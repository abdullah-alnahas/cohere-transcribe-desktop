# Review 16 — Settings gear, overlay dropdowns, modern fonts

## What changed
- **Settings gear**: SVG cog (`assets/icon/gear.svg`, embedded via
  `svg().data(...)` — ⚙ U+2699 is absent from Inter/Noto/Plex/Readex cmaps,
  verified) in the client titlebar next to the window buttons; mirrors to
  the left cluster in RTL. Opens a deferred anchored popover with
  UI-language rows (English/العربية/Türkçe, ✓ current), model rows
  (Nano/Full, ✓ current) and the model cost line. Language switches live;
  model switch calls `refresh_ready`. Inert while busy.
- **Overlay dropdowns**: ASR-language and transcript-style dropdowns are
  now true popups (`deferred(anchored().attach(toggle_bounds,...))`),
  snapped inside the window, flipping above the toggle near the bottom.
  Toggle bounds are captured every frame via `on_children_prepainted`
  into `Rc<Cell<Bounds>>`. Close on select, toggle re-click, or outside
  click (new root mouse-down handler with popup-bounds guard). The
  Options card no longer grows/shrinks when a dropdown opens — content
  below is overlapped, not pushed.
- **Options slimmed**: UI-language and Model rows removed (single home in
  Settings). Remaining: ASR language, transcript style, word-timestamps.
- **Fonts**: Inter 400/500/600/700 (Latin) + Noto Sans Arabic 400/500/700
  fallback replace Readex Pro (files deleted; git history retains them).
  `IBMPlexSansArabic-Regular.ttf` stays for the lib `textshape` module.
  New `settings_title` i18n field (73 strings ×3 languages, completeness
  test updated). Dangling Readex references in deb/NSIS/packaging docs
  swapped to Inter/Noto OFLs. GPUI.md updated (fonts + overlay pattern).

## Also fixed (release CI, found via v0.1.0 run logs)
- `.github/workflows/release.yml` windows upload pattern pointed at
  `dist/cohere-transcribe-windows.zip` but `build-windows.ps1` writes
  `dist/cohere-transcribe-desktop-windows.zip` — Windows assets silently
  missing from the v0.1.0 release despite a green job. Pattern corrected;
  NSIS dir added to GITHUB_PATH so `makensis` is found in CI.

## Evidence
- Gate: fmt/clippy -D warnings/test (101)/shear exit 0 (nightly +
  RUSTFLAGS xkblibs); release binary rebuilt (46 MB).
- Xvfb click-through (screenshots in `codev/resources/spec16-*.png`):
  gear popover EN + AR (mirrored, ✓ moves), model Nano→Full (cost line
  0.9 GB/~4 GB RAM → 4.3 GB/~13 GB RAM), language ar→en live switch,
  Options without UI-lang/Model rows, ASR dropdown overlay (flips above
  toggle when space below is tight; German selected), style dropdown
  overlay below toggle, outside-click dismissal without selection change.
- Arabic (Noto Sans Arabic) joined/RTL, Turkish İ/ş/ğ correct, no tofu.

## Deviations / notes
- ASR dropdown popup shows the first rows; with 15 languages the list is
  taller than the visible popup area near the window bottom and the
  anchor flips it above the toggle instead of scrolling internally —
  selecting far-down languages may need the window maximized. Acceptable
  for now; a scrollable popup is future work.
- Browse dialog path unchanged (rfd + parent handle from Spec 12 fix).
