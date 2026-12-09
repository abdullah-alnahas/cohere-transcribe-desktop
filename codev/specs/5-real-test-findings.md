# Spec 5 — Real-App Test Findings & Fixes

> SPIR iteration 5. User request (2026-12-10): "do actuall test for the app. record findings.
> then run codev SPIR iteration 5 for fixing all found issues after a real/actual test for the app"
> and "do two tests: one using the library code. and another by actually running the released
> app's ui, clicking through it, interacting with it, etc."

## What was actually tested

1. **Library-level real pipeline run** (real ffmpeg + real transcribe binary + real Nano weights,
   on a real .mp4 built from the known fixture): PASSED. Transcript
   "The quick brown fox jumps over the lazy dog.", 9 word timestamps, SRT rendered as two cues,
   TXT with trailing newline. Verified both `verbatim` and `clean` transcript modes with
   `--word-timestamps`.
2. **Released app UI** (release binary, real mode, real cache, Xvfb): launched, 780x700 window,
   initial state renders correctly, readiness passes silently against the real cache.
3. **UI interaction (clicking/typing)**: attempted extensively (xdotool click/type, right-click
   context menu, clipboard paste, explicit `XSetInputFocus`). Synthetic input did not reach the
   egui text widgets on this headless Xvfb display. This environment has **no window manager**;
   recorded as an environment limitation, not an app defect. Rendering was verified by screenshot.

## Findings from the real tests

- F1 (medium): An unreadable/corrupt media file surfaces as `backend failed (exit 183): [ffmpeg ...]`
  — the message names no tool and gives no fix, although the failing program is ffmpeg.
- F2 (minor): `JobId` implements only `Debug`, so callers must format it with `{:?}`.
- F3 (env): Headless Xvfb without a WM cannot deliver synthetic keyboard/mouse input to egui;
  interactive click-through is not automatable here (screenshots only). Documented, not fixed.
- F4 (test gap): The real end-to-end pipeline (video → ffmpeg → CLI → Transcript → SRT) was only
  ever proven ad hoc; the permanent suite covers CLI and downloads separately.

## Baked decisions

- Fix F1 at the library boundary: when ffmpeg fails, prefix its stderr tail with one plain
  sentence naming ffmpeg and a likely fix (better-writing: problem + fix, no blame).
- Fix F2 with a `Display` impl (delegates to the inner number) plus a unit test.
- Fix F4 by promoting the ad-hoc probe into a permanent env-gated integration test
  (`tests/real_pipeline.rs`, skipped unless `REAL_TRANSCRIBE_CACHE` and `REAL_MEDIA` are set),
  asserting expected text, word timestamps, and SRT output.
- F3 is recorded here and in the review; no code change (nothing to fix in the app).

## Acceptance criteria

- [ ] AC1: ffmpeg failure tail begins with a sentence naming ffmpeg and a fix hint; stub test still passes.
- [ ] AC2: `JobId` implements `Display`; unit test covers it.
- [ ] AC3: `tests/real_pipeline.rs` exists, is env-gated, and passes on the real cache + real mp4; the temporary probe is removed.
- [ ] AC4: `cargo fmt --check`, clippy `-D warnings`, full `cargo test` green; release build ok.
- [ ] AC5: findings (incl. F3 limitation) recorded; SPIR review written.
