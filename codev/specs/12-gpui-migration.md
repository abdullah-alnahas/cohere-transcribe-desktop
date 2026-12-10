# Spec 12 — Migrate UI from egui to gpui

## Goal
Replace the egui/eframe GUI (src/main.rs bootstrap + src/app.rs) with a gpui
application (zed-industries/gpui), preserving all current behavior, copy, and
the warm theme. The library (domain, runner, childproc, cli, ffmpeg,
download, render, store, mock, textshape) stays unchanged except for the
pure-helper extraction below.

## Decisions
- **Pin gpui 0.3.0** (current stable; default features include
  font-kit/wayland/x11). gpui is pre-1.0 — pinning avoids silent API churn.
  Fallback if 0.3.0 proves unworkable here: 0.2.2 (same feature set, older API).
- **Feature flag unchanged:** `gui = ["dep:gpui", "dep:rfd"]` (was eframe).
  `--no-default-features` lib builds stay headless. Binary target name
  `cohere-transcribe-desktop` unchanged.
- **Extract pure helpers first:** `parse_ffmpeg_duration`,
  `expected_total_seconds`, `progress_fraction`, `format_remaining`,
  `format_elapsed`, `stage_label` move from src/app.rs to a new lib module
  `src/progress.rs` with their unit tests, so the gpui rewrite reuses them
  verbatim and helper tests survive the GUI swap (they currently live in the
  bin's app.rs tests). egui keeps working against the moved helpers until the
  swap commit.
- **State/port:** the gpui view holds the same state App::new built (path
  text, options, worker handle, job state, live transcript, logs, ETA fields)
  and applies WorkerEvents via a `cx.spawn` polling loop (~50ms drain of the
  existing std mpsc channel; notify on change, plus a ~250ms tick while running
  for elapsed/ETA labels). The worker factory (real vs COHERE_TRANSCRIBE_MOCK
  env override) moves with it unchanged.
- **File pick:** gpui has no file dialog — keep `rfd` (xdg-portal) called from
  the Browse handler on a background executor, result applied back to state.
- **Text input:** gpui core has no input widget; implement a minimal
  single-line input element in the bin (`EntityInputHandler` + focus handle,
  cursor/selection rendering, placeholder). Must support the click-through
  flow: click, type a path, edit.
- **Drag-and-drop:** keep via gpui `ExternalPaths` `on_drop` (first path wins),
  matching current egui behavior.
- **Fonts:** embed the same assets via `cx.text_system().add_fonts([...])`
  (Readex Pro Regular/Medium/Bold + IBM Plex Sans Arabic). Base font
  "Readex Pro" with `FontFallbacks ["IBM Plex Sans Arabic", ...]`; Medium/Bold
  via font weight. Bundled-fonts-as-fallback concept maps to gpui's platform
  fallback stack.
- **Arabic shaping — verify, don't assume:** gpui's Linux text system is
  cosmic-text (shaping + bidi). Spike-check with the mock Arabic sentence: if
  gpui renders it joined and correctly ordered from logical text, drop the
  `textshape` preprocessing on the GUI path (keep the lib module + its tests;
  note in review). If not, keep `shape_for_display` exactly as now.
- **Copy/theme preserved:** all English strings, warm cream/amber colors, and
  section structure carry over. i18n/RTL is Spec 13, not this spec.
- **Copy text** uses gpui clipboard (`cx.write_to_clipboard`).

## Acceptance criteria
- [x] AC1: `gui` feature builds on gpui 0.3 (eframe dep removed); headless lib
  build (`--no-default-features`) still works; binary name unchanged.
- [x] AC2: Pure helpers live in lib `progress.rs` with their tests passing;
  lib test count does not drop (94 + ported helper tests).
- [x] AC3: Click-through on Xvfb/openbox (recipe in
  `codev/resources/gui-clickthrough.md`): initial render, typed path enables
  Transcribe, mock run shows progress + live panel, Cancel returns to idle,
  completion shows result, Save .txt/.srt writes files. Screenshots saved.
- [x] AC4: Arabic mock sentence renders in-app joined/correctly ordered with
  no tofu (whichever shaping path the spike selects); Latin uses Readex.
- [x] AC5: `cargo test` green, clippy -D warnings clean, fmt clean,
  cargo shear clean.
- [x] AC6: Review doc written; release binary rebuilt.

**AC3 note (honest):** click-through verified for typing/editing, Options/dropdowns,
run+progress+elapsed/ETA, cancel, completion (Arabic result), Save .txt/.srt,
Copy, Details/log, custom titlebar drag. The rfd Browse dialog itself could not
be shown under Xvfb+xdg-portal (dialog thread runs; no portal dialog appears
headless) — needs a real desktop session to verify. Minimize did not unmap
under Xvfb/openbox (close uses `cx.quit`, same pattern as verified Cancel).
Live transcript panel was REMOVED during the fix batch (user request) — chunks
still flow internally; only the panel/wording is gone.
