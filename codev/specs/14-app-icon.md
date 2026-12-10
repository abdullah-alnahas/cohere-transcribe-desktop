# Spec 14 — App Icon (Desktop, Dock, File Explorer)

## Goal
Create an app icon so the program shows a proper icon in the file
explorer, the Linux desktop/menu, the macOS Dock, and the Windows
taskbar/Start menu — currently the app has no icon anywhere.

## Decisions
- **Design:** warm theme matching the UI — cream rounded-square tile
  with amber sound-wave bars (the app's job is speech→text), simple
  geometric shapes that read at 16px. Source of truth:
  `assets/icon/icon.svg` (hand-authored vector), rasterized with
  ImageMagick (librsvg delegate if present).
- **Linux:** PNGs at hicolor sizes 16/32/48/64/128/256/512 →
  `assets/icon/hicolor/*/apps/cohere-transcribe-desktop.png`;
  `.desktop` `Icon=cohere-transcribe-desktop` (Spec 15 ships them);
  AppImage uses `icon.png` at AppDir root (512).
- **macOS:** `assets/icon/icon.icns` (standard iconset sizes
  16..512@2x) referenced by Info.plist `CFBundleIconFile` (Spec 15).
- **Windows:** `assets/icon/icon.ico` (16/20/24/32/40/48/64/128/256)
  used by the NSIS installer shortcuts (Spec 15) and embedded in the
  exe via the NSIS/windres step documented there.
- **In-app window icon:** set the gpui window icon from the 512 PNG
  if the gpui 0.3 `WindowOptions.icon` API accepts it (verify in
  vendored source during implementation; if not available, note it).

## Acceptance criteria
- [x] AC1: `assets/icon/icon.svg` source committed; renders cleanly
  (inspected visually) at large size and recognizable at 32px.
- [x] AC2: Linux hicolor PNG set generated (all sizes, correct
  dimensions via `identify`), `.desktop` references the icon name.
- [x] AC3: `icon.icns` + `icon.ico` generated and structurally valid
  (`file` identifies them; ico contains multiple sizes).
- [x] AC4: Linux desktop entry validates (`desktop-file-validate`
  if available, else key check) and the icon appears in the
  Xvfb/openbox session menu or a file-manager listing screenshot
  where feasible.
- [x] AC5 (paths fixed here; consumed by Spec 15 packaging — done in Spec 15: deb assets, AppDir, macOS bundle, NSIS all reference assets/icon/ paths): Spec 15 artifacts reference these exact paths (deb
  contents, .app bundle, NSIS script).
- [x] AC6: Review doc written.
