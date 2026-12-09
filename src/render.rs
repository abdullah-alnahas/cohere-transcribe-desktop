//! Pure rendering of a [`Transcript`] to on-disk formats.
//! TXT (Spec 1) plus SRT/VTT subtitles (Spec 2 AC8). Cue timing comes
//! from word timestamps when present, else segment timings, else one
//! fallback cue spanning the known duration (or the first second).

use std::time::Duration;

use crate::domain::{Segment, Transcript, Word};

/// Render as plain text: the transcript trimmed, with exactly one
/// trailing newline (empty transcript renders as an empty string).
pub fn render_txt(transcript: &Transcript) -> String {
    let text = transcript.text.trim();
    if text.is_empty() {
        String::new()
    } else {
        format!("{text}\n")
    }
}

/// One subtitle cue.
struct Cue {
    start: Duration,
    end: Duration,
    text: String,
}

/// Group words into readable cues: break on a >=0.8s silence gap, after
/// sentence-ending punctuation, or at 7 words.
fn cues_from_words(words: &[Word]) -> Vec<Cue> {
    let mut cues = Vec::new();
    let mut cur: Vec<&Word> = Vec::new();
    let mut prev_end: Option<Duration> = None;
    for word in words {
        let gap_break =
            prev_end.is_some_and(|pe| word.start.saturating_sub(pe) >= Duration::from_millis(800));
        let sentence_break = cur
            .last()
            .is_some_and(|w| w.text.ends_with(['.', '?', '!']));
        if !cur.is_empty() && (gap_break || sentence_break || cur.len() >= 7) {
            cues.push(Cue {
                start: cur[0].start,
                end: cur[cur.len() - 1].end,
                text: cur
                    .iter()
                    .map(|w| w.text.as_str())
                    .collect::<Vec<_>>()
                    .join(" "),
            });
            cur.clear();
        }
        prev_end = Some(word.end);
        cur.push(word);
    }
    if !cur.is_empty() {
        cues.push(Cue {
            start: cur[0].start,
            end: cur[cur.len() - 1].end,
            text: cur
                .iter()
                .map(|w| w.text.as_str())
                .collect::<Vec<_>>()
                .join(" "),
        });
    }
    cues
}

fn cues_from_segments(segments: &[Segment]) -> Vec<Cue> {
    segments
        .iter()
        .filter(|s| !s.text.trim().is_empty())
        .map(|s| Cue {
            start: s.start,
            end: s.end.max(s.start + Duration::from_millis(1)),
            text: s.text.trim().to_string(),
        })
        .collect()
}

fn cues(transcript: &Transcript) -> Vec<Cue> {
    if let Some(words) = &transcript.words {
        if !words.is_empty() {
            return cues_from_words(words);
        }
    }
    if !transcript.segments.is_empty() {
        return cues_from_segments(&transcript.segments);
    }
    let text = transcript.text.trim();
    if text.is_empty() {
        return Vec::new();
    }
    let end = transcript
        .duration
        .filter(|d| *d > Duration::ZERO)
        .unwrap_or(Duration::from_secs(1));
    vec![Cue {
        start: Duration::ZERO,
        end,
        text: text.to_string(),
    }]
}

/// `HH:MM:SS.mmm` (VTT) or `HH:MM:SS,mmm` (SRT).
fn fmt_ts(d: Duration, millis_sep: char) -> String {
    let total_ms = d.as_millis() as u64;
    let h = total_ms / 3_600_000;
    let m = (total_ms / 60_000) % 60;
    let s = (total_ms / 1_000) % 60;
    let ms = total_ms % 1_000;
    format!("{h:02}:{m:02}:{s:02}{millis_sep}{ms:03}")
}

/// Render as SubRip (.srt): numbered cues, comma millisecond separator.
pub fn render_srt(transcript: &Transcript) -> String {
    let mut out = String::new();
    for (i, cue) in cues(transcript).iter().enumerate() {
        out.push_str(&format!(
            "{}\n{} --> {}\n{}\n\n",
            i + 1,
            fmt_ts(cue.start, ','),
            fmt_ts(cue.end, ','),
            cue.text
        ));
    }
    out
}

