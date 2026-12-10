# GUI click-through in the headless (Xvfb) environment

## TL;DR

Bare Xvfb cannot drive this app's window at all, and no X11 window
manager is installed on this machine, so real click-through is currently
**blocked** (needs `sudo apt install openbox` or similar, which the
agent cannot do unapproved). Until then, verification falls back to
headless logic/cmap unit tests plus rendering the exact displayed
string with ImageMagick. An earlier draft of this doc claimed `mutter`
worked under Xvfb — that was wrong (see correction below).

## Correction: mutter does NOT work here (checked 2026-12-10)

- `mutter --replace --sm-disable` fails with "Failed to configure:
  Unknown option --replace": the installed mutter is Wayland-only and
  cannot run as an X11 window manager under Xvfb.
- `which openbox fluxbox icewm twm metacity` etc. finds nothing; only
  sway helper binaries (`swaybg`/`swayidle`/`swaylock`) and Xephyr
  exist. There is no usable X11 WM.
- Do not touch the live user's Wayland session mutter/Xwayland.

## Why bare Xvfb blocks click-through (verified)

Xvfb is a bare X server: no window manager means no focus management,
windows are never mapped/positioned, and egui's winit window sits as a
1×1 unnamed stub (`0x200000 (has no name): 1x1+0+0`). Forcing
`xdotool windowmap/move/windowsize 780 700` makes the stub viewable but
the app still never paints (CPU time stays 00:00:00, root captures are
blank 278B frames). Synthetic X events therefore have nothing real to
hit. This is a property of the *environment*, not the app: the same
binary is fully interactive on a real desktop.

## Paths forward

1. **Install an X11 WM (needs user approval for sudo):**
   `sudo apt install openbox`, then:
   ```zsh
   Xvfb :99 -screen 0 1280x900x24 &
   DISPLAY=:99 openbox &
   DISPLAY=:99 ./target/release/cohere-transcribe-desktop &
   DISPLAY=:99 xdotool search --name "Cohere Transcribe" windowactivate
   DISPLAY=:99 xdotool mousemove <x> <y> click 1   # or type/key
   DISPLAY=:99 import -window <WID> shot.png       # screenshot window only
   ```
2. **egui headless logic tests** (`egui::Context::run` with synthetic
   `RawInput`): drive widget state without an X server — good for unit
   tests, but cannot validate real rendering or the rfd dialog.
3. **Proven fallback (in use):** pure-helper unit tests for display
   logic (font registration families, shaping output, ETA helpers) +
   cmap-presence tests proving every shaped char has a glyph in the
   embedded font (`shaped_chars_all_exist_in_plex_cmap` in
   `src/textshape.rs`) + rasterizing the exact shaped string with
   ImageMagick using the embedded TTF (`convert -font
   assets/fonts/IBMPlexSansArabic-Regular.ttf …`; evidence:
   `codev/resources/spec10-arabic-render.png`). This proves glyphs and
   joining/order of the displayed text, but is not an in-app screenshot.

## Caveats

- Click coordinates must be re-measured per layout; prefer
  `xdotool search` + window-relative offsets over absolute guesses.
- The rfd xdg-desktop-portal file dialog will not appear under a bare
  Xvfb/openbox session (no portal backend) — test the typed-path flow
  instead, or expect the dialog to fail gracefully.
- Kill leftover processes between runs, but careful: `pkill -f cohere`
  also matches your own shell command line — use the bracket trick
  (`pkill -9 -f '[c]ohere-transcribe-desktop'`) and remove stale
  `/tmp/.X99-lock` only when the server is actually dead.
