//! Not part of rapier.js: wasm steps on one thread, the native build on several.

use std::sync::atomic::{AtomicU32, Ordering};

/// 0 leaves the choice to canvas-rapier-c.
pub static STEP_THREADS: AtomicU32 = AtomicU32::new(0);

/// Threads `World.step` may use; 1 keeps steps on the calling thread, 0 restores the default.
#[wasm_bindgen::prelude::wasm_bindgen]
pub fn setStepThreads(count: u32) {
    STEP_THREADS.store(count, Ordering::Relaxed);
}
