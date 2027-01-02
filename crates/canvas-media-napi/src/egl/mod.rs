//! Video frames in textures for canvases, on HarmonyOS and Samsung TVs.

mod frame;
// HarmonyOS uses a few more
#[cfg_attr(feature = "tizen", allow(dead_code))]
pub mod gl;
pub mod slots;

pub use frame::{NSCVideoFrame, Source};
