ARCHS_IOS = x86_64-apple-ios aarch64-apple-ios aarch64-apple-ios-sim
ARCHS_VISIONOS = aarch64-apple-visionos aarch64-apple-visionos-sim
ARCHS_TVOS = aarch64-apple-tvos aarch64-apple-tvos-sim
ARCHS_CATALYST = aarch64-apple-ios-macabi x86_64-apple-ios-macabi
ARCHS_ANDROID = i686-linux-android x86_64-linux-android aarch64-linux-android armv7-linux-androideabi
# Node-API hosts (crates/canvas-napi).
ARCHS_WINDOWS = x86_64-pc-windows-msvc aarch64-pc-windows-msvc
# The nightly the Apple and Android builds use (-Z build-std). CI pins a dated one.
CANVAS_RUST_TOOLCHAIN ?= nightly

XCFRAMEWORK = CanvasNative.xcframework
RUST_LIB = canvasnative

all: GENERATE_HEADERS GENERATE_V8_HEADERS ios android

ios: $(XCFRAMEWORK)

visionos: $(ARCHS_VISIONOS)

tvos: $(ARCHS_TVOS)

catalyst: $(ARCHS_CATALYST)

android: GENERATE_ANDROID

windows: $(ARCHS_WINDOWS)

windows-svg: $(addsuffix _svg_napi,$(ARCHS_WINDOWS))

windows-audio: $(addsuffix _audio_napi,$(ARCHS_WINDOWS))

windows-media: $(addsuffix _media_napi,$(ARCHS_WINDOWS))

windows-gamepad: $(addsuffix _gamepad_napi,$(ARCHS_WINDOWS))

windows-rapier3d: $(addsuffix _rapier3d_napi,$(ARCHS_WINDOWS))

windows-rapier2d: $(addsuffix _rapier2d_napi,$(ARCHS_WINDOWS))

windows-jolt: $(addsuffix _jolt_napi,$(ARCHS_WINDOWS))

windows-draco: $(addsuffix _draco_napi,$(ARCHS_WINDOWS))

windows-gltf: $(addsuffix _gltf_napi,$(ARCHS_WINDOWS))

# Xbox (UWP, x64): every Node-API module into packages/*/platforms/xbox/x64/.
xbox:
	./tools/scripts/build-napi.sh xbox release-napi canvas-napi
	./tools/scripts/build-napi.sh xbox release-napi canvas-svg-napi
	./tools/scripts/build-napi.sh xbox release-napi audio-context-napi
	./tools/scripts/build-napi.sh xbox release-napi canvas-media-napi
	./tools/scripts/build-napi.sh xbox release-napi canvas-gamepad-napi
	./tools/scripts/build-napi.sh xbox release-napi canvas-rapier3d-napi
	./tools/scripts/build-napi.sh xbox release-napi canvas-rapier2d-napi
	./tools/scripts/build-napi.sh xbox release-napi canvas-jolt-napi
	./tools/scripts/build-napi.sh xbox release-napi canvas-draco-napi
	./tools/scripts/build-napi.sh xbox release-napi canvas-gltf-napi

ios-svg: GENERATE_IOS_SVG

visionos-svg: GENERATE_VISIONOS_SVG

tvos-svg: GENERATE_TVOS_SVG

catalyst-svg: GENERATE_CATALYST_SVG

svg: GENERATE_IOS_SVG GENERATE_VISIONOS_SVG GENERATE_TVOS_SVG GENERATE_CATALYST_SVG

android-svg: GENERATE_ANDROID_SVG

# Physics plugins, canvas-draco and canvas-gltf: every Apple slice into an xcframework; the Android static libraries the AAR's
# CMake links (then gradle :canvasrapier3d / :canvasrapier2d / :canvasjolt / :canvasdraco / :canvasgltf assembleRelease in its
# src-native/android).
apple-rapier3d:
	./tools/scripts/build-physics-apple.sh canvas-rapier3d-c CanvasRapier3D canvas-rapier3d

apple-rapier2d:
	./tools/scripts/build-physics-apple.sh canvas-rapier2d-c CanvasRapier2D canvas-rapier2d

apple-jolt:
	./tools/scripts/build-physics-apple.sh canvas-jolt-c CanvasJolt canvas-jolt

