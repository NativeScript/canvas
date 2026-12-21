`src/` is `src/` of [dimforge/rapier.js](https://github.com/dimforge/rapier.js) at
9f638c5384c282a8abd22515973ac7c82ccfbc43 (0.19.3), Apache-2.0 (`LICENSE-rapier.js`).

It compiles against `shim/`, with `wasm-bindgen` and `js-sys` renamed to native stand-ins. The
generator's only edits are public `mod`s and `mod` lines for our `bindgen_values.rs`, `threads.rs`
and `poses.rs`, so a sync is a copy of upstream `src/` followed by `tools/physics-bindgen/rapier.py`,
which regenerates the V8 and Node-API bindings from the `#[wasm_bindgen]` items.
