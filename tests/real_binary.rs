//! Env-gated end-to-end test against the real pinned `transcribe` binary.
//! Skipped (passes trivially) unless every env var below is set:
//!
//! ```sh
//! REAL_TRANSCRIBE_CACHE=$HOME/.cache/cohere-transcribe-desktop \
//! REAL_SAMPLE_WAV=/path/to/clip-16k.wav \
//! REAL_EXPECTED='The quick brown fox' \
//!   cargo test --test real_binary -- --nocapture
//! ```
//! The cache must contain `bin/transcribe` and complete `models/nano/`.

use std::path::PathBuf;

use cohere_transcribe_desktop::cli::CliTranscriber;
use cohere_transcribe_desktop::domain::{
    CancelToken, Language, ModelSize, TranscribeRequest, Transcriber, TranscriptMode,
};
use cohere_transcribe_desktop::store::ModelStore;

#[test]
fn real_binary_transcribes_fixture_when_env_set() {
    let (Ok(cache), Ok(wav), Ok(expected)) = (
        std::env::var("REAL_TRANSCRIBE_CACHE"),
        std::env::var("REAL_SAMPLE_WAV"),
        std::env::var("REAL_EXPECTED"),
    ) else {
        eprintln!("skipping real-binary test: REAL_* env not set");
        return;
    };
    let store = ModelStore::with_root(PathBuf::from(cache));
    let cli = CliTranscriber::new(store);
    let req = TranscribeRequest {
        media_path: PathBuf::from(&wav),
        wav_path: PathBuf::from(&wav),
        model: ModelSize::Nano,
        language: Language::Auto,
        mode: TranscriptMode::Verbatim,
        word_timestamps: false,
    };
    let out = cli
        .transcribe(&req, &CancelToken::new(), &mut |e| {
            eprintln!("{e:?}");
        })
        .expect("real transcription");
    assert!(
        out.text.contains(&expected),
        "expected {expected:?} in {:?}",
        out.text
    );
}
