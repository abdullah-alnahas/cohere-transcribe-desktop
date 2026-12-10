# Spec 18 — Settings persistence

## Goal
Deferred since Spec 3/6/13 reviews: UI choices reset on every launch.
Persist the user's settings to disk so the app reopens as left:
interface language, model, ASR language, transcript style, and the
word-timestamps toggle. (Spec 13 explicitly deferred disk storage of
the language choice: "storing the choice to disk is future work".)

## Decisions
- **New bin module `src/settings.rs`** (pure, unit-tested without a
  window; lives with `i18n`/`app` in the binary crate because it
  references `UiLang`): a `Settings` struct { `ui_lang: Option<UiLang>`, `model:
  Option<ModelSize>`, `lang_code: Option<String>`, `mode:
  Option<TranscriptMode>`, `word_timestamps: Option<bool>` } plus
  `load(path) -> Settings` and `save(path, &Settings)`. `None` means
  "unset" (fall back to today's defaults), so a missing/corrupt file
  is indistinguishable from a fresh install.
- **Format**: plain `key=value` lines (`ui_lang=ar`, `model=nano`,
  `lang=de`, `mode=clean`, `word_timestamps=true`). No new dependency
  (no serde in the tree today); unknown keys ignored, unknown values
  treated as unset — forward/backward tolerant.
- **Location**: `$COHERE_TRANSCRIBE_SETTINGS` override, else
  `$XDG_CONFIG_HOME/cohere-transcribe-desktop/settings.txt`, else
  `$HOME/.config/cohere-transcribe-desktop/settings.txt` — mirroring
  `cache_root_from_env` in `store.rs`. Writes are atomic-ish:
  write a sibling temp file then rename over the target (same pattern
  as transcript saves); failures are silent (settings are a
  convenience, never a reason to error the UI).
- **Precedence**: `COHERE_TRANSCRIBE_UI_LANG` env var (when set, even
  to an unrecognised value) overrides the persisted language for that
  launch only — env is an explicit per-launch/dev override, matching
  its documented role. Persisted values never override env. All other
  settings have no env equivalent and simply load-or-default.
- **Save points**: every mutation site (language select, model
  select, ASR language select, style select, word-timestamps toggle)
  calls `persist_settings()` after applying the change.
- **Startup application**: `TranscribeView::new` loads settings
  before constructing the view; placeholder/title already re-derive
  from `ui_lang` in the constructor/render guard (Bugfix 18), so no
  main.rs change is needed beyond nothing — verify by screenshot.

## Acceptance criteria
- [x] AC1: Changing UI language/model/ASR language/style/word
  timestamps and relaunching restores all five choices.
- [x] AC2: `COHERE_TRANSCRIBE_UI_LANG` set at launch wins over the
  persisted language for that launch; the persisted file is not
  rewritten by the mere env override (only by an explicit in-app
  selection).
- [x] AC3: Missing, empty, or malformed settings file (unknown keys,
  bad values, garbage lines) => defaults, no error, no panic.
- [x] AC4: Read-only/unwritable settings path => app still runs;
  saves fail silently.
- [x] AC5: Unit tests cover round-trip, unknown-key tolerance,
  invalid-value tolerance, and path resolution (env override).

## Out of scope
- Theme (Spec 20), window size/position, path text, queue contents.
