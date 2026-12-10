# GUI click-through in the headless (Xvfb) environment — VERIFIED

Real synthetic-input click-through works on this machine. Proved
end-to-end 2026-12-10 (typing, dropdowns, transcribe runs incl. real
ffmpeg pipeline, cancel, save copy .txt/.srt/.vtt, drag-the-window,
scrollbar drags, close) under Xvfb + openbox. Screenshots:
`clickthrough-*.png` and `i18n-*.png` in this directory.

## Recipe

1. Start Xvfb + a real X11 WM (openbox is installed):
   `Xvfb :99 -screen 0 1280x900x24 &` then `DISPLAY=:99 openbox &`
2. Launch the app **with the user's Wayland session scrubbed from the
   env** — this was the actual blocker for weeks of failed attempts:
   the agent shell inherits `WAYLAND_DISPLAY=wayland-0` +
   `DISPLAY=:0`, and winit/gpui *prefers Wayland*, so the window was
   silently opening on the user's real desktop while Xvfb showed only
   a 1x1 stub. Launch:
   `setsid env -u WAYLAND_DISPLAY DISPLAY=:99 WINIT_UNIX_BACKEND=x11 ./target/release/cohere-transcribe-desktop`
   (`setsid` so the app survives between shell calls; add
   `COHERE_TRANSCRIBE_MOCK=1 _TEXT=_DELAY_MS=` for mock runs.)
3. Window: 780x700. `xwininfo -id <win>` client origin is the click
   base; `xdotool getwindowgeometry` reports the frame position
   (22px titlebar offset under openbox) — always compute clicks from
   the client origin + screenshot-relative offsets.
4. Click/type: `xdotool mousemove X Y click 1`, `xdotool type --delay 40 "..."`.
   Wheel: `click 4` = up, `click 5` = down. Screenshot:
   `DISPLAY=:99 import -window <id> out.png` (DISPLAY prefix required
   on `import` too).
5. Kill the app **by pid** (`xdotool search --name ... getwindowpid`,
   then `kill -9 <pid>` in its own call). Never `pkill -f <name>` in
   the same command — the pattern matches your own shell.
6. Build env for this repo (gpui): nightly toolchain (see GPUI.md)
   plus `RUSTFLAGS="-L /tmp/opencode/xkblibs"` when libxkbcommon-dev
   symlinks are absent.

## Lessons (each cost real debugging time)

- **Env leak beats missing WM**: months of "no WM -> input never
  lands" was actually winit opening on the live Wayland session.
  `env -u WAYLAND_DISPLAY` is the one-line fix; openbox is still
  needed for frame/focus sanity.
- **mutter is not an X11 WM here** (Wayland-only build; unknown
  option `--replace`). An earlier draft of this doc claimed mutter
  worked — wrong; it confused the user's live session processes.
- **Eyeballed coordinates from scaled screenshots miss.** Measure
  with an ImageMagick pixel probe (e.g. find the amber `#B45309`
  column) or sweep clicks and diff screenshots.
- `import` without DISPLAY captures nothing useful; root-window
  captures are 1280x900 while the app is 780x700 — capture
  `-window <id>` only.
- Headless gpui tests (`#[gpui::test]`, see GPUI.md) complement but
  do not replace click-through for layout/visual bugs.

## Verified / not covered headless

- The rfd file dialog **is** verifiable headless (fixed 2026-12-10,
  see Bugfix commit): start a private session bus
  (`dbus-daemon --session --fork --print-address`), run
  `/usr/libexec/xdg-desktop-portal` + `xdg-desktop-portal-gtk` with
  `DISPLAY=:99 XDG_CURRENT_DESKTOP=gnome` and
  `~/.config/xdg-desktop-portal/portals.conf` containing
  `[preferred] default=gtk`, then launch the app with that
  `DBUS_SESSION_BUS_ADDRESS`. The app must pass its gpui window as
  the rfd parent (`FileDialog::set_parent`) — without a parent the
  GTK portal backend logs "Unhandled parent window type" and never
  presents the dialog (the pick hangs). With the parent handle the
  real GTK chooser appears and the full pick flow verifies.
- Minimize (re-checked 2026-12-10): clicking the titlebar – button
  iconifies the window under Xvfb+openbox (xwininfo Map State
  IsUnMapped). An earlier "does not unmap" note was a missed click
  from eyeballed coordinates, not an app bug.
