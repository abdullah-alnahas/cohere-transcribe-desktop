# Plan 20

1. Specs 20 committed (this plan + spec).
2. settings.rs: `Theme` enum (Light default/Dark) + `theme` field,
   parse/render, round-trip test updated.
3. i18n: `theme_label`/`theme_light`/`theme_dark` ×3 locales +
   struct/every_field (78→81).
4. app.rs: `DARK_*` consts + `DARK_MODE` atomic + `tone_*()`
   accessors; mechanical conversion of `col(X)` sites and
   `card_div(CARD, BORDER…)` calls; `button_div` non-brand arms to
   tones. View field `theme: Theme`, set global at construction;
   Appearance rows in the settings popover (set + persist + notify).
   Dark contrast tests mirroring the light gate.
5. Gate (nightly, RUSTFLAGS): fmt, clippy -D warnings, shear, tests.
6. Xvfb click-through: EN dark screenshot, relaunch restores dark
   (persistence), AR dark screenshot (RTL readable), back to light.
7. Tick ACs, review 20, commit as `[Spec 20][Review] …`, push.
