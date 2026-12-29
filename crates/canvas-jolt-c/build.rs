// Builds Jolt and the JoltPhysics.js glue (crates/canvas-jolt) with CMake. Linked as static
// libraries, so they are bundled into libcanvasjolt.a for the V8 bindings.
use std::env;
use std::path::PathBuf;

fn main() {
    let manifest = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let dir = manifest.parent().unwrap().join("canvas-jolt");
    if !dir.join("JoltPhysics/Build/CMakeLists.txt").exists() {
        panic!("crates/canvas-jolt/JoltPhysics is empty: run `git submodule update --init crates/canvas-jolt/JoltPhysics`");
    }
    for file in ["CMakeLists.txt", "JoltGlue.cpp", "JoltBindings.inc", "JoltJS.h", "JoltJS-DebugRenderer.h", "canvas_jolt.h", "canvas_jolt_runtime.h"] {
        println!("cargo:rerun-if-changed={}", dir.join(file).display());
    }
    println!("cargo:rerun-if-changed={}", dir.join("JoltPhysics/Jolt/Core/Core.h").display());

    let target_os = env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    let target_arch = env::var("CARGO_CFG_TARGET_ARCH").unwrap_or_default();

    let mut config = cmake::Config::new(&dir);
    // Always Release: a Debug build links the debug CRT on Windows, which Rust's link does not.
    config.profile("Release");

    if target_os == "windows" {
        // The cmake crate passes no optimization or NDEBUG for MSVC, and without NDEBUG Jolt turns
        // on JPH_DEBUG.
        config.define("CMAKE_CXX_FLAGS_RELEASE", "/O2 /GS- /DNDEBUG");
        config.cxxflag("/EHsc");
        // Rust links the DLL CRT; Jolt defaults to the static one.
        config.define("USE_STATIC_MSVC_RUNTIME_LIBRARY", "OFF");
    }

    if target_os == "android" {
        let ndk = env::var("ANDROID_NDK_HOME")
            .or_else(|_| env::var("ANDROID_NDK_ROOT"))
            .or_else(|_| env::var("ANDROID_NDK"))
            .expect("set ANDROID_NDK_HOME (tools/scripts/build-physics-android.sh does)");
        config.define("CMAKE_TOOLCHAIN_FILE", format!("{ndk}/build/cmake/android.toolchain.cmake"));
        let abi = match target_arch.as_str() {
            "aarch64" => "arm64-v8a",
            "arm" => "armeabi-v7a",
            "x86" => "x86",
            "x86_64" => "x86_64",
            arch => panic!("unsupported Android arch {arch}"),
        };
        config.define("ANDROID_ABI", abi);
        config.define("ANDROID_PLATFORM", "android-23");
        config.generator("Ninja");
    }

    let ohos = env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("ohos");
    if ohos {
        let sdk = env::var("ohos_sdk_native").expect("set ohos_sdk_native to the HarmonyOS SDK's native directory");
        config.define("CMAKE_TOOLCHAIN_FILE", format!("{sdk}/build/cmake/ohos.toolchain.cmake"));
        config.define("OHOS_ARCH", if target_arch == "x86_64" { "x86_64" } else { "arm64-v8a" });
        config.define("OHOS_STL", "c++_static");
    }

    // Portable x86 builds (Windows, Linux, Android emulators): SSE4.2 is the baseline; Jolt's
    // AVX2/FMA/F16C/LZCNT defaults fault on CPUs without them.
    if target_arch == "x86_64" || target_arch == "x86" {
        for option in ["USE_AVX", "USE_AVX2", "USE_AVX512", "USE_LZCNT", "USE_TZCNT", "USE_F16C", "USE_FMADD"] {
            config.define(option, "OFF");
        }
    }

    // As JoltPhysics.js's release build: malloc rather than an allocator hook (objects exist before
    // any JoltInterface), no ObjectStream or profiler, 32-bit object layers, no GPU compute backends.
    config.define("DISABLE_CUSTOM_ALLOCATOR", "ON");
    config.define("FLOATING_POINT_EXCEPTIONS_ENABLED", "OFF");
    config.define("ENABLE_OBJECT_STREAM", "OFF");
    config.define("OBJECT_LAYER_BITS", "32");
    for option in ["JPH_USE_DX12", "JPH_USE_VK", "JPH_USE_MTL", "PROFILER_IN_DEBUG_AND_RELEASE"] {
        config.define(option, "OFF");
    }
    // IPO breaks lld on Windows.
    config.define("INTERPROCEDURAL_OPTIMIZATION", "OFF");
    config.define("ENABLE_ALL_WARNINGS", "OFF");

    let dst = config.build();
    // Some distributions install into lib64.
    println!("cargo:rustc-link-search=native={}", dst.join("lib").display());
    println!("cargo:rustc-link-search=native={}", dst.join("lib64").display());
    println!("cargo:rustc-link-lib=static=canvasjoltglue");
    println!("cargo:rustc-link-lib=static=Jolt");

    // The Node-API cdylib is linked by rustc, which adds no C++ runtime on its own.
    match target_os.as_str() {
        "macos" => println!("cargo:rustc-link-lib=dylib=c++"),
        "linux" if ohos => {
            println!("cargo:rustc-link-lib=c++_static");
            println!("cargo:rustc-link-lib=c++abi");
        }
        "linux" => println!("cargo:rustc-link-lib=dylib=stdc++"),
        _ => {}
    }
}
