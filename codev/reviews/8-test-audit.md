# Review 8 — Test Audit and Fixes

## What was wrong / missing
- `ffmpeg_failure_maps_to_backend_failed_with_stderr` asserted the raw ffmpeg line but not the actionable "ffmpeg could not read the media file" prefix, so a regression dropping the prefix would pass.
- No test for ffmpeg exiting 0 but producing no/empty wav (InvalidOutput path) or for a pre-cancelled prepare.
- `run_job` success test didn't assert tagged Stage forwarding; cancel test didn't assert temp-wav cleanup.
- `cli_full_model_uses_full_dir` discarded the transcript, so it never proved model_used==Full.
- No parser tests for malformed word-timestamp lines or the no-words case; no SRT 7-word split test.
- No direct tests for `rename_replace` / `file_matches_spec`.
- `repairable_by_download`/`disabled_reason` missed DownloadFailed/Io/InvalidOutput/Cancelled and the "no download hint" guarantee.

## Fixes
- Strengthened existing assertions; added 9 new tests covering the cases above (total 68 -> 77).
- No production behavior changes except testability-none; fixes are tests/spec only.

## Evidence
- `cargo test`: 77 passed, 0 failed.
- `cargo clippy --all-targets -- -D warnings`: clean.
- `cargo fmt`: clean.
