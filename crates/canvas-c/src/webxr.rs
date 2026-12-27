//! The WebXR runtime (crates/canvas-webxr) for @nativescript/canvas-webxr.
//!
//! Numbers go into the caller's `out`, which holds `capacity` of them, so that a frame allocates
//! nothing. The return value is how many there are, even when they didn't all fit.
//! Text is returned, for `canvas_native_string_destroy`.

use std::cell::RefCell;
use std::ffi::{c_char, CString};
use std::sync::Arc;

use canvas_webxr::device::{XrArFrame, XrPlatform};
use canvas_webxr::graphics::{XrGraphicsBinding, XrGraphicsContext, XrGraphicsDevice};
use canvas_webxr::headset::{
    Pinch, XrHeadset, XrHeadsetFrame, XrHeadsetSize, XrHeadsetState, XrHeadsetView,
};
use canvas_webxr::math::RigidTransform;
use canvas_webxr::packed::pack_session;
use canvas_webxr::runtime;
use canvas_webxr::types::{
    XrColorFormat, XrError, XrFeatures, XrHandedness, XrNativeViewport, XrSessionInit,
    XrSessionMode, XrSwapchainImages, XrSwapchainInfo, XrSwapchainInit, XrTargetRayMode,
    XrVisibilityState,
};

use crate::webgpu::gpu_device::CanvasGPUDevice;
use crate::webgpu::gpu_texture::CanvasGPUTexture;
use crate::webgpu::xr::{frame_texture, XrGpuDevice};
use crate::{canvas_native_webgl_state_destroy, canvas_native_webgl_state_reference, WebGLState};

thread_local! {
    static ERROR: RefCell<Option<String>> = const { RefCell::new(None) };
}

fn checked<T>(result: Result<T, XrError>) -> Option<T> {
    result
        .map_err(|error| ERROR.set(Some(error.to_string())))
        .ok()
}

unsafe fn write(values: &[f64], out: *mut f64, capacity: usize) -> usize {
    if !out.is_null() {
        std::ptr::copy_nonoverlapping(values.as_ptr(), out, values.len().min(capacity));
    }
    values.len()
}

fn owned(text: String) -> *mut c_char {
    CString::new(text).unwrap_or_default().into_raw()
}

unsafe fn text<'a>(data: *const c_char, length: usize) -> &'a str {
    if data.is_null() {
        return "";
    }
    std::str::from_utf8(std::slice::from_raw_parts(data as *const u8, length)).unwrap_or_default()
}

/// Why the last call on this thread failed, once. Null if it didn't.
#[no_mangle]
pub extern "C" fn canvas_native_webxr_take_error() -> *mut c_char {
    ERROR.take().map_or(std::ptr::null_mut(), owned)
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct CanvasXRArFrame {
    /// In the session's space, y up.
    pub position: [f64; 3],
    pub orientation: [f64; 4],
    pub projection: [f64; 16],
    /// Milliseconds.
    pub time: f64,
    /// Height of the origin above the floor; NaN until one is found.
    pub floor_offset: f64,
    /// 0 none, 1 orientation only, 2 full.
    pub tracking: u32,
}

/// The device's AR and motion sensors: ARKit and CoreMotion.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct CanvasXRPlatform {
    pub ar_supported: extern "C" fn() -> bool,
    pub start_ar: extern "C" fn() -> bool,
    pub stop_ar: extern "C" fn(),
    /// False while there is no camera image yet.
    pub ar_frame: extern "C" fn(
        width: u32,
        height: u32,
        near_z: f64,
        far_z: f64,
        frame: *mut CanvasXRArFrame,
    ) -> bool,
    pub start_motion: extern "C" fn() -> bool,
    pub stop_motion: extern "C" fn(),
    /// `orientation` turns device axes to a world with z up; `screen_angle` is in degrees.
    pub motion: extern "C" fn(orientation: *mut f64, screen_angle: *mut f64) -> bool,
}

impl XrPlatform for CanvasXRPlatform {
    fn ar_supported(&self) -> bool {
        (self.ar_supported)()
    }

    fn start_ar(&self) -> bool {
        (self.start_ar)()
    }

    fn stop_ar(&self) {
        (self.stop_ar)()
    }

