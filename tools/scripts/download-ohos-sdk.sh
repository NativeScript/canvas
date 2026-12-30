#!/bin/bash
# Fetches the native part of the public OpenHarmony SDK for build-harmonyos.sh on Linux (x64).
#
# Usage: tools/scripts/download-ohos-sdk.sh <dir>     then OHOS_SDK_NATIVE=<dir>/native
set -euo pipefail

DEST="${1:?usage: $0 <dir>}"
VERSION=5.0.1 # API 13
SHA256=575a245258270b7847bc9ea7045757e6430c61143e0958bfe2da89c7c8de9bf1
# https://repo.huaweicloud.com/openharmony/os/$VERSION-Release has the same archive, in one piece.
URL="https://github.com/openharmony-rs/ohos-sdk/releases/download/v$VERSION/ohos-sdk-windows_linux-public.tar.gz"

mkdir -p "$DEST"
cd "$DEST"
curl -fsSL "$URL.aa" "$URL.ab" > sdk.tar.gz
echo "$SHA256  sdk.tar.gz" | sha256sum --check
tar -xzf sdk.tar.gz --wildcards 'linux/native-*.zip'
rm sdk.tar.gz
unzip -q linux/native-*.zip
rm -r linux
cat native/oh-uni-package.json
