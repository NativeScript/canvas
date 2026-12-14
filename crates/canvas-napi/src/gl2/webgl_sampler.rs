use napi::*;
use napi_derive::napi;

#[napi(js_name = "WebGLSampler")]
pub struct WebGLSampler(pub(crate) u32);

#[napi]
impl WebGLSampler {
  /// The id batched commands refer to it by.
  #[napi(getter, js_name = "__id")]
  pub fn batch_id(&self) -> u32 {
    self.0
  }
}
