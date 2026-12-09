//! Job runner: owns the one-job-at-a-time pipeline on a worker thread.
//!
//! `run_job` is what the GUI spawns: prepare audio (temp dir, always
//! cleaned up) -> transcribe -> exactly one `Completed` event. Backends
//! and preparers only emit `Stage`/`Log` events; the runner owns the
//! terminal event so the GUI state machine stays trivial.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::Sender;

use crate::domain::{
    CancelToken, JobEvent, Language, MediaPreparer, ModelSize, TranscribeError,
    TranscribeRequest, TranscriptMode, Transcriber,
};

/// Everything needed to start one job (GUI-owned inputs).
#[derive(Clone, Debug)]
pub struct JobSpec {
    pub media_path: PathBuf,
    pub model: ModelSize,
    pub language: Language,
    pub mode: TranscriptMode,
}

impl JobSpec {
    pub fn new(media_path: PathBuf) -> Self {
        Self {
            media_path,
            model: ModelSize::default(),
            language: Language::default(),
            mode: TranscriptMode::default(),
        }
    }
}

/// Run one job to completion, sending every event (including the terminal
/// `Completed`) to `tx`. Blocking; call on a dedicated worker thread.
pub fn run_job(
    preparer: &dyn MediaPreparer,
    transcriber: &dyn Transcriber,
    spec: &JobSpec,
    cancel: &CancelToken,
    tx: &Sender<JobEvent>,
) {
    let result = run_pipeline(preparer, transcriber, spec, cancel, tx);
    let _ = tx.send(JobEvent::Completed(result));
}

fn run_pipeline(
    preparer: &dyn MediaPreparer,
    transcriber: &dyn Transcriber,
    spec: &JobSpec,
    cancel: &CancelToken,
    tx: &Sender<JobEvent>,
) -> Result<crate::domain::Transcript, TranscribeError> {
    // Per-job temp dir: removed on Drop, i.e. on success, error, and cancel.
    let tmp = tempfile::tempdir().map_err(TranscribeError::from)?;
    let wav_path = tmp.path().join("audio.wav");

    {
        let tx2 = tx.clone();
        preparer.prepare(&spec.media_path, &wav_path, cancel, &mut |e| {
            let _ = tx2.send(e);
        })?;
    }

    let req = TranscribeRequest {
        media_path: spec.media_path.clone(),
        wav_path,
        model: spec.model,
        language: spec.language.clone(),
        mode: spec.mode,
        word_timestamps: false,
    };
    let tx3 = tx.clone();
    transcriber.transcribe(&req, cancel, &mut |e| {
        let _ = tx3.send(e);
    })
}

/// Convenience bundle for the GUI: preparer + transcriber behind `Arc`s so
/// the worker thread can own them while the UI keeps spawn parameters.
#[derive(Clone)]
pub struct JobRunner {
    pub preparer: Arc<dyn MediaPreparer>,
    pub transcriber: Arc<dyn Transcriber>,
}

impl JobRunner {
    pub fn new(preparer: Arc<dyn MediaPreparer>, transcriber: Arc<dyn Transcriber>) -> Self {
        Self {
            preparer,
            transcriber,
        }
    }

    /// Full readiness: transcriber (binary + model) *and* preparer (ffmpeg),
    /// so the GUI never enables a job that would fail at extraction.
    pub fn check_ready(
        &self,
        model: ModelSize,
        store: &crate::store::ModelStore,
    ) -> Result<(), TranscribeError> {
        self.transcriber.check_ready(model, store)?;
        self.preparer.check_ready()
    }

    pub fn run(&self, spec: &JobSpec, cancel: &CancelToken, tx: &Sender<JobEvent>) {
        run_job(
            self.preparer.as_ref(),
            self.transcriber.as_ref(),
            spec,
            cancel,
            tx,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{JobEvent as Ev, TranscribeError};
    use crate::mock::{FakeMediaPreparer, MockTranscriber};
    use std::sync::Mutex;

    #[test]
    fn run_job_with_fakes_completes_and_cleans_temp() {
        // Recording preparer: captures the wav path so we can assert cleanup.
        struct RecordingPreparer {
            seen: Arc<Mutex<Vec<PathBuf>>>,
        }
        impl MediaPreparer for RecordingPreparer {
            fn prepare(
                &self,
                _src: &std::path::Path,
                dst: &std::path::Path,
                _cancel: &CancelToken,
                _emit: crate::domain::ProgressSink<'_>,
            ) -> Result<(), TranscribeError> {
                self.seen.lock().unwrap().push(dst.to_path_buf());
                std::fs::write(dst, b"wav").map_err(TranscribeError::from)?;
                Ok(())
            }
        }

        let seen = Arc::new(Mutex::new(Vec::new()));
        let preparer = RecordingPreparer {
            seen: seen.clone(),
        };
        let mock = MockTranscriber {
            text: "hello runner".into(),
            delay: std::time::Duration::from_millis(10),
        };
        let (tx, rx) = std::sync::mpsc::channel();
        let spec = JobSpec::new(PathBuf::from("video.mp4"));
        run_job(&preparer, &mock, &spec, &CancelToken::new(), &tx);

        let events: Vec<JobEvent> = rx.try_iter().collect();
        assert!(matches!(
            events.last().unwrap(),
            Ev::Completed(Ok(t)) if t.text == "hello runner"
        ));
        let wav = seen.lock().unwrap()[0].clone();
        assert!(!wav.exists(), "temp wav must be cleaned up: {wav:?}");
    }

    #[test]
    fn run_job_cancelled_reports_cancelled() {
        let preparer = FakeMediaPreparer;
        let mock = MockTranscriber {
            text: "never".into(),
            delay: std::time::Duration::from_secs(5),
        };
        let token = CancelToken::new();
        token.cancel();
        let (tx, rx) = std::sync::mpsc::channel();
        let spec = JobSpec::new(PathBuf::from("video.mp4"));
        run_job(&preparer, &mock, &spec, &token, &tx);
        let events: Vec<JobEvent> = rx.try_iter().collect();
        assert!(matches!(
            events.last().unwrap(),
            Ev::Completed(Err(TranscribeError::Cancelled))
        ));
    }
}
