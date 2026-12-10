# Plan 15 — Packaging for Linux / macOS / Windows

1. `packaging/cohere-transcribe-desktop.desktop` + Cargo.toml
   `[package.metadata.deb]` (depends, assets incl. icons from Spec 14).
2. `cargo deb` → build .deb here; verify with dpkg-deb; install-test.
3. Tarball script (`packaging/linux/build-tarball.sh`).
4. AppImage: AppDir assembly script + appimagetool download/build here.
5. `packaging/macos/Info.plist` + `build-app.sh`; assemble+verify
   structure on Linux with a placeholder binary.
6. `packaging/windows/cohere-transcribe.nsi` + `build-windows.ps1`.
7. `.github/workflows/release.yml` (tag-triggered, 3 OS jobs).
8. `packaging/README.md`; review 14; commit.
