#!/bin/bash
# Makes what build-tizen.sh needs besides clang, on Linux: a sysroot of Debian 10 for 32-bit ARM,
# whose glibc is older than the TV's, and libc++ built for the TV from LLVM's sources.
#
# Needs clang 20 with lld, cmake, ninja and dpkg-deb. TIZEN_CLANG is the bin folder of LLVM
# (default: /usr/lib/llvm-20/bin).
#
# Usage: tools/scripts/download-tizen-toolchain.sh <dir>
#   then TIZEN_SYSROOT=<dir>/sysroot TIZEN_LIBCXX=<dir>/libcxx
set -euo pipefail

DEST="${1:?usage: $0 <dir>}"
CLANG="${TIZEN_CLANG:-/usr/lib/llvm-20/bin}"
LLVM_VERSION=20.1.2
LLVM_SHA256=f0a4a240aabc9b056142d14d5478bb6d962aeac549cbd75b809f5499240a8b38
DEBIAN=https://archive.debian.org/debian/pool/main
PACKAGES="
6fc712c0dc9aa9fe772875a916e6586414afd3c61c8c34be7fcba9ca5048928c e/expat/libexpat1_2.2.6-2+deb10u4_armel.deb
de578e07b6f67a0e156fa113791c34d1dce89daa9608230ab1a620e465fece64 e/expat/libexpat1-dev_2.2.6-2+deb10u4_armel.deb
93c8e6b329345d005b2f7c44d90cdf6e8aafa2f811f13fa29f75c4c7f93c9728 f/fontconfig/libfontconfig1_2.13.1-2_armel.deb
5d4617e986a822c421c0f73d353563b5be956397ddb09c86a8c172616b317a49 f/fontconfig/libfontconfig1-dev_2.13.1-2_armel.deb
d9493dc00ef2b4b1a41bffadaaed3e145b9193ae22b2c353237b512741885e47 f/freetype/libfreetype6_2.9.1-3+deb10u3_armel.deb
c12d384a0e3420bf01902f2c0d3a63488746009e60748ad86e82ad8f3569afcd f/freetype/libfreetype6-dev_2.9.1-3+deb10u3_armel.deb
2b1ab1e491c8d33d8c3e75a6823a7d3f872918a2370ffd4dfa0ce405dfc45391 g/gcc-8/libgcc-8-dev_8.3.0-6_armel.deb
46a388438c79b4b54dd5978a039cd9798baa60c870316a41297d683361326273 g/gcc-8/libgcc1_8.3.0-6_armel.deb
50e436121b18ac9125bc56dc828f1ad1a18b34ac6f0bfb6120d19114e65c4089 g/glibc/libc6_2.28-10+deb10u1_armel.deb
bd265f5f0068f0fdf6f0649ba9041af845ba1f789d6249fa7718184e2f26726f g/glibc/libc6-dev_2.28-10+deb10u1_armel.deb
acd23024e8589e67515ca35def16992c4de025e7ef5fe194df21b8d1b66f7809 libp/libpng1.6/libpng-dev_1.6.36-6_armel.deb
1b97e065112550f5e57240fc65d418a8622b28bbb6fc2baf8320c188464a5626 libp/libpng1.6/libpng16-16_1.6.36-6_armel.deb
e985f8e72e85476b162592e4df6b85e71e9fa54a5e9cfec681b216639c98dbf5 l/linux/linux-libc-dev_4.19.249-2_armel.deb
df33b697911ed2cd679e8340ff561ebf43f64362be6c3f74e311f5a79458bcf9 u/util-linux/libuuid1_2.33.1-0.1_armel.deb
6720262634911a313ad345f2f6a567fe6ec000ee1a9f59bdfb7c149c44f8de2f u/util-linux/uuid-dev_2.33.1-0.1_armel.deb
93176d9262f97f9790d52bbf469954001d1ace4e1824dbb625dae6d031eb6427 z/zlib/zlib1g_1.2.11.dfsg-1+deb10u1_armel.deb
bde80d10a62860b328dc2fd6b87941592ad26bbd6f949143765fec30323f74bb z/zlib/zlib1g-dev_1.2.11.dfsg-1+deb10u1_armel.deb
"

