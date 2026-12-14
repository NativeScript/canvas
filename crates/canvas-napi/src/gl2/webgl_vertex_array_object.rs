use napi::*;
use napi_derive::napi;

#[napi(js_name = "WebGLVertexArrayObject")]
pub struct WebGLVertexArrayObject(pub(crate) u32, pub(crate) crate::fast::Checked);

impl WebGLVertexArrayObject {
  pub(crate) fn new(id: u32) -> Self {
    Self(id, Default::default())
  }
}

#[napi]
impl WebGLVertexArrayObject {
  /// The id batched commands refer to it by.
  #[napi(getter, js_name = "__id")]
  pub fn batch_id(&self) -> u32 {
    self.0
  }
}
