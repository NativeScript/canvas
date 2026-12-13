use napi::*;

use napi_derive::napi;

#[napi(js_name = "WebGLProgram")]
pub struct WebGLProgram(pub(crate) u32, pub(crate) crate::fast::Checked);

impl WebGLProgram {
  pub(crate) fn new(id: u32) -> Self {
    Self(id, Default::default())
  }
}
