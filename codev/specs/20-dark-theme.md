# Spec 20 — Dark theme

## Goal
Deferred since Spec 6 ("Dark theme … remain[s] future specs").
Add a persisted Light/Dark appearance choice in Settings, with the
dark palette held to the same WCAG AA contrast gate as light.

## Decisions
- **Palette seam**: the existing `[u8; 3]` consts stay as the LIGHT
  palette (all current contrast tests keep their meaning). Dark
  twins (`DARK_CREAM`, `DARK_CARD`, …) are added for the semantic
  tones that change: cream, card, card-hover, titlebar, ink, muted,
  border, amber-tint, amber-dark-text, error, ok. Brand amber and
  white are theme-invariant (primary-button pairing already passes
  AA on both `AMBER` and `AMBER_DARK`).
- **Tone accessors**: `tone_cream()`, `tone_card()`, … read a
  process-global `DARK_MODE: AtomicBool` owned by the view (set at
  construction and on toggle). This is the one pragmatic seam: every
  `col(X)` render site and `card_div(CARD, BORDER, …)` call converts
  mechanically to its tone accessor; free helpers (`button_div`)
  use tone values for their non-brand arms. The global is set only
  from view code; unit tests assert dark contrast from the `DARK_*`
  consts directly (no global mutation in parallel tests).
- **UI**: Settings popover gains an Appearance section (Light/Dark
  option rows, ✓ current), below the model cost line. New strings
  `theme_label`, `theme_light`, `theme_dark` in EN/AR/TR.
- **Persistence**: `theme=dark|light` key via Spec 18's `Settings`
  (new `theme: Option<Theme>` field, `Theme` enum in settings.rs).
  Default (unset): Light — today's appearance unchanged.
- **Dark palette** (warm dark brown, brand-consistent): bg #171410,
  card #26211A, hover #2F2A21, titlebar #100D0A, ink #F2E8D5,
  muted #C9B99B, border #4A4033, amber-tint #4A3520,
  amber-dark-text #E8A34C, error #FF9D8A, ok #8FD694. All
  text pairings must pass the existing 4.5 gate in tests.

## Acceptance criteria
- [ ] AC1: Settings → Appearance → Dark switches the whole window
  (titlebar, cards, popovers, progress) to the dark palette
  immediately; Light switches back.
- [ ] AC2: Choice persists across relaunch (Spec 18 file).
- [ ] AC3: Dark palette passes the same contrast tests as light
  (body/muted on bg+card, status text, white-on-amber unchanged).
- [ ] AC4: Arabic RTL + dark: gear/popover mirrored, readable.
- [ ] AC5: Default launch (no settings file) is pixel-identical
  light theme (accessors return the original consts).

## Out of scope
- Following the OS color scheme automatically (gpui appearance
  probe is a possible later spec), custom accent colors.
