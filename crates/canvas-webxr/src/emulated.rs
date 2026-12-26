use std::collections::{HashMap, VecDeque};
use std::f64::consts::FRAC_PI_2;
use std::time::Instant;

use crate::backend::XrBackend;
use crate::math::{normalize_quat, perspective_asymmetric, perspective_symmetric, RigidTransform};
use crate::types::{
    XrEnvironmentBlendMode, XrError, XrEye, XrGraphicsBinding, XrHandedness, XrInteractionMode,
    XrNativeEvent, XrNativeFrame, XrNativeGamepad, XrNativeGamepadButton, XrNativeInputSource,
    XrNativePose, XrNativeView, XrNativeViewport, XrSessionInfo, XrSessionMode, XrSwapchainInfo,
    XrTargetRayMode, XrVisibilityState,
};

const SUPPORTED_FRAME_RATES: [f64; 3] = [72.0, 90.0, 120.0];
const DEFAULT_FRAME_RATE: f64 = 90.0;
const DEFAULT_STEREO_WIDTH: u32 = 2048;
const DEFAULT_STEREO_HEIGHT: u32 = 1024;
const HALF_IPD_METERS: f64 = 0.032; // 64mm IPD
const FLOOR_EYE_HEIGHT: f64 = 1.6;

struct EmulatedSwapchain {
    width: u32,
    height: u32,
    _sample_count: u32,
    image_index: u32,
}

struct EmulatedInputSource {
    id: u32,
    handedness: XrHandedness,
    target_ray_mode: XrTargetRayMode,
    profiles: Vec<String>,
    select_pressed: bool,
    squeeze_pressed: bool,
}

struct EmulatedSession {
    mode: XrSessionMode,
    visibility_state: XrVisibilityState,
    enabled_features: Vec<String>,
    depth_near: f64,
    depth_far: f64,
    inline_vertical_fov: f64,
    frame_rate: f64,
    viewer_transform: RigidTransform,
    width: u32,
    height: u32,
    swapchains: HashMap<u32, EmulatedSwapchain>,
    active_swapchain: Option<u32>,
    input_sources: Vec<EmulatedInputSource>,
    next_source_id: u32,
    events: VecDeque<XrNativeEvent>,
    started_at: Instant,
    frame_counter: u64,
}

/// Deterministic software WebXR backend compiled on ALL targets.
/// OFF by default; enabled ONLY when `NSC_WEBXR_EMULATED=1` or `xr_set_emulated(true)`.
pub struct EmulatedXrBackend {
    sessions: HashMap<u32, EmulatedSession>,
}

impl Default for EmulatedXrBackend {
    fn default() -> Self {
        Self::new()
    }
}

impl EmulatedXrBackend {
    pub fn new() -> Self {
        Self {
            sessions: HashMap::new(),
        }
    }

    fn is_supported_feature(feature: &str) -> bool {
        matches!(
            feature,
            "viewer" | "local" | "local-floor" | "bounded-floor" | "unbounded"
        )
    }

    pub fn set_viewer_pose(
        &mut self,
        session_id: u32,
        pos: [f64; 3],
        ori: [f64; 4],
    ) -> Result<(), XrError> {
        let session = self
            .sessions
            .get_mut(&session_id)
            .ok_or_else(|| XrError::invalid_state("Emulated session not found"))?;
        session.viewer_transform = RigidTransform::new(pos, ori)?;
        Ok(())
    }

    pub fn add_input_source(
        &mut self,
        session_id: u32,
        handedness: XrHandedness,
        target_ray_mode: XrTargetRayMode,
        profiles: Vec<String>,
    ) -> Result<u32, XrError> {
        let session = self
            .sessions
            .get_mut(&session_id)
            .ok_or_else(|| XrError::invalid_state("Emulated session not found"))?;
        let id = session.next_source_id;
        session.next_source_id += 1;
        session.input_sources.push(EmulatedInputSource {
            id,
            handedness,
            target_ray_mode,
            profiles,
            select_pressed: false,
            squeeze_pressed: false,
        });
        session
            .events
            .push_back(XrNativeEvent::input_sources_change(vec![id], Vec::new()));
        Ok(id)
    }

