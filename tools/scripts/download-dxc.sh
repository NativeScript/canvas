#!/bin/bash
# Fetches the dxcompiler.dll build that WebGPU's D3D12 backend compiles shaders with on Windows,
# into .dxc-prebuilt/dxc-<arch>/. build-napi.sh ships it next to canvasnative.node.
#
# Usage: download-dxc.sh [x64|arm64]   (default: both)
#        download-dxc.sh --key         prints the build key
#
# tools/scripts/build-dxc.ps1 makes the build; its key is a hash of that script. Each key is
# published once, from master, as the dxc-<key> release (.github/workflows/dxc.yml). A copy
# whose key.txt matches is kept, so a local build-dxc.ps1 -Out .dxc-prebuilt\dxc-<arch>
# is used as is. Exits 2 when the key has no release yet.
#
# DXC is under the LLVM and MIT licenses; see packages/canvas/platforms/windows/THIRD_PARTY_NOTICES.txt.

set -e

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
# Same hash as build-dxc.ps1 computes of itself.
KEY=$(tr -d '\r' < "$ROOT/tools/scripts/build-dxc.ps1" | sha256sum | cut -c1-16)
if [ "$1" = "--key" ]; then
  echo "$KEY"
  exit 0
fi

REPO="${DXC_REPO:-NativeScript/canvas}"
DEST="$ROOT/.dxc-prebuilt"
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
  DIR="$DEST/dxc-$ARCH"
  if [ -f "$DIR/key.txt" ] && [ "$(tr -d '\r' < "$DIR/key.txt")" = "$KEY" ] && [ -f "$DIR/bin/dxcompiler.dll" ]; then
    echo "$DIR (key $KEY)"
    continue
  fi
  URL="https://github.com/$REPO/releases/download/dxc-$KEY/dxc-$ARCH.zip"
  ZIP="$DEST/dxc-$ARCH-$KEY.zip"
  if ! curl -fsSL -o "$ZIP.sha256" "$URL.sha256"; then
    rm -f "$ZIP.sha256"
    echo "no DXC release for key $KEY ($URL)."
    echo "Build it: powershell -File tools/scripts/build-dxc.ps1 -Arch $ARCH -Out .dxc-prebuilt/dxc-$ARCH"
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
  echo "$DIR (key $(cat "$DIR/key.txt"), DXC $(cat "$DIR/commit.txt"))"
done
