//! Job runner + persistent worker (Spec 2 AC3/AC7).
//!
//! `run_job` is the one-shot pipeline: prepare audio (temp dir, always
//! cleaned up) -> transcribe -> exactly one terminal `Completed` event.
//! Backends/preparers emit untagged internal `JobEvent`s; the runner tags
//! everything with the job's `JobId` on the worker->GUI stream.
//!
//! `WorkerHandle` owns ONE persistent worker thread. The backend pair is
//! built *inside* that thread by a factory closure, so a future
//! non-`Send` in-process model (libtorch) fits without changing callers,
//! and readiness checks / capability queries run on the worker — never
//! the GUI thread. Jobs run one at a time (FIFO); a panicking backend is
//! caught (`catch_unwind`) and reported as an error `Completed` instead
//! of killing the worker, and if the worker ever does die the GUI sees a
//! disconnected event channel and can reset to Idle.

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;

use crate::domain::{
    CancelToken, Capabilities, JobEvent, JobId, Language, MediaPreparer, ModelSize, Stage,
    TranscribeError, TranscribeRequest, Transcriber, Transcript, TranscriptMode,
};

/// Everything needed to start one job (GUI-owned inputs).
#[derive(Clone, Debug)]
pub struct JobSpec {
    pub media_path: PathBuf,
    pub model: ModelSize,
    pub language: Language,
    pub mode: TranscriptMode,
    pub word_timestamps: bool,
}

impl JobSpec {
    pub fn new(media_path: PathBuf) -> Self {
        Self {
            media_path,
            model: ModelSize::default(),
            language: Language::default(),
            mode: TranscriptMode::default(),
            word_timestamps: false,
        }
    }
}

/// Events on the worker -> GUI stream. Everything job-related carries the
/// `JobId` the GUI assigned when it issued the command.
#[derive(Clone, Debug)]
pub enum WorkerEvent {
    Stage {
        job_id: JobId,
        stage: Stage,
    },
    Log {
        job_id: JobId,
        line: String,
    },
    /// Live transcript fragment (Spec 9); the GUI appends it verbatim.
    TranscriptChunk {
        job_id: JobId,
        text: String,
    },
    Completed {
        job_id: JobId,
        result: Result<Transcript, TranscribeError>,
    },
    Ready {
        model: ModelSize,
        result: Result<(), TranscribeError>,
    },
    Capabilities(Capabilities),
}

#[derive(Clone)]
pub enum WorkerCommand {
    Transcribe {
        job_id: JobId,
        spec: JobSpec,
        cancel: CancelToken,
    },
    CheckReady {
        model: ModelSize,
    },
    Capabilities,
    Shutdown,
}

/// Run one job to completion on the calling (worker) thread, sending
/// tagged events (including exactly one terminal `Completed`) to `tx`.
pub fn run_job(
    preparer: &dyn MediaPreparer,
    transcriber: &dyn Transcriber,
    spec: &JobSpec,
    job_id: JobId,
    cancel: &CancelToken,
    tx: &Sender<WorkerEvent>,
) {
    let tx2 = tx.clone();
    let mut emit = |e: JobEvent| {
        let tagged = match e {
            JobEvent::Stage(stage) => WorkerEvent::Stage { job_id, stage },
            JobEvent::Log(line) => WorkerEvent::Log { job_id, line },
            JobEvent::TranscriptChunk(text) => WorkerEvent::TranscriptChunk { job_id, text },
            // Backends never emit Completed (the runner owns it); forward
            // defensively rather than dropping.
            JobEvent::Completed(result) => WorkerEvent::Completed { job_id, result },
        };
        let _ = tx2.send(tagged);
    };
    let result = run_pipeline(preparer, transcriber, spec, cancel, &mut emit);
    let _ = tx.send(WorkerEvent::Completed { job_id, result });
}

fn run_pipeline(
    preparer: &dyn MediaPreparer,
    transcriber: &dyn Transcriber,
    spec: &JobSpec,
    cancel: &CancelToken,
    emit: &mut (dyn FnMut(JobEvent) + Send),
) -> Result<Transcript, TranscribeError> {
    // Per-job temp dir: removed on Drop, i.e. on success, error, and cancel.
    let tmp = tempfile::tempdir().map_err(TranscribeError::from)?;
    let wav_path = tmp.path().join("audio.wav");

    preparer.prepare(&spec.media_path, &wav_path, cancel, &mut |e| emit(e))?;

    let req = TranscribeRequest {
        media_path: spec.media_path.clone(),
        wav_path,
        model: spec.model,
        language: spec.language.clone(),
        mode: spec.mode,
        word_timestamps: spec.word_timestamps,
    };
    transcriber.transcribe(&req, cancel, &mut |e| emit(e))
}