    pub fn remove_input_source(&mut self, session_id: u32, source_id: u32) {
        let Some(session) = self.sessions.get_mut(&session_id) else {
            return;
        };
        let before = session.input_sources.len();
        session.input_sources.retain(|s| s.id != source_id);
        if session.input_sources.len() != before {
            session
                .events
                .push_back(XrNativeEvent::input_sources_change(
                    Vec::new(),
                    vec![source_id],
                ));
        }
    }

    pub fn trigger_select(&mut self, session_id: u32, source_id: u32, cancelled: bool) {
        let Some(session) = self.sessions.get_mut(&session_id) else {
            return;
        };
        if let Some(src) = session.input_sources.iter_mut().find(|s| s.id == source_id) {
            src.select_pressed = !cancelled;
            session
                .events
                .push_back(XrNativeEvent::input_action("selectstart", source_id));
            if !cancelled {
                session
                    .events
                    .push_back(XrNativeEvent::input_action("select", source_id));
            }
            session
                .events
                .push_back(XrNativeEvent::input_action("selectend", source_id));
            src.select_pressed = false;
        }
    }

    pub fn trigger_squeeze(&mut self, session_id: u32, source_id: u32, cancelled: bool) {
        let Some(session) = self.sessions.get_mut(&session_id) else {
            return;
        };
        if let Some(src) = session.input_sources.iter_mut().find(|s| s.id == source_id) {
            src.squeeze_pressed = !cancelled;
            session
                .events
                .push_back(XrNativeEvent::input_action("squeezestart", source_id));
            if !cancelled {
                session
                    .events
                    .push_back(XrNativeEvent::input_action("squeeze", source_id));
            }
            session
                .events
                .push_back(XrNativeEvent::input_action("squeezeend", source_id));
            src.squeeze_pressed = false;
        }
    }

    pub fn set_visibility(&mut self, session_id: u32, state: XrVisibilityState) {
        let Some(session) = self.sessions.get_mut(&session_id) else {
            return;
        };
        if session.visibility_state != state {
            session.visibility_state = state;
            session
                .events
                .push_back(XrNativeEvent::visibility_change(state));
        }
    }

    pub fn trigger_reset(&mut self, session_id: u32) {
        let Some(session) = self.sessions.get_mut(&session_id) else {
            return;
        };
        session
            .events
            .push_back(XrNativeEvent::reset(Some("local-floor")));
    }

    fn build_input_sources(session: &EmulatedSession) -> Vec<XrNativeInputSource> {
        session
            .input_sources
            .iter()
            .map(|src| {
                let side_x = match src.handedness {
                    XrHandedness::Left => -0.25,
                    XrHandedness::Right => 0.25,
                    XrHandedness::None => 0.0,
                };
                let ray_local = RigidTransform {
                    position: [side_x, -0.2, -0.45],
                    orientation: [0.0, 0.0, 0.0, 1.0],
                };
                let ray_world = session.viewer_transform.mul(&ray_local);
                let grip_local = RigidTransform {
                    position: [side_x, -0.22, -0.4],
                    orientation: [0.0, 0.0, 0.0, 1.0],
                };
                let grip_world = session.viewer_transform.mul(&grip_local);

                let grip_pose = match src.target_ray_mode {
                    XrTargetRayMode::TrackedPointer => Some(XrNativePose {
                        position: grip_world.position,
                        orientation: grip_world.orientation,
                        emulated_position: false,
                        linear_velocity: None,
                        angular_velocity: None,
                    }),
                    _ => None,
                };

                let gamepad = match src.target_ray_mode {
                    XrTargetRayMode::TrackedPointer => Some(XrNativeGamepad {
                        connected: true,
                        buttons: vec![
                            XrNativeGamepadButton {
                                pressed: src.select_pressed,
                                touched: src.select_pressed,
                                value: if src.select_pressed { 1.0 } else { 0.0 },
                            },
                            XrNativeGamepadButton {
                                pressed: src.squeeze_pressed,
                                touched: src.squeeze_pressed,
                                value: if src.squeeze_pressed { 1.0 } else { 0.0 },
                            },
                            XrNativeGamepadButton {
                                pressed: false,
                                touched: false,
                                value: 0.0,
                            },
                            XrNativeGamepadButton {
                                pressed: false,
                                touched: false,
                                value: 0.0,
                            },
                        ],
                        axes: vec![0.0, 0.0, 0.0, 0.0],
                    }),
                    _ => None,
                };

                XrNativeInputSource {
                    id: src.id,
                    handedness: src.handedness.as_str().to_string(),
                    target_ray_mode: src.target_ray_mode.as_str().to_string(),
                    profiles: src.profiles.clone(),
                    target_ray_pose: Some(XrNativePose {
                        position: ray_world.position,
                        orientation: ray_world.orientation,
                        emulated_position: false,
                        linear_velocity: None,
                        angular_velocity: None,
                    }),
                    grip_pose,
                    gamepad,
                }
            })
            .collect()
    }
}

