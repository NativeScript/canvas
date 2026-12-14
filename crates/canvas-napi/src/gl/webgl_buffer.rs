use napi::*;

use napi_derive::napi;

#[napi(js_name = "WebGLBuffer")]
pub struct WebGLBuffer(pub(crate) u32, pub(crate) crate::fast::Checked);

impl WebGLBuffer {
  pub(crate) fn new(id: u32) -> Self {
    Self(id, Default::default())
  }
}

#[napi]
impl WebGLBuffer {
  /// The id batched commands refer to it by.
  #[napi(getter, js_name = "__id")]
  pub fn batch_id(&self) -> u32 {
    self.0
  }
}