/// Render as WebVTT (.vtt): `WEBVTT` header, unnumbered cues, dot separator.
pub fn render_vtt(transcript: &Transcript) -> String {
    let mut out = String::from("WEBVTT\n\n");
    for cue in cues(transcript) {
        out.push_str(&format!(
            "{} --> {}\n{}\n\n",
            fmt_ts(cue.start, '.'),
            fmt_ts(cue.end, '.'),
            cue.text
        ));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{ModelSize, Segment};

    fn tr(text: &str) -> Transcript {
        Transcript::plain(text.to_string(), ModelSize::Nano)
    }

    fn word(text: &str, start_ms: u64, end_ms: u64) -> Word {
        Word {
            text: text.to_string(),
            start: Duration::from_millis(start_ms),
            end: Duration::from_millis(end_ms),
            speaker: None,
        }
    }

    #[test]
    fn txt_trims_and_adds_single_newline() {
        assert_eq!(render_txt(&tr("  hello world  \n\n")), "hello world\n");
    }

    #[test]
    fn txt_empty_is_empty() {
        assert_eq!(render_txt(&tr("   ")), "");
    }

    #[test]
    fn txt_preserves_internal_line_breaks() {
        assert_eq!(
            render_txt(&tr("line one\nline two")),
            "line one\nline two\n"
        );
    }

    #[test]
    fn srt_groups_words_into_sentence_cues() {
        let mut t = tr("The quick brown. Fox jumps.");
        t.words = Some(vec![
            word("The", 0, 400),
            word("quick", 410, 800),
            word("brown.", 810, 1200),
            word("Fox", 1250, 1600),
            word("jumps.", 1610, 2000),
        ]);
        assert_eq!(
            render_srt(&t),
            "1\n00:00:00,000 --> 00:00:01,200\nThe quick brown.\n\n\
             2\n00:00:01,250 --> 00:00:02,000\nFox jumps.\n\n"
        );
    }

    #[test]
    fn srt_breaks_cues_on_long_gaps() {
        let mut t = tr("a b");
        t.words = Some(vec![word("a", 0, 300), word("b", 1500, 1800)]);
        let srt = render_srt(&t);
        assert!(srt.contains("2\n00:00:01,500 --> 00:00:01,800\nb"), "{srt}");
    }

    #[test]
    fn srt_splits_long_runs_at_seven_words() {
        let mut t = tr("one two three four five six seven eight");
        t.words = Some(vec![
            word("one", 0, 100),
            word("two", 100, 200),
            word("three", 200, 300),
            word("four", 300, 400),
            word("five", 400, 500),
            word("six", 500, 600),
            word("seven", 600, 700),
            word("eight", 700, 800),
        ]);
        let srt = render_srt(&t);
        // First cue holds 7 words, second holds the remainder.
        assert!(
            srt.contains("1\n00:00:00,000 --> 00:00:00,700\none two three four five six seven"),
            "{srt}"
        );
        assert!(
            srt.contains("2\n00:00:00,700 --> 00:00:00,800\neight"),
            "{srt}"
        );
    }

    #[test]
    fn vtt_has_header_and_dot_separator() {
        let mut t = tr("hi there");
        t.words = Some(vec![word("hi", 0, 500), word("there", 600, 1040)]);
        let vtt = render_vtt(&t);
        assert!(vtt.starts_with("WEBVTT\n\n"), "{vtt}");
        assert!(
            vtt.contains("00:00:00.000 --> 00:00:01.040\nhi there"),
            "{vtt}"
        );
    }

    #[test]
    fn subtitles_fall_back_to_segments_then_plain_text() {
        let mut t = tr("ignored text");
        t.segments = vec![Segment {
            text: "segment one".to_string(),
            start: Duration::from_millis(1000),
            end: Duration::from_millis(2500),
            words: Vec::new(),
        }];
        assert!(render_srt(&t).contains("00:00:01,000 --> 00:00:02,500\nsegment one"));

        // No timings at all: single cue over the first second.
        assert_eq!(
            render_srt(&tr("plain only")),
            "1\n00:00:00,000 --> 00:00:01,000\nplain only\n\n"
        );
        assert_eq!(render_srt(&tr("  ")), "");
        assert_eq!(render_vtt(&tr("  ")), "WEBVTT\n\n");
    }
}
