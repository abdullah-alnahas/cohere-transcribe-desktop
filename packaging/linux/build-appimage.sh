#!/usr/bin/env bash
# Assemble and build the Linux AppImage (Spec 15). Needs appimagetool:
# set APPIMAGETOOL=/path/to/appimagetool or it is downloaded to
# ${XDG_CACHE_HOME:-~/.cache}/cohere-transcribe-desktop/.
# NOTE: ffmpeg is NOT bundled; the app probes for it on PATH (the GUI
# explains when it is missing). Bundling static ffmpeg is future work.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
VERSION="${VERSION:-$(grep -m1 '^version' "$ROOT/Cargo.toml" | cut -d'"' -f2)}"
ARCH="${ARCH:-x86_64}"
APPDIR="${APPDIR:-$ROOT/dist/AppDir}"
rm -rf "$APPDIR"
mkdir -p "$APPDIR/usr/bin" "$APPDIR/usr/share/applications" "$APPDIR/usr/share/icons/hicolor"
cp "$ROOT/target/release/cohere-transcribe-desktop" "$APPDIR/usr/bin/"
cp "$ROOT/packaging/linux/cohere-transcribe-desktop.desktop" "$APPDIR/usr/share/applications/"
cp "$ROOT/packaging/linux/cohere-transcribe-desktop.desktop" "$APPDIR/cohere-transcribe-desktop.desktop"
cp -r "$ROOT/assets/icon/hicolor/." "$APPDIR/usr/share/icons/hicolor/"
cp "$ROOT/assets/icon/icon.png" "$APPDIR/icon.png"
ln -s usr/bin/cohere-transcribe-desktop "$APPDIR/AppRun"
TOOL="${APPIMAGETOOL:-}"
if [ -z "$TOOL" ]; then
  CACHE="${XDG_CACHE_HOME:-$HOME/.cache}/cohere-transcribe-desktop"
  mkdir -p "$CACHE"
  TOOL="$CACHE/appimagetool-$ARCH.AppImage"
  if [ ! -x "$TOOL" ]; then
    curl -L -o "$TOOL" \
      "https://github.com/AppImage/appimagetool/releases/download/continuous/appimagetool-$ARCH.AppImage"
    chmod +x "$TOOL"
  fi
fi
mkdir -p "$ROOT/dist"
ARCH="$ARCH" "$TOOL" --appimage-extract-and-run "$APPDIR" \
  "$ROOT/dist/cohere-transcribe-desktop-$VERSION-$ARCH.AppImage"
echo "$ROOT/dist/cohere-transcribe-desktop-$VERSION-$ARCH.AppImage"
