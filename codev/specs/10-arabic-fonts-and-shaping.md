# Spec 10 — Arabic Rendering and Neat Latin/Arabic Fonts

## Goal
Fix Arabic text rendering in the UI (currently "weird symbols") and use neat fonts for both Latin and Arabic throughout the UI.

## Root cause (evidence-based)
1. **Missing glyphs → tofu.** `apply_theme` (src/app.rs) uses only egui's bundled proportional font, which has no Arabic glyphs. Arabic transcript text renders as replacement/weird symbols.
2. **No shaping.** egui 0.29 lays out glyphs in logical order with no complex-text shaping: no Arabic joining (initial/medial/final forms), no bidi reordering. Even with glyphs present, Arabic would appear disconnected and left-to-right. Fixing tofu alone is not enough.

## Font research (local system fonts, OFL-1.1)
- `Readex Pro` (~/.fonts/, Google Fonts, OFL): modern neat family covering Latin **and** basic Arabic (0600-06FF present per `fc-query` charset). No presentation-form codepoints in cmap (FE8D/FB50 absent) — fine for Latin and for unshaped Arabic glyphs, unusable as the shaped-Arabic font.
- `IBM Plex Sans Arabic` (~/.local/share/fonts/plex-ar/, OFL): full Arabic coverage incl. presentation forms (125 codepoints in FE80-FEFF, 196 in FB50-FDFF per `fc-query`) plus Latin. This is the shaped-Arabic font.
- Rejected: DejaVu (present but ugly), Inter (not installed locally).

## Decisions
- Embed TTFs in the repo under `assets/fonts/` with an OFL license note (`assets/fonts/README.md`): Readex Pro Regular/Medium/Bold for Latin/UI, IBM Plex Sans Arabic Regular as the Arabic fallback+shaping face. Total approx. 500 KB.
- `apply_theme` registers them via `FontDefinitions`/`include_bytes!`: Proportional = [Readex Regular, Plex Arabic, egui defaults]; headings use a named Readex Bold family, buttons Readex Medium (each with Plex Arabic fallback). Bundled egui fonts stay as last-resort fallback.
- **Shaping for display:** new lib module `textshape` using `rustybuzz` (adding a dependency is justified — correct joining/bidi needs a real shaper). For each Arabic-script run in transcript text: shape with Plex Sans Arabic (direction RTL), map shaped glyphs back to Unicode presentation-form characters via the font's reverse cmap (ttf-parser), yielding a visual-order string egui renders joined and correctly ordered. Latin/other runs pass through unchanged. Unmapped glyphs fall back to the cluster's original characters reversed.
- Apply shaping only where transcript text is *displayed* (result card + live transcript panel). Text-edit fields keep logical text; Arabic filenames elsewhere still get correct glyphs via font fallback.
- Final transcript/save formats (txt/srt/vtt) are untouched — shaping is display-only.

## Acceptance criteria
- [x] AC1: Readex Pro + Plex Sans Arabic embedded under `assets/fonts/` with license note; `apply_theme` registers them (Proportional + heading/button families), Latin UI visibly uses the neat fonts.
- [x] AC2: Arabic transcript text is shaped to visual-order presentation forms for display; unit tests pin Latin passthrough, Arabic joining form selection, and visual order.
- [x] AC3: Screenshot verification: Arabic sentence in the result card renders joined, correctly ordered, no tofu (evidence saved under `codev/resources/`). Note: an in-app screenshot is blocked in this headless environment (no X11 WM — see `codev/resources/gui-clickthrough.md`); evidence is the cmap-presence unit test (`shaped_chars_all_exist_in_plex_cmap`) plus an ImageMagick raster of the exact shaped string using the embedded Plex TTF (`codev/resources/spec10-arabic-render.png`), which renders joined and correctly ordered with no tofu.
- [x] AC4: `cargo test` green, clippy -D warnings clean, fmt clean, cargo shear clean.
- [x] AC5: Release binary rebuilt.
