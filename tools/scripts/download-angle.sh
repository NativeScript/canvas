#!/bin/bash
# Fetches the ANGLE build (libEGL/libGLESv2 on Direct3D 11) that WebGL uses on Windows and Xbox,
# into .angle-prebuilt/angle-<arch>/. build-napi.sh ships its DLLs next to canvasnative.node.
#
# Usage: download-angle.sh [x64|arm64]   (default: both)
#        download-angle.sh --key         prints the build key
#
# tools/scripts/build-angle.ps1 makes the build; its key is a hash of that script. Each key is
# published once, from master, as the angle-<key> release (.github/workflows/angle.yml). A copy
# whose key.txt matches is kept, so a local build-angle.ps1 -Out .angle-prebuilt\angle-<arch>
# is used as is. Exits 2 when the key has no release yet.
#
# ANGLE is BSD-licensed; see packages/canvas/platforms/windows/THIRD_PARTY_NOTICES.txt.

set -e

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
# Same hash as build-angle.ps1 computes of itself.
KEY=$(tr -d '\r' < "$ROOT/tools/scripts/build-angle.ps1" | sha256sum | cut -c1-16)
if [ "$1" = "--key" ]; then
  echo "$KEY"
  exit 0
fi

REPO="${ANGLE_REPO:-NativeScript/canvas}"
DEST="$ROOT/.angle-prebuilt"
ARCHS=${1:-"x64 arm64"}

mkdir -p "$DEST"
for ARCH in $ARCHS; do
  case "$ARCH" in
    x64 | arm64) ;;
    *)
      echo "unsupported arch: $ARCH"
      exit 1
      ;;
  esac
  DIR="$DEST/angle-$ARCH"
  if [ -f "$DIR/key.txt" ] && [ "$(tr -d '\r' < "$DIR/key.txt")" = "$KEY" ] && [ -f "$DIR/bin/libGLESv2.dll" ]; then
    echo "$DIR (key $KEY)"
    continue
  fi
  URL="https://github.com/$REPO/releases/download/angle-$KEY/angle-$ARCH.zip"
  ZIP="$DEST/angle-$ARCH-$KEY.zip"
  if ! curl -fsSL -o "$ZIP.sha256" "$URL.sha256"; then
    rm -f "$ZIP.sha256"
    echo "no ANGLE release for key $KEY ($URL)."
    echo "Build it: powershell -File tools/scripts/build-angle.ps1 -Arch $ARCH -Out .angle-prebuilt/angle-$ARCH"
    exit 2
  fi
  EXPECTED=$(cut -d' ' -f1 < "$ZIP.sha256")
  if [ ! -f "$ZIP" ] || [ "$(sha256sum "$ZIP" | cut -d' ' -f1)" != "$EXPECTED" ]; then
    curl -fsSL -o "$ZIP" "$URL"
  fi
  ACTUAL=$(sha256sum "$ZIP" | cut -d' ' -f1)
  if [ "$ACTUAL" != "$EXPECTED" ]; then
    echo "checksum mismatch for $ZIP: $ACTUAL"
    exit 1
  fi
  rm -rf "$DIR"
  mkdir -p "$DIR"
  # Newer Windows runner images ship no unzip; Windows' own tar.exe (bsdtar) reads zip.
  if command -v unzip >/dev/null; then
    (cd "$DIR" && unzip -q "$ZIP")
  else
    (cd "$DIR" && "$(cygpath -u "$SYSTEMROOT")/System32/tar.exe" -xf "$(cygpath -w "$ZIP")")
  fi
  echo "$DIR (key $(cat "$DIR/key.txt"), ANGLE $(cat "$DIR/commit.txt"))"
done
