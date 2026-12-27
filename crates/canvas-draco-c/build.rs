use std::env;
use std::fs;
use std::path::{Path, PathBuf};

const DIRS: &[&str] = &["attributes", "compression", "core", "mesh", "metadata", "point_cloud"];
// The transcoder and the point cloud compressor that needs a third-party library.
const SKIP: &[&str] = &["pmc", "mesh_splitter.cc", "mesh_utils.cc"];

fn sources(dir: &Path, out: &mut Vec<PathBuf>) {
    let mut entries: Vec<_> = fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()).collect();
    entries.sort();
    for path in entries {
        let name = path.file_name().unwrap().to_str().unwrap();
        if SKIP.contains(&name) {
            continue;
        }
        if path.is_dir() {
            sources(&path, out);
        } else if name.ends_with(".cc") && !name.ends_with("_test.cc") && !name.contains("test_") {
            out.push(path);
        }
    }
}

fn main() {
    let manifest = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let dir = manifest.parent().unwrap().join("canvas-draco");
    let src = dir.join("draco/src");
    if !src.join("draco/core").exists() {
        panic!("crates/canvas-draco/draco is empty: run `git submodule update --init crates/canvas-draco/draco`");
    }
    println!("cargo:rerun-if-changed={}", src.join("draco/core/draco_version.h").display());
    for entry in fs::read_dir(&dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_file() {
            println!("cargo:rerun-if-changed={}", path.display());
        }
    }

    let mut files = Vec::new();
    for name in DIRS {
        sources(&src.join("draco").join(name), &mut files);
    }
    for name in ["decoder_webidl_wrapper.cc", "encoder_webidl_wrapper.cc"] {
        files.push(src.join("draco/javascript/emscripten").join(name));
    }
    for name in ["DracoRuntime.cpp", "DracoDecoder.cpp", "DracoEncoder.cpp", "DracoGeometry.cpp"] {
        files.push(dir.join(name));
    }

    let mut build = cc::Build::new();
    build
        .cpp(true)
        .std("c++17")
        .opt_level(3)
        .define("NDEBUG", None)
        .include(&dir)
        .include(dir.join("features"))
        .include(&src)
        .files(files)
        .warnings(false);
    if build.get_compiler().is_like_msvc() {
        build.flag("/EHsc").flag("/bigobj");
    } else {
        // Fused multiply-adds would round decoded values differently than the wasm builds.
        build.flag("-ffp-contract=off").flag("-fvisibility=hidden").flag("-fvisibility-inlines-hidden");
        if build.get_compiler().is_like_clang() {
            // The prediction schemes' per-value functions stay calls at the default threshold.
            build.flag("-mllvm").flag("-inline-threshold=1000");
        }
    }
    // The plugin's library links at API 21, where stderr is not a symbol yet.
    if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("android") {
        let target = env::var("TARGET").unwrap().replace("armv7-", "armv7a-");
        build.flag(format!("--target={target}21"));
    }
    build.compile("canvasdracoglue");
}
