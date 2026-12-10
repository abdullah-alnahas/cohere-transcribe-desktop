//! `CliTranscriber`: the v1 backend (Spec 1, Approach 1).
//!
//! Spawns the pinned prebuilt `transcribe` binary from
//! `second-state/cohere_transcribe_rs` as a child process. Contract
//! (probed in Phase 1): transcript text on stdout, logs on stderr,
//! exit status always checked. All argument construction and output
//! parsing lives here and nowhere else.

use std::ffi::OsString;

use crate::childproc::{probe_ok, run_process};
use std::time::Duration;

use crate::domain::{
    CancelToken, Capabilities, JobEvent, ModelSize, ProgressSink, Stage, TranscribeError,
    TranscribeRequest, Transcriber, Transcript, Word,
};
use crate::store::ModelStore;

#[derive(Clone, Debug)]
pub struct CliTranscriber {
    store: ModelStore,
}

impl CliTranscriber {
    pub fn new(store: ModelStore) -> Self {
        Self { store }
    }

    /// Probe `<binary> --help`: proves the binary (and its bundled libs)
    /// actually executes on this machine, not just that the file exists.
    /// Exit 127 conventionally means a shared library is missing.
    fn probe_binary(&self) -> Result<(), TranscribeError> {
        let bin = self.store.binary_path();
        if !bin.is_file() {
            return Err(TranscribeError::BackendNotFound { path: bin });
        }
        // Bounded probe (Spec 2 AC3): a hung binary can no longer wedge
        // readiness forever.
        if probe_ok(
            &bin,
            &[OsString::from("--help")],
            std::time::Duration::from_secs(10),
        ) {
            Ok(())
        } else {
            Err(TranscribeError::BackendFailed {
                exit: None,
                stderr_tail: format!(
                    "`{} --help` did not exit 0 within 10s (a 127 exit usually means a bundled library is missing next to the binary)",
                    bin.display()
                ),
            })
        }
    }
}

impl Default for CliTranscriber {
    fn default() -> Self {
        Self::new(ModelStore::new())
    }
}

impl Transcriber for CliTranscriber {
    fn capabilities(&self) -> Capabilities {
        // The pinned CLI prints per-word `start end word` lines with
        // `--word-timestamps` (probed 2026-12-10, Spec 2 AC8). It has no
        // segment/diarization output, so `segments` stays false.
        Capabilities {
            word_timestamps: true,
            segments: false,
        }
    }

    fn check_ready(&self, model: ModelSize) -> Result<(), TranscribeError> {
        // Backend-owned readiness (Spec 2 AC7): our own store is the only
        // one that matters — no caller-supplied dual-store parameter.
        self.store.check_ready(model)?;
        self.probe_binary()
    }

    fn transcribe(
        &self,
        req: &TranscribeRequest,
        cancel: &CancelToken,
        emit: ProgressSink<'_>,
    ) -> Result<Transcript, TranscribeError> {
        self.store.check_ready(req.model)?;
        emit(JobEvent::Stage(Stage::Transcribing));

        let bin = self.store.binary_path();
        let model_dir = self.store.model_dir(req.model);
        let mut args: Vec<OsString> = vec![
            "-m".into(),
            model_dir.as_os_str().to_os_string(),
            "--language".into(),
            req.language.as_cli_arg().into(),
            "--transcript-mode".into(),
            req.mode.as_cli_arg().into(),
        ];
        if req.word_timestamps {
            args.push("--word-timestamps".into());
        }
        args.push(req.wav_path.as_os_str().to_os_string());
        let word_timestamps = req.word_timestamps;
        let out = run_process(&bin, &args, cancel, &mut |line| {
            use crate::childproc::OutputLine;
            match line {
                OutputLine::Stderr(line) => emit(JobEvent::Log(line)),
                OutputLine::Stdout(line) => {
                    // Live preview only (Spec 9): transcript text lines,
                    // never the `start end word` timestamp lines. The
                    // pinned binary emits everything at the end today,
                    // but a streaming backend fills the panel gradually.
                    // Final parsing below stays authoritative either way.
                    let trimmed = line.trim();
                    if !trimmed.is_empty()
                        && !(word_timestamps && parse_word_line(trimmed).is_some())
                    {
                        emit(JobEvent::TranscriptChunk(format!("{trimmed}\n")));
                    }
                }
            }
        })?
        .ensure_success()?;
        let transcript = parse_cli_output(&out.stdout, req.model, req.word_timestamps)?;
        if transcript.text.is_empty() {
            return Err(TranscribeError::InvalidOutput(
                "no speech detected: the model produced no transcript text \
                 (the file may contain no speech, or only music/tones)"
                    .to_string(),
            ));
        }
        emit(JobEvent::Stage(Stage::Done));
        Ok(transcript)
    }
}

