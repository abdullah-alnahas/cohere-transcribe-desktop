# Plan 15 — App icon

1. Author `assets/icon/icon.svg` (cream tile, amber waveform bars).
2. Rasterize with ImageMagick: hicolor PNG set 16–512; verify sizes
   with `identify`; visually inspect 512 + 32 renders.
3. Build `icon.ico` (multi-size) and `icon.icns` (iconset → icns via
   ImageMagick/png2icns as available); verify with `file`.
4. Wire into Spec 14: deb assets, macOS bundle, NSIS script, .desktop.
5. Probe gpui 0.3 window-icon API; set if supported.
6. Xvfb check (desktop/menu icon visibility where feasible),
   review 15, commit.
