# Architecture

## Component map
- `src/domain.rs` — seam types: `ModelSize`/`ModelDescriptor`, `JobId`, `Language`, `TranscriptMode`, `TranscribeRequest`, `Transcript/Word(speaker)/Segment`, `Stage`, `JobEvent` (backend-internal), `TranscribeError`, `CancelToken`, traits `Transcriber`/`MediaPreparer` (backend-owned `check_ready`).
- `src/store.rs` — `ModelStore` + model manifest (`ModelSpec`: revision, per-file size/SHA-256 pins): platform cache root, binary/ffmpeg resolution (exe suffix), size-exact model completeness.
- `src/childproc.rs` — subprocess runner: fixed argv, process-group spawn (Unix), separate drain threads, bounded stderr ring, live log forwarding, timed `probe_ok`, cancel group-kill-reap, per-OS ETXTBSY spawn retry, Windows `CREATE_NO_WINDOW`.
- `src/ffmpeg.rs` — `FfmpegMediaPreparer`: PATH/`FFMPEG_BIN` resolution + timed `--version` preflight; media → 16kHz mono WAV in job tempdir.
- `src/cli.rs` — `CliTranscriber`: current backend; `parse_cli_output` handles plain text and `--word-timestamps` (`start end word` lines → `Word`s, speaker `None`); capabilities advertise word timestamps, not segments.
- `src/runner.rs` — `run_job` (prepare → transcribe → exactly one tagged `Completed`, per-job tempdir) + persistent `WorkerHandle`: factory-built backends owned by one thread, `WorkerCommand`/`WorkerEvent` (JobId-tagged), `catch_unwind` panic survival, `WorkerDrain` disconnect detection.
- `src/render.rs` — pure `render_txt` / `render_srt` / `render_vtt(&Transcript)` (word cues grouped by gap/sentence/length; segment then plain-text fallbacks).
- `src/mock.rs` — `MockTranscriber` + `FakeMediaPreparer` (GUI smoke, `COHERE_TRANSCRIBE_MOCK=1`); capabilities stay honest (no word timestamps).
- `src/download.rs` — per-platform `ReleaseArtifact` table (SHA-256 digests; unsupported platforms error clearly), Content-Length progress + streaming SHA verification, transactional staging unpack with `.complete` sentinel, revision-pinned size/SHA-verified HF model downloads.
- `src/app.rs` — eframe GUI (behind `gui` feature): path field as single source of truth, picker (rfd xdg-portal) + drag-drop, worker-driven readiness/capabilities, read-only selectable transcript + Copy, source-bound save .txt/.srt/.vtt with overwrite confirm, download/repair button, `on_exit` cancel+shutdown.
- `src/main.rs` — eframe entrypoint (`windows_subsystem` on Windows).

## Data flow
Pick media (path field is the single source of truth) → worker-thread preflight (binary probe + model manifest sizes + ffmpeg `--version`) → `Transcribe{JobId, JobSpec}` → worker: ffmpeg extract to temp WAV → `transcribe -m <dir> --language … --transcript-mode … [--word-timestamps]` → stdout parsed (plain or words) → GUI shows read-only transcript → Save writes `<stem>.txt/.srt/.vtt` beside the *job's* source. Temp WAV removed with tempdir; window close cancels + shuts the worker down.

## Backend flip conditions
Stay on CLI binary while: one-job-at-a-time, per-run model reload (~0.2–0.6s) is fine. CLI now covers word timestamps (SRT/VTT render from `Transcript.words`, speaker field reserved for diarization backends).
Flip to `transcribe-server` (same release zip) when: batch/queue, persistent weights, or lower latency matters — the persistent worker is already the FIFO queue point; only the backend behind the factory changes.
Flip to libtorch library only if server HTTP surface is insufficient — the factory runs inside the worker thread, so even a non-`Send` in-process backend fits the seam.

## Cache layout
```
$COHERE_TRANSCRIBE_CACHE | <platform cache>/cohere-transcribe-desktop/
  bin/transcribe (+ transcribe-server, libtorch/, .complete sentinel)  # flattened v2.0.0 zip, transactional install
  downloads/transcribe-<platform>.zip                                  # verified zip cache, reused when SHA-256 matches
  models/nano/  models/full/                                           # 4 files each, exact manifest sizes, safetensors SHA-256 pinned at download
```
Overrides: `TRANSCRIBE_BIN`, `FFMPEG_BIN`, `COHERE_TRANSCRIBE_MOCK=1`.