    fn ar_frame(&self, width: u32, height: u32, near: f64, far: f64) -> Option<XrArFrame> {
        let mut frame = CanvasXRArFrame {
            position: [0.0; 3],
            orientation: [0.0, 0.0, 0.0, 1.0],
            projection: [0.0; 16],
            time: 0.0,
            floor_offset: f64::NAN,
            tracking: 0,
        };
        (self.ar_frame)(width, height, near, far, &mut frame).then_some(XrArFrame {
            position: frame.position,
            orientation: frame.orientation,
            projection: frame.projection,
            time: frame.time,
            floor_offset: frame.floor_offset,
            tracking: frame.tracking,
        })
    }

    fn start_motion(&self) -> bool {
        (self.start_motion)()
    }

    fn stop_motion(&self) {
        (self.stop_motion)()
    }

    fn motion(&self) -> Option<([f64; 4], f64)> {
        let (mut orientation, mut screen_angle) = ([0.0; 4], 0.0);
        (self.motion)(orientation.as_mut_ptr(), &mut screen_angle)
            .then_some((orientation, screen_angle))
    }
}

#[no_mangle]
pub extern "C" fn canvas_native_webxr_set_platform(platform: CanvasXRPlatform) {
    canvas_webxr::device::set_platform(platform);
}

/// In the headset's space, y up, whose origin is on the floor.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct CanvasXRPose {
    pub position: [f64; 3],
    pub orientation: [f64; 4],
}

