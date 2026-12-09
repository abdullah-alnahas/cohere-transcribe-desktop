# Architecture

## Component map
- `src/domain.rs` — seam types: `ModelSize`, `Language`, `TranscriptMode`, `TranscribeRequest`, `Transcript/Word/Segment`, `Stage`, `JobEvent`, `TranscribeError`, `CancelToken`, traits `Transcriber`/`MediaPreparer`.
- `src/store.rs` — `ModelStore`: cache root, binary/ffmpeg resolution, model completeness, `check_ready`.
- `src/childproc.rs` — subprocess runner: fixed argv, separate drain threads, live stderr forwarding, cancel-kill-reap, ETXTBSY spawn retry.
- `src/ffmpeg.rs` — `FfmpegMediaPreparer`: media → 16kHz mono WAV in job tempdir.
- `src/cli.rs` — `CliTranscriber`: current backend, spawns pinned `transcribe` binary.
- `src/runner.rs` — `JobRunner::run_job`: prepare → transcribe → exactly one `Completed` event; per-job tempdir.
- `src/render.rs` — pure `render_txt(&Transcript)`.
- `src/mock.rs` — `MockTranscriber` + `FakeMediaPreparer` (GUI smoke, `COHERE_TRANSCRIBE_MOCK=1`).
- `src/download.rs` — pinned binary zip + HF model downloads into cache (worker thread, SHA-256 verified, zip flattened).
- `src/app.rs` — eframe GUI: picker (rfd xdg-portal) + drag-drop + typed path, controls, stage/log/transcript views, save .txt, download button.
- `src/main.rs` — eframe entrypoint.

## Data flow
Pick media → preflight `check_ready(selected model)` → worker thread: ffmpeg extract to temp WAV → `transcribe -m <dir> --language … --transcript-mode …` → stdout parsed as transcript → GUI shows text → Save writes `<stem>.txt` beside source. Temp WAV removed with tempdir.

## Backend flip conditions
Stay on CLI binary while: one-job-at-a-time, plain-text output, per-run model reload (~0.2–0.6s) is fine.
Flip to `transcribe-server` (same release zip) when: batch/queue, persistent weights, or lower latency matters.
Flip to libtorch library only if server HTTP surface is insufficient for structured (word/segment) output — seam types already carry segments/words.

## Cache layout
```
$COHERE_TRANSCRIBE_CACHE | ~/.cache/cohere-transcribe-desktop/
  bin/transcribe (+ transcribe-server, libtorch/)   # flattened v2.0.0 zip
  models/nano/  models/full/                        # 4 files each (config, processor_config, tokenizer, model.safetensors)
```
Overrides: `TRANSCRIBE_BIN`, `FFMPEG_BIN`, `COHERE_TRANSCRIBE_MOCK=1`.
