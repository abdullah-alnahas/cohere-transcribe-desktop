# Plan 18

1. Specs 18 committed (this plan + spec).
2. `src/settings.rs` (+ `mod settings;` in main.rs, beside `i18n`): `Settings`
   struct, `settings_path()` (env → XDG_CONFIG_HOME → ~/.config),
   `load`/`save` key=value with temp+rename, tolerant parsing.
   Unit tests (round-trip in tempdir, garbage tolerance, unknown keys).
3. `UiLang::from_env_opt()` in i18n.rs: `Some(lang)` iff the env var
   is set (parse_lang semantics), so startup can distinguish
   "env-forced" from "unset".
4. app.rs: load in `TranscribeView::new` (apply to model/lang_code/
   ui_lang/mode/word_timestamps fields); `persist_settings()` helper;
   call it at the five mutation sites. Mock mode persists too (same
   code path; acceptable).
5. Gate (nightly, RUSTFLAGS): fmt, clippy -D warnings, shear, tests.
6. Xvfb click-through with `COHERE_TRANSCRIBE_SETTINGS` pointed at a
   temp file: switch language+model, relaunch, verify restored;
   launch with env lang override, verify override wins and file
   unchanged; launch with garbage settings file, verify defaults.
7. Tick ACs, review 18, commit as `[Spec 18][Review] …`, push.
