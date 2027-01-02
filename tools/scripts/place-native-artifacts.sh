#!/bin/bash
# Puts the native binaries .github/workflows/build-native.yml built under packages/*/platforms,
# replacing any committed or locally built copy, so npm ships what CI built from the same commit.
#
# Usage: tools/scripts/place-native-artifacts.sh <dir>
#   <dir>: an actions/download-artifact download of every build-native artifact
#          (one subdirectory per artifact name).
#
# Fails if any artifact is missing, so a partial build can't publish stale binaries.
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
ARTIFACTS="$(cd "${1:?usage: $0 <artifacts dir>}" && pwd)"
cd "$ROOT/packages"

need() {
    [ -e "$ARTIFACTS/$1" ] || { echo "error: artifact $1 missing" >&2; exit 1; }
}

for pair in canvas-android/canvas-release.aar:canvas \
            canvas-svg-android/canvassvg-release.aar:canvas-svg \
            audio-context-android/audiocontext-release.aar:audio-context \
            canvas-rapier3d-android/canvasrapier3d-release.aar:canvas-rapier3d \
            canvas-rapier2d-android/canvasrapier2d-release.aar:canvas-rapier2d \
            canvas-jolt-android/canvasjolt-release.aar:canvas-jolt \
            canvas-draco-android/canvasdraco-release.aar:canvas-draco \
            canvas-gltf-android/canvasgltf-release.aar:canvas-gltf; do
    src=${pair%%:*}
    need "$src"
    dest="${pair##*:}/platforms/android"
    mkdir -p "$dest"
    cp "$ARTIFACTS/$src" "$dest/"
done

# xcframeworks come tarred (upload-artifact drops file modes). Remove any local one first
# so a slice CI no longer builds can't linger.
for triple in canvas-ios:canvas:CanvasNative \
              canvas-svg-ios:canvas-svg:CanvasSVG \
              audio-context-ios:audio-context:AudioContextNative \
              canvas-rapier3d-ios:canvas-rapier3d:CanvasRapier3D \
              canvas-rapier2d-ios:canvas-rapier2d:CanvasRapier2D \
              canvas-jolt-ios:canvas-jolt:CanvasJolt \
              canvas-draco-ios:canvas-draco:CanvasDraco \
              canvas-gltf-ios:canvas-gltf:CanvasGltf; do
    IFS=: read -r artifact pkg framework <<< "$triple"
    need "$artifact/$artifact.tar.gz"
    dest="$pkg/platforms/ios/${framework}Binary"
    rm -rf "$dest/$framework.xcframework"
    tar -xzf "$ARTIFACTS/$artifact/$artifact.tar.gz" -C "$dest"
done

MODULES="canvas/canvasnative canvas-svg/canvassvg audio-context/audiocontext canvas-media/canvasmedia canvas-gamepad/canvasgamepad canvas-rapier3d/canvasrapier3d canvas-rapier2d/canvasrapier2d canvas-jolt/canvasjolt canvas-draco/canvasdraco canvas-gltf/canvasgltf"
for arch in x64 arm64; do
    for module in $MODULES; do
        pkg=${module%%/*}
        name=${module##*/}.node
        # <pkg>-windows-<arch>: the module (+ ANGLE DLLs for canvas)
        need "$pkg-windows-$arch/$name"
        rm -rf "$pkg/platforms/windows/$arch"
        mkdir -p "$pkg/platforms/windows/$arch"
        cp "$ARTIFACTS/$pkg-windows-$arch"/* "$pkg/platforms/windows/$arch/"
        # linux-<arch> and harmonyos-<arch> are rooted at packages/
        for os in linux harmonyos; do
            dir="$pkg/platforms/$os/lib/$arch"
            need "$os-$arch/$dir/$name"
            rm -rf "$dir"
            mkdir -p "$dir"
            install -m 755 "$ARTIFACTS/$os-$arch/$dir/$name" "$dir/$name"
        done
    done
done

# tizen is rooted at packages/
for module in canvas/canvasnative canvas-svg/canvassvg canvas-media/canvasmedia; do
    dir="${module%%/*}/platforms/tizen/lib"
    name=${module##*/}.node
    need "tizen/$dir/$name"
    rm -rf "$dir"
    mkdir -p "$dir"
    install -m 755 "$ARTIFACTS/tizen/$dir/$name" "$dir/$name"
done

# <pkg>-xbox-x64: the module (+ ANGLE DLLs for canvas); platforms/xbox keeps its notices.
for module in $MODULES; do
    pkg=${module%%/*}
    need "$pkg-xbox-x64/${module##*/}.node"
    rm -rf "$pkg/platforms/xbox/x64"
    mkdir -p "$pkg/platforms/xbox/x64"
    cp "$ARTIFACTS/$pkg-xbox-x64"/* "$pkg/platforms/xbox/x64/"
done

"$ROOT/tools/scripts/download-openxr.sh"

echo "placed:"
git -C "$ROOT" status --short --untracked-files=all -- packages | sed 's/^/  /'
