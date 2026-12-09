//! Backend-neutral domain types for Spec 1 (see `codev/specs/1-video-transcription.md`).
//!
//! The GUI, job runner, and renderers depend only on these types. Concrete
//! transcription backends (`CliTranscriber`, future server/libtorch) and media
//! preparers (ffmpeg, fake) implement the traits here; no subprocess or
//! libtorch types leak across this boundary.

use std::fmt;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

/// Which cached Cohere Transcribe 2.0 weights to use. Nano is the default;
/// both sizes are cached side by side (see `ModelStore`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ModelSize {
    #[default]
    Nano,
    Full,
}

impl ModelSize {
    pub fn dir_name(self) -> &'static str {
        match self {
            ModelSize::Nano => "nano",
            ModelSize::Full => "full",
        }
    }

    pub fn hf_repo(self) -> &'static str {
        match self {
            ModelSize::Nano => "CohereLabs/cohere-transcribe-2.0-nano",
            ModelSize::Full => "CohereLabs/cohere-transcribe-2.0",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            ModelSize::Nano => "Nano (0.45B, default)",
            ModelSize::Full => "Full (2B)",
        }
    }
}

/// Spoken language: automatic detection (default) or an explicit code.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Language {
    #[default]
    Auto,
    Code(String),
}

impl Language {
    /// Language codes the model was trained on (Cohere Transcribe 2.0 card).
    pub const SUPPORTED: [&'static str; 14] = [
        "ar", "de", "el", "en", "es", "fr", "it", "ja", "ko", "nl", "pl", "pt", "vi", "zh",
    ];

    pub fn is_supported_code(code: &str) -> bool {
        Self::SUPPORTED.contains(&code)
    }

    /// Value passed to the backend (`--language auto|en|...`).
    pub fn as_cli_arg(&self) -> &str {
        match self {
            Language::Auto => "auto",
            Language::Code(code) => code.as_str(),
        }
    }
}

impl fmt::Display for Language {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_cli_arg())
    }
}

/// Verbatim keeps fillers/repetitions; Clean drops them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TranscriptMode {
    #[default]
    Verbatim,
    Clean,
}

impl TranscriptMode {
    pub fn as_cli_arg(self) -> &'static str {
        match self {
            TranscriptMode::Verbatim => "verbatim",
            TranscriptMode::Clean => "clean",
        }
    }
}

/// One transcription job. `media_path` is the user-picked video/audio file;
/// `wav_path` is the prepared 16 kHz mono WAV the backend actually reads
/// (set by the job runner after media preparation).
#[derive(Clone, Debug)]
pub struct TranscribeRequest {
    pub media_path: PathBuf,
    pub wav_path: PathBuf,
    pub model: ModelSize,
    pub language: Language,
    pub mode: TranscriptMode,
    /// Reserved for structured-output backends; v1 always requests `false`.
    /// Backends that cannot honour a `true` request return
    /// [`TranscribeError::Unsupported`] instead of silently dropping data.
    pub word_timestamps: bool,
}

impl TranscribeRequest {
    pub fn new(media_path: PathBuf, wav_path: PathBuf) -> Self {
        Self {
            media_path,
            wav_path,
            model: ModelSize::default(),
            language: Language::default(),
            mode: TranscriptMode::default(),
            word_timestamps: false,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Word {
    pub text: String,
    pub start: Duration,
    pub end: Duration,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Segment {
    pub text: String,
    pub start: Duration,
    pub end: Duration,
    pub words: Vec<Word>,
}

/// Backend result. In v1 (CLI backend) only `text` is populated;
/// `words`/`segments` stay empty until a structured backend lands.
#[derive(Clone, Debug, PartialEq)]
pub struct Transcript {
    pub text: String,
    pub detected_language: Option<String>,
    pub words: Option<Vec<Word>>,
    pub segments: Vec<Segment>,
    pub model_used: ModelSize,
    pub duration: Option<Duration>,
}

impl Transcript {
    /// Plain-text transcript (the v1 shape).
    pub fn plain(text: String, model_used: ModelSize) -> Self {
        Self {
            text,
            detected_language: None,
            words: None,
            segments: Vec::new(),
            model_used,
            duration: None,
        }
    }
}

/// What a backend can produce; the GUI uses this to decide which controls
/// to enable (e.g. word-timestamp export stays off until supported).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Capabilities {
    pub word_timestamps: bool,
    pub segments: bool,
}

/// Coarse job stage. v1 deliberately reports stages + raw log lines instead
/// of percentages: no backend here can report a truthful fraction.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Stage {
    ExtractingAudio,
    LoadingModel(ModelSize),
    Transcribing,
    Done,
}

/// Events flowing from the job worker to the GUI over an mpsc channel.
#[derive(Clone, Debug)]
pub enum JobEvent {
    Stage(Stage),
    /// One raw backend log line (stderr), for display only.
    Log(String),
    Completed(Result<Transcript, TranscribeError>),
}

#[derive(Clone, Debug)]
pub enum TranscribeError {
    Cancelled,
    /// Requested feature not available in this backend (never silently dropped).
    Unsupported(&'static str),
    BackendNotFound { path: PathBuf },
    BackendFailed {
        exit: Option<i32>,
        stderr_tail: String,
    },
    InvalidOutput(String),
    ModelMissing {
        dir: PathBuf,
        missing: Vec<String>,
    },
    DownloadFailed {
        url: String,
        message: String,
    },
    Io(String),
}

impl fmt::Display for TranscribeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TranscribeError::Cancelled => write!(f, "cancelled"),
            TranscribeError::Unsupported(what) => write!(f, "unsupported: {what}"),
            TranscribeError::BackendNotFound { path } => {
                write!(f, "backend executable not found: {}", path.display())
            }
            TranscribeError::BackendFailed { exit, stderr_tail } => {
                let tail = stderr_tail.trim();
                match exit {
                    Some(code) => write!(f, "backend failed (exit {code}): {tail}"),
                    None => write!(f, "backend failed: {tail}"),
                }
            }
            TranscribeError::InvalidOutput(what) => write!(f, "invalid backend output: {what}"),
            TranscribeError::ModelMissing { dir, missing } => write!(
                f,
                "model files missing in {}: {}",
                dir.display(),
                missing.join(", ")
            ),
            TranscribeError::DownloadFailed { url, message } => {
                write!(f, "download failed ({url}): {message}")
            }
            TranscribeError::Io(msg) => write!(f, "io error: {msg}"),
        }
    }
}

