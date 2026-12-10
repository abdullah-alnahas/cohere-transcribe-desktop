# Packaging — Cohere Transcribe

Installable artifacts for Linux, macOS, and Windows (Spec 15). Runtime
notes for all platforms: **ffmpeg must be on PATH** (the app explains
how to get it when missing). The pinned `transcribe` binary and the
chosen model (Nano by default) download into the per-user cache on
first run — nothing platform-specific is bundled in the installer.

## Linux

| Artifact | How |
|---|---|
| `.deb` | `cargo install cargo-deb` then `cargo build --release && cargo deb --no-build`; install with `sudo dpkg -i target/debian/*.deb` (pulls ffmpeg + xkbcommon deps) |
| Portable tarball | `cargo build --release && packaging/linux/build-tarball.sh` → `dist/*.tar.gz` (binary + `.desktop` + icons + licenses) |
| AppImage | `cargo build --release && packaging/linux/build-appimage.sh` → `dist/*.AppImage` (needs `appimagetool`; script downloads it). ffmpeg not bundled — install it on the host |

Debian packaging metadata lives in `Cargo.toml` under
`[package.metadata.deb]`; the `.desktop` file is committed at
`packaging/linux/cohere-transcribe-desktop.desktop` and icons come
from Spec 14 (`assets/icon/hicolor/`).

## macOS

`packaging/macos/build-app.sh` (run on a Mac) builds the release
binary, assembles `dist/Cohere Transcribe.app` (bundle id
`dev.cohere.transcribe`, `Info.plist` from `packaging/macos/`,
`icon.icns` from Spec 14), and zips it with `ditto`. Users open the
zipped `.app` from Finder/Dock; unsigned builds need
`xattr -dr com.apple.quarantine "Cohere Transcribe.app"` once.
`SKIP_BUILD=1 BIN=/path/to/binary` assembles from an existing binary
(used to verify bundle structure off-macOS).

## Windows

On Windows with Rust nightly and NSIS installed:

```powershell
pwsh packaging\windows\build-windows.ps1
```

produces `dist\cohere-transcribe-desktop-setup.exe` (per-user NSIS
installer: Start-Menu + desktop shortcuts with the Spec 14 `.ico`,
uninstaller, license files) and a portable
`dist\cohere-transcribe-desktop-windows.zip`.

## CI

`.github/workflows/release.yml` runs on tag `v*`: Linux job builds
deb/tarball/AppImage, macOS job runs the bundle script, Windows job
runs the PowerShell/NSIS script; all artifacts upload to the GitHub
Release.

## Licenses in artifacts

The app embeds Inter and Noto Sans Arabic fonts (SIL Open Font
License); IBM Plex Sans Arabic is embedded only in the library's
display-shaping helper — their license texts ship in the tarball/deb/installer
(`licenses/` resp. `usr/share/doc/.../licenses/`). App code is
Apache-2.0 per `Cargo.toml`.
