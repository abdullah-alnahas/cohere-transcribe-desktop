# Review 14 — App Icon

## Delivered (assets/icon/)
- `icon.svg`: cream (#FAF4EA) rounded tile, #E3D5BE border, five amber
  (#B45309) rounded waveform bars — the app's job (speech → text) in
  shapes that read at 16px. Visually verified clean at 512, readable
  at 32px.
- Linux hicolor PNGs 16/32/48/64/128/256/512 (inkscape rasterization;
  rsvg-convert absent on this machine), `icon.png` = 512 copy for
  AppImage, `cohere-transcribe-desktop.desktop` (AudioVideo;Audio,
  MimeType audio/*;video/*).
- `icon.ico`: 9 sizes (16..256, ImageMagick). `icon.icns`:
  hand-assembled (icp4/icp5/ic07/ic08/ic09/ic10 incl. 1024 PNG; no
  png2icns on this machine). `file` identifies both formats.

## Wiring
- gpui 0.3 `WindowOptions.icon: Option<Arc<image::RgbaImage>>` verified
  in vendored source; `src/main.rs` decodes the embedded 512 PNG at
  startup (new optional `image` dep, png-only) and sets it. Decode
  failure is non-fatal (platform default icon).
- Verified in Xvfb/openbox: waveform icon appears in the window frame
  titlebar.

## Desktop-entry verification (AC4)
- `desktop-file-validate` exit 0 (single main category AudioVideo;
  removed the >1-category hint).
- Installed to ~/.local/share/{icons/hicolor,applications} for the
  test: Gio hides entries whose `Exec` binary is not in PATH — after
  symlinking the binary into ~/.local/bin, `Gio.AppInfo.get_all()`
  lists `cohere-transcribe-desktop.desktop` and `gtk-launch
  cohere-transcribe-desktop` launches the app (screenshot-verified).
- Openbox's root menu is a static distro menu.xml and does not pick
  up the new entry; real desktops (GNOME/KDE/Xfce) build menus from
  .desktop files, which is the path proven above.

## Notes
- AC5 (Spec 15 referencing these exact paths) completes in Spec 15.
- Tools: inkscape, ImageMagick 7.1.2; icns assembled manually.