impl std::error::Error for TranscribeError {}

impl From<std::io::Error> for TranscribeError {
    fn from(e: std::io::Error) -> Self {
        TranscribeError::Io(e.to_string())
    }
}

/// Cooperative cancellation flag shared between GUI and worker thread.
/// For subprocess backends, setting this kills + reaps the active child.
#[derive(Clone, Default)]
pub struct CancelToken(Arc<AtomicBool>);

impl CancelToken {
    pub fn new() -> Self {
        Self(Arc::new(AtomicBool::new(false)))
    }

    pub fn cancel(&self) {
        self.0.store(true, Ordering::SeqCst);
    }

    pub fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::SeqCst)
    }
}

pub type ProgressSink<'a> = &'a mut (dyn FnMut(JobEvent) + Send);

/// Turns a user media file (video container etc.) into the 16 kHz mono WAV
/// every backend consumes. Kept outside `Transcriber` so backends never need
/// to know about video formats.
pub trait MediaPreparer: Send + Sync {
    /// Verify the tool this preparer needs (e.g. ffmpeg binary) exists and
    /// runs. Part of overall readiness: the GUI must never enable Transcribe
    /// only to fail at audio extraction.
    fn check_ready(&self) -> Result<(), TranscribeError> {
        Ok(())
    }

    fn prepare(
        &self,
        src: &std::path::Path,
        dst_wav: &std::path::Path,
        cancel: &CancelToken,
        emit: ProgressSink<'_>,
    ) -> Result<(), TranscribeError>;
}

/// Transcription backend. Implementations are synchronous and run on one
/// dedicated worker thread (never the GUI thread); a job is in flight at
/// most once. The backend is constructed from `Send + Sync` config inside
/// that worker thread, so a future non-`Send` in-process model also fits.
pub trait Transcriber: Send + Sync {
    fn capabilities(&self) -> Capabilities;

    /// Verify everything this backend needs at runtime (binary, libraries,
    /// model files for `model`) exists. Called before enabling Transcribe.
    fn check_ready(
        &self,
        model: ModelSize,
        store: &crate::store::ModelStore,
    ) -> Result<(), TranscribeError>;

    /// Blocking transcription of `req.wav_path`. Emits `JobEvent`s via
    /// `emit`; polls `cancel` and aborts promptly when set.
    fn transcribe(
        &self,
        req: &TranscribeRequest,
        cancel: &CancelToken,
        emit: ProgressSink<'_>,
    ) -> Result<Transcript, TranscribeError>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nano_is_default_model() {
        assert_eq!(ModelSize::default(), ModelSize::Nano);
        assert_eq!(Language::default(), Language::Auto);
        assert_eq!(TranscriptMode::default(), TranscriptMode::Verbatim);
    }

    #[test]
    fn language_cli_args_and_supported_codes() {
        assert_eq!(Language::Auto.as_cli_arg(), "auto");
        assert_eq!(Language::Code("fr".into()).as_cli_arg(), "fr");
        assert!(Language::is_supported_code("zh"));
        assert!(!Language::is_supported_code("xx"));
    }

    #[test]
    fn cancel_token_starts_clear_and_latches() {
        let t = CancelToken::new();
        assert!(!t.is_cancelled());
        let clone = t.clone();
        clone.cancel();
        assert!(t.is_cancelled());
    }

    #[test]
    fn plain_transcript_has_no_structured_fields() {
        let tr = Transcript::plain("hello".into(), ModelSize::Full);
        assert_eq!(tr.text, "hello");
        assert!(tr.words.is_none());
        assert!(tr.segments.is_empty());
        assert_eq!(tr.model_used, ModelSize::Full);
    }
}