apple-draco:
	./tools/scripts/build-physics-apple.sh canvas-draco-c CanvasDraco canvas-draco

apple-gltf:
	./tools/scripts/build-physics-apple.sh canvas-gltf-c CanvasGltf canvas-gltf

android-rapier3d: $(addsuffix _rapier3d,$(ARCHS_ANDROID))

android-rapier2d: $(addsuffix _rapier2d,$(ARCHS_ANDROID))

android-jolt: $(addsuffix _jolt,$(ARCHS_ANDROID))

android-draco: $(addsuffix _draco,$(ARCHS_ANDROID))

android-gltf: $(addsuffix _gltf,$(ARCHS_ANDROID))

apple: ios visionos tvos catalyst

# Host-side tests. The workspace pins `-C panic=abort` for the Apple host
# targets in .cargo/config.toml (needed by the macOS dylib build) and libtest
# cannot link against that, so the rustflags are replaced for this run.
.PHONY: test
test:
	python3 ./tools/tests/check-v8-bridge-invariants.py
	RUSTFLAGS="-C link-arg=-undefined -C link-arg=dynamic_lookup" \
	    cargo test -p canvas-c --features 2d,webgl,gl

.PHONY: GENERATE_HEADERS
GENERATE_HEADERS:
	./tools/scripts/build-headers.sh

.PHONY: GENERATE_V8_HEADERS
GENERATE_V8_HEADERS:
	./tools/scripts/download-v8.sh

.PHONY: GENERATE_ANDROID_V8_STUB
GENERATE_ANDROID_V8_STUB:
	./tools/scripts/build-android-v8-stub.sh

# Match Xcode's pre-build env: cargo tracks SDKROOT and the deployment targets, so a mismatch
# rebuilds the whole tree (std too) on every switch. tvOS also needs it because cc has no default.
apple_sdk = $(if $(findstring macabi,$1),macosx,$(if $(findstring visionos-sim,$1),xrsimulator,$(if $(findstring visionos,$1),xros,$(if $(findstring tvos-sim,$1),appletvsimulator,$(if $(findstring tvos,$1),appletvos,$(if $(or $(findstring ios-sim,$1),$(findstring x86_64-apple-ios,$1)),iphonesimulator,iphoneos))))))
# Catalyst's floor is iOS 14 (rust-skia); 14.2 is what the Xcode project sets for it.
apple_ios_min = $(if $(findstring macabi,$1),14.2,12.0)
apple_env = SDKROOT="$$(xcrun --sdk $(call apple_sdk,$1) --show-sdk-path)" IPHONEOS_DEPLOYMENT_TARGET=$(call apple_ios_min,$1) TVOS_DEPLOYMENT_TARGET=12.0 XROS_DEPLOYMENT_TARGET=1.0

.PHONY: $(ARCHS_IOS)
$(ARCHS_IOS): %:
	$(call apple_env,$@) RUSTFLAGS="-Zlocation-detail=none -Zunstable-options -Cpanic=immediate-abort" \
	cargo +$(CANVAS_RUST_TOOLCHAIN) build -Z build-std='std,panic_abort' \
	    --target $@ --release -p canvas-ios

$(XCFRAMEWORK): $(ARCHS_IOS)

.PHONY: $(ARCHS_VISIONOS)
$(ARCHS_VISIONOS): %:
	$(call apple_env,$@) RUSTFLAGS="-Zlocation-detail=none -Zunstable-options -Cpanic=immediate-abort" \
	cargo +$(CANVAS_RUST_TOOLCHAIN) build -Z build-std='std,panic_abort' \
	    --target $@ --release -p canvas-ios

.PHONY: $(ARCHS_CATALYST)
$(ARCHS_CATALYST): %:
	$(call apple_env,$@) RUSTFLAGS="-Zlocation-detail=none -Zunstable-options -Cpanic=immediate-abort" \
	cargo +$(CANVAS_RUST_TOOLCHAIN) build -Z build-std='std,panic_abort' \
	    --target $@ --release -p canvas-ios

.PHONY: $(ARCHS_TVOS)
$(ARCHS_TVOS): %:
	$(call apple_env,$@) RUSTFLAGS="-Zlocation-detail=none -Zunstable-options -Cpanic=immediate-abort" \
	cargo +$(CANVAS_RUST_TOOLCHAIN) build -Z build-std='std,panic_abort' \
	    --target $@ --release -p canvas-ios

