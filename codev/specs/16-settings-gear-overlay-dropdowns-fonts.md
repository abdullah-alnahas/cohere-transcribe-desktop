# Spec 16 — Settings gear, overlay dropdowns, modern fonts

## Goal
User feedback after Specs 12–15:
1. Add a settings (gear) icon in the upper corner of the app to choose the
   UI language and the transcription model.
2. Fix dropdown behavior: expanded dropdowns currently expand their
   container (accordion). Naturally, dropdowns render ON TOP of the app
   content (overlay popups), staying inside the main window.
3. Fonts: user dislikes the current ones (Readex Pro / IBM Plex Sans
   Arabic). Choose neat, nice, eye-comforting, modern fonts.

## Decisions
- **Settings gear + popover**: a gear button in the client titlebar, next
  to the window buttons (mirrors to the other corner in RTL). Clicking it
  opens an overlay popover (deferred anchored element, attached below the
  gear, snapped inside the window) containing:
  - UI language: option rows English / العربية / Türkçe (direct rows,
    no nested dropdown), ✓ on the current one.
  - Transcription model: option rows Nano (0.45B, default) / Full (2B),
    ✓ current; the model cost line ("nano model · 0.9 GB download ·
    ~4 GB RAM") moves here under the model rows.
  - Gear is drawn as an embedded SVG (`svg().data(...)`), NOT a text
    glyph: ⚙ U+2699 is absent from Inter, Noto Sans Arabic, Plex Arabic
    and Readex (verified by cmap parsing), so a glyph would depend on OS
    fallback fonts (absent on some platforms).
  - The UI-language row and Model row are REMOVED from the Options
    collapsible (single home in settings). ASR language, transcript
    style, and word-timestamps stay in Options.
- **Overlay dropdowns**: the remaining dropdowns (ASR language,
  transcript style) become true popups: `deferred(anchored()
  .attach(toggle_bounds, corner)...)` rendered above content, flipping
  above the toggle if the window bottom would overflow
  (AnchoredFitMode::SwitchAnchor default), snapped to window edges.
  Toggle bounds captured via `on_children_prepainted` on the toggle
  wrapper into a shared `Rc<Cell<Bounds<Pixels>>>` (bounds exist from the
  first frame because the listener is attached while closed too).
  RTL: attach BottomRight + anchor TopRight. Close on select and on
  outside click (root mouse-down handler already closes menus; popover
  clicks must still register selection — popup options keep on_click).
  No accordion expansion anymore: content below the toggle does not move.
- **Fonts**: Inter (Latin UI/headings/buttons; static TTF 400/500/600/700
  from Google Fonts v21) + Noto Sans Arabic (Arabic fallback; static TTF
  400/500/700, Google Fonts v33). Rationale: Inter is the modern,
  screen-first, highly legible UI sans; Noto Sans Arabic is its clean
  Noto-family counterpart with full Arabic coverage and proper shaping
  under cosmic-text. Both OFL. Embedded via `add_fonts` like today;
  base font family "Inter", fallbacks ["Noto Sans Arabic"], weights
  400/500/600/700 mapped as before (body 400, buttons 500, headings 600
  or 700 — pick 700 for heading to keep presence, or 600; designer
  chooses and screenshots). Readex Pro files are removed from
  `assets/fonts/` (git history retains them); `IBMPlexSansArabic-Regular.ttf`
  STAYS because the lib `textshape` module embeds it (lib tests).
  OFL license texts for Inter + Noto Sans Arabic added to assets/fonts/.
  GPUI.md font section updated.

## Acceptance criteria
- [ ] AC1: Gear button visible in titlebar corner (both LTR/RTL); opens
  settings popover overlaying content; contains UI-language and model
  option rows with ✓ on current values; selecting applies immediately
  (language switches live, model refreshes readiness); popover closes
  on outside click / gear re-click / selection where natural.
- [ ] AC2: Options no longer contains UI-language or Model rows.
- [ ] AC3: ASR-language and style dropdowns render as overlays above
  content beneath them (screenshot proof: rows below overlap, layout
  position of following content unchanged); flip above toggle when near
  window bottom; close on select/outside click; RTL anchors mirror.
- [ ] AC4: UI renders in Inter + Noto Sans Arabic (screenshots en/ar/tr
  show the new faces; Arabic joined/RTL, Turkish İ/ş/ğ correct; no tofu
  incl. ✓ (present in Inter) and chevrons via fallback).
- [ ] AC5: fmt/clippy -D warnings/test/shear green (nightly toolchain,
  RUSTFLAGS xkblibs locally); release binary rebuilt.
- [ ] AC6: Xvfb click-through: gear open, switch language ar→en in
  popover, switch model Nano→Full in popover, open ASR dropdown overlay,
  select German, close popover by outside click; screenshots saved.
- [ ] AC7: Review doc written; GPUI.md updated (fonts + overlay +
  on_children_prepainted bounds pattern); committed.
