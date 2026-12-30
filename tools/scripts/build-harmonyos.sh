#!/bin/bash
# Builds the HarmonyOS Node-API modules into each package's platforms/harmonyos/lib/<arm64|x64>/.
#
# Needs the OpenHarmony native SDK (DevEco Studio's by default, else OHOS_SDK_NATIVE), ninja, and
# the rust-src component. Runs on macOS and Linux.
#
# ARCH=arm64 or ARCH=x64 builds only that one.
#
# Usage: tools/scripts/build-harmonyos.sh [--debug] [crate...]   (crates as in build-linux.sh; default: all)
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$ROOT"

case "${ARCH:-}" in
    "") for ARCH in arm64 x64; do ARCH=$ARCH "tools/scripts/$(basename "$0")" "$@"; done; exit ;;
    arm64) CPU=aarch64 ;;
    x64) CPU=x86_64 ;;
    *) echo "unknown architecture: $ARCH" >&2; exit 1 ;;
esac

PROFILE=release-napi
if [ "${1:-}" = "--debug" ]; then
    PROFILE=dev
    shift
fi
CRATES=("$@")
[ ${#CRATES[@]} -eq 0 ] && CRATES=(canvas-napi canvas-svg-napi canvas-media-napi canvas-gamepad-napi audio-context-napi canvas-rapier3d-napi canvas-rapier2d-napi canvas-jolt-napi canvas-draco-napi canvas-gltf-napi)

export ohos_sdk_native="${OHOS_SDK_NATIVE:-/Applications/DevEco-Studio.app/Contents/sdk/default/openharmony/native}"
TARGET=$CPU-unknown-linux-ohos
LLVM="$ohos_sdk_native/llvm"
[ -x "$LLVM/bin/$TARGET-clang" ] || { echo "no OpenHarmony native SDK in $ohos_sdk_native: set OHOS_SDK_NATIVE" >&2; exit 1; }
[ -d "$(rustc --print sysroot)/lib/rustlib/src/rust/library" ] || { echo "rust-src not found: rustup component add rust-src" >&2; exit 1; }
command -v ninja >/dev/null || [ -n "${SKIA_NINJA_COMMAND:-}" ] || { echo "ninja not found: put it on PATH or set SKIA_NINJA_COMMAND" >&2; exit 1; }

OUT="$ROOT/target/harmonyos"
mkdir -p "$OUT"
export RUSTC_BOOTSTRAP=1 CARGO_TARGET_DIR="$OUT/build"

# Rust gives every thread local of this target its own pthread key, and a process only has 128:
# emulated TLS takes one per module, but needs its own standard library.
rustc -Z unstable-options --print target-spec-json --target $TARGET |
    sed 's/^{$/{ "has-thread-local": true,/' > "$OUT/$TARGET.json"
# The name has to end in clang: rustc picks the kind of linker by it.
BUILTINS=$(ls "$LLVM"/lib/clang/*/lib/$CPU-linux-ohos/libclang_rt.builtins.a | tail -1)
printf '#!/bin/sh\nexec "%s" "$@" "%s"\n' "$LLVM/bin/$TARGET-clang" "$BUILTINS" > "$OUT/$CPU-ohos-clang"
chmod +x "$OUT/$CPU-ohos-clang"

ENV=${TARGET//-/_}
CARGO_ENV=CARGO_TARGET_$(echo "$ENV" | tr '[:lower:]' '[:upper:]')
export "CC_$ENV=$LLVM/bin/$TARGET-clang" "CXX_$ENV=$LLVM/bin/$TARGET-clang++" "AR_$ENV=$LLVM/bin/llvm-ar" "CXXSTDLIB_$ENV=c++_static"
export "${CARGO_ENV}_LINKER=$OUT/$CPU-ohos-clang"
# Keeps the paths of the machine that built them out of the modules.
export "${CARGO_ENV}_RUSTFLAGS=--remap-path-prefix=$(rustc --print sysroot)=rust --remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=cargo --remap-path-prefix=$ROOT=canvas"
export CLANGCC="$LLVM/bin/$TARGET-clang" CLANGCXX="$LLVM/bin/$TARGET-clang++" LIBCLANG_PATH="$LLVM/lib"
export "BINDGEN_EXTRA_CLANG_ARGS_$ENV=--sysroot=$ohos_sdk_native/sysroot -nostdinc++ -isystem $LLVM/include/libcxx-ohos/include/c++/v1"

OUT_PROFILE=$PROFILE
[ "$PROFILE" = dev ] && OUT_PROFILE=debug

for CRATE in "${CRATES[@]}"; do
    case "$CRATE" in
        canvas-napi) PACKAGE=packages/canvas; NAME=canvasnative ;;
        canvas-svg-napi) PACKAGE=packages/canvas-svg; NAME=canvassvg ;;
        canvas-media-napi) PACKAGE=packages/canvas-media; NAME=canvasmedia ;;
        canvas-gamepad-napi) PACKAGE=packages/canvas-gamepad; NAME=canvasgamepad ;;
        audio-context-napi) PACKAGE=packages/audio-context; NAME=audiocontext ;;
        canvas-rapier3d-napi) PACKAGE=packages/canvas-rapier3d; NAME=canvasrapier3d ;;
        canvas-rapier2d-napi) PACKAGE=packages/canvas-rapier2d; NAME=canvasrapier2d ;;
        canvas-jolt-napi) PACKAGE=packages/canvas-jolt; NAME=canvasjolt ;;
        canvas-draco-napi) PACKAGE=packages/canvas-draco; NAME=canvasdraco ;;
        canvas-gltf-napi) PACKAGE=packages/canvas-gltf; NAME=canvasgltf ;;
        *) echo "unsupported crate: $CRATE" >&2; exit 1 ;;
    esac
    # shellcheck disable=SC2086
    cargo ${CANVAS_CARGO_FLAGS:-} build -p "$CRATE" --profile "$PROFILE" -Z json-target-spec -Z build-std=std,panic_unwind,panic_abort --target "$OUT/$TARGET.json"
    DEST="$PACKAGE/platforms/harmonyos/lib/$ARCH"
    mkdir -p "$DEST"
    install -m 755 "$CARGO_TARGET_DIR/$TARGET/$OUT_PROFILE/lib${CRATE//-/_}.so" "$DEST/$NAME.node"
    [ "$PROFILE" = dev ] || "$LLVM/bin/llvm-strip" --strip-debug "$DEST/$NAME.node"
    echo "built $DEST/$NAME.node ($PROFILE)"
done
