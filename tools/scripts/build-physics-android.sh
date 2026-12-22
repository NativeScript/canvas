#!/bin/bash
# Builds a physics plugin's C ABI crate as a static library for one Android target; the plugin's
# CMake links it into its V8 binding (lib<name>nativev8.so).
#
#   tools/scripts/build-physics-android.sh <crate> <rust target>
#
# Same NDK and API pin as build-android.sh, but `unwind`: an engine panic becomes a JS exception.

set -e

CRATE="$1"
TARGET="$2"
if [ -z "$CRATE" ] || [ -z "$TARGET" ]; then
  echo "Usage: $0 CRATE TARGET" >&2
  exit 1
fi

NDK_TARGET=$TARGET
case "$TARGET" in
  arm-linux-androideabi|armv7-linux-androideabi) NDK_TARGET="armv7a-linux-androideabi" ;;
esac

API_VERSION="23"
NDK_VERSION="28.2.13676358"
ANDROID_HOME="${ANDROID_HOME:-${ANDROID_SDK_ROOT:-$HOME/Library/Android/sdk}}"
NDK="${NDK:-$ANDROID_HOME/ndk/$NDK_VERSION}"
if [ -z "$NDK_HOST" ]; then
  case "$(uname -s)" in
    Linux) NDK_HOST="linux-x86_64" ;;
    *) NDK_HOST="darwin-x86_64" ;;
  esac
fi
TOOLS="$NDK/toolchains/llvm/prebuilt/$NDK_HOST"
CLANG="$TOOLS/bin/${NDK_TARGET}${API_VERSION}-clang"

RUSTFLAGS="-Zlocation-detail=none -C link-arg=-Wl,-z,max-page-size=16384"
if [ "$TARGET" = "aarch64-linux-android" ]; then
  RUSTFLAGS="$RUSTFLAGS -C target-feature=-outline-atomics"
fi

TRIPLE_ENV=$(echo "$TARGET" | tr '-' '_')
LINKER_ENV="CARGO_TARGET_$(echo "$TRIPLE_ENV" | tr '[:lower:]' '[:upper:]')_LINKER"
export ANDROID_NDK="$NDK" ANDROID_NDK_ROOT="$NDK" ANDROID_NDK_HOME="$NDK"

RUSTFLAGS="$RUSTFLAGS" \
env "CC_${TRIPLE_ENV}=$CLANG" "CXX_${TRIPLE_ENV}=${CLANG}++" "AR_${TRIPLE_ENV}=$TOOLS/bin/llvm-ar" \
  "CXXSTDLIB_${TRIPLE_ENV}=c++_static" "${LINKER_ENV}=$CLANG" \
  cargo +"${CANVAS_RUST_TOOLCHAIN:-nightly}" build -Z build-std=std,panic_unwind --profile release-physics --target "$TARGET" -p "$CRATE"
