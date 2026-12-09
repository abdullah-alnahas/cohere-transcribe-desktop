//! Real end-to-end pipeline test (Spec 5 F4): real ffmpeg extraction from a
//! video, the real `transcribe` binary, and the real model weights.
//!
//! Env-gated so the default suite needs no weights or network:
//!   REAL_TRANSCRIBE_CACHE  cache root containing `bin/transcribe` + `models/nano`
//!   REAL_MEDIA             a real video (or audio) file
//!   REAL_EXPECTED          optional substring the transcript must contain
//!
//! Example:
//!   REAL_TRANSCRIBE_CACHE=$HOME/.cache/cohere-transcribe-desktop \
//!   REAL_MEDIA=/tmp/clip.mp4 REAL_EXPECTED='quick brown fox' \
//!   cargo test --test real_pipeline -- --nocapture

use cohere_transcribe_desktop::cli::CliTranscriber;
use cohere_transcribe_desktop::domain::{CancelToken, JobId, Language, ModelSize, TranscriptMode};
use cohere_transcribe_desktop::ffmpeg::FfmpegMediaPreparer;
use cohere_transcribe_desktop::render::{render_srt, render_txt};
use cohere_transcribe_desktop::runner::{run_job, JobSpec, WorkerEvent};
use cohere_transcribe_desktop::store::ModelStore;
use std::path::PathBuf;
use std::sync::mpsc;

#[test]
fn real_video_pipeline_produces_transcript_words_and_srt() {
    let (Ok(cache), Ok(media)) = (
        std::env::var("REAL_TRANSCRIBE_CACHE"),
        std::env::var("REAL_MEDIA"),
    ) else {
        eprintln!("skipped: set REAL_TRANSCRIBE_CACHE and REAL_MEDIA to run");
        return;
    };

    let store = ModelStore::with_root(PathBuf::from(cache));
    let preparer = FfmpegMediaPreparer::from_store(&store);
    let transcriber = CliTranscriber::new(store);
    let mut spec = JobSpec::new(PathBuf::from(media));
    spec.model = ModelSize::Nano;
    spec.language = Language::Auto;
    spec.mode = TranscriptMode::Verbatim;
    spec.word_timestamps = true;

    let cancel = CancelToken::default();
    let (tx, rx) = mpsc::channel();
    run_job(&preparer, &transcriber, &spec, JobId(1), &cancel, &tx);
    drop(tx);

    let mut result = None;
    for ev in rx {
        if let WorkerEvent::Completed { job_id, result: r } = ev {
            assert_eq!(job_id, JobId(1));
            result = Some(r);
        }
    }
    let transcript = result
        .expect("runner must send exactly one Completed")
        .unwrap();

    println!("TEXT: {:?}", transcript.text);
    println!("SRT:\n{}", render_srt(&transcript));
    assert!(!transcript.text.trim().is_empty(), "empty transcript");
    let words = transcript
        .words
        .as_ref()
        .expect("word timestamps requested");
    assert!(!words.is_empty(), "no word timestamps parsed");
    assert!(!render_srt(&transcript).trim().is_empty(), "empty SRT");
    assert!(render_txt(&transcript).ends_with('\n'));

    if let Ok(expected) = std::env::var("REAL_EXPECTED") {
        assert!(
            transcript.text.contains(&expected),
            "transcript {:?} does not contain {expected:?}",
            transcript.text
        );
    }
}
