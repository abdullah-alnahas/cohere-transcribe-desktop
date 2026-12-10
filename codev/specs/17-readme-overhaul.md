# Spec 17 — README.md complete overhaul

## Goal
The README is stale and misleading: it describes the old egui UI, says
"Rust (stable)" (gpui build needs nightly), cites 59 tests (now 101+),
references renamed test files, and omits screenshots, installers,
badges, the EN/AR/TR interface, and packaging. Rewrite it following
best practices for comparable local-transcription desktop apps
(research: Buzz, LocalSend, whisper.cpp, Vibe, Zed, whisper-ui).

## Decisions (from research, tailored to this app)
- Pitch-first, user-facing structure (~250–400 lines): centered hero
  (logo, H1, one-line pitch with the precise claim "offline after the
  one-time model download"), 3 badges (latest release, total downloads,
  license — flat-square, linked), plain-text platform line, hero
  screenshot immediately below badges.
- Why/features: 2–3 sentences + max 6 benefit bullets. No spec history
  or dev-process above the fold (Codev/SPIR gets one sentence in
  Development near the bottom).
- Download table per OS (LocalSend pattern): Linux .deb (recommended) /
  AppImage / tarball; macOS .app zip; Windows NSIS setup / portable zip.
  Honest notes: installer size vs installed footprint, Nano ≈0.9 GB /
  Full ≈4.3 GB first-run downloads (internet once), ffmpeg is a SYSTEM
  prerequisite on every platform (not bundled), unsigned-build warnings
  (Gatekeeper `xattr -dr com.apple.quarantine`, SmartScreen "More info →
  Run anyway").
- Platform honesty: upstream `transcribe` ships Linux x86_64/aarch64 +
  macOS arm64 binaries only — Windows/macOS-Intel get the app UI but no
  downloadable backend (the app says so in-app). Status table states
  this plainly instead of implying full Windows support.
- Screenshots: fresh captures (post-Spec-16 Inter/Noto fonts) under
  `assets/screenshots/` with relative paths + descriptive alt text:
  hero EN main window, Arabic RTL result, mid-transcription progress.
  <300 KB each.
- Models table (params/download/best-for; RAM labelled approximate,
  no invented measurements) and languages split into TWO labelled
  lists: transcription languages (14: ar de el en es fr it ja ko nl pl
  pt vi zh) vs UI languages (English/العربية/Türkçe, RTL for Arabic).
  Turkish is UI-only — never conflated.
- Building from source in ~15 lines: nightly via `rust-toolchain.toml`,
  ffmpeg, exact apt line copied from `.github/workflows/release.yml`,
  `cargo run --release`; deep details link to `GPUI.md`.
- Troubleshooting/FAQ table (ffmpeg missing, quarantine/SmartScreen,
  interrupted download, disk space, slow/OOM → use Nano, unsupported
  file). Scope honesty line: no diarization/translation/summarization,
  one file at a time, no batch queue.
- Accuracy caveat one-liner (Nano trails Full on noisy/far-field;
  Arabic dialect variance) without copying Cohere server benchmarks.
- New minimal `CONTRIBUTING.md` (issues/PRs welcome; do NOT attach
  audio/video files to issues — privacy + GitHub can't transcribe).
- Credits (Cohere models, gpui/Zed, ffmpeg, second-state CLI) and
  License split (app Apache-2.0; weights Apache-2.0; fonts OFL).
- Manual TOC (section count >8). No emoji headings.
- Every claim/command/link verified against the repo at write time
  (test count from `cargo test`, apt line from workflow YAML, cache
  paths from store.rs, download sizes from model_spec).

## Acceptance criteria
- [ ] AC1: README rewritten per structure above (hero, badges,
  platforms, features, download table, quickstart, screenshots,
  privacy, models, languages, status, building, troubleshooting,
  development, contributing, credits/license).
- [ ] AC2: All facts verified: nightly toolchain, apt deps, test count,
  env vars (TRANSCRIBE_BIN, FFMPEG_BIN, COHERE_TRANSCRIBE_CACHE,
  COHERE_TRANSCRIBE_MOCK), cache layout, model sizes/languages, formats.
- [ ] AC3: Fresh screenshots (EN hero, AR RTL, running) in
  assets/screenshots/, <300 KB each, alt text, relative paths; logo
  shown in hero.
- [ ] AC4: "Offline" claims always carry the one-time-download caveat;
  ffmpeg prerequisite unambiguous; unsigned warnings present; Windows
  backend caveat present; no diarization/translation implied.
- [ ] AC5: CONTRIBUTING.md created (short), linked from README.
- [ ] AC6: README renders (markdown lint if available / visual check
  via gh preview not possible — at minimum balanced fences, working
  relative links verified with ls); review doc; committed.
