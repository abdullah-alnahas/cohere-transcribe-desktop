//! Env-gated end-to-end test against the real `transcribe-server`
//! binary (Spec 21). Skipped (passes trivially) unless every env
//! var below is set — same `REAL_*` pattern as `real_binary.rs`:
//!
//! ```sh
//! REAL_TRANSCRIBE_CACHE=$HOME/.cache/cohere-transcribe-desktop \
//! REAL_SAMPLE_WAV=/path/to/clip-16k.wav \
//! REAL_EXPECTED='The quick brown fox' \
//!   cargo test --test real_server -- --nocapture
//! ```
//! The cache must contain `bin/transcribe-server` and complete
//! `models/nano/`.

use std::path::PathBuf;

use cohere_transcribe_desktop::domain::{
    CancelToken, Language, ModelSize, TranscribeRequest, Transcriber, TranscriptMode,
};
use cohere_transcribe_desktop::server::ServerTranscriber;
use cohere_transcribe_desktop::store::ModelStore;

#[test]
fn real_server_transcribes_fixture_with_words_and_segments() {
    let (Ok(cache), Ok(wav), Ok(expected)) = (
        std::env::var("REAL_TRANSCRIBE_CACHE"),
        std::env::var("REAL_SAMPLE_WAV"),
        std::env::var("REAL_EXPECTED"),
    ) else {
        eprintln!("skipping real-server test: REAL_* env not set");
        return;
    };
    let store = ModelStore::with_root(PathBuf::from(cache));
    let server = ServerTranscriber::new(store);
    let req = TranscribeRequest {
        media_path: PathBuf::from(&wav),
        wav_path: PathBuf::from(&wav),
        model: ModelSize::Nano,
        language: Language::Auto,
        mode: TranscriptMode::Verbatim,
        word_timestamps: true,
    };
    let out = server
        .transcribe(&req, &CancelToken::new(), &mut |e| {
            eprintln!("{e:?}");
        })
        .expect("server transcription");
    assert!(
        out.text.contains(&expected),
        "expected {expected:?} in {:?}",
        out.text
    );
    let words = out.words.expect("server returns word timestamps");
    assert!(!words.is_empty(), "expected non-empty words");
    assert!(!out.segments.is_empty(), "expected non-empty segments");
    // Dropping the transcriber must stop the server child.
    drop(server);
}
