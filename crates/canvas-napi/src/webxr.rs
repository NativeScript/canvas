//! The functions of packages/canvas/platforms/ios/src/cpp/webxr/WebXRImpl.cpp, with the same names
//! and arguments.

use std::ffi::CStr;
use std::sync::Arc;

use canvas_c::webxr;
use canvas_webxr::packed::pack_session;
use canvas_webxr::runtime;
use canvas_webxr::types::{
  XrError, XrFeatures, XrHandedness, XrSessionInit, XrSessionMode, XrTargetRayMode,
  XrVisibilityState,
};
use napi::bindgen_prelude::*;
use napi_derive::napi;

use crate::gl::web_g_l_rendering_context;
use crate::gl2::web_g_l_2_rendering_context;
use crate::gpu::device::g_p_u_device;
use crate::gpu::texture::g_p_u_texture;

fn throw(error: XrError) -> Error {
  Error::from_reason(error.to_string())
}

fn write(values: &[f64], mut out: Float64ArraySlice) -> u32 {
  let out = unsafe { out.as_mut() };
  let count = values.len().min(out.len());
  out[..count].copy_from_slice(&values[..count]);
  values.len() as u32
}

#[napi(namespace = "webxr")]
pub fn runtime_info() -> String {
  let info = runtime().lock().runtime_info();
  format!(
    "{}\n{}",
    info.backend,
    info.openxr_runtime.unwrap_or_default()
  )
}

#[napi(namespace = "webxr")]
pub fn set_emulated(enabled: bool) {
  runtime().lock().set_emulated(enabled);
}

#[napi(namespace = "webxr")]
pub fn is_session_supported(mode: u32) -> bool {
  XrSessionMode::from_code(mode).is_ok_and(|mode| runtime().lock().is_session_supported(mode))
}

#[napi(namespace = "webxr")]
pub fn request_session(mode: u32, required: u32, optional: u32) -> Result<Float64Array> {
  let info = XrSessionMode::from_code(mode).and_then(|mode| {
    runtime().lock().request_session(&XrSessionInit {
      mode,
      required: XrFeatures(required),
      optional: XrFeatures(optional),
    })
  });
  Ok(pack_session(&info.map_err(throw)?).into())
}

#[napi(namespace = "webxr")]
pub fn end_session(session: u32) {
  runtime().lock().end_session(session);
}

/// `inline_vertical_fov` is NaN for none.
#[napi(namespace = "webxr")]
pub fn update_render_state(
  session: u32,
  depth_near: f64,
  depth_far: f64,
  inline_vertical_fov: f64,
) -> Result<()> {
  runtime()
    .lock()
    .update_render_state(
      session,
      depth_near,
      depth_far,
      Some(inline_vertical_fov).filter(|fov| !fov.is_nan()),
    )
    .map_err(throw)
}

#[napi(namespace = "webxr")]
pub fn update_target_frame_rate(session: u32, rate: f64) -> Result<f64> {
  runtime()
    .lock()
    .update_target_frame_rate(session, rate)
    .map_err(throw)
}

#[napi(namespace = "webxr")]
pub fn bounds_geometry(session: u32) -> Option<Float64Array> {
  runtime().lock().bounds_geometry(session).map(Into::into)
}

#[napi(namespace = "webxr")]
pub fn create_swapchain(
  session: u32,
  width: u32,
  height: u32,
  context: Option<
    Either<ClassInstance<web_g_l_rendering_context>, ClassInstance<web_g_l_2_rendering_context>>,
  >,
) -> Result<Float64Array> {
  let context = context.map_or(std::ptr::null_mut(), |context| match context {
    Either::A(context) => context.state,
    Either::B(context) => context.state,
  });
  swapchain(|out| unsafe {
    webxr::canvas_native_webxr_create_swapchain(session, width, height, context, out)
  })
}

/// `format` is an `XrColorFormat`, `usage` has GPUTextureUsage bits.
#[napi(namespace = "webxr", js_name = "createGPUSwapchain")]
pub fn create_gpu_swapchain(
  session: u32,
  width: u32,
  height: u32,
  device: ClassInstance<g_p_u_device>,
  format: u32,
  usage: u32,
) -> Result<Float64Array> {
  let device = Arc::as_ptr(&device.device);
  swapchain(|out| unsafe {
    webxr::canvas_native_webxr_create_gpu_swapchain(
      session, width, height, device, format, usage, out,
    )
  })
}

