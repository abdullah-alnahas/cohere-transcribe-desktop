# Review 12 — gpui Migration (+ user bugfix batch)

## What shipped
- UI migrated from egui/eframe 0.29 to **gpui 0.3.0** (`gpui` +
  `gpui_platform`, font-kit/wayland/x11). `gui` feature now depends on
  gpui+rfd; eframe dep removed. Binary name unchanged.
- `src/app.rs` rewritten as gpui `TranscribeView`; new `src/text_input.rs`
  minimal single-line input (EntityInputHandler element adapted from gpui's
  example; actions backspace/delete/arrows/select-all/paste/cut/copy/home/end);
  `src/main.rs` rewritten (bootstrap, bind_keys ctrl+cmd variants, embedded
  fonts via `add_fonts`, focus path input on open).
- All state/logic/copy preserved from egui (worker factory incl.
  COHERE_TRANSCRIBE_MOCK* env overrides, start/cancel/download/save flows,
  disabled_reason, mock banner). Helpers extracted to lib `src/progress.rs`
  in c03911b (before the swap).
- Toolchain: **nightly required** (gpui 0.3 uses `std::mem::DropGuard`;
  oo7 dep needs rustc ≥1.95) — `rust-toolchain.toml` pins nightly.
  Linking on Linux needs libxkbcommon dev symlinks (this machine:
  `/tmp/opencode/xkblibs` + `RUSTFLAGS="-L …"`; proper fix on dev machines:
  `libxkbcommon-dev`).
- Headless gpui test harness works: `#[gpui::test]` mock-run test in
  `src/app.rs` (dev-dep `gpui` test-support). Requires vendored
  `vendor/proptest` (see guide) because gpui 0.3 declares proptest ^1.12.0
  which is unpublished; patch notes in Cargo.toml + GPUI.md.

## Arabic decision
gpui's Linux text stack (cosmic-text) shapes Arabic natively — spike
screenshot showed joined, correctly-ordered RTL from logical text, mixed
bidi correct. **textshape is not used on the gpui GUI path** (lib + tests
kept; saved files were already logical-order and remain untouched).

## Bugfix batch (user report, verified by Xvfb click-through 2026-12-10)
- No titlebar/drag → client-side titlebar (drag, double-click maximize,
  –/□/× buttons; `WindowDecorations::Client` on Linux — Wayland has no
  server frame). Minimize-unmap not observed under Xvfb/openbox; close is
  `cx.quit` (same handler pattern as verified Cancel).
- Long filename overflow → ellipsized (card name + path line).
- Dropdowns didn't look like dropdowns → popup card styling (border,
  shadow, amber-tinted selected row with ✓).
- No scrolling in result text / invisible main scrollbar → custom
  grabbable overlay scrollbars for main/result/log; drag verified.
  (Fixed stale-frame bug: ScrollHandle.max_offset lags one frame —
  render records seen max, poll notifies on change.)
- Spinner glyph (\ _ /) removed; step titles restored.
- "Live transcript" panel/wording removed entirely (user request; the
  pinned CLI only emits at end, so it never streamed).
- ETA: now pessimistic (Nano 10s + d/6, Full 20s + d/2.5); verified
  "~0:13 left (estimate)" on a real 30s tone run.
- Browse dialog: rfd thread runs but xdg-portal dialog cannot appear
  under Xvfb — unverified headless (needs real desktop session).

## Evidence
- Gate: fmt/clippy -D warnings/test/shear all exit 0; **95 tests** pass
  (incl. headless #[gpui::test] mock run).
- Release binary rebuilt (41MB). Screenshots: /tmp/opencode/fix-*.png
  (titlebar, ellipsized filename, dropdown popup, scrollbar drag,
  running ETA), /tmp/opencode/gpui-*.png (full flow).
- Agent guide: GPUI.md (patterns + update procedure for new gpui versions).

## Addendum (2026-12-10, Browse bugfix)

The "Browse dialog unverified headless" note is resolved: the dialog
never presented because rfd was called without a parent window
handle, so the xdg-portal GTK backend could not associate/present it
(the background pick thread hung). Fixed by passing the gpui `Window`
as rfd parent (`set_parent`, raw handles moved to the dialog thread)
and verified end-to-end under Xvfb with a private portal session —
real GTK chooser, pick fills the path field, Transcribe enables.
See `[Bugfix]` commit + `codev/resources/gui-clickthrough.md`.