/// Parse CLI stdout.
///
/// Without timestamps this is the trimmed transcript text. With
/// `--word-timestamps` the pinned binary prints the transcript lines
/// first, then one line per word: `<start_secs> <end_secs> <word...>`
/// (word text may itself contain spaces). Lines before the first word
/// line form the transcript text; word lines become `Word`s with
/// `speaker: None` (the CLI does no diarization).
pub fn parse_cli_output(
    stdout: &str,
    model: ModelSize,
    word_timestamps: bool,
) -> Result<Transcript, TranscribeError> {
    if !word_timestamps {
        return Ok(Transcript::plain(stdout.trim().to_string(), model));
    }
    let mut text_lines: Vec<&str> = Vec::new();
    let mut words: Vec<Word> = Vec::new();
    for line in stdout.lines() {
        if let Some(word) = parse_word_line(line) {
            words.push(word);
        } else if words.is_empty() {
            text_lines.push(line);
        }
        // Non-word lines after word lines start are ignored: the probed
        // format never produces them, and the transcript text is already
        // complete by then.
    }
    let text = text_lines.join("\n").trim().to_string();
    let mut transcript = Transcript::plain(text, model);
    transcript.words = Some(words);
    Ok(transcript)
}

/// One `--word-timestamps` output line: two leading float seconds then the
/// word (the rest of the line). Returns `None` for transcript text lines.
fn parse_word_line(line: &str) -> Option<Word> {
    let mut tokens = line.split_whitespace();
    let start: f64 = tokens.next()?.parse().ok()?;
    let end: f64 = tokens.next()?.parse().ok()?;
    let word = tokens.collect::<Vec<_>>().join(" ");
    if word.is_empty() || !start.is_finite() || !end.is_finite() || end < start {
        return None;
    }
    Some(Word {
        text: word,
        start: Duration::from_secs_f64(start),
        end: Duration::from_secs_f64(end),
        speaker: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_output_is_trimmed_text() {
        let tr = parse_cli_output("  hello world \n", ModelSize::Nano, false).unwrap();
        assert_eq!(tr.text, "hello world");
        assert!(tr.words.is_none());
    }

    #[test]
    fn word_timestamp_output_parses_text_and_words() {
        // Fixture shape probed from the real binary (Spec 2, 2026-12-10):
        // transcript line, then `start end word` lines.
        let stdout = [
            "The quick brown fox jumps over the lazy dog.",
            "   0.41    0.52  The",
            "   0.52    0.80  quick",
            "   3.13    3.65  dog.",
            "",
        ]
        .join("\n");
        let tr = parse_cli_output(&stdout, ModelSize::Nano, true).unwrap();
        assert_eq!(tr.text, "The quick brown fox jumps over the lazy dog.");
        let words = tr.words.as_ref().unwrap();
        assert_eq!(words.len(), 3);
        assert_eq!(words[0].text, "The");
        assert_eq!(words[0].start, Duration::from_millis(410));
        assert_eq!(words[0].end, Duration::from_millis(520));
        assert_eq!(words[2].text, "dog.");
        assert_eq!(words[2].end, Duration::from_millis(3650));
        assert!(words.iter().all(|w| w.speaker.is_none()));
    }

    #[test]
    fn word_lines_may_contain_spaces_and_follow_multiline_text() {
        let stdout = "first line\nsecond line\n1.00 2.50 New York\n";
        let tr = parse_cli_output(stdout, ModelSize::Full, true).unwrap();
        assert_eq!(tr.text, "first line\nsecond line");
        let words = tr.words.as_ref().unwrap();
        assert_eq!(words[0].text, "New York");
        assert_eq!(tr.model_used, ModelSize::Full);
    }

    #[test]
    fn word_timestamp_parser_ignores_malformed_lines() {
        // Bad lines (end < start, non-numeric, missing word) are not word
        // records; they must not panic or fabricate words.
        let stdout = [
            "Hello world.",
            "0.00 0.50 Hello",
            "1.00 0.50 backwards", // end < start -> ignored
            "nan 1.00 nope",       // non-finite -> ignored
            "0.50 1.00",           // missing word text -> ignored
            "0.50 1.00 world",
        ]
        .join("\n");
        let tr = parse_cli_output(&stdout, ModelSize::Nano, true).unwrap();
        assert_eq!(tr.text, "Hello world.");
        let words = tr.words.as_ref().unwrap();
        assert_eq!(words.len(), 2);
        assert_eq!(words[0].text, "Hello");
        assert_eq!(words[1].text, "world");
    }

    #[test]
    fn word_timestamp_mode_with_no_word_lines_yields_empty_words() {
        let tr = parse_cli_output("just text\n", ModelSize::Nano, true).unwrap();
        assert_eq!(tr.text, "just text");
        assert!(tr.words.as_ref().unwrap().is_empty());
    }

    #[test]
    fn capabilities_advertise_word_timestamps_honestly() {
        let cli = CliTranscriber::default();
        assert!(cli.capabilities().word_timestamps);
        assert!(!cli.capabilities().segments);
    }
}