/// The texture of a WebGPU layer for this frame.
#[napi(namespace = "webxr")]
pub fn swapchain_texture(swapchain: u32, image: u32) -> Option<g_p_u_texture> {
  let texture = webxr::canvas_native_webxr_swapchain_texture(swapchain, image);
  unsafe { g_p_u_texture::from_raw(texture) }
}

fn swapchain(create: impl FnOnce(*mut f64) -> bool) -> Result<Float64Array> {
  let mut out = vec![0.0; 4];
  if create(out.as_mut_ptr()) {
    return Ok(out.into());
  }
  let message = webxr::canvas_native_webxr_take_error();
  let reason = unsafe { CStr::from_ptr(message) }
    .to_string_lossy()
    .into_owned();
  canvas_c::canvas_native_string_destroy(message);
  Err(Error::from_reason(reason))
}

#[napi(namespace = "webxr")]
pub fn destroy_swapchain(session: u32, swapchain: u32) {
  runtime().lock().destroy_swapchain(session, swapchain);
}

#[napi(namespace = "webxr")]
pub fn begin_frame(session: u32, out: Float64ArraySlice) -> u32 {
  write(runtime().lock().begin_frame_packed(session), out)
}

#[napi(namespace = "webxr")]
pub fn read_frame(out: Float64ArraySlice) -> u32 {
  write(runtime().lock().packed_frame(), out)
}

#[napi(namespace = "webxr")]
pub fn end_frame(session: u32, rendered: bool) {
  runtime().lock().end_frame(session, rendered);
}

#[napi(namespace = "webxr")]
pub fn input_profiles(session: u32, source: u32) -> String {
  runtime().lock().input_profiles(session, source).join("\n")
}

#[napi(namespace = "webxr")]
pub fn set_inline_orientation(session: u32, x: f64, y: f64, z: f64, w: f64) {
  runtime()
    .lock()
    .set_inline_orientation(session, [x, y, z, w]);
}

#[napi(namespace = "webxr")]
pub fn touch(session: u32, pointer: i32, phase: u32, x: f64, y: f64) {
  runtime().lock().touch(session, pointer, phase, x, y);
}

#[napi(namespace = "webxr")]
#[allow(clippy::too_many_arguments)]
pub fn emulated_set_viewer_pose(
  session: u32,
  px: f64,
  py: f64,
  pz: f64,
  x: f64,
  y: f64,
  z: f64,
  w: f64,
) -> Result<()> {
  runtime()
    .lock()
    .emulated
    .set_viewer_pose(session, [px, py, pz], [x, y, z, w])
    .map_err(throw)
}

#[napi(namespace = "webxr")]
pub fn emulated_add_input_source(
  session: u32,
  handedness: u32,
  target_ray_mode: u32,
  profiles: String,
) -> Result<u32> {
  let handedness = XrHandedness::from_code(handedness).map_err(throw)?;
  let target_ray_mode = XrTargetRayMode::from_code(target_ray_mode).map_err(throw)?;
  let profiles = profiles.lines().map(str::to_owned).collect();
  runtime()
    .lock()
    .emulated
    .add_input_source(session, handedness, target_ray_mode, profiles)
    .map_err(throw)
}

#[napi(namespace = "webxr")]
pub fn emulated_remove_input_source(session: u32, source: u32) {
  runtime()
    .lock()
    .emulated
    .remove_input_source(session, source);
}

#[napi(namespace = "webxr")]
pub fn emulated_trigger_select(session: u32, source: u32, cancelled: bool) {
  runtime()
    .lock()
    .emulated
    .trigger_select(session, source, cancelled);
}

#[napi(namespace = "webxr")]
pub fn emulated_trigger_squeeze(session: u32, source: u32, cancelled: bool) {
  runtime()
    .lock()
    .emulated
    .trigger_squeeze(session, source, cancelled);
}

#[napi(namespace = "webxr")]
pub fn emulated_set_visibility(session: u32, state: u32) {
  if let Ok(state) = XrVisibilityState::from_code(state) {
    runtime().lock().emulated.set_visibility(session, state);
  }
}

#[napi(namespace = "webxr")]
pub fn emulated_trigger_reset(session: u32) {
  runtime().lock().emulated.trigger_reset(session);
}
