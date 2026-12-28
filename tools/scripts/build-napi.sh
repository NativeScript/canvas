#!/bin/bash
# Builds a Node-API native module for one target triple and copies it into its package's
# platforms/<platform>/<arch>/ as <name>.node.
#
# Usage: build-napi.sh TARGET [PROFILE] [CRATE]
#   TARGET   x86_64-pc-windows-msvc | aarch64-pc-windows-msvc | xbox
#            (xbox: x86_64-pc-windows-msvc built for UWP on Xbox, into platforms/xbox/x64/: Skia with
#            skia_enable_winuwp, the crates' `xbox` feature (system XAML interop IIDs), and its own
#            target dir, CARGO_TARGET_DIR_XBOX, default target/xbox; keep it short, as clang-cl
#            fails with "filename too long" under a deep path, e.g. C:\cx)
#   PROFILE  release-napi (default; panic=unwind so the host app survives a panic) or dev
#   CRATE    canvas-napi (default: @nativescript/canvas, canvasnative.node), canvas-svg-napi
#            (@nativescript/canvas-svg, canvassvg.node), audio-context-napi
#            (@nativescript/audio-context, audiocontext.node), canvas-media-napi
#            (@nativescript/canvas-media, canvasmedia.node), canvas-gamepad-napi
#            (@nativescript/canvas-gamepad, canvasgamepad.node), canvas-rapier3d-napi
#            (@nativescript/canvas-rapier3d, canvasrapier3d.node), canvas-rapier2d-napi
#            (@nativescript/canvas-rapier2d, canvasrapier2d.node), canvas-jolt-napi
#            (@nativescript/canvas-jolt, canvasjolt.node), canvas-draco-napi
#            (@nativescript/canvas-draco, canvasdraco.node) or canvas-gltf-napi
#            (@nativescript/canvas-gltf, canvasgltf.node)

set -e

TARGET="$1"
PROFILE=${2:-release-napi}
CRATE=${3:-canvas-napi}

if [ "$TARGET" = "" ]; then
    echo "missing argument TARGET"
    echo "Usage: $0 TARGET [PROFILE] [CRATE]"
    exit 1
fi

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
case "$CRATE" in
  canvas-napi)     PACKAGE="$ROOT/packages/canvas";     NAME=canvasnative ;;
  canvas-svg-napi) PACKAGE="$ROOT/packages/canvas-svg"; NAME=canvassvg ;;
  audio-context-napi) PACKAGE="$ROOT/packages/audio-context"; NAME=audiocontext ;;
  canvas-media-napi) PACKAGE="$ROOT/packages/canvas-media"; NAME=canvasmedia ;;
  canvas-gamepad-napi) PACKAGE="$ROOT/packages/canvas-gamepad"; NAME=canvasgamepad ;;
  canvas-rapier3d-napi) PACKAGE="$ROOT/packages/canvas-rapier3d"; NAME=canvasrapier3d ;;
  canvas-rapier2d-napi) PACKAGE="$ROOT/packages/canvas-rapier2d"; NAME=canvasrapier2d ;;
  canvas-jolt-napi) PACKAGE="$ROOT/packages/canvas-jolt"; NAME=canvasjolt ;;
  canvas-draco-napi) PACKAGE="$ROOT/packages/canvas-draco"; NAME=canvasdraco ;;
  canvas-gltf-napi) PACKAGE="$ROOT/packages/canvas-gltf"; NAME=canvasgltf ;;
  *)
    echo "unsupported crate: $CRATE"
    exit 1
    ;;
esac
LIB="${CRATE//-/_}.dll"

case "$TARGET" in
  x86_64-pc-windows-msvc)  PLATFORM=windows; ARCH=x64 ;;
  aarch64-pc-windows-msvc) PLATFORM=windows; ARCH=arm64 ;;
  xbox)                    PLATFORM=xbox; ARCH=x64; TARGET=x86_64-pc-windows-msvc ;;
  *)
    echo "unsupported target: $TARGET"
    exit 1
    ;;
esac

# Local toolchain for Skia (LLVM/libclang, ninja, a Skia source checkout), when there is one.
if [ -f "$ROOT/.tools/env.sh" ]; then
    source "$ROOT/.tools/env.sh"
