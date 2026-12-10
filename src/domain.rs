//! Backend-neutral domain types for Spec 1 (see `codev/specs/1-video-transcription.md`).
//!
//! The GUI, job runner, and renderers depend only on these types. Concrete
//! transcription backends (`CliTranscriber`, future server/libtorch) and media
//! preparers (ffmpeg, fake) implement the traits here; no subprocess or
//! libtorch types leak across this boundary.

use std::fmt;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

/// Which cached Cohere Transcribe 2.0 weights to use. Nano is the default;
/// both sizes are cached side by side (see `ModelStore`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ModelSize {
    #[default]
    Nano,
    Full,
}

/// Manifest descriptor for one downloadable model (Spec 2 AC7): identity,
/// display label, cache dir name, and upstream repo. The pinned revision
/// and per-file sizes/hashes live with the store's `ModelSpec`, which
/// references this descriptor — adding a model means adding a descriptor
/// and a spec, not editing scattered match arms.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ModelDescriptor {
    pub id: &'static str,
    pub label: &'static str,
    pub dir_name: &'static str,
    pub hf_repo: &'static str,
}

pub const NANO_DESCRIPTOR: ModelDescriptor = ModelDescriptor {
    id: "cohere-transcribe-2.0-nano",
    label: "Nano (0.45B, default)",
    dir_name: "nano",
    hf_repo: "CohereLabs/cohere-transcribe-2.0-nano",
};

pub const FULL_DESCRIPTOR: ModelDescriptor = ModelDescriptor {
    id: "cohere-transcribe-2.0",
    label: "Full (2B)",
    dir_name: "full",
    hf_repo: "CohereLabs/cohere-transcribe-2.0",
};

impl ModelSize {
    pub fn descriptor(self) -> &'static ModelDescriptor {
        match self {
            ModelSize::Nano => &NANO_DESCRIPTOR,
            ModelSize::Full => &FULL_DESCRIPTOR,
        }
    }

    pub fn dir_name(self) -> &'static str {
        self.descriptor().dir_name
    }

    pub fn hf_repo(self) -> &'static str {
        self.descriptor().hf_repo
    }

    pub fn label(self) -> &'static str {
        self.descriptor().label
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

    #[cfg(test)]
    pub(crate) fn is_supported_code(code: &str) -> bool {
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
    /// Request per-word timestamps. Backends advertise support via
    /// [`Capabilities`]; one that cannot honour a `true` request returns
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
    /// Diarization speaker label when the backend provides one;
    /// `None` for the CLI backend (Spec 2 AC8).
    pub speaker: Option<String>,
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

/// Monotonic id tagging every event of one job on the worker->GUI stream,
/// so stale events from a previous job can never be mistaken for the
/// current one (Spec 2 AC7).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct JobId(pub u64);

impl std::fmt::Display for JobId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// Events flowing from a backend to the job runner (internal stream).
/// The runner tags these with a [`JobId`] when forwarding to the GUI.
#[derive(Clone, Debug)]
pub enum JobEvent {
    Stage(Stage),
    /// One raw backend log line (stderr), for display only.
    Log(String),
    /// One fragment of transcript text, emitted as the backend produces
    /// it (Spec 9). Fragments are appended verbatim by the GUI, so the
    /// emitter owns any trailing separators. The final parsed
    /// `Transcript` stays authoritative — chunks are only a live preview.
    TranscriptChunk(String),
    Completed(Result<Transcript, TranscribeError>),
}

#[derive(Clone, Debug)]
pub enum TranscribeError {
    Cancelled,
    /// Requested feature not available in this backend (never silently dropped).
    Unsupported(&'static str),
    BackendNotFound {
        path: PathBuf,
    },
    BackendFailed {
        exit: Option<i32>,
        stderr_tail: String,
    },
    /// An external tool we depend on (e.g. ffmpeg) exists but does not run.
    /// Downloading our own artifacts cannot fix this, so it is distinct
    /// from `BackendFailed` (Bugfix: misleading repair action).
    ToolBroken {
        tool: String,
        reason: String,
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
            TranscribeError::ToolBroken { tool, reason } => {
                write!(f, "{tool} is not working: {reason}")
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
    fn check_ready(&self, model: ModelSize) -> Result<(), TranscribeError>;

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
    fn job_id_displays_its_number() {
        // Spec 5 F2: callers should not need Debug formatting.
        assert_eq!(JobId(42).to_string(), "42");
        assert_eq!(format!("job {}", JobId(7)), "job 7");
    }

    #[test]
    fn model_descriptors_are_distinct_and_consistent() {
        let nano = ModelSize::Nano.descriptor();
        let full = ModelSize::Full.descriptor();
        assert_ne!(nano.id, full.id);
        assert_ne!(nano.dir_name, full.dir_name);
        assert_ne!(nano.hf_repo, full.hf_repo);
        assert_eq!(ModelSize::Nano.label(), nano.label);
        assert_eq!(ModelSize::Full.dir_name(), full.dir_name);
        assert_eq!(ModelSize::Nano.hf_repo(), nano.hf_repo);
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
