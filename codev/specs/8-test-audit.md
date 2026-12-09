# Spec 8 — Test Audit and Fixes

## Goal
Find and fix logically wrong, weak, or missing tests; add the missing tests that guard real behavior.

## Findings (evidence-based)

1. **Weak ffmpeg failure assertion** (`stub_backends::ffmpeg_failure_maps_to_backend_failed_with_stderr`): asserts stderr contains the raw ffmpeg line but not the actionable prefix added by `FfmpegMediaPreparer` ("ffmpeg could not read the media file..."). A regression dropping the prefix would still pass.
2. **Missing: ffmpeg exits 0 but produces no/empty wav** — `FfmpegMediaPreparer::prepare` returns `InvalidOutput`; no test covers this branch.
3. **Missing: ffmpeg prepare honours pre-cancel** — preparer checks `cancel` before spawning; no test.
4. **Missing: run_job forwards tagged Stage events and cleans temp on cancel** — success test asserts only final Completed + temp cleanup; cancel test asserts only Cancelled, not cleanup. Stage forwarding/tagging is unpinned.
5. **Weak: `cli_full_model_uses_full_dir`** doesn't assert the returned transcript's `model_used` is Full (it discards the result).
6. **Missing: `parse_cli_output` word-timestamps edge cases** — end < start / non-finite / missing word text are ignored (treated as non-word lines) by design; pin this so parser doesn't panic or mis-parse.
7. **Missing: render SRT max-words-per-cue split** (code splits at 7 words) — no test.
8. **Missing: `rename_replace` overwrites existing dest** (Windows-critical behavior) and `file_matches_spec` size/hash logic — both pure functions with no direct tests.
9. **Missing: `disabled_reason` / `repairable_by_download` coverage** — DownloadFailed/Io/InvalidOutput not pinned; disabled_reason strings not pinned (regression risk after bugfix).
10. **Not a bug (kept):** env-gated real/download e2e tests skip by returning Ok — honest, intentional.

## Acceptance criteria
- [x] AC1: Weak ffmpeg-failure test strengthened to assert the actionable prefix.
- [x] AC2: New tests cover ffmpeg empty/missing output -> InvalidOutput, and pre-cancelled prepare -> Cancelled.
- [x] AC3: run_job tests assert tagged Stage events are forwarded; cancel-path asserts temp wav cleaned up.
- [x] AC4: cli_full_model test asserts model_used == Full and text.
- [x] AC5: parse/render edge-case tests added (bad word line ignored; SRT splits at 7 words).
- [x] AC6: rename_replace and file_matches_spec have direct tests.
- [x] AC7: disabled_reason / repairable_by_download cases pinned.
- [x] AC8: `cargo test` all green, clippy -D warnings clean, fmt clean.
