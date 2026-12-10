# Spec 13 — UI Internationalization (English / Arabic / Turkish) and RTL

## Goal
The gpui UI (Spec 12) speaks English only. Add a UI-language setting —
English (default), Arabic, Turkish — translating all chrome copy, with
Arabic rendering pleasant, correct, and friendly: mirrored layout,
right-aligned labels, no broken mixing with transcript text.

## Decisions
- **UI language ≠ transcription language.** The existing Options
  "Language" dropdown selects the ASR language; the new UI-language
  selector is separate (Options, top row: "Interface language").
  Default English; override for tests/support via env
  `COHERE_TRANSCRIBE_UI_LANG=en|ar|tr` (mirrors the mock env pattern).
- **String table in the bin:** new `src/i18n.rs` with a `Strings`
  struct (one field per UI literal, inventoried from the pre-gpui
  app.rs copy list) and `const EN: Strings`, `const AR: Strings`,
  `const TR: Strings`. The view holds the selected `Strings` (by
  value/`&'static`) and renders from it; no string building depends on
  runtime case mapping (Turkish dotted-İ trap: translations are
  authored literals, never uppercased/lowercased in code).
- **RTL mirroring (Arabic):** a `dir` derived from the language
  (`Rtl` for ar, else `Ltr`) drives: flex row order reversed for
  header/action/button rows, labels right-aligned, chevrons and
  Cancel-button placement mirrored, scroll content unaffected.
  Numbers/units (model sizes, elapsed) stay LTR within their labels.
- **Transcript text is untouched:** result/live text is user content,
  rendered logically — gpui/cosmic-text shapes and bidi-orders it
  (verified in the Spec 12 spike). Arabic *filenames* in labels get
  the same treatment. Saved files remain logical order.
- **Fonts unchanged:** Readex Pro (Latin) + IBM Plex Sans Arabic
  fallback stack already covers ar/tr glyphs incl. Turkish ş/ğ/İ and
  Arabic-Indic digits if present.
- Persistence: in-memory only this iteration (selector + env
  override); storing the choice to disk is future work.

## Acceptance criteria
- [ ] AC1: Interface-language selector (en/ar/tr) in Options; env
  override `COHERE_TRANSCRIBE_UI_LANG` forces the startup language.
- [ ] AC2: Every user-facing UI string inventoried from the egui app
  exists in all three languages (no English leakage in ar/tr except
  proper nouns/file paths/model names).
- [ ] AC3: Arabic mode: chrome mirrored (rows reversed, text
  right-aligned), Arabic copy correct and joined, transcript panel
  and result still render Arabic content correctly; Turkish mode:
  strings correct incl. İ/i/ş/ğ characters.
- [ ] AC4: Transcription language (ASR) dropdown unaffected; mock
  and real runs work in all three UI languages.
- [ ] AC5: `cargo test` green, clippy -D warnings clean, fmt clean,
  cargo shear clean. Unit tests pin: all three tables complete
  (non-empty fields), dir mapping (ar→RTL, en/tr→LTR), env override
  parsing.
- [ ] AC6: Xvfb click-through screenshots: same flow in ar and tr
  (plus en regression), saved under `codev/resources/`.
- [ ] AC7: Review doc written; release binary rebuilt.
