use napi::*;

use napi_derive::napi;

#[napi(js_name = "WebGLRenderbuffer")]
pub struct WebGLRenderbuffer(pub(crate) u32);

#[napi]
impl WebGLRenderbuffer {
  /// The id batched commands refer to it by.
  #[napi(getter, js_name = "__id")]
  pub fn batch_id(&self) -> u32 {
    self.0
  }
}
