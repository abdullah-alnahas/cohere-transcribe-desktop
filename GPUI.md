# GPUI agent guide — cohere-transcribe-desktop

> **Version pin: gpui 0.3.0** (`gpui` + `gpui_platform` 0.3, features
> font-kit/wayland/x11) · **nightly rustc** (see Toolchain) · written
> 2026-12-10. When gpui is upgraded, follow "Updating gpui" below and
> refresh this banner + date in the same commit.

This file is the agent-optimized summary of what this codebase needs from
gpui. Project-specific; general gpui API truth lives in the vendored crate
source under `~/.cargo/registry/src/*/gpui-0.3.0/` (read it before writing
gpui code — APIs differ from blog posts).

## Toolchain (non-obvious, load-bearing)
- gpui 0.3 needs **nightly**: it uses `std::mem::DropGuard`, and its dep
  `oo7 0.7` needs rustc ≥1.95. Stable 1.93 fails; `RUSTC_BOOTSTRAP=1` does
  NOT help (undeclared unstable items). `rust-toolchain.toml` pins nightly;
  use the rustup proxy cargo (`~/.cargo/bin/cargo`), not `/usr/bin/cargo`.
- Linux link needs the libxkbcommon dev symlinks: install
  `libxkbcommon-dev` + `libxkbcommon-x11-dev`, or symlink the `.so.0`
  runtime libs into a dir and build with `RUSTFLAGS="-L <dir>"`.
- gpui 0.3's `test-support` feature declares `proptest ^1.12.0`, which is
  unpublished (max 1.10.0). Workaround in-tree: `vendor/proptest` (1.10.0
  relabeled 1.12.0, one nightly-compat patch in `src/num.rs`) via
  `[patch.crates-io]` in Cargo.toml. **Remove the patch when proptest
  ≥1.12 is published** and delete `vendor/proptest`.

## Patterns used here (verified against vendored 0.3.0 source)
- Bootstrap: `gpui_platform::application().run(|cx: &mut App| …)` — there
  is no `Application::new()` in 0.3. `cx.text_system().add_fonts(vec![
  Cow::Borrowed(bytes)])` embeds fonts; family names come from the TTF
  name table (Spec 16: "Inter" + "Noto Sans Arabic"; IBM Plex Sans
  Arabic remains embedded only for the lib `textshape` helper). Base font:
  `Font{family, fallbacks: Some(FontFallbacks::from_fonts([...]))}`,
  weights via `font_weight(FontWeight::MEDIUM/BOLD)`.
- Overlay popups (dropdown menus, settings popover):
  `deferred(anchored().attach(bounds, corner).anchor(corner)
  .offset(point(px(0.), px(6.))).snap_to_window_with_margin(px(8.))
  .child(card)).with_priority(n)` — renders ABOVE content and flips
  to the other side of the anchor on overflow. Capture the toggle's
  bounds with a wrapper div's `on_children_prepainted` (it reports
  CHILDREN's bounds) into an `Rc<Cell<Bounds<Pixels>>>` (listener is
  `'static`; attach the listener even while closed so bounds exist on
  first open). Anchored containers shrink-to-fit: set the popup width
  explicitly from the captured toggle width. Outside-click close:
  root `on_mouse_down` comparing the press position against the stored
  toggle AND popup-card bounds (ignore presses inside either, so
  toggle re-click and option presses work).
- Window: `cx.open_window(WindowOptions{ window_bounds:
  Some(WindowBounds::Windowed(Bounds::centered(None, size(px(780.),px(700.)), cx))),
  window_min_size, titlebar: Some(TitlebarOptions{…}),
  window_decorations: WindowDecorations::Client /* Linux: Wayland has no
  server frame, Client = we draw our own titlebar */ }, |window, cx|
  cx.new(|cx| view)).detach_and_log_err(cx)`. Focus-on-open: in the
  builder, `window.focus(&input.focus_handle(cx), cx)` after creating the
  entity.
- Client titlebar: `on_mouse_down` → `window.start_window_move()` (skip
  when the click hits a button: buttons call `ev.stop_propagation()`),
  double-click → `window.zoom_window()`, buttons →
  `window.minimize_window()` / `cx.quit()`.
- Views are `Entity<T>` (`cx.new`); `impl Render` returns `impl
  IntoElement`; mutate + `cx.notify()`. Handlers: `cx.listener(|this, ev,
  window, cx| …)`; clickable divs need `.id(…)` first.
- **Polling loop**: `cx.spawn(async move |this, cx| loop { timer(50ms);
  this.update(|this, cx| { drain channels; cx.notify() if changed }) })`
  — our worker uses a std mpsc channel drained inside the update.
