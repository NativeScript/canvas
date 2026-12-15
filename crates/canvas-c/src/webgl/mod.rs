mod gl;
pub use gl::*;
mod gl2;
pub use gl2::*;
mod result;
pub use result::*;
pub(crate) mod thread;
pub(crate) mod canvas_source;
mod commands;
pub use commands::{
    canvas_native_webgl_attach_commands, canvas_native_webgl_detach_commands, canvas_native_webgl_run_commands,
    canvas_native_webgl_run_recorded,
};
pub(crate) use commands::run_recorded;
pub use thread::{canvas_native_canvases_behind, canvas_native_canvases_behind_address};

#[allow(non_camel_case_types)]
#[derive(Copy, Clone, Debug, PartialOrd, PartialEq)]
#[repr(C)]
pub enum GLConstants {
    UnPackFlipYWebGL = 0x9240,
    UnpackPremultiplyAlphaWebGL = 0x9241,
    UnpackColorSpaceConversionWebGL = 0x9243,
}
