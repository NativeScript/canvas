#!/bin/sh
# Builds a physics plugin's C ABI crate as a dynamic framework per Apple platform and joins them into
# an xcframework in packages/<package>/platforms/ios/<Framework>Binary.
#
#   tools/scripts/build-physics-apple.sh <crate> <framework> <package> [ios|sim|catalyst|tvos|visionos ...]
#
# No platforms builds them all. Dynamic, not static: each Rust library carries its own std, and two
# static ones in an app (rapier and jolt) would collide. A crate without a cdylib (canvas-jolt-c, C++
# under a Rust build driver) is linked from its staticlib, exporting only the canvas_* C ABI.

set -e

CRATE="$1"
FRAMEWORK="$2"
PACKAGE="$3"
shift 3
PLATFORMS="${*:-ios sim catalyst tvos visionos}"
LIB=$(grep -A3 '^\[lib\]' "crates/$CRATE/Cargo.toml" | sed -n 's/^name = "\(.*\)"/\1/p')
TOOLCHAIN="${CANVAS_RUST_TOOLCHAIN:-nightly}"
PROFILE=release-physics
DIST="target/physics-apple/$FRAMEWORK"
HEADERS="packages/$PACKAGE/platforms/ios/src/cpp"
CDYLIB=$(grep -q '"cdylib"' "crates/$CRATE/Cargo.toml" && echo 1 || echo 0)

sdk_of() {
  case "$1" in
    *macabi) echo macosx ;;
    *visionos-sim) echo xrsimulator ;;
    *visionos) echo xros ;;
    *tvos-sim) echo appletvsimulator ;;
    *tvos) echo appletvos ;;
    *ios-sim | x86_64-apple-ios) echo iphonesimulator ;;
    *) echo iphoneos ;;
  esac
}

clang_target_of() {
  arch=$(echo "$1" | cut -d- -f1 | sed 's/aarch64/arm64/')
  case "$1" in
    *ios-macabi) echo "$arch-apple-ios14.2-macabi" ;;
    *ios-sim | x86_64-apple-ios) echo "$arch-apple-ios12.0-simulator" ;;
    *ios) echo "$arch-apple-ios12.0" ;;
    *tvos-sim) echo "$arch-apple-tvos12.0-simulator" ;;
    *tvos) echo "$arch-apple-tvos12.0" ;;
    *visionos-sim) echo "$arch-apple-xros1.0-simulator" ;;
    *visionos) echo "$arch-apple-xros1.0" ;;
  esac
}

build_target() {
  target="$1"
  sdk=$(sdk_of "$target")
  sdkroot="$(xcrun --sdk "$sdk" --show-sdk-path)"
  ios_min=12.0
  case "$target" in *macabi) ios_min=14.2 ;; esac
  # tvOS and visionOS are tier 3 (no prebuilt std); iOS rebuilds std too, as the canvas builds do.
  SDKROOT="$sdkroot" IPHONEOS_DEPLOYMENT_TARGET=$ios_min TVOS_DEPLOYMENT_TARGET=12.0 XROS_DEPLOYMENT_TARGET=1.0 \
    RUSTFLAGS="-Zlocation-detail=none -C link-arg=-Wl,-install_name,@rpath/$FRAMEWORK.framework/$FRAMEWORK" \
    cargo +"$TOOLCHAIN" build -Z build-std='std,panic_unwind' --target "$target" --profile $PROFILE -p "$CRATE"
  if [ "$CDYLIB" = 0 ]; then
    dir="target/$target/$PROFILE"
    echo '_canvas_*' > "$dir/$LIB.exports"
    xcrun clang++ -dynamiclib -target "$(clang_target_of "$target")" -isysroot "$sdkroot" \
      -Wl,-force_load,"$dir/lib$LIB.a" -Wl,-dead_strip -Wl,-exported_symbols_list,"$dir/$LIB.exports" \
      -install_name "@rpath/$FRAMEWORK.framework/$FRAMEWORK" -o "$dir/lib$LIB.dylib"
  fi
}

# framework <slice name> <min OS key> <targets...>
framework() {
  slice="$1"
  shift
  out="$DIST/$slice/$FRAMEWORK.framework"
  rm -rf "$DIST/$slice"
  mkdir -p "$out/Headers"
  libs=""
  for target in "$@"; do
    build_target "$target"
    libs="$libs target/$target/$PROFILE/lib$LIB.dylib"
  done
  # shellcheck disable=SC2086
  lipo -create $libs -output "$out/$FRAMEWORK"
  cp "$HEADERS"/*.h "$out/Headers/" 2>/dev/null || true
  cat > "$out/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleExecutable</key><string>$FRAMEWORK</string>
  <key>CFBundleIdentifier</key><string>org.nativescript.$FRAMEWORK</string>
  <key>CFBundleName</key><string>$FRAMEWORK</string>
  <key>CFBundlePackageType</key><string>FMWK</string>
  <key>CFBundleShortVersionString</key><string>1.0</string>
  <key>CFBundleVersion</key><string>1</string>
  <key>MinimumOSVersion</key><string>12.0</string>
</dict>
</plist>
PLIST
  if [ "$slice" = catalyst ]; then
    # macOS bundles are versioned: Versions/A plus the Current links.
    tmp="$DIST/$slice/tmp"
    mv "$out" "$tmp"
    mkdir -p "$out/Versions/A/Resources"
    mv "$tmp/$FRAMEWORK" "$tmp/Headers" "$out/Versions/A/"
    mv "$tmp/Info.plist" "$out/Versions/A/Resources/"
    rm -rf "$tmp"
    ln -s A "$out/Versions/Current"
    ln -s Versions/Current/$FRAMEWORK "$out/$FRAMEWORK"
    ln -s Versions/Current/Headers "$out/Headers"
    ln -s Versions/Current/Resources "$out/Resources"
  fi
}

for platform in $PLATFORMS; do
  case "$platform" in
    ios) framework ios aarch64-apple-ios ;;
    sim) framework sim aarch64-apple-ios-sim x86_64-apple-ios ;;
    catalyst) framework catalyst aarch64-apple-ios-macabi x86_64-apple-ios-macabi ;;
    tvos) framework tvos aarch64-apple-tvos; framework tvos-sim aarch64-apple-tvos-sim ;;
    visionos) framework visionos aarch64-apple-visionos; framework visionos-sim aarch64-apple-visionos-sim ;;
    *) echo "unknown platform $platform" >&2; exit 1 ;;
  esac
done

set --
for slice in ios sim catalyst tvos tvos-sim visionos visionos-sim; do
  [ -d "$DIST/$slice/$FRAMEWORK.framework" ] && set -- "$@" -framework "$DIST/$slice/$FRAMEWORK.framework"
done
DEST="packages/$PACKAGE/platforms/ios/${FRAMEWORK}Binary"
mkdir -p "$DEST"
rm -rf "$DEST/$FRAMEWORK.xcframework"
xcodebuild -create-xcframework "$@" -output "$DEST/$FRAMEWORK.xcframework"
echo "Wrote $DEST/$FRAMEWORK.xcframework"