.PHONY: $(ARCHS_ANDROID)
$(ARCHS_ANDROID): %:
	./tools/scripts/build-android.sh $@

.PHONY: windows xbox $(ARCHS_WINDOWS)
$(ARCHS_WINDOWS): %:
	./tools/scripts/build-napi.sh $@

.PHONY: windows-rapier3d windows-rapier2d $(addsuffix _rapier3d_napi,$(ARCHS_WINDOWS)) $(addsuffix _rapier2d_napi,$(ARCHS_WINDOWS))
$(addsuffix _rapier3d_napi,$(ARCHS_WINDOWS)): %_rapier3d_napi:
	./tools/scripts/build-napi.sh $* release-napi canvas-rapier3d-napi

$(addsuffix _rapier2d_napi,$(ARCHS_WINDOWS)): %_rapier2d_napi:
	./tools/scripts/build-napi.sh $* release-napi canvas-rapier2d-napi

.PHONY: windows-jolt $(addsuffix _jolt_napi,$(ARCHS_WINDOWS))
$(addsuffix _jolt_napi,$(ARCHS_WINDOWS)): %_jolt_napi:
	./tools/scripts/build-napi.sh $* release-napi canvas-jolt-napi

.PHONY: windows-draco $(addsuffix _draco_napi,$(ARCHS_WINDOWS))
$(addsuffix _draco_napi,$(ARCHS_WINDOWS)): %_draco_napi:
	./tools/scripts/build-napi.sh $* release-napi canvas-draco-napi

.PHONY: windows-gltf $(addsuffix _gltf_napi,$(ARCHS_WINDOWS))
$(addsuffix _gltf_napi,$(ARCHS_WINDOWS)): %_gltf_napi:
	./tools/scripts/build-napi.sh $* release-napi canvas-gltf-napi

.PHONY: apple-rapier3d apple-rapier2d apple-jolt apple-draco apple-gltf android-rapier3d android-rapier2d android-jolt android-draco android-gltf
.PHONY: $(addsuffix _rapier3d,$(ARCHS_ANDROID)) $(addsuffix _rapier2d,$(ARCHS_ANDROID)) $(addsuffix _jolt,$(ARCHS_ANDROID)) $(addsuffix _draco,$(ARCHS_ANDROID)) $(addsuffix _gltf,$(ARCHS_ANDROID))
$(addsuffix _rapier3d,$(ARCHS_ANDROID)): %_rapier3d:
	./tools/scripts/build-physics-android.sh canvas-rapier3d-c $*

$(addsuffix _rapier2d,$(ARCHS_ANDROID)): %_rapier2d:
	./tools/scripts/build-physics-android.sh canvas-rapier2d-c $*

$(addsuffix _jolt,$(ARCHS_ANDROID)): %_jolt:
	./tools/scripts/build-physics-android.sh canvas-jolt-c $*

$(addsuffix _draco,$(ARCHS_ANDROID)): %_draco:
	./tools/scripts/build-physics-android.sh canvas-draco-c $*

$(addsuffix _gltf,$(ARCHS_ANDROID)): %_gltf:
	./tools/scripts/build-physics-android.sh canvas-gltf-c $*

.PHONY: windows-svg $(addsuffix _svg_napi,$(ARCHS_WINDOWS))
$(addsuffix _svg_napi,$(ARCHS_WINDOWS)): %_svg_napi:
	./tools/scripts/build-napi.sh $* release-napi canvas-svg-napi

.PHONY: windows-audio $(addsuffix _audio_napi,$(ARCHS_WINDOWS))
$(addsuffix _audio_napi,$(ARCHS_WINDOWS)): %_audio_napi:
	./tools/scripts/build-napi.sh $* release-napi audio-context-napi

.PHONY: windows-media $(addsuffix _media_napi,$(ARCHS_WINDOWS))
$(addsuffix _media_napi,$(ARCHS_WINDOWS)): %_media_napi:
	./tools/scripts/build-napi.sh $* release-napi canvas-media-napi

.PHONY: windows-gamepad $(addsuffix _gamepad_napi,$(ARCHS_WINDOWS))
$(addsuffix _gamepad_napi,$(ARCHS_WINDOWS)): %_gamepad_napi:
	./tools/scripts/build-napi.sh $* release-napi canvas-gamepad-napi

