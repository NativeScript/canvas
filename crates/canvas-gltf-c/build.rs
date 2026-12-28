use std::env;
use std::path::PathBuf;

fn configure(build: &mut cc::Build) {
    build.opt_level(3).define("NDEBUG", None).warnings(false);
    // Hidden: the app may load another zstd.
    build.define("ZSTDLIB_VISIBLE", "");
    if build.get_compiler().is_like_msvc() {
        build.flag("/bigobj").flag("/EHsc");
    } else {
        // Fused multiply-adds would round HDR texels and filtered vertices differently than the wasm builds.
        build.flag("-ffp-contract=off").flag("-fvisibility=hidden");
    }
    // The plugin's library links at API 21, where stderr is not a symbol yet.
    if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("android") {
        let target = env::var("TARGET").unwrap().replace("armv7-", "armv7a-");
        build.flag(format!("--target={target}21"));
    }
}

fn main() {
    let dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap())
        .parent()
        .unwrap()
        .join("canvas-gltf");
    let header = dir.join("../../packages/canvas-gltf/platforms/ios/src/cpp");
    println!("cargo:rerun-if-changed={}", dir.display());
    println!("cargo:rerun-if-changed={}", header.display());

    let mut zstd = cc::Build::new();
    zstd.file(dir.join("basisu/zstd/zstddeclib.c"));
    configure(&mut zstd);
    zstd.compile("canvasgltfzstd");

    let mut build = cc::Build::new();
    build
        .cpp(true)
        .std("c++17")
        .include(&dir)
        .include(&header)
        .file(dir.join("Gltf.cpp"))
        .file(dir.join("basisu/transcoder/basisu_transcoder.cpp"));
    for name in ["allocator", "indexcodec", "vertexcodec", "vertexfilter"] {
        build.file(
            dir.join("meshoptimizer/src")
                .join(name)
                .with_extension("cpp"),
        );
    }
    // What three.js's wasm transcoder has: the rest are formats no engine asks for.
    for name in [
        "ATC",
        "FXT1",
        "PVRTC2",
        "ETC2_EAC_RG11",
        "ASTC_HIGHER_OPAQUE_QUALITY",
    ] {
        build.define(&format!("BASISD_SUPPORT_{name}"), "0");
    }
    configure(&mut build);
    build.compile("canvasgltfglue");
}
