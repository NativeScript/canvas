use napi::*;

use napi_derive::napi;

#[napi(js_name = "WebGLTexture")]
pub struct WebGLTexture(pub(crate) u32, pub(crate) crate::fast::Checked);

impl WebGLTexture {
  pub(crate) fn new(id: u32) -> Self {
    Self(id, Default::default())
  }
}

#[napi]
impl WebGLTexture {
  /// The id batched commands refer to it by.
  #[napi(getter, js_name = "__id")]
  pub fn batch_id(&self) -> u32 {
    self.0
  }
}