/// Convenience bundle: preparer + transcriber behind `Arc`s.
#[derive(Clone)]
pub(crate) struct JobRunner {
    pub preparer: Arc<dyn MediaPreparer>,
    pub transcriber: Arc<dyn Transcriber>,
}

impl JobRunner {
    pub(crate) fn new(preparer: Arc<dyn MediaPreparer>, transcriber: Arc<dyn Transcriber>) -> Self {
        Self {
            preparer,
            transcriber,
        }
    }

    /// Full readiness: transcriber (binary + model) *and* preparer (ffmpeg),
    /// so the GUI never enables a job that would fail at extraction.
    /// Backend-owned (Spec 2 AC7): no caller store parameter.
    pub fn check_ready(&self, model: ModelSize) -> Result<(), TranscribeError> {
        self.transcriber.check_ready(model)?;
        self.preparer.check_ready()
    }
}

/// Handle to the persistent worker thread. Cheap to keep in the GUI;
/// commands are fire-and-forget, results arrive on the event channel.
pub struct WorkerHandle {
    cmd_tx: Sender<WorkerCommand>,
    events_rx: Receiver<WorkerEvent>,
}

impl WorkerHandle {
    /// Spawn the worker. `factory` runs *inside* the worker thread and
    /// returns the (preparer, transcriber) pair it will own for life.
    pub fn spawn<F>(factory: F) -> Self
    where
        F: FnOnce() -> (Arc<dyn MediaPreparer>, Arc<dyn Transcriber>) + Send + 'static,
    {
        let (cmd_tx, cmd_rx) = channel::<WorkerCommand>();
        let (ev_tx, events_rx) = channel::<WorkerEvent>();
        std::thread::spawn(move || {
            let (preparer, transcriber) = factory();
            let runner = JobRunner::new(preparer, transcriber);
            while let Ok(cmd) = cmd_rx.recv() {
                match cmd {
                    WorkerCommand::Transcribe {
                        job_id,
                        spec,
                        cancel,
                    } => {
                        let preparer: &dyn MediaPreparer = runner.preparer.as_ref();
                        let transcriber: &dyn Transcriber = runner.transcriber.as_ref();
                        let ev = ev_tx.clone();
                        // A panicking backend must not kill the worker:
                        // report it as this job's error and keep serving.
                        let outcome = catch_unwind(AssertUnwindSafe(|| {
                            run_job(preparer, transcriber, &spec, job_id, &cancel, &ev)
                        }));
                        if outcome.is_err() {
                            let _ = ev.send(WorkerEvent::Completed {
                                job_id,
                                result: Err(TranscribeError::Io(
                                    "worker backend panicked; job aborted".to_string(),
                                )),
                            });
                        }
                    }
                    WorkerCommand::CheckReady { model } => {
                        let result = catch_unwind(AssertUnwindSafe(|| runner.check_ready(model)))
                            .unwrap_or_else(|_| {
                                Err(TranscribeError::Io("readiness check panicked".to_string()))
                            });
                        let _ = ev_tx.send(WorkerEvent::Ready { model, result });
                    }
                    WorkerCommand::Capabilities => {
                        let _ = ev_tx
                            .send(WorkerEvent::Capabilities(runner.transcriber.capabilities()));
                    }
                    WorkerCommand::Shutdown => break,
                }
            }
        });
        Self { cmd_tx, events_rx }
    }

    pub fn transcribe(&self, job_id: JobId, spec: JobSpec, cancel: CancelToken) {
        let _ = self.cmd_tx.send(WorkerCommand::Transcribe {
            job_id,
            spec,
            cancel,
        });
    }

    pub fn check_ready(&self, model: ModelSize) {
        let _ = self.cmd_tx.send(WorkerCommand::CheckReady { model });
    }

    pub fn capabilities(&self) {
        let _ = self.cmd_tx.send(WorkerCommand::Capabilities);
    }

    pub fn shutdown(&self) {
        let _ = self.cmd_tx.send(WorkerCommand::Shutdown);
    }

