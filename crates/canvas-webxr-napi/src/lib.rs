#![deny(clippy::all)]

use std::str::FromStr;

use canvas_webxr::types::{
    XrError, XrGraphicsBinding, XrHandedness, XrSessionMode, XrTargetRayMode, XrVisibilityState,
};
use napi::bindgen_prelude::*;
use napi_derive::napi;

fn to_napi_err(err: XrError) -> Error {
    Error::new(Status::GenericFailure, err.to_string())
}

#[napi(object)]
pub struct XrRuntimeInfo {
    pub backend: String,
    pub openxr_available: bool,
    pub openxr_runtime_name: Option<String>,
    pub emulated: bool,
}

#[napi(object)]
pub struct XrSessionInfo {
    pub session_id: u32,
    pub mode: String,
    pub environment_blend_mode: String,
    pub interaction_mode: String,
    pub visibility_state: String,
    pub enabled_features: Vec<String>,
    pub recommended_width: u32,
    pub recommended_height: u32,
    pub frame_rate: Option<f64>,
    pub supported_frame_rates: Option<Vec<f64>>,
}

#[napi(object)]
pub struct XrSwapchainInfo {
    pub swapchain_id: u32,
    pub width: u32,
    pub height: u32,
    pub sample_count: u32,
    pub color_texture: u32,
    pub depth_texture: u32,
    pub native_handle: f64,
}

#[napi(object)]
pub struct XrNativePose {
    pub position: Vec<f64>,
    pub orientation: Vec<f64>,
    pub emulated_position: bool,
    pub linear_velocity: Option<Vec<f64>>,
    pub angular_velocity: Option<Vec<f64>>,
}

