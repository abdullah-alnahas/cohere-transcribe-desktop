# Spec 11 — UI Layout Overhaul and Estimated Remaining Time

## Goal
Fix the two user-reported problems with the rebuilt app: (1) the progress display shows no remaining time, (2) the UI elements are ugly and not well organized.

## Evidence
- Transcription throughput measured on this machine (Nano, tone clips): 60s audio = 3.6s wall, 120s = 5.8s wall → slope ≈ 28x realtime, ≈1.5s load overhead. Tone decodes faster than speech, so estimates use a conservative rate.
- The CLI gives no percent-complete signal (Spec 9), so remaining time is necessarily an estimate. It must be labelled as such and derived from the same model as the bar so the two never contradict.

## Decisions
- **Estimated remaining time:** media duration is parsed from ffmpeg's `Duration:` log line during extraction and stored on the app. Expected total wall time = 2s overhead + duration / rate, with rate = 15 audio-sec/wall-sec (Nano, conservative vs the 28x measured slope) and 4 (Full). Remaining = expected − elapsed; when it runs out, show "Finishing…" instead of a fake 0. The progress fraction during Transcribing uses elapsed/expected (capped, asymptote 0.90) when duration is known, and the previous time-asymptote when it is not.
- **Layout overhaul (designer pass):** reorganize the existing sections into a clear hierarchy — file selection, options, primary action, progress/result — with consistent spacing, grouped cards, and the live transcript + result panels visually distinct. Warm light theme and existing copy/behavior stay; fonts are handled by Spec 10 (do not touch `apply_theme` in this pass).
- No behavioral changes beyond duration plumbing for the estimate; save formats untouched.

## Acceptance criteria
- [x] AC1: While running with a known duration, the progress area shows elapsed **and** estimated remaining labelled as an estimate (e.g. "~1:20 left (estimate)"), switching to "Finishing…" past the estimate.
- [x] AC2: `parse_ffmpeg_duration` helper handles ffmpeg `Duration: HH:MM:SS.cc` lines and rejects non-duration lines; estimate helpers are pure and unit-tested (fraction monotonic, remaining clamps, unknown duration → no ETA).
- [x] AC3: Layout reorganized: clear section hierarchy, consistent spacing/grouping, progress+live+result visually distinct; no copy or behavior regressions (existing app tests pass).
- [x] AC4: `cargo test` green, clippy -D warnings clean, fmt clean, cargo shear clean.
- [x] AC5: Release binary rebuilt and screenshot-verified as far as the headless environment allows (in-app screenshot blocked by no-WM Xvfb; see `codev/resources/gui-clickthrough.md` — the Arabic render evidence was captured via ImageMagick instead).
