use napi::*;
use napi_derive::napi;

#[napi(js_name = "WebGLVertexArrayObject")]
pub struct WebGLVertexArrayObject(pub(crate) u32, pub(crate) crate::fast::Checked);

impl WebGLVertexArrayObject {
  pub(crate) fn new(id: u32) -> Self {
    Self(id, Default::default())
  }
}
