//! `CliTranscriber`: the v1 backend (Spec 1, Approach 1).
//!
//! Spawns the pinned prebuilt `transcribe` binary from
//! `second-state/cohere_transcribe_rs` as a child process. Contract
//! (probed in Phase 1): transcript text on stdout, logs on stderr,
//! exit status always checked. All argument construction and output
//! parsing lives here and nowhere else.

use std::ffi::OsString;

use crate::childproc::run_process;
use crate::domain::{
    CancelToken, Capabilities, JobEvent, ModelSize, ProgressSink, Stage, TranscribeError,
    TranscribeRequest, Transcriber, Transcript,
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

    pub fn store(&self) -> &ModelStore {
        &self.store
    }

    /// Probe `<binary> --help`: proves the binary (and its bundled libs)
    /// actually executes on this machine, not just that the file exists.
    /// Exit 127 conventionally means a shared library is missing.
    fn probe_binary(&self) -> Result<(), TranscribeError> {
        let bin = self.store.binary_path();
        if !bin.is_file() {
            return Err(TranscribeError::BackendNotFound { path: bin });
        }
        let out = run_process(&bin, &[OsString::from("--help")], &CancelToken::new(), &mut |_| {})?;
        match out.exit_code {
            Some(0) => Ok(()),
            code => Err(TranscribeError::BackendFailed {
                exit: code,
                stderr_tail: if out.stderr_tail.is_empty() {
                    format!(
                        "`{} --help` exited {:?} (127 usually means a bundled library is missing next to the binary)",
                        bin.display(),
                        code
                    )
                } else {
                    out.stderr_tail
                },
            }),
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
        // v1 CLI usage is plain-text only; structured output is a
        // future backend (or a future CLI parsing mode).
        Capabilities::default()
    }

    fn check_ready(&self, model: ModelSize, store: &ModelStore) -> Result<(), TranscribeError> {
        // `store` is the caller's store; normally identical to ours.
        store.check_ready(model)?;
        // Probe *our* resolved binary — when stores differ (tests), ours wins.
        let _ = store;
        self.probe_binary()
    }

    fn transcribe(
        &self,
        req: &TranscribeRequest,
        cancel: &CancelToken,
        emit: ProgressSink<'_>,
    ) -> Result<Transcript, TranscribeError> {
        if req.word_timestamps {
            return Err(TranscribeError::Unsupported(
                "word timestamps (CLI backend v1)",
            ));
        }
        self.store.check_ready(req.model)?;
        emit(JobEvent::Stage(Stage::Transcribing));

        let bin = self.store.binary_path();
        let model_dir = self.store.model_dir(req.model);
        let args: Vec<OsString> = vec![
            "-m".into(),
            model_dir.as_os_str().to_os_string(),
            "--language".into(),
            req.language.as_cli_arg().into(),
            "--transcript-mode".into(),
            req.mode.as_cli_arg().into(),
            req.wav_path.as_os_str().to_os_string(),
        ];
        let out = run_process(&bin, &args, cancel, &mut |line| {
            emit(JobEvent::Log(line));
        })?;
        match out.exit_code {
            Some(0) => {}
            code => {
                return Err(TranscribeError::BackendFailed {
                    exit: code,
                    stderr_tail: out.stderr_tail,
                });
            }
        }
        let text = out.stdout.trim().to_string();
        if text.is_empty() {
            return Err(TranscribeError::InvalidOutput(
                "backend exited successfully but produced no transcript text".to_string(),
            ));
        }
        emit(JobEvent::Stage(Stage::Done));
        Ok(Transcript::plain(text, req.model))
    }
}
