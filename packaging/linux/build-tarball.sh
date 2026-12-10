#!/usr/bin/env bash
# Build the portable Linux tarball (Spec 15): binary + desktop file +
# icons + licenses + README. Run from anywhere; output in dist/.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
VERSION="${VERSION:-$(grep -m1 '^version' "$ROOT/Cargo.toml" | cut -d'"' -f2)}"
OUT="$ROOT/dist/cohere-transcribe-desktop-$VERSION-linux-x86_64.tar.gz"
STAGE="$(mktemp -d)"
trap 'rm -rf "$STAGE"' EXIT
PKG="$STAGE/cohere-transcribe-desktop-$VERSION-linux-x86_64"
mkdir -p "$PKG/bin" "$PKG/share/applications" "$PKG/share/icons/hicolor" "$PKG/licenses"
cp "$ROOT/target/release/cohere-transcribe-desktop" "$PKG/bin/"
cp "$ROOT/packaging/linux/cohere-transcribe-desktop.desktop" "$PKG/share/applications/"
cp -r "$ROOT/assets/icon/hicolor/." "$PKG/share/icons/hicolor/"
cp "$ROOT/assets/fonts"/OFL-*.txt "$PKG/licenses/" 2>/dev/null || true
cp "$ROOT/packaging/README.md" "$PKG/README.md"
mkdir -p "$(dirname "$OUT")"
tar -czf "$OUT" -C "$STAGE" "$(basename "$PKG")"
echo "$OUT"