mkdir -p "$DEST"
DEST="$(cd "$DEST" && pwd)"
SYSROOT="$DEST/sysroot"
WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT
cd "$WORK"

mkdir -p "$SYSROOT"
while read -r sha path; do
    [ -n "$sha" ] || continue
    curl -fsSL --retry 5 -o package.deb "$DEBIAN/$path"
    echo "$sha  package.deb" | sha256sum --check --quiet
    dpkg-deb -x package.deb "$SYSROOT"
done <<< "$PACKAGES"
# Links to the root of the system, which here is the sysroot.
find "$SYSROOT" -type l -lname '/*' -print0 | while IFS= read -r -d '' link; do
    ln -sf --relative "$SYSROOT$(readlink "$link")" "$link"
done

curl -fsSL --retry 5 -o llvm.tar.xz "https://github.com/llvm/llvm-project/releases/download/llvmorg-$LLVM_VERSION/llvm-project-$LLVM_VERSION.src.tar.xz"
echo "$LLVM_SHA256  llvm.tar.xz" | sha256sum --check --quiet
SOURCE=llvm-project-$LLVM_VERSION.src
tar -xJf llvm.tar.xz $SOURCE/{runtimes,libcxx,libcxxabi,libc,cmake,llvm/cmake,llvm/utils}

TARGET=armv7-unknown-linux-gnueabi
FLAGS="-march=armv7-a -mfloat-abi=softfp -mfpu=neon --gcc-toolchain=$SYSROOT/usr -ffile-prefix-map=$WORK=."
cmake -G Ninja -S $SOURCE/runtimes -B build -Wno-dev \
    -DCMAKE_BUILD_TYPE=Release -DCMAKE_INSTALL_PREFIX="$DEST/libcxx" -DCMAKE_TRY_COMPILE_TARGET_TYPE=STATIC_LIBRARY \
    -DCMAKE_SYSTEM_NAME=Linux -DCMAKE_SYSTEM_PROCESSOR=armv7 -DCMAKE_SYSROOT="$SYSROOT" -DCMAKE_POSITION_INDEPENDENT_CODE=ON \
    -DCMAKE_C_COMPILER="$CLANG/clang" -DCMAKE_CXX_COMPILER="$CLANG/clang++" -DCMAKE_AR="$CLANG/llvm-ar" -DCMAKE_RANLIB="$CLANG/llvm-ranlib" \
    -DCMAKE_{C,CXX,ASM}_COMPILER_TARGET=$TARGET -DCMAKE_{C,CXX,ASM}_FLAGS="$FLAGS" \
    -DLLVM_ENABLE_RUNTIMES="libcxx;libcxxabi" -DLLVM_INCLUDE_TESTS=OFF -DLIBCXX_INCLUDE_BENCHMARKS=OFF \
    -DLIBCXX_ENABLE_SHARED=OFF -DLIBCXXABI_ENABLE_SHARED=OFF -DLIBCXXABI_USE_LLVM_UNWINDER=OFF \
    -DLIBCXX_STATICALLY_LINK_ABI_IN_STATIC_LIBRARY=ON -DLIBCXX_HERMETIC_STATIC_LIBRARY=ON -DLIBCXXABI_HERMETIC_STATIC_LIBRARY=ON
ninja -C build install-cxx install-cxxabi

# What build-tizen.sh expects.
mv "$DEST"/libcxx/include/c++/v1/* "$DEST/libcxx/include/"
rm -r "$DEST/libcxx/include/c++"
mv "$DEST/libcxx/lib/libc++.a" "$DEST/libcxx/lib/libstdc++.a"
echo "made $SYSROOT and $DEST/libcxx"