#[napi(object)]
pub struct XrNativeViewport {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

#[napi(object)]
pub struct XrNativeView {
    pub eye: String,
    pub position: Vec<f64>,
    pub orientation: Vec<f64>,
    pub projection_matrix: Vec<f64>,
    pub viewport: XrNativeViewport,
    pub recommended_viewport_scale: Option<f64>,
}

#[napi(object)]
pub struct XrNativeGamepadButton {
    pub pressed: bool,
    pub touched: bool,
    pub value: f64,
}

#[napi(object)]
pub struct XrNativeGamepad {
    pub connected: bool,
    pub buttons: Vec<XrNativeGamepadButton>,
    pub axes: Vec<f64>,
}

#[napi(object)]
pub struct XrNativeInputSource {
    pub id: u32,
    pub handedness: String,
    pub target_ray_mode: String,
    pub profiles: Vec<String>,
    pub target_ray_pose: Option<XrNativePose>,
    pub grip_pose: Option<XrNativePose>,
    pub gamepad: Option<XrNativeGamepad>,
}

#[napi(object)]
pub struct XrNativeFrame {
    pub predicted_display_time: f64,
    pub should_render: bool,
    pub visibility_state: String,
    pub viewer_pose: Option<XrNativePose>,
    pub floor_offset_y: f64,
    pub views: Vec<XrNativeView>,
    pub input_sources: Vec<XrNativeInputSource>,
    pub swapchain_image_index: Option<u32>,
    pub color_texture: u32,
    pub color_texture_native_handle: f64,
}

#[napi(object)]
pub struct XrNativeEvent {
    pub kind: String,
    pub visibility_state: Option<String>,
    pub reference_space_type: Option<String>,
    pub frame_rate: Option<f64>,
    pub input_source_id: Option<u32>,
    pub added: Option<Vec<u32>>,
    pub removed: Option<Vec<u32>>,
}

impl From<canvas_webxr::types::XrNativePose> for XrNativePose {
    fn from(p: canvas_webxr::types::XrNativePose) -> Self {
        Self {
            position: p.position.to_vec(),
            orientation: p.orientation.to_vec(),
            emulated_position: p.emulated_position,
            linear_velocity: p.linear_velocity.map(|v| v.to_vec()),
            angular_velocity: p.angular_velocity.map(|v| v.to_vec()),
        }
    }
}

#[napi]
pub fn xr_runtime_info() -> XrRuntimeInfo {
    let info = canvas_webxr::runtime().lock().runtime_info();
    XrRuntimeInfo {
        backend: info.backend,
        openxr_available: info.openxr_available,
        openxr_runtime_name: info.openxr_runtime_name,
        emulated: info.emulated,
    }
}

#[napi]
pub fn xr_set_emulated(enabled: bool) {
    canvas_webxr::runtime().lock().set_emulated(enabled);
}

#[napi]
pub fn xr_is_session_supported(mode: String) -> Result<bool> {
    let parsed = XrSessionMode::from_str(&mode).map_err(to_napi_err)?;
    Ok(canvas_webxr::runtime().lock().is_session_supported(parsed))
}

#[napi]
pub fn xr_request_session(
    mode: String,
    required_features: Vec<String>,
    optional_features: Vec<String>,
    graphics_binding_json: Option<String>,
) -> Result<XrSessionInfo> {
    let parsed = XrSessionMode::from_str(&mode).map_err(to_napi_err)?;
    let binding: Option<XrGraphicsBinding> = match graphics_binding_json {
        Some(ref s) if !s.trim().is_empty() => serde_json::from_str(s)
            .map(Some)
            .map_err(|e| Error::new(Status::InvalidArg, format!("Invalid graphicsBindingJson: {e}")))?,
        _ => None,
    };
    let info = canvas_webxr::runtime()
        .lock()
        .request_session(parsed, &required_features, &optional_features, binding.as_ref())
        .map_err(to_napi_err)?;
    Ok(XrSessionInfo {
        session_id: info.session_id,
        mode: info.mode,
        environment_blend_mode: info.environment_blend_mode,
        interaction_mode: info.interaction_mode,
        visibility_state: info.visibility_state,
        enabled_features: info.enabled_features,
        recommended_width: info.recommended_width,
        recommended_height: info.recommended_height,
        frame_rate: info.frame_rate,
        supported_frame_rates: info.supported_frame_rates,
    })
}

#[napi]
pub fn xr_end_session(session_id: u32) {
    canvas_webxr::runtime().lock().end_session(session_id);
}

#[napi]
pub fn xr_update_render_state(
    session_id: u32,
    depth_near: f64,
    depth_far: f64,
    inline_vertical_fov: Option<f64>,
) -> Result<()> {
    canvas_webxr::runtime()
        .lock()
        .update_render_state(session_id, depth_near, depth_far, inline_vertical_fov)
        .map_err(to_napi_err)
}

#[napi]
pub fn xr_update_target_frame_rate(session_id: u32, rate: f64) -> Result<f64> {
    canvas_webxr::runtime()
        .lock()
        .update_target_frame_rate(session_id, rate)
        .map_err(to_napi_err)
}

#[napi]
pub fn xr_get_bounds_geometry(session_id: u32) -> Option<Vec<f64>> {
    canvas_webxr::runtime()
        .lock()
        .get_bounds_geometry(session_id)
}

#[napi]
#[allow(clippy::too_many_arguments)]
pub fn xr_create_swapchain(
    session_id: u32,
    width: u32,
    height: u32,
    sample_count: u32,
    depth: bool,
    stencil: bool,
    alpha: bool,
) -> Result<XrSwapchainInfo> {
    let sc = canvas_webxr::runtime()
        .lock()
        .create_swapchain(session_id, width, height, sample_count, depth, stencil, alpha)
        .map_err(to_napi_err)?;
    Ok(XrSwapchainInfo {
        swapchain_id: sc.swapchain_id,
        width: sc.width,
        height: sc.height,
        sample_count: sc.sample_count,
        color_texture: sc.color_texture,
        depth_texture: sc.depth_texture,
        native_handle: sc.native_handle,
    })
}

#[napi]
pub fn xr_destroy_swapchain(session_id: u32, swapchain_id: u32) {
    canvas_webxr::runtime()
        .lock()
        .destroy_swapchain(session_id, swapchain_id);
}

#[napi]
pub fn xr_begin_frame(session_id: u32) -> Option<XrNativeFrame> {
    let frame = canvas_webxr::runtime().lock().begin_frame(session_id)?;
    Some(XrNativeFrame {
        predicted_display_time: frame.predicted_display_time,
        should_render: frame.should_render,
        visibility_state: frame.visibility_state,
        viewer_pose: frame.viewer_pose.map(Into::into),
        floor_offset_y: frame.floor_offset_y,
        views: frame
            .views
            .into_iter()
            .map(|v| XrNativeView {
                eye: v.eye,
                position: v.position.to_vec(),
                orientation: v.orientation.to_vec(),
                projection_matrix: v.projection_matrix.to_vec(),
                viewport: XrNativeViewport {
                    x: v.viewport.x,
                    y: v.viewport.y,
                    width: v.viewport.width,
                    height: v.viewport.height,
                },
                recommended_viewport_scale: v.recommended_viewport_scale,
            })
            .collect(),
        input_sources: frame
            .input_sources
            .into_iter()
            .map(|s| XrNativeInputSource {
                id: s.id,
                handedness: s.handedness,
                target_ray_mode: s.target_ray_mode,
                profiles: s.profiles,
                target_ray_pose: s.target_ray_pose.map(Into::into),
                grip_pose: s.grip_pose.map(Into::into),
                gamepad: s.gamepad.map(|g| XrNativeGamepad {
                    connected: g.connected,
                    buttons: g
                        .buttons
                        .into_iter()
                        .map(|b| XrNativeGamepadButton {
                            pressed: b.pressed,
                            touched: b.touched,
                            value: b.value,
                        })
                        .collect(),
                    axes: g.axes,
                }),
            })
            .collect(),
        swapchain_image_index: frame.swapchain_image_index,
        color_texture: frame.color_texture,
        color_texture_native_handle: frame.color_texture_native_handle as f64,
    })
}

#[napi]
pub fn xr_end_frame(session_id: u32, swapchain_id: u32) {
    canvas_webxr::runtime()
        .lock()
        .end_frame(session_id, swapchain_id);
}

#[napi]
pub fn xr_poll_events(session_id: u32) -> Vec<XrNativeEvent> {
    canvas_webxr::runtime()
        .lock()
        .poll_events(session_id)
        .into_iter()
        .map(|e| XrNativeEvent {
            kind: e.kind,
            visibility_state: e.visibility_state,
            reference_space_type: e.reference_space_type,
            frame_rate: e.frame_rate,
            input_source_id: e.input_source_id,
            added: e.added,
            removed: e.removed,
        })
        .collect()
}

#[napi]
pub fn xr_set_inline_orientation(session_id: u32, x: f64, y: f64, z: f64, w: f64) {
    canvas_webxr::runtime()
        .lock()
        .set_inline_orientation(session_id, [x, y, z, w]);
}

#[napi]
pub fn xr_emulated_set_viewer_pose(
    session_id: u32,
    pos: Vec<f64>,
    ori: Vec<f64>,
) -> Result<()> {
    if pos.len() < 3 || ori.len() < 4 {
        return Err(Error::new(
            Status::InvalidArg,
            "pos must have 3 elements and ori must have 4 elements",
        ));
    }
    canvas_webxr::runtime()
        .lock()
        .emulated_set_viewer_pose(session_id, [pos[0], pos[1], pos[2]], [ori[0], ori[1], ori[2], ori[3]])
        .map_err(to_napi_err)
}

#[napi]
pub fn xr_emulated_add_input_source(
    session_id: u32,
    handedness: String,
    target_ray_mode: String,
    profiles: Vec<String>,
) -> Result<u32> {
    let h = XrHandedness::from_str(&handedness).map_err(to_napi_err)?;
    let trm = XrTargetRayMode::from_str(&target_ray_mode).map_err(to_napi_err)?;
    canvas_webxr::runtime()
        .lock()
        .emulated_add_input_source(session_id, h, trm, profiles)
        .map_err(to_napi_err)
}

#[napi]
pub fn xr_emulated_remove_input_source(session_id: u32, source_id: u32) {
    canvas_webxr::runtime()
        .lock()
        .emulated_remove_input_source(session_id, source_id);
}

#[napi]
pub fn xr_emulated_trigger_select(session_id: u32, source_id: u32, cancelled: bool) {
    canvas_webxr::runtime()
        .lock()
        .emulated_trigger_select(session_id, source_id, cancelled);
}

#[napi]
pub fn xr_emulated_trigger_squeeze(session_id: u32, source_id: u32, cancelled: bool) {
    canvas_webxr::runtime()
        .lock()
        .emulated_trigger_squeeze(session_id, source_id, cancelled);
}

#[napi]
pub fn xr_emulated_set_visibility(session_id: u32, state: String) -> Result<()> {
    let vis = XrVisibilityState::from_str(&state).map_err(to_napi_err)?;
    canvas_webxr::runtime()
        .lock()
        .emulated_set_visibility(session_id, vis);
    Ok(())
}

#[napi]
pub fn xr_emulated_trigger_reset(session_id: u32) {
    canvas_webxr::runtime()
        .lock()
        .emulated_trigger_reset(session_id);
}