    /// Drain all pending events. `WorkerDrain::Disconnected` means the
    /// worker thread is gone (channel disconnected) — the GUI must reset
    /// to Idle and surface an error rather than wait forever (Spec 2 AC3).
    /// Events received before the disconnect are preserved.
    pub fn try_drain(&self) -> WorkerDrain {
        let mut out = Vec::new();
        loop {
            match self.events_rx.try_recv() {
                Ok(e) => out.push(e),
                Err(std::sync::mpsc::TryRecvError::Empty) => return WorkerDrain::Events(out),
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    return WorkerDrain::Disconnected(out)
                }
            }
        }
    }
}

/// Result of [`WorkerHandle::try_drain`].
#[derive(Clone, Debug)]
pub enum WorkerDrain {
    /// Worker alive; these are the pending events (possibly empty).
    Events(Vec<WorkerEvent>),
    /// Worker thread gone; carries any events drained before the drop.
    Disconnected(Vec<WorkerEvent>),
}

impl Drop for WorkerHandle {
    fn drop(&mut self) {
        self.shutdown();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::TranscribeError;
    use crate::mock::{FakeMediaPreparer, MockTranscriber};
    use std::sync::Mutex;

    fn drain_all(rx: &Receiver<WorkerEvent>) -> Vec<WorkerEvent> {
        rx.try_iter().collect()
    }

    #[test]
    fn run_job_with_fakes_completes_and_cleans_temp() {
        struct RecordingPreparer {
            seen: Arc<Mutex<Vec<PathBuf>>>,
        }
        impl MediaPreparer for RecordingPreparer {
            fn prepare(
                &self,
                _src: &std::path::Path,
                dst: &std::path::Path,
                _cancel: &CancelToken,
                emit: crate::domain::ProgressSink<'_>,
            ) -> Result<(), TranscribeError> {
                self.seen.lock().unwrap().push(dst.to_path_buf());
                std::fs::write(dst, b"wav").map_err(TranscribeError::from)?;
                emit(crate::domain::JobEvent::Stage(Stage::ExtractingAudio));
                Ok(())
            }
        }

        let seen = Arc::new(Mutex::new(Vec::new()));
        let preparer = RecordingPreparer { seen: seen.clone() };
        let mock = MockTranscriber {
            text: "hello runner".into(),
            delay: std::time::Duration::from_millis(10),
        };
        let (tx, rx) = channel();
        let spec = JobSpec::new(PathBuf::from("video.mp4"));
        run_job(&preparer, &mock, &spec, JobId(7), &CancelToken::new(), &tx);

        let events = drain_all(&rx);
        // Every forwarded event must carry the job id (tagging regression).
        for ev in &events {
            match ev {
                WorkerEvent::Stage { job_id, .. }
                | WorkerEvent::Log { job_id, .. }
                | WorkerEvent::TranscriptChunk { job_id, .. }
                | WorkerEvent::Completed { job_id, .. } => assert_eq!(*job_id, JobId(7)),
                _ => {}
            }
        }
        assert!(events.iter().any(|e| matches!(
            e,
            WorkerEvent::Stage {
                stage: Stage::ExtractingAudio,
                ..
            }
        )));
        assert!(events.iter().any(|e| matches!(
            e,
            WorkerEvent::Stage {
                stage: Stage::Transcribing,
                ..
            }
        )));
        // Spec 9: live chunks arrive before completion and reassemble.
        let mut live = String::new();
        for e in &events {
            if let WorkerEvent::TranscriptChunk { text, .. } = e {
                live.push_str(text);
            }
        }
        assert_eq!(live.trim(), "hello runner");
        assert!(matches!(
            events.last().unwrap(),
            WorkerEvent::Completed { job_id: JobId(7), result: Ok(t) } if t.text == "hello runner"
        ));
        let wav = seen.lock().unwrap()[0].clone();
        assert!(!wav.exists(), "temp wav must be cleaned up: {wav:?}");
    }

    #[test]
    fn run_job_cancelled_reports_cancelled() {
        // Preparer records the temp wav path so we can assert cleanup on cancel.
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
        let preparer = RecordingPreparer { seen: seen.clone() };
        let mock = MockTranscriber {
            text: "never".into(),
            delay: std::time::Duration::from_secs(5),
        };
        let token = CancelToken::new();
        token.cancel();
        let (tx, rx) = channel();
        let spec = JobSpec::new(PathBuf::from("video.mp4"));
        run_job(&preparer, &mock, &spec, JobId(1), &token, &tx);
        let events = drain_all(&rx);
        assert!(matches!(
            events.last().unwrap(),
            WorkerEvent::Completed {
                job_id: JobId(1),
                result: Err(TranscribeError::Cancelled),
            }
        ));
        // The per-job temp dir (and its wav) must be gone even on cancel.
        let wav = seen.lock().unwrap()[0].clone();
        assert!(
            !wav.exists(),
            "temp wav must be cleaned up on cancel: {wav:?}"
        );
    }

    #[test]
    fn job_spec_carries_word_timestamps_request() {
        let mut spec = JobSpec::new(PathBuf::from("video.mp4"));
        assert!(!spec.word_timestamps);
        spec.word_timestamps = true;
        assert!(spec.word_timestamps);
    }

    #[test]
    fn persistent_worker_serves_capabilities_ready_and_job() {
        let worker = WorkerHandle::spawn(|| {
            let preparer: Arc<dyn MediaPreparer> = Arc::new(FakeMediaPreparer);
            let transcriber: Arc<dyn Transcriber> = Arc::new(MockTranscriber::default());
            (preparer, transcriber)
        });
        worker.capabilities();
        worker.check_ready(ModelSize::Nano);
        worker.transcribe(
            JobId(42),
            JobSpec::new(PathBuf::from("video.mp4")),
            CancelToken::new(),
        );

        // Poll briefly: worker is a real thread now.
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        let mut saw_caps = false;
        let mut saw_ready = false;
        let mut completed_text = None;
        while std::time::Instant::now() < deadline {
            let events = match worker.try_drain() {
                WorkerDrain::Events(events) => events,
                WorkerDrain::Disconnected(_) => panic!("worker died"),
            };
            for e in events {
                match e {
                    WorkerEvent::Capabilities(_) => saw_caps = true,
                    WorkerEvent::Ready { model, result } => {
                        assert_eq!(model, ModelSize::Nano);
                        assert!(result.is_ok());
                        saw_ready = true;
                    }
                    WorkerEvent::Completed {
                        job_id: JobId(42),
                        result: Ok(t),
                    } => completed_text = Some(t.text),
                    WorkerEvent::Completed { job_id, .. } => {
                        panic!("unexpected job id {job_id:?}")
                    }
                    _ => {}
                }
            }
            if saw_caps && saw_ready && completed_text.is_some() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert!(saw_caps && saw_ready, "caps={saw_caps} ready={saw_ready}");
        assert_eq!(completed_text.as_deref(), Some("Mock transcript."));
        worker.shutdown();
    }

    #[test]
    fn panicking_backend_reports_error_and_worker_survives() {
        struct PanicTranscriber;
        impl Transcriber for PanicTranscriber {
            fn capabilities(&self) -> Capabilities {
                Capabilities::default()
            }
            fn check_ready(&self, _model: ModelSize) -> Result<(), TranscribeError> {
                Ok(())
            }
            fn transcribe(
                &self,
                _req: &TranscribeRequest,
                _cancel: &CancelToken,
                _emit: crate::domain::ProgressSink<'_>,
            ) -> Result<Transcript, TranscribeError> {
                panic!("boom");
            }
        }

        let worker = WorkerHandle::spawn(|| {
            let preparer: Arc<dyn MediaPreparer> = Arc::new(FakeMediaPreparer);
            let transcriber: Arc<dyn Transcriber> = Arc::new(PanicTranscriber);
            (preparer, transcriber)
        });
        worker.transcribe(
            JobId(1),
            JobSpec::new(PathBuf::from("video.mp4")),
            CancelToken::new(),
        );
        // Second command after the panic: readiness must still answer,
        // proving the worker survived.
        worker.check_ready(ModelSize::Nano);

        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        let mut saw_error = false;
        let mut saw_ready_after = false;
        while std::time::Instant::now() < deadline {
            let events = match worker.try_drain() {
                WorkerDrain::Events(events) => events,
                WorkerDrain::Disconnected(_) => panic!("worker died after panic"),
            };
            for e in events {
                match e {
                    WorkerEvent::Completed {
                        result: Err(TranscribeError::Io(_)),
                        ..
                    } => saw_error = true,
                    WorkerEvent::Ready { result, .. } => saw_ready_after = result.is_ok(),
                    _ => {}
                }
            }
            if saw_error && saw_ready_after {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert!(saw_error, "panic must surface as Io error Completed");
        assert!(saw_ready_after, "worker must survive a backend panic");
        worker.shutdown();
    }
}