fi

cd "$ROOT"

FEATURES=()
if [ "$PLATFORM" = "xbox" ]; then
    # Skia without its desktop-only imports (opengl32, user32, usp10, fontsub, dbghelp), which
    # Xbox lacks. Needs the rust-skia SK_WINUWP guard in C_GrGLInterfaces_MakeWin.
    export FORCE_SKIA_BUILD=1
    export SKIA_GN_ARGS="skia_enable_winuwp=true${SKIA_GN_ARGS:+ $SKIA_GN_ARGS}"
    export CARGO_TARGET_DIR="${CARGO_TARGET_DIR_XBOX:-$ROOT/target/xbox}"
    case "$CRATE" in
      canvas-napi|canvas-media-napi) FEATURES=(--features xbox) ;;
    esac
fi

# The NativeScript Windows runtime exports Node-API from nativescript.dll, which only the vendored
# napi-sys (crates/vendor/napi-sys, the `[canvas patch]` hunks) looks in. When `napi` needs a newer
# napi-sys than the vendored copy, Cargo drops the [patch.crates-io] entry with only a warning,
# and the module aborts on load in a NativeScript app. Fail the build instead.
NAPI_SYS=$(cargo tree -p "$CRATE" -i napi-sys --target "$TARGET" --depth 0)
case "$NAPI_SYS" in
  *vendor?napi-sys*) ;;
  *)
    echo "error: $CRATE resolves napi-sys from crates.io, not crates/vendor/napi-sys:"
    echo "  $NAPI_SYS"
    echo "Re-vendor napi-sys at that version and re-apply the [canvas patch] hunks in src/functions.rs."
    exit 1
    ;;
esac

# Cargo names the dev profile's output directory "debug".
OUT_PROFILE=$PROFILE
[ "$PROFILE" = "dev" ] && OUT_PROFILE=debug

# For the host triple, build without --target: that reuses the plain `cargo build` artifacts
# (Skia included) instead of a second copy under target/<triple>/.
TARGET_DIR="${CARGO_TARGET_DIR:-target}"
if [ "$(rustc -vV | sed -n 's/^host: //p')" = "$TARGET" ]; then
    cargo build -p "$CRATE" --profile "$PROFILE" "${FEATURES[@]}"
    OUT="$TARGET_DIR/$OUT_PROFILE"
else
    cargo build -p "$CRATE" --target "$TARGET" --profile "$PROFILE" "${FEATURES[@]}"
    OUT="$TARGET_DIR/$TARGET/$OUT_PROFILE"
fi

DEST="$PACKAGE/platforms/$PLATFORM/$ARCH"
mkdir -p "$DEST"
cp "$OUT/$LIB" "$DEST/$NAME.node"
echo "$DEST/$NAME.node"

# WebGL on Windows runs on ANGLE, loaded from next to the module (d3dcompiler_47 ships with
# Windows 10+ and Xbox). The prebuilt ANGLE is D3D11-only, with no desktop-only imports.
if [ "$CRATE" = "canvas-napi" ]; then
    ANGLE="$ROOT/.angle-prebuilt/angle-$ARCH/bin"
    [ -f "$ANGLE/libEGL.dll" ] || "$ROOT/tools/scripts/download-angle.sh" "$ARCH"
    cp "$ANGLE/libEGL.dll" "$ANGLE/libGLESv2.dll" "$DEST/"
    echo "$DEST/libEGL.dll, libGLESv2.dll"
fi

# WebGPU's D3D12 backend needs DXC for shader model 6 (ray queries, shader-f16); without
# it wgpu falls back to FXC. Apps drop it with NSCanvasSkipDxc (platforms/windows/plugin.targets).
if [ "$CRATE" = "canvas-napi" ] && [ "$PLATFORM" = "windows" ]; then
    DXC="$ROOT/.dxc-prebuilt/dxc-$ARCH/bin"
    [ -f "$DXC/dxcompiler.dll" ] || "$ROOT/tools/scripts/download-dxc.sh" "$ARCH"
    cp "$DXC/dxcompiler.dll" "$DEST/"
    echo "$DEST/dxcompiler.dll"
fi
