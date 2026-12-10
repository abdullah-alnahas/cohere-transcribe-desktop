//! Test doubles: `MockTranscriber` and `FakeMediaPreparer`.
//! These let the whole pipeline (runner, GUI state machine) be tested with
//! no model weights, no `transcribe` binary, and no ffmpeg (Spec AC8).

use std::path::Path;
use std::time::Duration;

use crate::domain::{
    CancelToken, Capabilities, JobEvent, MediaPreparer, ModelSize, ProgressSink, Stage,
    TranscribeError, TranscribeRequest, Transcriber, Transcript,
};

/// Replays a canned transcript with staged events and a small delay,
/// polling the cancel token so cancel behaviour is testable too.
#[derive(Clone, Debug)]
pub struct MockTranscriber {
    pub text: String,
    /// Total simulated transcription time, spent in small cancel-checked steps.
    pub delay: Duration,
}

impl Default for MockTranscriber {
    fn default() -> Self {
        Self {
            text: "Mock transcript.".to_string(),
            delay: Duration::from_millis(30),
        }
    }
}

impl Transcriber for MockTranscriber {
    fn capabilities(&self) -> Capabilities {
        Capabilities::default()
    }

    fn check_ready(&self, _model: ModelSize) -> Result<(), TranscribeError> {
        Ok(())
    }

    fn transcribe(
        &self,
        req: &TranscribeRequest,
        cancel: &CancelToken,
        emit: ProgressSink<'_>,
    ) -> Result<Transcript, TranscribeError> {
        if req.word_timestamps {
            return Err(TranscribeError::Unsupported(
                "word timestamps (mock backend)",
            ));
        }
        emit(JobEvent::Stage(Stage::LoadingModel(req.model)));
        emit(JobEvent::Log("mock: simulated model load".to_string()));
        emit(JobEvent::Stage(Stage::Transcribing));

        // Emit the text word-by-word as TranscriptChunks (Spec 9) so the
        // live-transcript panel demonstrably fills during a mock run.
        let words: Vec<&str> = self.text.split_whitespace().collect();
        let step = self.delay / words.len().max(1) as u32;
        for word in &words {
            if cancel.is_cancelled() {
                return Err(TranscribeError::Cancelled);
            }
            emit(JobEvent::TranscriptChunk(format!("{word} ")));
            std::thread::sleep(step);
        }
        if cancel.is_cancelled() {
            return Err(TranscribeError::Cancelled);
        }
        emit(JobEvent::Stage(Stage::Done));
        Ok(Transcript::plain(self.text.clone(), req.model))
    }
}

/// Writes a placeholder WAV so runner tests never need ffmpeg.
#[derive(Clone, Debug)]
pub struct FakeMediaPreparer;

impl MediaPreparer for FakeMediaPreparer {
    fn prepare(
        &self,
        _src: &Path,
        dst_wav: &Path,
        cancel: &CancelToken,
        emit: ProgressSink<'_>,
    ) -> Result<(), TranscribeError> {
        emit(JobEvent::Stage(Stage::ExtractingAudio));
        if cancel.is_cancelled() {
            return Err(TranscribeError::Cancelled);
        }
        if let Some(parent) = dst_wav.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(dst_wav, b"fake-wav")?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::JobEvent as Ev;
    use std::path::PathBuf;

    fn req() -> TranscribeRequest {
        TranscribeRequest::new(PathBuf::from("video.mp4"), PathBuf::from("audio.wav"))
    }

    #[test]
    fn mock_emits_stages_and_returns_text() {
        let mock = MockTranscriber::default();
        let mut events = Vec::new();
        let out = mock
            .transcribe(&req(), &CancelToken::new(), &mut |e| events.push(e))
            .unwrap();
        assert_eq!(out.text, "Mock transcript.");
        assert_eq!(out.model_used, ModelSize::Nano);
        assert!(matches!(
            events[0],
            Ev::Stage(Stage::LoadingModel(ModelSize::Nano))
        ));
        assert!(matches!(events.last().unwrap(), Ev::Stage(Stage::Done)));
        // Spec 9: word chunks stream before Done and reassemble to the text.
        let chunks: Vec<&str> = events
            .iter()
            .filter_map(|e| match e {
                Ev::TranscriptChunk(s) => Some(s.as_str()),
                _ => None,
            })
            .collect();
        assert_eq!(chunks.len(), 2, "one chunk per word: {chunks:?}");
        assert_eq!(chunks.concat().trim(), "Mock transcript.");
    }

    #[test]
    fn mock_honours_cancel() {
        let mock = MockTranscriber {
            text: "never".into(),
            delay: Duration::from_millis(500),
        };
        let token = CancelToken::new();
        token.cancel();
        let err = mock.transcribe(&req(), &token, &mut |_| {}).unwrap_err();
        assert!(matches!(err, TranscribeError::Cancelled));
    }

    #[test]
    fn mock_rejects_word_timestamps_as_unsupported() {
        let mock = MockTranscriber::default();
        let mut r = req();
        r.word_timestamps = true;
        let err = mock
            .transcribe(&r, &CancelToken::new(), &mut |_| {})
            .unwrap_err();
        assert!(matches!(err, TranscribeError::Unsupported(_)));
    }

    #[test]
    fn fake_preparer_writes_placeholder_wav() {
        let tmp = tempfile::tempdir().unwrap();
        let dst = tmp.path().join("out.wav");
        FakeMediaPreparer
            .prepare(Path::new("in.mp4"), &dst, &CancelToken::new(), &mut |_| {})
            .unwrap();
        assert_eq!(std::fs::read(&dst).unwrap(), b"fake-wav");
    }
}
