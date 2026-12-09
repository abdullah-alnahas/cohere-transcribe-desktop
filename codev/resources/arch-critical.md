# arch-critical.md — Always-On System-Shape Facts (HOT tier)

<!-- HOT tier: capped facts + a bounded map of arch.md. CAP: <=10 facts, <=12 map topics, <=35 lines. -->

## Critical facts (consult before deciding)
- Backend seam: GUI talks only to `Transcriber` + `MediaPreparer` traits (`src/domain.rs`), backend-owned `check_ready(model)`; backends swap without GUI changes — flip CLI→server/libtorch when batch/streaming/persistent weights are needed (CLI already covers word timestamps).
- One persistent worker thread owns the factory-built `(preparer, transcriber)` pair (`runner.rs` `WorkerHandle::spawn`); the GUI only sends `WorkerCommand`s and consumes `WorkerEvent`s tagged with `JobId`. Readiness probes never run on the GUI thread; a backend panic is caught at the job boundary and reported as `Completed(Err(Io))` — the worker survives.
- `ModelStore` (`src/store.rs`) is the single source of paths: binary resolution env `TRANSCRIBE_BIN` > beside-exe > `$cache/bin/` (with platform exe suffix); models in `$cache/models/{nano,full}/`.
- Cache root: `$COHERE_TRANSCRIBE_CACHE` else platform cache dir (Linux XDG/`~/.cache`, macOS `~/Library/Caches`, Windows `%LOCALAPPDATA%`) + `/cohere-transcribe-desktop`. Model completeness = all 4 manifest files at exact pinned sizes.
- Model manifest: `ModelDescriptor` (domain.rs: id/label/dir/repo) + `ModelSpec` (store.rs: pinned HF revision, per-file sizes, SHA-256 for `model.safetensors`). Downloads verify size+SHA before use; runtime readiness checks size only.
- Per-platform release artifacts (`download.rs` `release_artifact_for`): upstream v2.0.0 ships linux-x86_64, linux-aarch64, macos-aarch64 (digests pinned). Windows/Intel-Mac have NO upstream binary — fail with a clear message, never download a wrong-platform zip. Installs are transactional: verify → unpack to staging → atomic promote + `.complete` sentinel; `downloads/` caches the verified zip.
- ffmpeg extraction (16kHz mono WAV, tempdir per job) lives OUTSIDE `Transcriber` and is preflighted (path resolution + timed `--version` probe) like the binary. The upstream binary decodes audio only, never video.
- Subprocess discipline (`childproc.rs`): fixed argv (no shell), separate stdout/stderr drain threads, bounded stderr ring (500 lines), timed `probe_ok` for preflights, cancel kills the whole Unix process group (direct child elsewhere) and reaps; ETXTBSY spawn retry with per-OS errno (26 Unix / 32 Windows). Nonzero child exits map through shared `ProcessOutput::ensure_success` (CLI + ffmpeg).
- No fake % progress for transcription (stages/logs only); downloads report real Content-Length percentages with timed reads. Unsupported capabilities return typed `Unsupported`; word timestamps are supported by the CLI backend (parsed from `--word-timestamps`) and rendered to SRT/VTT in `render.rs`.
- GUI is behind the default `gui` Cargo feature (eframe/rfd optional; bin requires it) — `cargo build --lib --no-default-features` builds headless. Save always targets the completed job's own source file, with overwrite confirmation. View (Spec 3): warm theme tokens + `apply_theme` in `app.rs` (contrast-tested), guided 3-step cards inside a main `ScrollArea`, result auto-scroll via `scroll_to_me`, drag-hover tint via `hovered_files`; window 780×700.

## Map of arch.md (consult when…)
- Component map — locating any piece of code.
- Backend flip conditions — choosing CLI vs server vs libtorch for new work.
- Data flow — tracing a job from picker to saved .txt/.srt/.vtt.

- Spec 6 UI: hero drop card, collapsed Options disclosure, body 16px, one 44px CTA, explicit completion state.
