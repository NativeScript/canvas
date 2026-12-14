use napi::*;
use napi_derive::napi;

#[napi(js_name = "WebGLUniformLocation")]
pub struct WebGLUniformLocation(pub(crate) i32, pub(crate) crate::fast::Checked);

impl WebGLUniformLocation {
  pub(crate) fn new(id: i32) -> Self {
    Self(id, Default::default())
  }
}

#[napi]
impl WebGLUniformLocation {
  /// The id batched commands refer to it by.
  #[napi(getter, js_name = "__id")]
  pub fn batch_id(&self) -> i32 {
    self.0
  }
}
