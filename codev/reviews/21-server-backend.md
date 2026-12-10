# Review 21 — transcribe-server backend

Deferred since Spec 1/2. The pinned zip already shipped
`transcribe-server` in every user cache; this iteration makes it
usable. Protocol was probed live first (Spec 21 probe results):
`verbose_json` + `timestamp_granularities[]=word` returns real
segments and per-word timestamps.

## What changed
- `src/server.rs`: `ServerTranscriber` (lazy spawn per model on
  127.0.0.1 ephemeral port, TCP-poll startup ≤60 s, reuse across
  jobs, kill on switch/drop), hand-rolled multipart POST via the
  existing ureq dep, hand-rolled JSON parser (objects/arrays/
  strings with `\u` escapes + surrogate pairs/numbers), response
  mapping to `Transcript` with words grouped into segments,
  no-speech error identical to the CLI path, server HTTP errors
  surfaced with the response body. `SwitchingTranscriber<A,B>`
  generic delegate on a shared `Arc<AtomicBool>`.
- `store.rs`: `server_binary_path()` (env override → beside-exe →
  cache bin), mirroring `binary_path()`.
- Settings: `Backend` enum + `backend=cli|server` key. View seeds
  the shared flag from the persisted setting before spawning the
  worker; popover Backend rows (CLI per job / Server persistent)
  flip it live, persist, and re-probe readiness (selecting Server
  warms/loads via `check_ready` spawning the server).
- i18n: `backend_label/backend_cli/backend_server` ×3 locales
  (81→84 fields). The Arabic-paren guard test caught and fixed
  parens in the first Arabic labels drafted.
- `tests/real_server.rs`: env-gated twin of `real_binary.rs`,
  asserts text + words + segments.

## Evidence
- Gate: fmt, clippy `-D warnings`, shear clean; 118 tests pass
  (7 new server unit tests: verbose-shape parse, unicode/surrogate
  escapes, malformed JSON, missing text, multipart shape, free
  port, delegate routing/caps).
- Real run: `REAL_*` env test against cached Nano + speech
  fixture passed in 2.1 s with words+segments; no server process
  remained after the test's drop.
- Xvfb in-app (real model, no mock): switched Backend→Server in
  the popover (persisted `backend=server`; server child spawned
  immediately on the readiness re-probe), transcribed
  `real-clip.mp3` → "The quick brown fox jumps over the lazy dog."
  in the result panel. Screenshots `spec21-*.png`.
- Orphan hunt (found a real bug): after WM-close-without-quit the
  app process legitimately stays alive (pre-existing gpui
  behavior; our titlebar × calls `quit()`), so initial "orphan"
  sightings were live app+server pairs. Verified properly:
  titlebar-close quit ⇒ app exited, no server remains; and
  `kill -9` of the app ⇒ server died too, thanks to the new
  Unix `PR_SET_PDEATHSIG` pre-exec (with the getppid race check)
  on the server spawn — belt-and-braces for abrupt exits.

## Notes
- Cancel during an in-flight HTTP request takes effect only after
  the response returns (checked before POST and on response);
  documented in Spec 21. CLI remains default + fully cancellable.
- Windows: no PDEATHSIG equivalent here; normal quit kills the
  child via Drop (verified only by construction — no Windows
  machine in this loop).
- Diarization remains unimplemented (no surface in either binary).