impl XrBackend for EmulatedXrBackend {
    fn name(&self) -> &'static str {
        "emulated"
    }

    fn is_session_supported(&mut self, _mode: XrSessionMode) -> bool {
        true
    }

    fn request_session(
        &mut self,
        session_id: u32,
        mode: XrSessionMode,
        required_features: &[String],
        optional_features: &[String],
        graphics_binding: Option<&XrGraphicsBinding>,
    ) -> Result<XrSessionInfo, XrError> {
        let mut enabled = if mode.is_immersive() {
            vec!["viewer".to_string(), "local".to_string()]
        } else {
            vec!["viewer".to_string()]
        };

        for feat in required_features {
            if !Self::is_supported_feature(feat) {
                return Err(XrError::not_supported(format!(
                    "Emulated XR backend does not support required feature '{feat}'"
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

        let (blend_mode, interaction_mode, default_w, default_h) = match mode {
            XrSessionMode::Inline => (
                XrEnvironmentBlendMode::Opaque,
                XrInteractionMode::ScreenSpace,
                1280,
                720,
            ),
            XrSessionMode::ImmersiveVr => (
                XrEnvironmentBlendMode::Opaque,
                XrInteractionMode::WorldSpace,
                DEFAULT_STEREO_WIDTH,
                DEFAULT_STEREO_HEIGHT,
            ),
            XrSessionMode::ImmersiveAr => (
                XrEnvironmentBlendMode::AlphaBlend,
                XrInteractionMode::WorldSpace,
                DEFAULT_STEREO_WIDTH,
                DEFAULT_STEREO_HEIGHT,
            ),
        };

        let width = graphics_binding
            .and_then(|b| b.width)
            .unwrap_or(default_w)
            .max(2);
        let height = graphics_binding
            .and_then(|b| b.height)
            .unwrap_or(default_h)
            .max(1);

        let frame_rate = if mode.is_immersive() {
            Some(DEFAULT_FRAME_RATE)
        } else {
            None
        };
        let supported_frame_rates = if mode.is_immersive() {
            Some(SUPPORTED_FRAME_RATES.to_vec())
        } else {
            None
        };

        self.sessions.insert(
            session_id,
            EmulatedSession {
                mode,
                visibility_state: XrVisibilityState::Visible,
                enabled_features: enabled.clone(),
                depth_near: 0.1,
                depth_far: 1000.0,
                inline_vertical_fov: FRAC_PI_2,
                frame_rate: DEFAULT_FRAME_RATE,
                viewer_transform: RigidTransform::identity(),
                width,
                height,
                swapchains: HashMap::new(),
                active_swapchain: None,
                input_sources: Vec::new(),
                next_source_id: 1,
                events: VecDeque::new(),
                started_at: Instant::now(),
                frame_counter: 0,
            },
        );

        Ok(XrSessionInfo {
            session_id,
            mode: mode.as_str().to_string(),
            environment_blend_mode: blend_mode.as_str().to_string(),
            interaction_mode: interaction_mode.as_str().to_string(),
            visibility_state: XrVisibilityState::Visible.as_str().to_string(),
            enabled_features: enabled,
            recommended_width: width,
            recommended_height: height,
            frame_rate,
            supported_frame_rates,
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
            .ok_or_else(|| XrError::invalid_state("Emulated session not found"))?;
        if depth_near.is_finite() && depth_near > 0.0 {
            session.depth_near = depth_near;
        }
        if depth_far > session.depth_near {
            session.depth_far = depth_far;
        }
        if let Some(fov) = inline_vertical_fov {
            if session.mode.is_immersive() {
                return Err(XrError::invalid_state(
                    "inlineVerticalFieldOfView cannot be set on an immersive session",
                ));
            }
            if fov.is_finite() && fov > 0.0 && fov < std::f64::consts::PI {
                session.inline_vertical_fov = fov;
            }
        }
        Ok(())
    }

    fn update_target_frame_rate(&mut self, session_id: u32, rate: f64) -> Result<f64, XrError> {
        let session = self
            .sessions
            .get_mut(&session_id)
            .ok_or_else(|| XrError::invalid_state("Emulated session not found"))?;
        if !session.mode.is_immersive() {
            return Err(XrError::invalid_state(
                "updateTargetFrameRate is not supported on inline sessions",
            ));
        }
        let matched = SUPPORTED_FRAME_RATES
            .iter()
            .copied()
            .find(|&supported| (supported - rate).abs() < 0.5)
            .ok_or_else(|| {
                XrError::invalid_state(format!(
                    "Requested frame rate {rate} is not in supportedFrameRates"
                ))
            })?;
        session.frame_rate = matched;
        session
            .events
            .push_back(XrNativeEvent::frame_rate_change(matched));
        Ok(matched)
    }

    fn get_bounds_geometry(&self, session_id: u32) -> Option<Vec<f64>> {
        let session = self.sessions.get(&session_id)?;
        if !session
            .enabled_features
            .iter()
            .any(|f| f == "bounded-floor")
        {
            return None;
        }
        // 4-corner clockwise 2m x 2m polygon on Y=0 plane: (x, y, z, w) per vertex
        Some(vec![
            -1.0, 0.0, -1.0, 1.0, // front-left
            1.0, 0.0, -1.0, 1.0, // front-right
            1.0, 0.0, 1.0, 1.0, // back-right
            -1.0, 0.0, 1.0, 1.0, // back-left
        ])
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
        let session = self
            .sessions
            .get_mut(&session_id)
            .ok_or_else(|| XrError::invalid_state("Emulated session not found"))?;
        let w = width.max(2);
        let h = height.max(1);
        let sc = sample_count.max(1);
        session.swapchains.insert(
            swapchain_id,
            EmulatedSwapchain {
                width: w,
                height: h,
                _sample_count: sc,
                image_index: 0,
            },
        );
        session.active_swapchain = Some(swapchain_id);
        Ok(XrSwapchainInfo {
            swapchain_id,
            width: w,
            height: h,
            sample_count: sc,
            color_texture: 0,
            depth_texture: 0,
            native_handle: 0.0,
        })
    }

    fn destroy_swapchain(&mut self, session_id: u32, swapchain_id: u32) {
        if let Some(session) = self.sessions.get_mut(&session_id) {
            session.swapchains.remove(&swapchain_id);
            if session.active_swapchain == Some(swapchain_id) {
                session.active_swapchain = session.swapchains.keys().copied().next();
            }
        }
    }

    fn begin_frame(&mut self, session_id: u32) -> Option<XrNativeFrame> {
        let session = self.sessions.get_mut(&session_id)?;
        session.frame_counter += 1;

        let elapsed_ms = session.started_at.elapsed().as_secs_f64() * 1000.0;
        let predicted_ms = elapsed_ms + (1000.0 / session.frame_rate);

        let (fb_w, fb_h, img_idx) = if let Some(sc_id) = session.active_swapchain {
            if let Some(sc) = session.swapchains.get_mut(&sc_id) {
                let idx = sc.image_index;
                sc.image_index = (sc.image_index + 1) % 3;
                (sc.width, sc.height, Some(idx))
            } else {
                (session.width, session.height, None)
            }
        } else {
            (session.width, session.height, None)
        };

        if session.visibility_state == XrVisibilityState::Hidden {
            return Some(XrNativeFrame {
                predicted_display_time: predicted_ms,
                should_render: false,
                visibility_state: XrVisibilityState::Hidden.as_str().to_string(),
                viewer_pose: None,
                floor_offset_y: FLOOR_EYE_HEIGHT,
                views: Vec::new(),
                input_sources: Self::build_input_sources(session),
                swapchain_image_index: img_idx,
                color_texture: 0,
                color_texture_native_handle: 0,
            });
        }

        let viewer_pose = XrNativePose {
            position: session.viewer_transform.position,
            orientation: session.viewer_transform.orientation,
            emulated_position: !session.mode.is_immersive(),
            linear_velocity: None,
            angular_velocity: None,
        };

        let views = if session.mode.is_immersive() {
            let half_w = (fb_w / 2).max(1);
            let left_offset = RigidTransform {
                position: [-HALF_IPD_METERS, 0.0, 0.0],
                orientation: [0.0, 0.0, 0.0, 1.0],
            };
            let right_offset = RigidTransform {
                position: [HALF_IPD_METERS, 0.0, 0.0],
                orientation: [0.0, 0.0, 0.0, 1.0],
            };
            let left_pose = session.viewer_transform.mul(&left_offset);
            let right_pose = session.viewer_transform.mul(&right_offset);

            // Asymmetric stereo frustum matching typical HMD optics (wider temporal than nasal FOV)
            let left_proj = perspective_asymmetric(
                -0.82,
                0.72,
                0.78,
                -0.78,
                session.depth_near,
                session.depth_far,
            );
            let right_proj = perspective_asymmetric(
                -0.72,
                0.82,
                0.78,
                -0.78,
                session.depth_near,
                session.depth_far,
            );

            vec![
                XrNativeView {
                    eye: XrEye::Left.as_str().to_string(),
                    position: left_pose.position,
                    orientation: left_pose.orientation,
                    projection_matrix: left_proj,
                    viewport: XrNativeViewport {
                        x: 0,
                        y: 0,
                        width: half_w,
                        height: fb_h,
                    },
                    recommended_viewport_scale: Some(1.0),
                },
                XrNativeView {
                    eye: XrEye::Right.as_str().to_string(),
                    position: right_pose.position,
                    orientation: right_pose.orientation,
                    projection_matrix: right_proj,
                    viewport: XrNativeViewport {
                        x: half_w,
                        y: 0,
                        width: fb_w - half_w,
                        height: fb_h,
                    },
                    recommended_viewport_scale: Some(1.0),
                },
            ]
        } else {
            let aspect = fb_w as f64 / fb_h.max(1) as f64;
            let proj = perspective_symmetric(
                session.inline_vertical_fov,
                aspect,
                session.depth_near,
                session.depth_far,
            );
            vec![XrNativeView {
                eye: XrEye::None.as_str().to_string(),
                position: session.viewer_transform.position,
                orientation: session.viewer_transform.orientation,
                projection_matrix: proj,
                viewport: XrNativeViewport {
                    x: 0,
                    y: 0,
                    width: fb_w,
                    height: fb_h,
                },
                recommended_viewport_scale: None,
            }]
        };

        Some(XrNativeFrame {
            predicted_display_time: predicted_ms,
            should_render: true,
            visibility_state: session.visibility_state.as_str().to_string(),
            viewer_pose: Some(viewer_pose),
            floor_offset_y: FLOOR_EYE_HEIGHT,
            views,
            input_sources: Self::build_input_sources(session),
            swapchain_image_index: img_idx,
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
                session.viewer_transform.orientation = q;
            }
        }
    }
}
