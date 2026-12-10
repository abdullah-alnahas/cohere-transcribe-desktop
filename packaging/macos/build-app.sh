#!/usr/bin/env bash
# Assemble `Cohere Transcribe.app` on macOS (Spec 15). The binary is
# built here (cargo build --release); the bundle structure, Info.plist,
# and Spec 14 icon.icns are copied in, then the .app is zipped with
# ditto (preserves bundle metadata). Codesigning/notarization are out
# of scope: run `xattr -dr com.apple.quarantine` on unsigned downloads.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
APP_NAME="Cohere Transcribe"
OUT_DIR="${OUT_DIR:-$ROOT/dist}"
APP="$OUT_DIR/$APP_NAME.app"
# SKIP_BUILD=1 (with BIN=path) assembles from an existing binary — used
# to verify the bundle structure on non-macOS hosts.
if [ "${SKIP_BUILD:-0}" != "1" ]; then
  (cd "$ROOT" && cargo build --release)
  BIN="$ROOT/target/release/cohere-transcribe-desktop"
else
  BIN="${BIN:?set BIN=/path/to/binary when SKIP_BUILD=1}"
fi
rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
cp "$BIN" "$APP/Contents/MacOS/$APP_NAME"
chmod +x "$APP/Contents/MacOS/$APP_NAME"
cp "$ROOT/packaging/macos/Info.plist" "$APP/Contents/Info.plist"
cp "$ROOT/assets/icon/icon.icns" "$APP/Contents/Resources/icon.icns"
if [ "$(uname)" = "Darwin" ]; then
  ditto -c -k --keepParent "$APP" "$OUT_DIR/$APP_NAME-macos.zip"
  echo "$OUT_DIR/$APP_NAME-macos.zip"
else
  (cd "$OUT_DIR" && zip -r -q "$APP_NAME-macos.zip" "$APP_NAME.app")
  echo "$OUT_DIR/$APP_NAME-macos.zip"
fi
