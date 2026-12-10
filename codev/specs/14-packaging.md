# Spec 14 — Packaging / Distribution (Linux, macOS, Windows)

## Goal
"Making a way to install it on a Linux system, a Mac, and Windows" —
i.e. **packaging**: produce installable artifacts per platform that a
user can download, install, and launch from their desktop/menu/Dock,
with the app icon (Spec 15) wired into every bundle.

## Decisions
- **Linux (built + verified on this machine):**
  - `.deb` via `cargo-deb` (binary → `/usr/bin`, icon → hicolor,
    `.desktop` → `/usr/share/applications`; Depends: ffmpeg,
    libxkbcommon0, libxkbcommon-x11-0, fontconfig).
  - Portable `.tar.gz` (binary + desktop file + icon + README).
  - AppImage assembled manually (AppDir + `appimagetool`): portable,
    needs system ffmpeg (documented in the AppImage README/`--help`
    dialog text; bundling a static ffmpeg is future work).
- **macOS (assembly script committed; binary built on macOS):**
  `packaging/macos/build-app.sh` builds release binary and assembles
  `Cohere Transcribe.app` (Contents/MacOS binary, Info.plist with
  bundle id `dev.cohere.transcribe`, NSHighResolutionCapable, icon
  `icon.icns` from Spec 15) + zips it. Bundle structure and plist are
  verified on Linux by parsing; the script itself runs on macOS.
- **Windows (definitions committed; built on Windows):**
  NSIS installer script `packaging/windows/cohere-transcribe.nsi`
  (per-user install, Start-Menu + desktop shortcuts with the Spec 15
  `.ico`, uninstaller) + `build-windows.ps1` (cargo build --release →
  makensis). A plain zip layout is produced by the same script.
  Honest scope: installer compiles on Windows with NSIS installed;
  definitions are verified structurally here.
- **CI:** `.github/workflows/release.yml` on tag `v*`: Linux job
  builds deb/tarball/AppImage; macOS job runs the bundle script;
  Windows job runs the PowerShell/NSIS script; all upload artifacts
  to the GitHub Release. YAML syntax verified locally.
- Runtime requirements documented per platform (ffmpeg on PATH;
  model/binary downloads happen on first run into the user cache —
  nothing platform-specific ships in the installer).

## Acceptance criteria
- [ ] AC1: Linux `.deb` builds (`cargo deb`), `dpkg-deb --info`/
  `--contents` show binary, desktop file, icons; package installs
  (`dpkg -i` dry verification) and the installed binary launches.
- [ ] AC2: Linux tarball + AppImage build; AppImage `--appimage-extract`
  shows AppDir layout; tarball binary launches.
- [ ] AC3: macOS bundle script committed; assembling the bundle
  structure on Linux (dummy binary) yields a valid `.app` whose
  Info.plist parses (python plistlib) with correct keys + icon ref.
- [ ] AC4: Windows NSIS script + PowerShell build script committed,
  key sections present (install dir, shortcuts, uninstaller, icon).
- [ ] AC5: `.github/workflows/release.yml` parses as valid YAML and
  builds all three platforms on tag.
- [ ] AC6: Packaging README (`packaging/README.md`): what to run
  per platform, runtime deps, license files included in artifacts.
- [ ] AC7: Gate green (fmt/clippy/test/shear unaffected); review doc.
