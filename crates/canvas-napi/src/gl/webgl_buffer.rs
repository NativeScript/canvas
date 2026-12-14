use napi::*;

use napi_derive::napi;

#[napi(js_name = "WebGLBuffer")]
pub struct WebGLBuffer(pub(crate) u32, pub(crate) crate::fast::Checked);

impl WebGLBuffer {
  pub(crate) fn new(id: u32) -> Self {
    Self(id, Default::default())
  }
}
