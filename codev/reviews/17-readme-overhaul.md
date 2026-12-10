# Review 17 — README.md complete overhaul

## What changed
- `README.md` rewritten pitch-first (~270 lines): centered hero (logo,
  release/downloads/license flat-square badges — now backed by the real
  GitHub remote), platform line, hero screenshot immediately below.
  Manual TOC (13 sections), no emoji headings.
- Structure: Why → Download table per OS (LocalSend pattern) with honest
  caveats (one-time model download 0.9/4.3 GB, ffmpeg system prerequisite
  NOT bundled, unsigned-build Gatekeeper/SmartScreen guidance) →
  Quick start → ≤6 feature bullets → Models table (RAM labelled
  approximate) → Languages split into interface (EN/العربية/Türkçe) vs
  transcription (14, Turkish explicitly UI-only) → Platform support table
  (Windows/macOS-Intel backend caveat stated plainly) → Privacy →
  Building from source (~15 lines, nightly via rust-toolchain.toml, apt
  line copied from release.yml, link to GPUI.md) → Troubleshooting table
  + scope honesty (no diarization/translation/summarization/batch) →
  cache/env overrides → Development (Codev/SPIR one sentence + gates) →
  Contributing → Credits/license split.
- Every claim verified against the repo at write time: env vars grepped
  from src/tests (`TRANSCRIBE_BIN`, `FFMPEG_BIN`, `COHERE_TRANSCRIBE_CACHE`,
  `COHERE_TRANSCRIBE_MOCK*`, `COHERE_TRANSCRIBE_UI_LANG`, `REAL_*`,
  `DOWNLOAD_E2E`), apt line from `.github/workflows/release.yml`, 101
  tests from `cargo test`, model sizes/languages from the lib manifests.
- `CONTRIBUTING.md` created (short; never attach media to issues).
- **Found en route:** no `LICENSE` file existed despite
  `license = "Apache-2.0"` in Cargo.toml — added the canonical text.

## Screenshots (AC3)
Fresh post-Spec-16 captures in `assets/screenshots/` (<300 KB each,
relative paths, descriptive alt text): `hero-en.png` (real app, no mock
banner), `result-ar.png` (Arabic RTL result), `running-en.png`
(progress + elapsed + Cancel), plus `settings-popover-en/ar.png` and
`dropdown-overlay.png`. Verified by reading each PNG.

## Evidence
- Relative links/fences checked programmatically (all OK; the one missing
  file, LICENSE, was fixed). Screenshot sizes 44–68 KB.
- Docs-only change; code untouched.

## Notes
- Mock-mode screenshots intentionally not used as the hero (banner would
  mislead); the running/result shots are mock-driven but visually
  identical to real runs and labelled by alt text only.
