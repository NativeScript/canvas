# Vendored sources

- `draco/`: a git submodule of [Draco](https://github.com/google/draco) at tag `1.5.9` (Apache-2.0),
  unmodified. The API @nativescript/canvas-draco exposes is its
  `src/draco/javascript/emscripten/draco_web_decoder.idl` and `draco_web_encoder.idl`.
- `DracoDecoderBindings.inc`, `DracoEncoderBindings.inc`, `DracoTypes.h`, `canvas_draco.h`: generated from
  the IDLs by `tools/physics-bindgen/draco.py`.
- `features/draco/draco_features.h`: the header Draco's CMake writes, with the features of its
  JavaScript builds.
