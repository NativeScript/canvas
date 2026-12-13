use napi::*;
use napi_derive::napi;

#[napi(js_name = "WebGLUniformLocation")]
pub struct WebGLUniformLocation(pub(crate) i32, pub(crate) crate::fast::Checked);

impl WebGLUniformLocation {
  pub(crate) fn new(id: i32) -> Self {
    Self(id, Default::default())
  }
}
