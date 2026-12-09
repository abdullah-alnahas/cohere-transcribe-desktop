# Plan 5 — Real-Test Fixes

```json
[
  {"phase": 1, "name": "ffmpeg-error-context", "status": "completed"},
  {"phase": 2, "name": "jobid-display", "status": "completed"},
  {"phase": 3, "name": "permanent-real-pipeline-test", "status": "completed"},
  {"phase": 4, "name": "verify-review", "status": "completed"}
]
```

## Phase 1 — ffmpeg error context (F1)

`src/ffmpeg.rs` `prepare()`: on `ensure_success` failure, map `BackendFailed { exit, stderr_tail }`
to the same variant with one context line prepended to the tail:
"ffmpeg could not read the media file (is it a supported video or audio file?)".
Other errors pass through unchanged. Gate: `cargo test` (the stub ffmpeg failure test must stay green).

## Phase 2 — JobId Display (F2)

`src/domain.rs`: `impl fmt::Display for JobId` (prints the inner number) + unit test.

## Phase 3 — permanent real pipeline test (F4)

Replace the temporary `tests/zz_real_probe.rs` with `tests/real_pipeline.rs`: env-gated on
`REAL_TRANSCRIBE_CACHE` + `REAL_MEDIA` (+ optional `REAL_EXPECTED`), runs `run_job` with
`word_timestamps: true`, asserts the transcript contains the expected text when given, that words
are present, and that the SRT is non-empty. Skips (prints a note) when env is unset.

## Phase 4 — verify + review (AC4, AC5)

`cargo fmt --check`, clippy `-D warnings`, full `cargo test`, real run of the new test with the
real cache + real mp4, `cargo build --release`. Then `codev/reviews/5-real-test-findings.md`,
tick ACs, route lessons to HOT files if novel, commit.
