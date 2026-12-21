# Vendored sources

- `JoltJS.idl`, `JoltJS.h`, `JoltJS-DebugRenderer.*`: [JoltPhysics.js](https://github.com/jrouwe/JoltPhysics.js)
  at tag `1.1.0` (c9c122b, the release on Jolt 5.6.0; MIT, `LICENSE-JoltPhysics.js`). The IDL is
  the API @nativescript/canvas-jolt exposes; `JoltJS.h` holds the helper classes it names
  (JoltInterface, the listener bases, ...). Its `[canvas patch]` hunks are the native-build changes.
- `JoltGlue.cpp`, `JoltBindings.inc`, `canvas_jolt.h`: generated from the IDL by
  `tools/physics-bindgen/jolt.py`.
- `JoltPhysics/`: a git submodule of [Jolt Physics](https://github.com/jrouwe/JoltPhysics) at tag
  `v5.6.0`, unmodified. `CMakeLists.txt` builds it with the glue; crates/canvas-jolt-c/build.rs
  sets the options.
