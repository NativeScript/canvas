use napi::*;

use napi_derive::napi;

#[napi]
pub struct web_g_l_framebuffer {
  pub(crate) buffer: u32,
}

#[napi]
impl web_g_l_framebuffer {
  /// The id batched commands refer to it by.
  #[napi(getter, js_name = "__id")]
  pub fn batch_id(&self) -> u32 {
    self.buffer
  }
}
