# Review 20 — Dark theme

Deferred since Spec 6. Implemented per Spec 20.

## What changed
- `Theme` (Light/Dark) in settings.rs + `theme` persisted key via
  Spec 18; i18n `theme_label/theme_light/theme_dark` ×3 locales
  (المظهر/فاتح/داكن, Görünüm/Açık/Koyu) — `every_field` 78→81.
- Palette: existing consts are the LIGHT palette; `DARK_*` twins
  added for the 11 semantic tones that change. Brand amber/white
  theme-invariant. `tone_*()` accessors read a view-owned
  `DARK_MODE` atomic; all `col(X)` sites, `card_div(CARD, BORDER…)`
  calls, and `button_div`'s non-brand arms converted mechanically
  (verified by grep: no remaining bare semantic consts outside
  tone fns/tests). Tooltip keeps const `AMBER_DARK` (white-on-amber
  pairing is theme-invariant).
- Text input (`src/text_input.rs`) converted the same way: field
  bg/border/text, selection tint via `tone_amber_tint()`,
  placeholder lightness via `dark_mode()`. (Found by screenshot:
  the field stayed white in dark until this.)
- Settings popover: Appearance section (Light/Dark rows, ✓),
  applies immediately, persists, closes popover like other rows.
- Contrast: `dark_palette_passes_the_same_aa_gate` mirrors the
  light gate (ink/muted on cream+card, error/ok on card,
  amber-dark text on dark cream, amber accent ≥3:1); debug_asserts
  extended. Tests assert from `DARK_*` consts — the global is never
  mutated by tests.

## Evidence
- Gate: fmt, clippy `-D warnings`, shear clean; 111 tests pass
  (1 new dark-gate test + settings theme round-trip).
- Xvfb: EN light popover shows Appearance/Light✓; clicking Dark
  switched the whole window instantly and wrote `theme=dark`;
  relaunch restored dark from file; AR relaunch (env lang) showed
  dark RTL with المظهر/فاتح/داكن in the mirrored popover and the
  Spec 19 queue button localized. Screenshots `spec20-*.png`.
- AC5: light is the default and tone accessors return the original
  consts when unset — verified by the unchanged light screenshots
  in the same session (gear popover before the click).

## Notes
- The `DARK_MODE` global is a deliberate pragmatic seam (see Spec
  20 Decisions): one window, one view, set only at construction
  and toggle. A future gpui upgrade could move tones onto
  `cx.theme()`; the tone_* names are the single conversion point.
- OS-appearance following remains future work (out of scope).
