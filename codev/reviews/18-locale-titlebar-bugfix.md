# Review 18 — Locale coherence + titlebar/gear bugfix

User report: Arabic/Turkish coherence was off — «التفريغ النصي» badly
placed in the progress line, parentheses around mixed Latin/Arabic
tokens mirrored wrongly, the settings gear sat on the titlebar where
users do not expect controls, the titlebar looked ugly, and the window
name did not follow locale changes.

## Root causes

- Latin/number tokens (paths, model names, extensions, elapsed times)
  were interpolated into Arabic copy with plain `fill()`. In an RTL
  paragraph, bidi reordering detached them: parentheses flipped,
  a path's leading `/` migrated across the token, step numerals
  floated away from their labels.
- Arabic templates used ASCII parentheses around Latin tokens
  (`Nano (0.45B، الافتراضي)`, `جارٍ استخراج الصوت (ffmpeg)…`,
  `(COHERE_TRANSCRIBE_MOCK=1)`) and one wrong word: `نُسخ من`
  ("copied from") for "transcribed from".
- The gear lived in the client titlebar (Spec 16 placement); the OS
  window title was set once at startup and never on runtime switch.

## What changed

- `src/i18n.rs`: new `isolate()` (FSI/PDI U+2068/U+2069) and
  `Strings::render()`, which isolates every substituted value when
  the UI is RTL. All user-visible interpolations in `app.rs` now go
  through `render()` (notices, errors, save labels, progress line,
  cost lines, result source). Stage/elapsed/remaining helpers take
  `rtl` and render through it; `model_display_label` returns an
  isolated `String`; `path_placeholder()` isolates the example path
  (its leading slash was migrating in RTL).
- Arabic copy fixes: step titles `الخطوة 1: …` (numeral attaches),
  progress line `{label}، {elapsed}` (no parentheses), elapsed
  `مضت {secs} ثانية`, remaining without `(تقدير)`, verbatim/clean
  options with commas instead of parens, mock banner without the
  embedded env assignment, `تم التفريغ من {path}`, save buttons
  `حفظ {ext}` (no `.` before the extension), model labels without
  parens (`الافتراضي: Nano 0.45B`, `Full 2B`), RAM strings in Arabic
  (`نحو 4 غيغابايت ذاكرة` — the `~4 GB RAM` tilde rendered after the
  digit), and the cost line shortened so it fits the popover.
- Turkish fixes: `saved_to`/`click_again_overwrite` word order;
  final period on `not_ready_yet` in all three locales.
- Title localized per locale (`Cohere Transcribe` /
  `… | التفريغ النصي` / `… | Metne Döküm`) and synced at runtime:
  the language-select handler and a guarded per-frame check call
  `window.set_window_title`.
- Gear moved out of the titlebar into the main pane (trailing edge
  of the heading row, mirrored in RTL); the anchored popover and
  outside-click dismissal are unchanged.
- Titlebar slimmed (38→34 px, 13 px muted title, softer window
  buttons) with drag/double-click/min/max/close preserved.
- Tests: placeholder-token parity now holds across locales (all use
  `{path}`); new tests pin Arabic templates to contain no ASCII
  parentheses and `render()` to isolate values only in RTL.

## Evidence

- Gate: `cargo fmt`, clippy `-D warnings`, `cargo shear`, release
  build all clean; 104 tests pass (was 101).
- Xvfb click-through (mock backend): EN initial + gear popover;
  runtime switch EN→AR verified the OS window title changed
  (`xdotool getwindowname` and the openbox frame); AR initial
  (placeholder slash now leads the path), AR running progress
  («مضت 10 ثانية، جارٍ التفريغ النصي…» reads correctly RTL),
  AR result (source line + `حفظ txt/srt/vtt` buttons), AR gear
  popover anchored top-left under the in-pane gear; TR initial +
  gear popover. Screenshots: `bugfix-locale-*.png` in resources.
- GitHub `v0.1.0` release assets re-checked: Windows
  `cohere-transcribe-desktop-windows.zip` and
  `cohere-transcribe-desktop-setup.exe` are now present (the Spec 16
  workflow filename/PATH fix worked). This bugfix is not yet in a
  release tag.

## Notes

- Saved transcripts/files are untouched: isolation marks exist only
  in strings rendered into the view/nodice/error surfaces, never in
  file contents.
- LTR rendering is byte-identical: `render()` is a no-op when not RTL.
