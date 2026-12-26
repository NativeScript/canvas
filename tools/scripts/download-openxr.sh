#!/bin/bash
# Fetches Khronos' OpenXR loader for Windows into packages/canvas-webxr/platforms/windows/x64/.
# Android gets it from Maven, Linux from the system. There is no arm64 build of this package.
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
# Keep in step with packages/canvas-webxr/platforms/android/include.gradle.
VERSION=1.1.65
SHA256=05638c526f07ba3a5f1084bbc3308d654d5167f844ffa1e35515325cb72e0c34
DEST="$ROOT/packages/canvas-webxr/platforms/windows/x64"

sha256() {
  if command -v sha256sum >/dev/null; then sha256sum "$1"; else shasum -a 256 "$1"; fi | cut -d' ' -f1
}

if [ -f "$DEST/openxr_loader.dll" ] && [ "$(cat "$DEST/version.txt" 2>/dev/null)" = "$VERSION" ]; then
  echo "$DEST (OpenXR loader $VERSION)"
  exit 0
fi

WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT
curl -fsSL --retry 3 -o "$WORK/loader.zip" "https://github.com/KhronosGroup/OpenXR-SDK-Source/releases/download/release-$VERSION/OpenXR.Loader.$VERSION.nupkg"
ACTUAL=$(sha256 "$WORK/loader.zip")
if [ "$ACTUAL" != "$SHA256" ]; then
  echo "error: checksum mismatch for the OpenXR loader: $ACTUAL" >&2
  exit 1
fi
DLL=native/x64/release/bin/openxr_loader.dll
if command -v unzip >/dev/null; then
  (cd "$WORK" && unzip -q loader.zip "$DLL")
else
  (cd "$WORK" && "$(cygpath -u "$SYSTEMROOT")/System32/tar.exe" -xf loader.zip "$DLL")
fi
mkdir -p "$DEST"
cp "$WORK/$DLL" "$DEST/"
echo "$VERSION" > "$DEST/version.txt"
echo "$DEST (OpenXR loader $VERSION)"