.PHONY: GENERATE_ANDROID
GENERATE_ANDROID: $(ARCHS_ANDROID)

.PHONY: $(addsuffix _svg,$(ARCHS_IOS))
$(addsuffix _svg,$(ARCHS_IOS)): %_svg:
	$(call apple_env,$*) RUSTFLAGS="-Zlocation-detail=none -Zunstable-options -Cpanic=immediate-abort" \
	cargo +$(CANVAS_RUST_TOOLCHAIN) build -Z build-std='std,panic_abort' \
	    --target $* --release -p canvas-svg-ios

.PHONY: GENERATE_IOS_SVG
GENERATE_IOS_SVG: $(addsuffix _svg,$(ARCHS_IOS))

.PHONY: $(addsuffix _svg,$(ARCHS_VISIONOS))
$(addsuffix _svg,$(ARCHS_VISIONOS)): %_svg:
	$(call apple_env,$*) RUSTFLAGS="-Zlocation-detail=none -Zunstable-options -Cpanic=immediate-abort" \
	cargo +$(CANVAS_RUST_TOOLCHAIN) build -Z build-std='std,panic_abort' \
	    --target $* --release -p canvas-svg-ios

.PHONY: GENERATE_VISIONOS_SVG
GENERATE_VISIONOS_SVG: $(addsuffix _svg,$(ARCHS_VISIONOS))

.PHONY: $(addsuffix _svg,$(ARCHS_TVOS))
$(addsuffix _svg,$(ARCHS_TVOS)): %_svg:
	$(call apple_env,$*) RUSTFLAGS="-Zlocation-detail=none -Zunstable-options -Cpanic=immediate-abort" \
	cargo +$(CANVAS_RUST_TOOLCHAIN) build -Z build-std='std,panic_abort' \
	    --target $* --release -p canvas-svg-ios

.PHONY: GENERATE_TVOS_SVG
GENERATE_TVOS_SVG: $(addsuffix _svg,$(ARCHS_TVOS))

.PHONY: $(addsuffix _svg,$(ARCHS_CATALYST))
$(addsuffix _svg,$(ARCHS_CATALYST)): %_svg:
	$(call apple_env,$*) RUSTFLAGS="-Zlocation-detail=none -Zunstable-options -Cpanic=immediate-abort" \
	cargo +$(CANVAS_RUST_TOOLCHAIN) build -Z build-std='std,panic_abort' \
	    --target $* --release -p canvas-svg-ios

.PHONY: GENERATE_CATALYST_SVG
GENERATE_CATALYST_SVG: $(addsuffix _svg,$(ARCHS_CATALYST))

.PHONY: ios-svg visionos-svg tvos-svg catalyst-svg svg

.PHONY: $(addsuffix _svg,$(ARCHS_ANDROID))
$(addsuffix _svg,$(ARCHS_ANDROID)): %_svg:
	./tools/scripts/build-svg-android.sh $*

.PHONY: GENERATE_ANDROID_SVG
GENERATE_ANDROID_SVG: $(addsuffix _svg,$(ARCHS_ANDROID))

.PHONY: ios_debug
ios_debug: $(addsuffix _debug,$(ARCHS_IOS))

.PHONY: android_debug
android_debug: $(addsuffix _debug,$(ARCHS_ANDROID))

.PHONY: $(addsuffix _debug,$(ARCHS_IOS))
$(addsuffix _debug,$(ARCHS_IOS)): %_debug:
	cargo +$(CANVAS_RUST_TOOLCHAIN) build --target $* -p canvas-ios

.PHONY: visionos_debug
visionos_debug: $(addsuffix _debug,$(ARCHS_VISIONOS))

.PHONY: $(addsuffix _debug,$(ARCHS_VISIONOS))
$(addsuffix _debug,$(ARCHS_VISIONOS)): %_debug:
	cargo +$(CANVAS_RUST_TOOLCHAIN) build -Z build-std='std,panic_abort' --target $* -p canvas-ios

.PHONY: $(addsuffix _debug,$(ARCHS_ANDROID))
$(addsuffix _debug,$(ARCHS_ANDROID)): %_debug:
	./tools/scripts/build-android.sh $* debug

.PHONY: clean
clean:
	rm -rf target