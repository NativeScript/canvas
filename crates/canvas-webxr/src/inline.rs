use std::collections::{HashMap, VecDeque};
use std::f64::consts::FRAC_PI_2;
use std::time::Instant;

use crate::backend::XrBackend;
use crate::math::{normalize_quat, perspective_symmetric};
use crate::types::{
    XrEnvironmentBlendMode, XrError, XrEye, XrGraphicsBinding, XrInteractionMode, XrNativeEvent,
    XrNativeFrame, XrNativePose, XrNativeView, XrNativeViewport, XrSessionInfo, XrSessionMode,
    XrSwapchainInfo, XrVisibilityState,
};

struct InlineSession {
    depth_near: f64,
    depth_far: f64,
    inline_vertical_fov: f64,
    width: u32,
    height: u32,
    orientation: [f64; 4],
    events: VecDeque<XrNativeEvent>,
    started_at: Instant,
}

/// Platform-agnostic WebXR `'inline'` backend compiled on ALL targets.
/// Never claims `'immersive-vr'` or `'immersive-ar'`.
pub struct InlineBackend {
    sessions: HashMap<u32, InlineSession>,
}

impl Default for InlineBackend {
    fn default() -> Self {
        Self::new()
    }
}

impl InlineBackend {
    pub fn new() -> Self {
        Self {
            sessions: HashMap::new(),
        }
    }

    fn is_supported_feature(feature: &str) -> bool {
        matches!(feature, "viewer" | "local")
    }
}

impl XrBackend for InlineBackend {
    fn name(&self) -> &'static str {
        "inline"
    }

    fn is_session_supported(&mut self, mode: XrSessionMode) -> bool {
        matches!(mode, XrSessionMode::Inline)
    }

    fn request_session(
        &mut self,
        session_id: u32,
        mode: XrSessionMode,
        required_features: &[String],
        optional_features: &[String],
        graphics_binding: Option<&XrGraphicsBinding>,
    ) -> Result<XrSessionInfo, XrError> {
        if mode != XrSessionMode::Inline {
            return Err(XrError::not_supported(format!(
                "Inline backend does not support session mode '{}'",
                mode.as_str()
            )));
        }

        let mut enabled = vec!["viewer".to_string()];

        for feat in required_features {
            if !Self::is_supported_feature(feat) {
                return Err(XrError::not_supported(format!(
                    "Inline session does not support required feature '{feat}'"
                )));
            }
            if !enabled.iter().any(|e| e == feat) {
                enabled.push(feat.clone());
            }
        }

        for feat in optional_features {
            if Self::is_supported_feature(feat) && !enabled.iter().any(|e| e == feat) {
                enabled.push(feat.clone());
            }
        }

        let width = graphics_binding.and_then(|b| b.width).unwrap_or(1280).max(1);
        let height = graphics_binding.and_then(|b| b.height).unwrap_or(720).max(1);

        self.sessions.insert(
            session_id,
            InlineSession {
                depth_near: 0.1,
                depth_far: 1000.0,
                inline_vertical_fov: FRAC_PI_2,
                width,
                height,
                orientation: [0.0, 0.0, 0.0, 1.0],
                events: VecDeque::new(),
                started_at: Instant::now(),
            },
        );

        Ok(XrSessionInfo {
            session_id,
            mode: XrSessionMode::Inline.as_str().to_string(),
            environment_blend_mode: XrEnvironmentBlendMode::Opaque.as_str().to_string(),
            interaction_mode: XrInteractionMode::ScreenSpace.as_str().to_string(),
            visibility_state: XrVisibilityState::Visible.as_str().to_string(),
            enabled_features: enabled,
            recommended_width: width,
            recommended_height: height,
            frame_rate: None,
            supported_frame_rates: None,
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
        let session = self
            .sessions
            .get_mut(&session_id)
            .ok_or_else(|| XrError::invalid_state("Inline session not found"))?;
        if depth_near.is_finite() && depth_near > 0.0 {
            session.depth_near = depth_near;
        }
        if depth_far > session.depth_near {
            session.depth_far = depth_far;
        }
        if let Some(fov) = inline_vertical_fov {
            if fov.is_finite() && fov > 0.0 && fov < std::f64::consts::PI {
                session.inline_vertical_fov = fov;
            }
        }
        Ok(())
    }

    fn update_target_frame_rate(&mut self, _session_id: u32, _rate: f64) -> Result<f64, XrError> {
        Err(XrError::invalid_state(
            "updateTargetFrameRate is not supported on inline sessions",
        ))
    }

    fn get_bounds_geometry(&self, _session_id: u32) -> Option<Vec<f64>> {
        None
    }

    fn create_swapchain(
        &mut self,
        session_id: u32,
        swapchain_id: u32,
        width: u32,
        height: u32,
        sample_count: u32,
        _depth: bool,
        _stencil: bool,
        _alpha: bool,
    ) -> Result<XrSwapchainInfo, XrError> {
        if let Some(session) = self.sessions.get_mut(&session_id) {
            if width > 0 {
                session.width = width;
            }
            if height > 0 {
                session.height = height;
            }
        }
        Ok(XrSwapchainInfo {
            swapchain_id,
            width: width.max(1),
            height: height.max(1),
            sample_count: sample_count.max(1),
            color_texture: 0,
            depth_texture: 0,
            native_handle: 0.0,
        })
    }

    fn destroy_swapchain(&mut self, _session_id: u32, _swapchain_id: u32) {}

    fn begin_frame(&mut self, session_id: u32) -> Option<XrNativeFrame> {
        let session = self.sessions.get(&session_id)?;
        let elapsed_ms = session.started_at.elapsed().as_secs_f64() * 1000.0;
        let aspect = session.width as f64 / session.height.max(1) as f64;
        let proj = perspective_symmetric(
            session.inline_vertical_fov,
            aspect,
            session.depth_near,
            session.depth_far,
        );

        let viewer_pose = XrNativePose {
            position: [0.0, 0.0, 0.0],
            orientation: session.orientation,
            emulated_position: true,
            linear_velocity: None,
            angular_velocity: None,
        };

        let view = XrNativeView {
            eye: XrEye::None.as_str().to_string(),
            position: [0.0, 0.0, 0.0],
            orientation: session.orientation,
            projection_matrix: proj,
            viewport: XrNativeViewport {
                x: 0,
                y: 0,
                width: session.width,
                height: session.height,
            },
            recommended_viewport_scale: None,
        };

        Some(XrNativeFrame {
            predicted_display_time: elapsed_ms,
            should_render: true,
            visibility_state: XrVisibilityState::Visible.as_str().to_string(),
            viewer_pose: Some(viewer_pose),
            floor_offset_y: 0.0,
            views: vec![view],
            input_sources: Vec::new(),
            swapchain_image_index: None,
            color_texture: 0,
            color_texture_native_handle: 0,
        })
    }

    fn end_frame(&mut self, _session_id: u32, _swapchain_id: u32) {}

    fn poll_events(&mut self, session_id: u32) -> Vec<XrNativeEvent> {
        let Some(session) = self.sessions.get_mut(&session_id) else {
            return Vec::new();
        };
        session.events.drain(..).collect()
    }

    fn set_inline_orientation(&mut self, session_id: u32, quat: [f64; 4]) {
        if let Some(session) = self.sessions.get_mut(&session_id) {
            if let Ok(q) = normalize_quat(quat) {
                session.orientation = q;
            }
        }
    }
}
