# Review 15 — Packaging / Distribution

## What was built
- **Linux `.deb`** via cargo-deb 3.8.0 (`cargo deb --no-build` reusing
  the release binary). `[package.metadata.deb]` in Cargo.toml:
  Depends `ffmpeg, libxkbcommon0, libxkbcommon-x11-0, fontconfig`
  (+ cargo-deb `$auto` soname deps); assets: binary → `usr/bin`,
  `.desktop` → `usr/share/applications`, all 7 hicolor sizes → icons,
  OFL font licenses → `usr/share/doc/.../licenses/`.
  Verified: `dpkg-deb --info/--contents` correct; extracted with
  `ar x` + `tar -xJf` (no sudo available for `dpkg -i`) and the
  extracted `usr/bin` binary launched on Xvfb (window + screenshot).
- **Linux tarball** (`packaging/linux/build-tarball.sh`): binary +
  desktop file + hicolor icons + OFL licenses + packaging README.
  Built and listed OK.
- **Linux AppImage** (`packaging/linux/build-appimage.sh`, appimagetool
  fetched to user cache): AppDir with AppRun symlink, root
  `.desktop` + `icon.png`, `usr/share` layout. Built 14.3MB;
  `--appimage-extract` shows correct layout; extracted AppRun
  launched on Xvfb. ffmpeg NOT bundled (documented in script header
  + README) per spec decision.
- **macOS**: `packaging/macos/Info.plist` (bundle id
  `dev.cohere.transcribe`, `icon.icns` ref, NSHighResolutionCapable,
  min system 11.0) + `build-app.sh` (builds binary on macOS, assembles
  `.app`, ditto-zips). Verified on Linux with `SKIP_BUILD=1 BIN=/bin/true`:
  bundle structure correct, plist parses with plistlib, keys asserted.
  The script's cargo build + ditto path runs on macOS only.
- **Windows**: `packaging/windows/cohere-transcribe.nsi` (MUI2,
  per-user install to `%LOCALAPPDATA%\Programs\CohereTranscribe`,
  Start-Menu + desktop shortcuts using installed `icon.ico`,
  uninstaller, registry keys, OFL licenses installed) +
  `build-windows.ps1` (cargo build → stage → portable zip → makensis
  when present). Shortcut icon references the installed copy in
  `$INSTDIR` (caught + fixed during review). Compiles on Windows
  with NSIS installed; not compiled here (no makensis on Linux).
- **CI**: `.github/workflows/release.yml` on tag `v*` — Linux
  (nightly + apt deps incl libxkbcommon-dev, cargo-deb, all three
  artifacts), macOS (bundle script), Windows (choco NSIS + pwsh
  script); softprops/action-gh-release uploads. YAML validated with
  python yaml.
- `packaging/README.md`: per-platform build/install instructions,
  runtime deps (ffmpeg on PATH; first-run downloads), license notes.

## Gate evidence
- fmt/clippy -D warnings/test (101 passed)/shear all exit 0 after
  Cargo.toml deb-metadata changes.
- cargo-deb needed `extended-description` (not `description`) in
  metadata — first build failed on that, fixed.

## Honest unverified bits
- `dpkg -i` system install not run (no sudo in agent env); verified
  instead by full extraction + launch of the packaged binary.
- macOS script's ditto/cargo steps execute only on macOS; bundle
  structure + plist verified here.
- Windows installer not compiled here (makensis unavailable on this
  Linux box); definitions written against NSIS MUI2 conventions and
  cross-checked for section/path consistency.
- No git remote exists, so the workflow has never run; first tag
  push will exercise it.
