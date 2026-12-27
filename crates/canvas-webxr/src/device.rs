//! Immersive AR on the device's own screen, and its motion sensors, both supplied by the platform
//! code (ARKit and CoreMotion). The canvas is drawn over the camera, so the layer is the canvas's
//! own drawing buffer.

use std::sync::Arc;

use parking_lot::Mutex;

use crate::backend::XrBackend;
use crate::graphics::XrGraphicsBinding;
use crate::math::with_depth_range;
use crate::screen_input::ScreenInput;
use crate::types::{
    XrEnvironmentBlendMode, XrError, XrEye, XrFeatures, XrInteractionMode, XrNativeEvent,
    XrNativeFrame, XrNativePose, XrNativeView, XrNativeViewport, XrSessionInfo, XrSessionInit,
    XrSessionMode, XrSwapchainInfo, XrSwapchainInit, XrVisibilityState,
};

/// The platform's view of the frame about to be drawn.
#[derive(Debug, Clone, Copy)]
pub struct XrArFrame {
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

pub trait XrPlatform: Send + Sync {
    fn ar_supported(&self) -> bool;
    fn start_ar(&self) -> bool;
    fn stop_ar(&self);
    /// None while there is no camera image yet.
    fn ar_frame(&self, width: u32, height: u32, near: f64, far: f64) -> Option<XrArFrame>;
    fn start_motion(&self) -> bool;
    fn stop_motion(&self);
    /// An orientation that turns device axes to a world with z up, and the screen's angle in
    /// degrees.
    fn motion(&self) -> Option<([f64; 4], f64)>;
}

static PLATFORM: Mutex<Option<Arc<dyn XrPlatform>>> = Mutex::new(None);

pub fn set_platform(platform: impl XrPlatform + 'static) {
    *PLATFORM.lock() = Some(Arc::new(platform));
}

pub(crate) fn platform() -> Option<Arc<dyn XrPlatform>> {
    PLATFORM.lock().clone()
}

const FEATURES: XrFeatures = XrFeatures::VIEWER
    .with(XrFeatures::LOCAL)
    .with(XrFeatures::LOCAL_FLOOR)
    .with(XrFeatures::WEBGPU)
    .with(XrFeatures::UNBOUNDED);
/// Until a floor is found: a phone held by someone standing.
const ESTIMATED_FLOOR_OFFSET: f64 = 1.4;

struct Session {
    id: u32,
    size: (u32, u32),
    depth: (f64, f64),
    floor_offset: f64,
    input: ScreenInput,
    events: Vec<XrNativeEvent>,
}

#[derive(Default)]
pub struct DeviceArBackend {
    session: Option<Session>,
}

impl DeviceArBackend {
    fn session(&mut self, id: u32) -> Option<&mut Session> {
        self.session.as_mut().filter(|session| session.id == id)
    }

    pub fn touch(&mut self, session_id: u32, pointer: i32, phase: u32, x: f64, y: f64) {
        if let Some(session) = self.session(session_id) {
            session.input.touch(pointer, phase, x, y);
        }
    }
}

impl XrBackend for DeviceArBackend {
    fn is_session_supported(&mut self, mode: XrSessionMode) -> bool {
        mode == XrSessionMode::ImmersiveAr
            && platform().is_some_and(|platform| platform.ar_supported())
    }

    fn request_session(
        &mut self,
        session_id: u32,
        init: &XrSessionInit,
    ) -> Result<XrSessionInfo, XrError> {
        let features = init.enable(FEATURES)?;
        if !platform().is_some_and(|platform| platform.start_ar()) {
            return Err(XrError::not_supported("AR is not available"));
        }
        self.session = Some(Session {
            id: session_id,
            size: (1, 1),
            depth: (0.1, 1000.0),
            floor_offset: ESTIMATED_FLOOR_OFFSET,
            input: ScreenInput::default(),
            events: Vec::new(),
        });
        Ok(XrSessionInfo {
            session_id,
            environment_blend_mode: XrEnvironmentBlendMode::AlphaBlend,
            interaction_mode: XrInteractionMode::ScreenSpace,
            visibility_state: XrVisibilityState::Visible,
            features,
            recommended_width: 1,
            recommended_height: 1,
            renders_to_canvas: true,
            frame_rate: None,
            supported_frame_rates: Vec::new(),
        })
    }

    fn end_session(&mut self, session_id: u32) {
        if self.session(session_id).is_some() {
            self.session = None;
            if let Some(platform) = platform() {
                platform.stop_ar();
            }
        }
    }

    fn update_render_state(
        &mut self,
        session_id: u32,
        depth_near: f64,
        depth_far: f64,
        _inline_vertical_fov: Option<f64>,
    ) -> Result<(), XrError> {
        if let Some(session) = self.session(session_id) {
            session.depth = (depth_near, depth_far);
        }
        Ok(())
    }

    /// Only records the canvas's size: there is no swapchain.
    fn create_swapchain(
        &mut self,
        session_id: u32,
        swapchain_id: u32,
        init: &XrSwapchainInit,
        _binding: Option<XrGraphicsBinding>,
    ) -> Result<XrSwapchainInfo, XrError> {
        let session = self
            .session(session_id)
            .ok_or_else(|| XrError::invalid_state("The XRSession has ended"))?;
        session.size = (init.width.max(1), init.height.max(1));
        Ok(XrSwapchainInfo {
            swapchain_id,
            width: session.size.0,
            height: session.size.1,
            layers: 1,
        })
    }

    fn begin_frame(&mut self, session_id: u32) -> Option<XrNativeFrame> {
        let session = self.session(session_id)?;
        let (width, height) = session.size;
        let ar = platform()?.ar_frame(width, height, session.depth.0, session.depth.1)?;
        if ar.floor_offset.is_finite() {
            session.floor_offset = ar.floor_offset;
        }
        let (near, far) = session.depth;
        let mut frame = XrNativeFrame {
            predicted_display_time: ar.time,
            should_render: true,
            visibility_state: XrVisibilityState::Visible,
            viewer_pose: (ar.tracking > 0).then_some(XrNativePose {
                position: ar.position,
                orientation: ar.orientation,
                emulated_position: ar.tracking == 1,
                velocity: None,
            }),
            floor_offset_y: session.floor_offset,
            views: vec![XrNativeView {
                eye: XrEye::None,
                position: ar.position,
                orientation: ar.orientation,
                projection_matrix: with_depth_range(ar.projection, near, far),
                viewport: XrNativeViewport {
                    x: 0,
                    y: 0,
                    width,
                    height,
                },
                recommended_viewport_scale: None,
            }],
            input_sources: Vec::new(),
            color_texture: 0,
            color_texture_d3d11: 0,
        };
        session.input.update(&mut frame, &mut session.events);
        Some(frame)
    }

    fn poll_events(&mut self, session_id: u32, events: &mut Vec<XrNativeEvent>) {
        if let Some(session) = self.session(session_id) {
            events.append(&mut session.events);
        }
    }

    fn input_profiles(&self, _session_id: u32, _source_id: u32) -> Vec<String> {
        vec!["generic-touchscreen".to_owned()]
    }
}
