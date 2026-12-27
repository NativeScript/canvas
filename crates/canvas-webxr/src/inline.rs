//! `inline` sessions, which every platform has: one mono view of the canvas, turned by the device's
//! sensors when the session has a `local` space.

use std::collections::HashMap;
use std::f64::consts::{FRAC_PI_2, PI};
use std::time::Instant;

use crate::backend::XrBackend;
use crate::graphics::XrGraphicsBinding;
use crate::math::{normalize_quat, perspective_symmetric};
use crate::orientation::DeviceOrientation;
use crate::screen_input::ScreenInput;
use crate::types::{
    XrEnvironmentBlendMode, XrError, XrEye, XrFeatures, XrInteractionMode, XrNativeEvent,
    XrNativeFrame, XrNativePose, XrNativeView, XrNativeViewport, XrSessionInfo, XrSessionInit,
    XrSessionMode, XrSwapchainInfo, XrSwapchainInit, XrVisibilityState,
};

struct InlineSession {
    depth_near: f64,
    depth_far: f64,
    vertical_fov: f64,
    width: u32,
    height: u32,
    orientation: [f64; 4],
    sensors: Option<DeviceOrientation>,
    input: ScreenInput,
    events: Vec<XrNativeEvent>,
    started_at: Instant,
}

#[derive(Default)]
pub struct InlineBackend {
    sessions: HashMap<u32, InlineSession>,
}

impl InlineBackend {
    pub fn touch(&mut self, session_id: u32, pointer: i32, phase: u32, x: f64, y: f64) {
        if let Some(session) = self.sessions.get_mut(&session_id) {
            session.input.touch(pointer, phase, x, y);
        }
    }

    fn session(&mut self, session_id: u32) -> Result<&mut InlineSession, XrError> {
        self.sessions
            .get_mut(&session_id)
            .ok_or_else(|| XrError::invalid_state("The XRSession has ended"))
    }
}

impl XrBackend for InlineBackend {
    fn is_session_supported(&mut self, mode: XrSessionMode) -> bool {
        mode == XrSessionMode::Inline
    }

    fn request_session(
        &mut self,
        session_id: u32,
        init: &XrSessionInit,
    ) -> Result<XrSessionInfo, XrError> {
        let features = init.enable(XrFeatures::VIEWER.with(XrFeatures::LOCAL))?;
        let sensors = features
            .contains(XrFeatures::LOCAL)
            .then(DeviceOrientation::start)
            .flatten();
        let (width, height) = (1280, 720);
        self.sessions.insert(
            session_id,
            InlineSession {
                depth_near: 0.1,
                depth_far: 1000.0,
                vertical_fov: FRAC_PI_2,
                width,
                height,
                orientation: [0.0, 0.0, 0.0, 1.0],
                sensors,
                input: ScreenInput::default(),
                events: Vec::new(),
                started_at: Instant::now(),
            },
        );
        Ok(XrSessionInfo {
            session_id,
            environment_blend_mode: XrEnvironmentBlendMode::Opaque,
            interaction_mode: XrInteractionMode::ScreenSpace,
            visibility_state: XrVisibilityState::Visible,
            features,
            recommended_width: width,
            recommended_height: height,
            renders_to_canvas: true,
            frame_rate: None,
            supported_frame_rates: Vec::new(),
        })
    }

    fn end_session(&mut self, session_id: u32) {
        self.sessions.remove(&session_id);
    }

    fn update_render_state(
        &mut self,
        session_id: u32,
        depth_near: f64,
        depth_far: f64,
        inline_vertical_fov: Option<f64>,
    ) -> Result<(), XrError> {
        let session = self.session(session_id)?;
        if depth_near.is_finite() && depth_near > 0.0 {
            session.depth_near = depth_near;
        }
        if depth_far > session.depth_near {
            session.depth_far = depth_far;
        }
        if let Some(fov) = inline_vertical_fov.filter(|&fov| fov > 0.0 && fov < PI) {
            session.vertical_fov = fov;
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
        let session = self.session(session_id)?;
        session.width = init.width.max(1);
        session.height = init.height.max(1);
        Ok(XrSwapchainInfo {
            swapchain_id,
            width: session.width,
            height: session.height,
            layers: 1,
        })
    }

    fn begin_frame(&mut self, session_id: u32) -> Option<XrNativeFrame> {
        let session = self.sessions.get_mut(&session_id)?;
        if let Some(orientation) = session.sensors.as_mut().and_then(DeviceOrientation::latest) {
            session.orientation = orientation;
        }
        let (width, height) = (session.width, session.height);
        let mut frame = XrNativeFrame {
            predicted_display_time: session.started_at.elapsed().as_secs_f64() * 1000.0,
            should_render: true,
            visibility_state: XrVisibilityState::Visible,
            viewer_pose: Some(XrNativePose {
                position: [0.0; 3],
                orientation: session.orientation,
                emulated_position: true,
                velocity: None,
            }),
            floor_offset_y: 0.0,
            views: vec![XrNativeView {
                eye: XrEye::None,
                position: [0.0; 3],
                orientation: session.orientation,
                projection_matrix: perspective_symmetric(
                    session.vertical_fov,
                    width as f64 / height as f64,
                    session.depth_near,
                    session.depth_far,
                ),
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
        if let Some(session) = self.sessions.get_mut(&session_id) {
            events.append(&mut session.events);
        }
    }

    fn input_profiles(&self, _session_id: u32, _source_id: u32) -> Vec<String> {
        vec!["generic-touchscreen".to_owned()]
    }

    /// Takes over from the sensors.
    fn set_inline_orientation(&mut self, session_id: u32, orientation: [f64; 4]) {
        if let Ok(session) = self.session(session_id) {
            if let Ok(orientation) = normalize_quat(orientation) {
                session.sensors = None;
                session.orientation = orientation;
            }
        }
    }
}
