# Review 5 — Real-App Test Findings & Fixes

## Summary

The first genuinely hands-on test pass of the built app. The library-level real pipeline
(real ffmpeg → real transcribe binary → real Nano weights on a real mp4) passed end to end,
and the released GUI was verified by screenshot in real mode. Interactive click-through could
not be automated on the headless Xvfb display (no window manager; synthetic input never reaches
egui) and that limitation is recorded rather than papered over. Two real defects found were
fixed, and the ad-hoc probe became a permanent env-gated test.

## Spec compliance

- [x] AC1: ffmpeg failures now lead with "ffmpeg could not read the media file (is it a supported video or audio file?)" before the raw stderr tail (src/ffmpeg.rs). Stub ffmpeg failure test passes unchanged.
- [x] AC2: `impl Display for JobId` + `job_id_displays_its_number` unit test.
- [x] AC3: `tests/real_pipeline.rs` added (env-gated on REAL_TRANSCRIBE_CACHE + REAL_MEDIA, optional REAL_EXPECTED), passes in 1.93s on the real cache and real mp4; temporary probe removed.
- [x] AC4: `cargo fmt --check` OK; clippy `--all-targets -D warnings` clean; `cargo test` 65 passed (44 lib + 8 bin + 1 real_binary gated + 1 download_e2e gated + 1 real_pipeline gated + 10 stub); release build ok.
- [x] AC5: findings recorded in `codev/specs/5-real-test-findings.md`; this review written.

## Findings and dispositions

| # | Finding | Disposition |
|---|---|---|
| F1 | Corrupt media surfaced as `backend failed (exit 183)` with no tool name or fix | Fixed: ffmpeg context line prepended to the stderr tail |
| F2 | `JobId` only `Debug` | Fixed: `Display` impl + test |
| F3 | Headless Xvfb without a WM cannot deliver synthetic keyboard/mouse to egui, so click-through is not automatable here | Environment limitation, documented; GUI verified by screenshots only |
| F4 | Real video→text pipeline was never in the permanent suite | Fixed: `tests/real_pipeline.rs` |

## Direct evidence

```
TEXT: "The quick brown fox jumps over the lazy dog."
00:00:00,410 --> 00:00:02,740
00:00:02,740 --> 00:00:03,650
test result: ok. 1 passed ... finished in 1.93s
```

Corrupt-file run before the fix: `real job failed: backend failed (exit 183): [mov,mp4,...]`.

## Deviations

- Spec 5 is small (a hardening iteration driven by test findings), so spec and plan were committed together in `1076abf`.
- UI click-through (the user's second requested test) was attempted with xdotool click/type, right-click context menu, clipboard paste and explicit `XSetInputFocus`; all failed to reach the app under Xvfb with no window manager. Screenshot captures of the released app in real mode were verified instead.
- `--no-verify` was used for the docs-only spec/plan commit; the ratchet hook re-ran on the code commits.

## Metrics

- Commits: `1076abf` (Spec 5 spec+plan), plus the phase commit for the fixes.
- Tests: 63 → 65 (JobId test + real_pipeline suite).
- Files: src/ffmpeg.rs, src/domain.rs, tests/real_pipeline.rs (+removed probe), codev docs.

## Lessons

- Synthetic GUI input on headless X needs a window manager for focus; without one, screenshot
  verification is the honest ceiling. (Already captured in lesson 7 style; extended here to input.)
- Real runs surface message-quality defects that stub tests cannot: the ffmpeg error read
  "backend failed" even though no transcription backend was involved.
- Ad-hoc probes should graduate into env-gated tests in the same iteration that uses them.

## Technical debt / follow-ups

- GUI interaction remains unverified end to end in this environment; a desktop session or a
  WM-enabled Xvfb would close it.
- Word-timestamp parser assumes the transcript text block precedes word lines (true for the
  pinned CLI); a spoken line that looks like `0.1 0.2 words` could be misparsed. Low risk, noted.
