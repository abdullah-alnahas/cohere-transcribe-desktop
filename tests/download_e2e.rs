//! Env-gated fresh-cache download + transcribe proof (Phase 4).
//! Skipped unless `DOWNLOAD_E2E=1`. Uses `REAL_TRANSCRIBE_CACHE` as the
//! (expected empty/fresh) cache root and downloads the pinned binary zip
//! and Nano model there, then transcribes `REAL_SAMPLE_WAV`.

use std::path::PathBuf;

use cohere_transcribe_desktop::cli::CliTranscriber;
use cohere_transcribe_desktop::domain::{
    CancelToken, Language, ModelSize, TranscribeRequest, Transcriber, TranscriptMode,
};
use cohere_transcribe_desktop::download::{ensure_all, DownloadEvent};
use cohere_transcribe_desktop::store::ModelStore;

#[test]
fn fresh_cache_download_then_transcribe() {
    if std::env::var("DOWNLOAD_E2E").ok().as_deref() != Some("1") {
        eprintln!("skipping download e2e: DOWNLOAD_E2E=1 not set");
        return;
    }
    let cache =
        PathBuf::from(std::env::var("REAL_TRANSCRIBE_CACHE").expect("REAL_TRANSCRIBE_CACHE"));
    let wav = PathBuf::from(std::env::var("REAL_SAMPLE_WAV").expect("REAL_SAMPLE_WAV"));
    let expected = std::env::var("REAL_EXPECTED").expect("REAL_EXPECTED");

    let store = ModelStore::with_root(cache);
    ensure_all(&store, ModelSize::Nano, &CancelToken::new(), &mut |e| {
        if let DownloadEvent::Log(l) = e {
            eprintln!("{l}");
        }
    })
    .expect("download into fresh cache");
    store
        .check_ready(ModelSize::Nano)
        .expect("ready after download");

    let cli = CliTranscriber::new(store);
    let req = TranscribeRequest {
        media_path: wav.clone(),
        wav_path: wav,
        model: ModelSize::Nano,
        language: Language::Auto,
        mode: TranscriptMode::Verbatim,
        word_timestamps: false,
    };
    let out = cli
        .transcribe(&req, &CancelToken::new(), &mut |_| {})
        .expect("transcribe after fresh download");
    assert!(out.text.contains(&expected), "got {:?}", out.text);
}