- Blocking work (file dialog): plain `std::thread` + mpsc, applied in the
  poll loop. gpui has no file dialog. **Must** pass the gpui `Window` as
  rfd parent (`FileDialog::set_parent`; gpui `Window` implements
  `HasWindowHandle`/`HasDisplayHandle` — call the trait method fully
  qualified, the inherent `window_handle()` shadows it, and snapshot the
  raw handles into a small `Send` wrapper for the dialog thread).
  Without a parent, the xdg-portal GTK backend logs "Unhandled parent
  window type" and never presents the dialog — the pick hangs forever.
- Scrolling: `.id("…").overflow_y_scroll()` + `ScrollHandle`.
  GOTCHA: `handle.max_offset()` updates **one frame after layout** — at
  the frame where content first appears it is still 0. Record the max
  seen during render and notify from the poll loop when it changes, or a
  scrollbar/transcript that appears while idle never repaints.
- Text input: no built-in widget. `src/text_input.rs` implements
  `EntityInputHandler` + a custom `Element` (pattern: gpui
  `examples/input.rs`) with actions bound in main (`bind_keys`, register
  BOTH `ctrl-…` and `cmd-…` variants for Linux). `window.handle_input`
  is called in `paint`.
- Text rendering: gpui Linux = cosmic-text → **shapes Arabic natively**
  (joined, RTL, mixed bidi) from logical text. Do NOT pre-shape Arabic
  for gpui display. (The lib `textshape` module exists for non-gpui
  consumers and is unused by the GUI.)
- Dropdowns/popovers: hand-rolled — popup card rendered in-flow under
  the toggle (bg card colour, border, `shadow_md()`, selected row tinted
  + ✓). No overlay menu anchoring needed at this scale.
- Drag & drop: root div `.on_drop::<ExternalPaths>(…)` → first path.
- Clipboard: `cx.write_to_clipboard(ClipboardItem::new_string(s))`.
- Ellipsis: `.text_ellipsis()` + `min_w_0()`/`flex_1` in the row, or
  long strings blow out the layout.

## Headless UI testing (agent-optimized)
- **In-process harness (preferred, works headless):** dev-dependency
  `gpui = { version = "0.3", features = ["test-support"] }`, then
  `#[gpui::test] async fn …(cx: &mut TestAppContext)`. Create the real
  view with `cx.add_window_view(|window, cx| …)`, drive the deterministic
  clock with `cx.dispatcher.advance_clock(Duration)` (note: on
  `cx.dispatcher`, the TestDispatcher — not on VisualTestContext),
  `cx.run_until_parked()`, and assert on entity state. Our mock run test
  in `src/app.rs` (`mod gpui_ui_tests`) is the working example. Background
  timers/tasks: `cx.background_executor()` / `timer` are virtualised by
  the harness; std threads are NOT — poll-channel designs test fine
  because the poll loop is a gpui task.
- **Screenshot contexts** (Zed main branch) are not in 0.3.0. For visual
  verification use Xvfb + openbox + `import -window` — see
  `codev/resources/gui-clickthrough.md` (recipe: always
  `env -u WAYLAND_DISPLAY`, or the window opens on the user's real
  session). Community crates `gpui-testing-library` / `gpui-kit` exist
  but we did not need them.
- Coordinate lesson: screenshots are scaled in tool output; eyeballed
  click coords miss. Probe amber pixels (`#B45309`) with ImageMagick or
  diff-sweep clicks instead. Kill GUI instances by pid
  (`xdotool search … getwindowpid`), never `pkill -f` with the pattern
  in the same shell command (it kills the agent shell).

## Updating gpui (procedure)
1. Read the gpui CHANGELOG/release notes for the target version; note
   breaking changes (0.2→0.3 renamed the constructor and moved platform
   selection into `gpui_platform`).
2. Bump `gpui`/`gpui_platform` in Cargo.toml (keep features aligned:
   font-kit, wayland, x11). If proptest ≥1.12 is published, delete
   `vendor/proptest` + the `[patch.crates-io]` block.
3. `cargo update -p gpui` with the nightly proxy cargo; fix compile
   errors by reading the **new** vendored source (APIs moved before —
   trust the source, not memory or this file).
4. Run the full gate (fmt/clippy/test/shear), rebuild release, re-run
   the headless test + Xvfb click-through (recipe in
   `codev/resources/gui-clickthrough.md`).
5. Update this file's banner (version, date) and any pattern sections
   that changed; note deviations in the spec review doc.
