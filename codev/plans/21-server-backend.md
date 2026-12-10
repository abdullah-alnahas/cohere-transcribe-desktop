# Plan 21

1. Specs 21 committed (this plan + spec). Probe server killed.
2. `store.rs`: `server_binary_path()` (+ beside-exe/`TRANSCRIBE_SERVER_BIN`).
3. `src/server.rs`: JSON parser, multipart builder, `ServerTranscriber`
   (spawn/poll/reuse/kill, Drop), `SwitchingTranscriber<A,B>` generic
   delegate. Unit tests per AC5.
4. settings.rs: `Backend` enum + `backend` key (+tests).
   i18n: `backend_label/backend_cli/backend_server` ×3 (81→84).
5. app.rs: view owns `Arc<AtomicBool>` (seeded from persisted
   setting); factory builds `SwitchingTranscriber` in real mode;
   popover Backend rows set atomic + persist. Mock mode unchanged.
6. `tests/real_server.rs`: env-gated (`REAL_*` + same cache/wav),
   asserts text + words + segments, runs here against the probe
   fixture.
7. Gate (nightly, RUSTFLAGS): fmt, clippy -D warnings, shear, tests,
   real_server run.
8. Xvfb: switch to Server in popover, run fixture job in-app;
   verify no orphan `transcribe-server` after quit (pgrep);
   screenshot popover. Tick ACs, review 21, commit, push.