impl From<CanvasXRPose> for RigidTransform {
    fn from(pose: CanvasXRPose) -> Self {
        Self {
            position: pose.position,
            orientation: pose.orientation,
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct CanvasXRHeadsetView {
    pub pose: CanvasXRPose,
    pub projection: [f64; 16],
    /// x, y, width and height.
    pub viewport: [u32; 4],
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct CanvasXRHeadsetFrame {
    /// Milliseconds.
    pub time: f64,
    pub tracked: bool,
    pub head: CanvasXRPose,
    /// 1, or 2 with the left eye first.
    pub view_count: u32,
    pub views: [CanvasXRHeadsetView; 2],
    /// An `MTLTexture`, `bgra8unorm`, with an array layer per view. Valid until `end_frame`.
    pub texture: *mut std::ffi::c_void,
}

/// A headset that shows what WebGPU draws: Compositor Services on visionOS.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct CanvasXRHeadset {
    pub supported: extern "C" fn() -> bool,
    /// `size` takes how many views there are, and the width and height of each. False if the space
    /// isn't open.
    pub start: extern "C" fn(size: *mut u32) -> bool,
    pub stop: extern "C" fn(),
    /// 0 running, 1 paused, 2 closed for good.
    pub state: extern "C" fn() -> u32,
    /// False when it isn't time for a frame. Otherwise `end_frame` follows.
    pub begin_frame: extern "C" fn(frame: *mut CanvasXRHeadsetFrame) -> bool,
    /// `queue` is the `MTLCommandQueue` that drew the frame, or null. Black unless `drawn`.
    pub end_frame: extern "C" fn(queue: *mut std::ffi::c_void, drawn: bool),
}

impl XrHeadset for CanvasXRHeadset {
    fn supported(&self) -> bool {
        (self.supported)()
    }

    fn start(&self) -> Option<XrHeadsetSize> {
        let mut size = [0; 3];
        (self.start)(size.as_mut_ptr()).then_some(XrHeadsetSize {
            views: size[0],
            width: size[1],
            height: size[2],
        })
    }

    fn stop(&self) {
        (self.stop)()
    }

    fn state(&self) -> XrHeadsetState {
        match (self.state)() {
            0 => XrHeadsetState::Running,
            1 => XrHeadsetState::Paused,
            _ => XrHeadsetState::Closed,
        }
    }

    fn begin_frame(&self) -> Option<XrHeadsetFrame> {
        const POSE: CanvasXRPose = CanvasXRPose {
            position: [0.0; 3],
            orientation: [0.0, 0.0, 0.0, 1.0],
        };
        let mut frame = CanvasXRHeadsetFrame {
            time: 0.0,
            tracked: false,
            head: POSE,
            view_count: 0,
            views: [CanvasXRHeadsetView {
                pose: POSE,
                projection: [0.0; 16],
                viewport: [0; 4],
            }; 2],
            texture: std::ptr::null_mut(),
        };
        (self.begin_frame)(&mut frame).then(|| XrHeadsetFrame {
            time: frame.time,
            head: frame.tracked.then_some(frame.head.into()),
            views: frame
                .views
                .iter()
                .take(frame.view_count as usize)
                .map(|view| {
                    let [x, y, width, height] = view.viewport;
                    XrHeadsetView {
                        pose: view.pose.into(),
                        projection: view.projection,
                        viewport: XrNativeViewport {
                            x,
                            y,
                            width,
                            height,
                        },
                    }
                })
                .collect(),
            texture: frame.texture,
        })
    }

    fn end_frame(&self, queue: *mut std::ffi::c_void, drawn: bool) {
        (self.end_frame)(queue, drawn)
    }
}

#[no_mangle]
pub extern "C" fn canvas_native_webxr_set_headset(headset: CanvasXRHeadset) {
    runtime().lock().set_headset(headset);
}

/// `phase` is 0 down, 1 move, 2 up, 3 cancel; `handedness` an `XrHandedness`. `ray` is a position
/// and a direction, 6 values, or null to leave the pinch where it was. `hand` may be null.
#[no_mangle]
pub unsafe extern "C" fn canvas_native_webxr_headset_pinch(
    pointer: i32,
    phase: u32,
    handedness: u32,
    ray: *const f64,
    hand: *const CanvasXRPose,
) {
    let pinch = (ray as *const [f64; 6]).as_ref().map(|ray| Pinch {
        handedness: XrHandedness::from_code(handedness).unwrap_or(XrHandedness::None),
        ray_origin: [ray[0], ray[1], ray[2]],
        ray_direction: [ray[3], ray[4], ray[5]],
        hand: hand.as_ref().map(|&hand| hand.into()),
    });
    runtime().lock().pinch(pointer, phase, pinch);
}

#[cfg(target_os = "android")]
#[no_mangle]
pub unsafe extern "C" fn canvas_native_webxr_set_activity(
    vm: *mut std::ffi::c_void,
    activity: *mut std::ffi::c_void,
) {
    canvas_webxr::openxr_backend::android::set_activity(vm, activity);
}

#[no_mangle]
pub extern "C" fn canvas_native_webxr_set_screen_angle(degrees: f64) {
    #[cfg(target_os = "android")]
    canvas_webxr::set_screen_angle(degrees);
    #[cfg(not(target_os = "android"))]
    let _ = degrees;
}

/// The backend, and on a second line the OpenXR runtime.
#[no_mangle]
pub extern "C" fn canvas_native_webxr_runtime_info() -> *mut c_char {
    let info = runtime().lock().runtime_info();
    owned(format!(
        "{}\n{}",
        info.backend,
        info.openxr_runtime.unwrap_or_default()
    ))
}

#[no_mangle]
pub extern "C" fn canvas_native_webxr_set_emulated(enabled: bool) {
    runtime().lock().set_emulated(enabled);
}

#[no_mangle]
pub extern "C" fn canvas_native_webxr_is_session_supported(mode: u32) -> bool {
    XrSessionMode::from_code(mode).is_ok_and(|mode| runtime().lock().is_session_supported(mode))
}

#[no_mangle]
pub unsafe extern "C" fn canvas_native_webxr_request_session(
    mode: u32,
    required: u32,
    optional: u32,
    out: *mut f64,
    capacity: usize,
) -> usize {
    let info = XrSessionMode::from_code(mode).and_then(|mode| {
        runtime().lock().request_session(&XrSessionInit {
            mode,
            required: XrFeatures(required),
            optional: XrFeatures(optional),
        })
    });
    checked(info).map_or(0, |info| write(&pack_session(&info), out, capacity))
}

#[no_mangle]
pub extern "C" fn canvas_native_webxr_end_session(session: u32) {
    runtime().lock().end_session(session);
}

/// `inline_vertical_fov` is NaN for none.
#[no_mangle]
pub extern "C" fn canvas_native_webxr_update_render_state(
    session: u32,
    depth_near: f64,
    depth_far: f64,
    inline_vertical_fov: f64,
) -> bool {
    checked(runtime().lock().update_render_state(
        session,
        depth_near,
        depth_far,
        Some(inline_vertical_fov).filter(|fov| !fov.is_nan()),
    ))
    .is_some()
}

#[no_mangle]
pub extern "C" fn canvas_native_webxr_update_target_frame_rate(session: u32, rate: f64) -> f64 {
    checked(runtime().lock().update_target_frame_rate(session, rate)).unwrap_or(0.0)
}

#[no_mangle]
pub unsafe extern "C" fn canvas_native_webxr_bounds_geometry(
    session: u32,
    out: *mut f64,
    capacity: usize,
) -> usize {
    let bounds = runtime().lock().bounds_geometry(session);
    bounds.map_or(0, |bounds| write(&bounds, out, capacity))
}

struct WebGlContext(*mut WebGLState);

impl XrGraphicsContext for WebGlContext {
    fn device(&self) -> XrGraphicsDevice {
        #[cfg(target_os = "windows")]
        return unsafe { &*self.0 }.sync(|_| XrGraphicsDevice::D3D11 {
            device: canvas_core::gpu::gl::angle_d3d11_device_ptr(),
        });
        #[cfg(any(target_os = "android", target_os = "linux"))]
        return unsafe { &*self.0 }.sync(|state| {
            let gl = state.gl_context();
            XrGraphicsDevice::Egl {
                display: gl.egl_display_ptr(),
                config: gl.egl_config_ptr(),
                context: gl.egl_context_ptr(),
            }
        });
        #[cfg(not(any(target_os = "android", target_os = "linux", target_os = "windows")))]
        XrGraphicsDevice::Unshared
    }

    fn id(&self) -> usize {
        self.0 as usize
    }

    fn call(&self, call: &mut dyn FnMut()) {
        unsafe { &*self.0 }.sync(|state| {
            state.make_current();
            call();
            // The runtime may have left another context current.
            #[cfg(any(target_os = "android", target_os = "linux", target_os = "windows"))]
            canvas_core::gpu::gl::invalidate_current_binding();
            state.make_current();
        });
    }
}

impl Drop for WebGlContext {
    fn drop(&mut self) {
        canvas_native_webgl_state_destroy(self.0);
    }
}

unsafe fn write_swapchain(info: Option<XrSwapchainInfo>, out: *mut f64) -> bool {
    let Some(info) = info else {
        return false;
    };
    let values = [info.swapchain_id, info.width, info.height, info.layers].map(f64::from);
    write(&values, out, values.len());
    true
}

/// `context` is what the layer renders with. `out` takes the id, width, height and array layers.
#[no_mangle]
pub unsafe extern "C" fn canvas_native_webxr_create_swapchain(
    session: u32,
    width: u32,
    height: u32,
    context: *mut WebGLState,
    out: *mut f64,
) -> bool {
    let binding = (!context.is_null()).then(|| {
        canvas_native_webgl_state_reference(context);
        XrGraphicsBinding::new(WebGlContext(context))
    });
    let init = XrSwapchainInit {
        width,
        height,
        images: XrSwapchainImages::SideBySide,
    };
    let info = runtime().lock().create_swapchain(session, &init, binding);
    write_swapchain(checked(info), out)
}

/// `create_swapchain` for a WebGPU layer: an array layer of `width` by `height` for each eye. `format`
/// is an `XrColorFormat`, `usage` has GPUTextureUsage bits.
#[no_mangle]
pub unsafe extern "C" fn canvas_native_webxr_create_gpu_swapchain(
    session: u32,
    width: u32,
    height: u32,
    device: *const CanvasGPUDevice,
    format: u32,
    usage: u32,
    out: *mut f64,
) -> bool {
    let create = || {
        let device = device
            .as_ref()
            .map(XrGpuDevice::new)
            .ok_or_else(|| XrError::type_error("An XR layer needs a GPUDevice"))?;
        let format = XrColorFormat::from_code(format)?;
        let init = XrSwapchainInit {
            width,
            height,
            images: XrSwapchainImages::Layered { format, usage },
        };
        let mut runtime = runtime().lock();
        let binding = XrGraphicsBinding::new(device.clone());
        let info = runtime.create_swapchain(session, &init, Some(binding))?;
        let images = runtime.swapchain_images(session, info.swapchain_id);
        device.add_swapchain(&info, images, format, usage);
        Ok(info)
    };
    write_swapchain(checked(create()), out)
}

/// The texture of a WebGPU layer for this frame, whose image `begin_frame` named. Null if there is
/// none. It is destroyed when the frame ends.
#[no_mangle]
pub extern "C" fn canvas_native_webxr_swapchain_texture(
    swapchain: u32,
    image: u32,
) -> *const CanvasGPUTexture {
    frame_texture(swapchain, image).map_or(std::ptr::null(), |texture| {
        Arc::into_raw(Arc::new(texture))
    })
}

#[no_mangle]
pub extern "C" fn canvas_native_webxr_destroy_swapchain(session: u32, swapchain: u32) {
    runtime().lock().destroy_swapchain(session, swapchain);
}

/// Begins a frame and writes it as `canvas_webxr::packed` lays it out. If it didn't fit, get it
/// with `canvas_native_webxr_read_frame`.
#[no_mangle]
pub unsafe extern "C" fn canvas_native_webxr_begin_frame(
    session: u32,
    out: *mut f64,
    capacity: usize,
) -> usize {
    write(runtime().lock().begin_frame_packed(session), out, capacity)
}

#[no_mangle]
pub unsafe extern "C" fn canvas_native_webxr_read_frame(out: *mut f64, capacity: usize) -> usize {
    write(runtime().lock().packed_frame(), out, capacity)
}

#[no_mangle]
pub extern "C" fn canvas_native_webxr_end_frame(session: u32, rendered: bool) {
    runtime().lock().end_frame(session, rendered);
}

/// One profile per line.
#[no_mangle]
pub extern "C" fn canvas_native_webxr_input_profiles(session: u32, source: u32) -> *mut c_char {
    owned(runtime().lock().input_profiles(session, source).join("\n"))
}

#[no_mangle]
pub extern "C" fn canvas_native_webxr_set_inline_orientation(
    session: u32,
    x: f64,
    y: f64,
    z: f64,
    w: f64,
) {
    runtime()
        .lock()
        .set_inline_orientation(session, [x, y, z, w]);
}

/// `x` and `y` go from -1 to 1, right and up. `phase` is 0 down, 1 move, 2 up, 3 cancel.
#[no_mangle]
pub extern "C" fn canvas_native_webxr_touch(
    session: u32,
    pointer: i32,
    phase: u32,
    x: f64,
    y: f64,
) {
    runtime().lock().touch(session, pointer, phase, x, y);
}

/// `pose` is a position and an orientation, 7 values.
#[no_mangle]
pub unsafe extern "C" fn canvas_native_webxr_emulated_set_viewer_pose(
    session: u32,
    pose: *const f64,
) -> bool {
    let [px, py, pz, x, y, z, w] = *(pose as *const [f64; 7]);
    checked(
        runtime()
            .lock()
            .emulated
            .set_viewer_pose(session, [px, py, pz], [x, y, z, w]),
    )
    .is_some()
}

/// `profiles` has one per line. 0 if it failed.
#[no_mangle]
pub unsafe extern "C" fn canvas_native_webxr_emulated_add_input_source(
    session: u32,
    handedness: u32,
    target_ray_mode: u32,
    profiles: *const c_char,
    profiles_length: usize,
) -> u32 {
    let add = || {
        runtime().lock().emulated.add_input_source(
            session,
            XrHandedness::from_code(handedness)?,
            XrTargetRayMode::from_code(target_ray_mode)?,
            text(profiles, profiles_length)
                .lines()
                .map(str::to_owned)
                .collect(),
        )
    };
    checked(add()).unwrap_or(0)
}

#[no_mangle]
pub extern "C" fn canvas_native_webxr_emulated_remove_input_source(session: u32, source: u32) {
    runtime()
        .lock()
        .emulated
        .remove_input_source(session, source);
}

#[no_mangle]
pub extern "C" fn canvas_native_webxr_emulated_trigger_select(
    session: u32,
    source: u32,
    cancelled: bool,
) {
    runtime()
        .lock()
        .emulated
        .trigger_select(session, source, cancelled);
}

#[no_mangle]
pub extern "C" fn canvas_native_webxr_emulated_trigger_squeeze(
    session: u32,
    source: u32,
    cancelled: bool,
) {
    runtime()
        .lock()
        .emulated
        .trigger_squeeze(session, source, cancelled);
}

#[no_mangle]
pub extern "C" fn canvas_native_webxr_emulated_set_visibility(session: u32, state: u32) {
    if let Ok(state) = XrVisibilityState::from_code(state) {
        runtime().lock().emulated.set_visibility(session, state);
    }
}

#[no_mangle]
pub extern "C" fn canvas_native_webxr_emulated_trigger_reset(session: u32) {
    runtime().lock().emulated.trigger_reset(session);
}
