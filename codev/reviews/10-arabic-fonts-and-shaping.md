# Review 10 — Arabic Rendering and Neat Latin/Arabic Fonts

## What was broken
Arabic transcript text showed "weird symbols". Two stacked causes:
(1) egui's bundled proportional font has no Arabic glyphs → tofu;
(2) egui 0.29 does no complex-text shaping (no joining, no bidi), so
even with glyphs Arabic would render disconnected and left-to-right.

## Fix
- Embedded OFL fonts under `assets/fonts/` (≈500KB): Readex Pro
  Regular/Medium/Bold (neat modern Latin) + IBM Plex Sans Arabic
  Regular (full Arabic incl. presentation forms), with license texts
  and `assets/fonts/README.md`.
- `build_font_definitions()` in `src/app.rs` registers them:
  Proportional = [Readex, Plex Arabic, egui defaults];
  heading family `readex-bold` and button family `readex-medium` lead
  with their face then Plex Arabic then defaults. Bundled fonts remain
  last-resort fallback. Pinned by
  `font_definitions_include_readex_and_plex_arabic`.
- New lib module `src/textshape.rs` (rustybuzz + ttf-parser +
  unicode-bidi): shapes Arabic-script runs with Plex Sans Arabic
  (RTL), maps glyphs back via reverse cmap to presentation-form
  characters (visual order) so egui renders joined, correctly ordered
  Arabic. Latin passes through unchanged. Applied **only** to the live
  panel and result card labels; saved txt/srt/vtt stay logical order.

## Evidence
- Unit tests: Latin passthrough, joined-form selection
  (`با` → alef-final + beh-initial), all-presentation-forms for
  `مرحبا`, multiword visual order, mixed Latin/Arabic.
- `shaped_chars_all_exist_in_plex_cmap`: every non-space shaped char
  of sample sentences has a glyph in the embedded Plex cmap (no tofu).
- `codev/resources/spec10-arabic-render.png`: ImageMagick raster of
  the exact shaped mock sentence with the embedded Plex TTF — joined,
  correctly ordered RTL, no tofu. An in-app screenshot remains blocked
  in this headless environment (bare Xvfb, no X11 WM installed — see
  `codev/resources/gui-clickthrough.md`); this is recorded honestly in
  Spec 10 AC3 rather than claimed.
- Full gate green; release binary rebuilt.

## Addendum (2026-12-10, Spec 12+ click-through)

The "in-app screenshot blocked" note above is superseded twice over:
(1) the egui app was click-through-verified in-app with joined Arabic
once the Xvfb recipe was fixed (see `codev/resources/gui-clickthrough.md`);
(2) after the gpui migration (Spec 12) Arabic renders natively via
cosmic-text from logical-order text — verified in-app screenshots
`codev/resources/clickthrough-result-arabic.png` and
`codev/resources/i18n-ar-result.png`. The `textshape` library and its
tests remain for the headless/lib path; saved output files are
logical-order in both UIs.
