# Review 18 — Settings persistence

Deferred since the Spec 3/6/13 reviews ("settings still reset every
launch", "storing the choice to disk is future work"). Implemented
per Spec 18.

## What changed
- New bin module `src/settings.rs` (beside `i18n`, which it
  references): `Settings { ui_lang, model, lang_code, mode,
  word_timestamps }`, all `Option` (unset = today's default).
  Key=value file format, tolerant parsing (unknown keys/values =>
  unset), atomic temp+rename saves, silent failures.
- Path: `$COHERE_TRANSCRIBE_SETTINGS`, else
  `$XDG_CONFIG_HOME/cohere-transcribe-desktop/settings.txt`, else
  `~/.config/cohere-transcribe-desktop/settings.txt`.
- `UiLang::from_env_opt()` + `UiLang::code()` in i18n.rs.
- `TranscribeView` loads at construction (persisted lang_code is
  validated against `Language::SUPPORTED`/`auto`) and calls
  `persist_settings()` at all five mutation sites: UI language,
  model, ASR language, transcript style, word-timestamps toggle.
  The backend-driven `word_timestamps = false` on capabilities is
  deliberately not persisted (it would clobber the user preference).

## Evidence
- Gate: fmt/check, clippy `-D warnings`, shear clean via commit;
  109 tests pass (5 new settings unit tests: round-trip, garbage
  tolerance, unknown keys/values, on-disk save/load + no temp litter,
  missing file).
- Xvfb click-through with
  `COHERE_TRANSCRIBE_SETTINGS=/tmp/opencode/test-settings.txt`:
  switched EN→AR in-app, file contained `ui_lang=ar` (+ other
  fields); relaunch without env restored Arabic (window title +
  screenshot `spec18-ar-restored.png`); relaunch with
  `COHERE_TRANSCRIBE_UI_LANG=en` showed English while the file still
  said `ui_lang=ar` (env wins, file untouched); garbage settings
  file relaunched to defaults (English title).
- Deviation from plan/spec wording: settings lives in the bin crate
  (with `i18n`) rather than the lib, because it references `UiLang`;
  behaviour identical.

## Notes
- AC4 (unwritable path) is by construction: `save()` returns
  silently on create/write failure; not GUI-exercised.
- Theme persistence arrives with Spec 20 by adding one key.
- Mock mode persists settings too (same code path); harmless.
