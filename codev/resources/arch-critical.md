# arch-critical.md — Always-On System-Shape Facts (HOT tier)

<!-- HOT tier: capped facts + a bounded map of arch.md. CAP: <=10 facts, <=12 map topics, <=35 lines. -->

## Critical facts (consult before deciding)
- Backend seam: GUI talks only to `Transcriber` + `MediaPreparer` traits (`src/domain.rs`); backends swap without GUI changes — flip CLI→server/libtorch when batch/streaming/structured timestamps are needed.
- `ModelStore` (`src/store.rs`) is the single source of paths: binary resolution env `TRANSCRIBE_BIN` > beside-exe > `$cache/bin/`; models in `$cache/models/{nano,full}/`.
- Cache root: `$COHERE_TRANSCRIBE_CACHE` else `XDG_CACHE_HOME|~/.cache` + `/cohere-transcribe-desktop`. Completeness = all 4 model files present.
- v1 backend is the PINNED upstream `transcribe` v2.0.0 linux-x86_64 zip (SHA-256 recorded in `src/download.rs`), flattened into `bin/` — its `$ORIGIN/libtorch/lib` RUNPATH makes this work with no `LD_LIBRARY_PATH`.
- ffmpeg extraction (16kHz mono WAV, tempdir per job) lives OUTSIDE `Transcriber` — every current/future backend needs it; the upstream binary decodes audio only, never video.
- One job at a time on one worker thread; GUI thread never blocks (mpsc `JobEvent`s). No fake % progress — stages/logs only.
- Unsupported capabilities (e.g. word timestamps on CLI backend) return typed `Unsupported`, never silently degraded output.
- Downloads are blocking `ureq` on the worker thread with SHA-256 verify before extraction; zip entries flattened (single top dir stripped, zip-slip guarded).

## Map of arch.md (consult when…)
- Component map — locating any piece of code.
- Backend flip conditions — choosing CLI vs server vs libtorch for new work.
- Data flow — tracing a job from picker to saved .txt.
