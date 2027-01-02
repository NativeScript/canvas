#!/bin/bash
# Builds the Node-API modules for Samsung TVs into each package's platforms/tizen/lib/:
# canvasnative.node (@nativescript/canvas), canvassvg.node (@nativescript/canvas-svg) and
# canvasmedia.node (@nativescript/canvas-media).
#
# TVs run 32-bit ARM code with floats passed in integer registers, which no released toolchain
# builds Skia for. On Linux, with ninja on PATH (or SKIA_NINJA_COMMAND set), it needs:
#   TIZEN_CLANG    the bin folder of LLVM 20 or later
#   TIZEN_SYSROOT  glibc 2.30 or older for armel with the development files of fontconfig, such as
#                  Debian 10's packages
#   TIZEN_LIBCXX   libc++ for the TV: its headers in include/, and lib/libstdc++.a, the name Skia's
#                  build links, with libc++ and libc++abi
# tools/scripts/download-tizen-toolchain.sh makes the last two.
# LIBCLANG_PATH can name another libclang for bindgen, which may not know the newest one.
#
# Usage: tools/scripts/build-tizen.sh [--debug] [crate...]   (crates: canvas-napi canvas-svg-napi canvas-media-napi, default: all)
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$ROOT"

PROFILE=release-napi
if [ "${1:-}" = "--debug" ]; then
    PROFILE=dev
    shift
fi
CRATES=("$@")
[ ${#CRATES[@]} -eq 0 ] && CRATES=(canvas-napi canvas-svg-napi canvas-media-napi)

[ -x "${TIZEN_CLANG:-}/clang++" ] || { echo "set TIZEN_CLANG to the bin folder of LLVM" >&2; exit 1; }
[ -d "${TIZEN_SYSROOT:-}/usr/include/fontconfig" ] || { echo "set TIZEN_SYSROOT to an armel sysroot with fontconfig" >&2; exit 1; }
[ -f "${TIZEN_LIBCXX:-}/lib/libstdc++.a" ] || { echo "set TIZEN_LIBCXX to a libc++ for the TV" >&2; exit 1; }
command -v ninja >/dev/null || [ -n "${SKIA_NINJA_COMMAND:-}" ] || { echo "ninja not found: put it on PATH or set SKIA_NINJA_COMMAND" >&2; exit 1; }

TARGET=armv7-unknown-linux-gnueabi
OUT="$ROOT/target/tizen"
mkdir -p "$OUT/bin"
CPU="--target=$TARGET --sysroot=$TIZEN_SYSROOT -march=armv7-a -mfloat-abi=softfp -mfpu=neon"
LIBCXX="-nostdinc++ -nostdlib++ -isystem $TIZEN_LIBCXX/include"
for cc in clang clang++; do
    FLAGS="$CPU --gcc-toolchain=$TIZEN_SYSROOT/usr -Wno-unused-command-line-argument"
    [ $cc = clang++ ] && FLAGS="$FLAGS $LIBCXX"
    printf '#!/bin/sh\nlink=-fuse-ld=lld\nfor a; do case $a in -c | -E | -S) link= ;; esac; done\nexec "%s" "$@" %s $link\n' "$TIZEN_CLANG/$cc" "$FLAGS" > "$OUT/bin/$cc"
    chmod +x "$OUT/bin/$cc"
done

ENV=${TARGET//-/_}
CARGO_ENV=CARGO_TARGET_$(echo "$ENV" | tr '[:lower:]' '[:upper:]')
export CARGO_TARGET_DIR="$OUT/build" SDKTARGETSYSROOT="$TIZEN_SYSROOT"
# There is no released Skia for this target, but CI keeps the one it built.
[ -n "${FORCE_SKIA_BINARIES_DOWNLOAD:-}" ] || export FORCE_SKIA_BUILD=1
export CLANGCC="$OUT/bin/clang" CLANGCXX="$OUT/bin/clang++"
export "CC_$ENV=$CLANGCC" "CXX_$ENV=$CLANGCXX" "AR_$ENV=$TIZEN_CLANG/llvm-ar" "${CARGO_ENV}_LINKER=$CLANGCC"
export PKG_CONFIG_ALLOW_CROSS=1 PKG_CONFIG_SYSROOT_DIR="$TIZEN_SYSROOT" PKG_CONFIG_LIBDIR="$TIZEN_SYSROOT/usr/lib/arm-linux-gnueabi/pkgconfig"
export LIBCLANG_PATH="${LIBCLANG_PATH:-$TIZEN_CLANG/../lib}"
BINDGEN="BINDGEN_EXTRA_CLANG_ARGS_$ENV"
export "$BINDGEN=${!BINDGEN:-$CPU $LIBCXX}"
# Rust doesn't use the processor's floating point unit for this target by default. The rest keeps the
# paths of the machine that built them out of the modules.
export "${CARGO_ENV}_RUSTFLAGS=-C target-feature=-soft-float,+neon -L $TIZEN_LIBCXX/lib --remap-path-prefix=$(rustc --print sysroot)=rust --remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=cargo --remap-path-prefix=$ROOT=canvas"

OUT_PROFILE=$PROFILE
[ "$PROFILE" = dev ] && OUT_PROFILE=debug

for CRATE in "${CRATES[@]}"; do
    case "$CRATE" in
        canvas-napi) PACKAGE=packages/canvas; NAME=canvasnative ;;
        canvas-media-napi) PACKAGE=packages/canvas-media; NAME=canvasmedia ;;
        canvas-svg-napi) PACKAGE=packages/canvas-svg; NAME=canvassvg ;;
        *) echo "unsupported crate: $CRATE" >&2; exit 1 ;;
    esac
    cargo build -p "$CRATE" --profile "$PROFILE" --target $TARGET --no-default-features --features napi8,tizen
    DEST="$PACKAGE/platforms/tizen/lib"
    mkdir -p "$DEST"
    install -m 755 "$CARGO_TARGET_DIR/$TARGET/$OUT_PROFILE/lib${CRATE//-/_}.so" "$DEST/$NAME.node"
    [ "$PROFILE" = dev ] || "$TIZEN_CLANG/llvm-strip" "$DEST/$NAME.node"
    echo "built $DEST/$NAME.node ($PROFILE)"
done
