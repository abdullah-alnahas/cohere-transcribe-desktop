# Spec 21 — transcribe-server backend

## Goal
Deferred since Spec 1/2 ("transcribe-server backend (persistent
weights, segments, lower latency)" on every follow-up list). The
pinned upstream zip already ships `transcribe-server` next to
`transcribe` in every user's cache — it was downloaded all along,
just never used. Add it as an opt-in backend behind the existing
`Transcriber` trait.

## Probe results (2026-12-10, real Nano model + speech fixture)
`transcribe-server --model-dir <nano> --host 127.0.0.1 -p <port>`
serves `POST /v1/audio/transcriptions` (multipart):
- default / `response_format=json` → `{"text": "..."}`
- `response_format=verbose_json` → `{language, duration, text,
  segments:[{start,end,text,…}]}`; adding form field
  `timestamp_granularities[]=word` also returns
  `words:[{word,start,end}]` — real word timestamps.
- `response_format=srt` works too (unused: we render SRT ourselves
  from segments, one code path for both backends).
- `language=<code|auto>` honored; unsupported code → plain-text
  error body. `transcript_mode=verbatim|clean` accepted.
- No `/v1/models` endpoint (404); readiness = TCP accept.

## Decisions
- **New lib module `src/server.rs`**: `ServerTranscriber` owns a
  lazily spawned `transcribe-server` child (one per model; killed
  and respawned on model switch; killed on drop). Binds
  127.0.0.1 on an OS-picked free port (never 0.0.0.0). Startup
  polls TCP connect up to 60 s; early exit ⇒ `BackendFailed`.
- **Protocol**: hand-rolled multipart POST via the existing `ureq`
  dep (no new dependency); fields: `file` (the prepared WAV),
  `language`, `transcript_mode`, `response_format=verbose_json`,
  `timestamp_granularities[]=word` when word timestamps requested.
  Hand-rolled minimal JSON parser (no serde in tree): objects,
  arrays, strings with `\u` escapes incl. surrogate pairs, numbers.
  Response maps to `Transcript { text, detected_language, words,
  segments (words grouped by segment range), model_used, duration }`.
  Empty text ⇒ the same friendly no-speech error as the CLI path.
- **Capabilities**: `word_timestamps: true, segments: true`
  (probe-verified) — the first backend that honestly fills
  `segments`.
- **Runtime switching**: `SwitchingTranscriber` delegates per call
  to CLI or server based on a shared `Arc<AtomicBool>` the view
  owns; the Settings popover gains a Backend section (CLI/Server
  rows) and the choice persists (`backend=cli|server`, Spec 18
  file). Default stays CLI (today's behavior) when unset.
  `check_ready` delegates too, so selecting Server warms the model
  server via the normal readiness probe.
- **Binary resolution**: `ModelStore::server_binary_path()`
  mirroring `binary_path()` (`TRANSCRIBE_SERVER_BIN` override →
  beside-exe → cache `bin/`).
- **Cancel limitation (documented)**: an in-flight HTTP request
  cannot be aborted mid-flight with ureq; cancel is honored before
  the POST and checked again on response. The CLI child-kill path
  remains the fully cancellable option.

## Acceptance criteria
- [ ] AC1: Backend=Server transcribes a real fixture end-to-end
  (env-gated integration test `tests/real_server.rs`, same
  `REAL_*` pattern as `real_binary.rs`), including word timestamps
  and segments in the result.
- [ ] AC2: Switching Backend in Settings applies to the next job
  without restart and persists across relaunch.
- [ ] AC3: Server child is spawned once per model, reused across
  jobs, killed on model switch and on app exit (no orphan
  processes after quit).
- [ ] AC4: Unsupported language / server errors surface as job
  errors with the server's message body (no panic, no hang beyond
  the request).
- [ ] AC5: JSON parser tests (probe-shaped payload, unicode
  escapes, surrogate pairs, malformed input) + multipart builder
  test + switching-delegate routing test.
- [ ] AC6: New Backend strings complete in EN/AR/TR.

## Out of scope
- Diarization (server exposes none), streaming partials (server is
  request/response), changing the default backend.
