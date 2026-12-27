//! A software headset for tests, on every platform. Off unless `NSC_WEBXR_EMULATED=1` or
//! `set_emulated(true)`.

use std::collections::HashMap;
use std::f64::consts::FRAC_PI_2;
use std::time::Instant;

use crate::backend::XrBackend;
use crate::graphics::XrGraphicsBinding;
use crate::math::{normalize_quat, perspective_asymmetric, perspective_symmetric, RigidTransform};
use crate::types::{
    XrEnvironmentBlendMode, XrError, XrEventKind, XrEye, XrFeatures, XrHandedness,
    XrInteractionMode, XrNativeEvent, XrNativeFrame, XrNativeGamepad, XrNativeGamepadButton,
    XrNativeInputSource, XrNativePose, XrNativeView, XrNativeViewport, XrReferenceSpaceType,
    XrSessionInfo, XrSessionInit, XrSessionMode, XrSwapchainImages, XrSwapchainInfo,
    XrSwapchainInit, XrTargetRayMode, XrVisibilityState,
};

const SUPPORTED_FRAME_RATES: [f64; 3] = [72.0, 90.0, 120.0];
const DEFAULT_FRAME_RATE: f64 = 90.0;
const HALF_IPD_METERS: f64 = 0.032;
const FLOOR_EYE_HEIGHT: f64 = 1.6;
const FEATURES: XrFeatures = XrFeatures::VIEWER
    .with(XrFeatures::LOCAL)
    .with(XrFeatures::LOCAL_FLOOR)
    .with(XrFeatures::BOUNDED_FLOOR)
    .with(XrFeatures::UNBOUNDED);

struct EmulatedInputSource {
    id: u32,
    handedness: XrHandedness,
    target_ray_mode: XrTargetRayMode,
    profiles: Vec<String>,
}

struct EmulatedSession {
    mode: XrSessionMode,
    visibility_state: XrVisibilityState,
    features: XrFeatures,
    depth_near: f64,
    depth_far: f64,
    inline_vertical_fov: f64,
    frame_rate: f64,
    viewer: RigidTransform,
    swapchain: XrSwapchainInit,
    /// The device a WebGPU layer draws with, and the layer's swapchain.
    gpu: Option<(u32, XrGraphicsBinding)>,
    input_sources: Vec<EmulatedInputSource>,
    next_source_id: u32,
    events: Vec<XrNativeEvent>,
    started_at: Instant,
}

#[derive(Default)]
pub struct EmulatedXrBackend {
    sessions: HashMap<u32, EmulatedSession>,
}

impl EmulatedXrBackend {
    fn session(&mut self, session_id: u32) -> Result<&mut EmulatedSession, XrError> {
        self.sessions
            .get_mut(&session_id)
            .ok_or_else(|| XrError::invalid_state("Emulated session not found"))
    }

    pub fn set_viewer_pose(
        &mut self,
        session_id: u32,
        position: [f64; 3],
        orientation: [f64; 4],
    ) -> Result<(), XrError> {
        self.session(session_id)?.viewer = RigidTransform::new(position, orientation)?;
        Ok(())
    }

    pub fn add_input_source(
        &mut self,
        session_id: u32,
        handedness: XrHandedness,
        target_ray_mode: XrTargetRayMode,
        profiles: Vec<String>,
    ) -> Result<u32, XrError> {
        let session = self.session(session_id)?;
        let id = session.next_source_id;
        session.next_source_id += 1;
        session.input_sources.push(EmulatedInputSource {
            id,
            handedness,
            target_ray_mode,
            profiles,
        });
        Ok(id)
    }

    pub fn remove_input_source(&mut self, session_id: u32, source_id: u32) {
        if let Ok(session) = self.session(session_id) {
            session
                .input_sources
                .retain(|source| source.id != source_id);
        }
    }

    fn act(&mut self, session_id: u32, source_id: u32, kinds: &[XrEventKind]) {
        if let Ok(session) = self.session(session_id) {
            if session
                .input_sources
                .iter()
                .any(|source| source.id == source_id)
            {
                session.events.extend(
                    kinds
                        .iter()
                        .map(|&kind| XrNativeEvent::input(kind, source_id)),
                );
            }
        }
    }

    pub fn trigger_select(&mut self, session_id: u32, source_id: u32, cancelled: bool) {
        use XrEventKind::{Select, SelectEnd, SelectStart};
        let kinds: &[_] = if cancelled {
            &[SelectStart, SelectEnd]
        } else {
            &[SelectStart, Select, SelectEnd]
        };
        self.act(session_id, source_id, kinds);
    }

    pub fn trigger_squeeze(&mut self, session_id: u32, source_id: u32, cancelled: bool) {
        use XrEventKind::{Squeeze, SqueezeEnd, SqueezeStart};
        let kinds: &[_] = if cancelled {
            &[SqueezeStart, SqueezeEnd]
        } else {
            &[SqueezeStart, Squeeze, SqueezeEnd]
        };
        self.act(session_id, source_id, kinds);
    }

    pub fn set_visibility(&mut self, session_id: u32, state: XrVisibilityState) {
        if let Ok(session) = self.session(session_id) {
            if session.visibility_state != state {
                session.visibility_state = state;
                session.events.push(XrNativeEvent::visibility_change(state));
            }
        }
    }

    pub fn trigger_reset(&mut self, session_id: u32) {
        if let Ok(session) = self.session(session_id) {
            session
                .events
                .push(XrNativeEvent::reset(Some(XrReferenceSpaceType::LocalFloor)));
        }
    }
}

fn pose(transform: &RigidTransform, emulated_position: bool) -> XrNativePose {
    XrNativePose {
        position: transform.position,
        orientation: transform.orientation,
        emulated_position,
        velocity: None,
    }
}

impl Drop for EmulatedSession {
    fn drop(&mut self) {
        self.drop_gpu();
    }
}

impl EmulatedSession {
    fn drop_gpu(&mut self) {
        if let Some((id, binding)) = self.gpu.take() {
            binding.images_expired(id);
        }
    }

    /// `position` from the viewer, facing the same way.
    fn beside_viewer(&self, position: [f64; 3]) -> RigidTransform {
        self.viewer.mul(&RigidTransform {
            position,
            orientation: [0.0, 0.0, 0.0, 1.0],
        })
    }

    fn input_sources(&self) -> Vec<XrNativeInputSource> {
        self.input_sources
            .iter()
            .map(|source| {
                let x = match source.handedness {
                    XrHandedness::Left => -0.25,
                    XrHandedness::Right => 0.25,
                    XrHandedness::None => 0.0,
                };
                let tracked = source.target_ray_mode == XrTargetRayMode::TrackedPointer;
                XrNativeInputSource {
                    id: source.id,
                    handedness: source.handedness,
                    target_ray_mode: source.target_ray_mode,
                    target_ray_pose: Some(pose(&self.beside_viewer([x, -0.2, -0.45]), false)),
                    grip_pose: tracked.then(|| pose(&self.beside_viewer([x, -0.22, -0.4]), false)),
                    gamepad: tracked.then(|| XrNativeGamepad {
                        buttons: vec![XrNativeGamepadButton::default(); 4],
                        axes: vec![0.0; 4],
                    }),
                }
            })
            .collect()
    }

    fn views(&self) -> Vec<XrNativeView> {
        let XrSwapchainInit { width, height, .. } = self.swapchain;
        if !self.mode.is_immersive() {
            return vec![XrNativeView {
                eye: XrEye::None,
                position: self.viewer.position,
                orientation: self.viewer.orientation,
                projection_matrix: perspective_symmetric(
                    self.inline_vertical_fov,
                    width as f64 / height as f64,
                    self.depth_near,
                    self.depth_far,
                ),
                viewport: XrNativeViewport {
                    x: 0,
                    y: 0,
                    width,
                    height,
                },
                recommended_viewport_scale: None,
            }];
        }
        // Wider towards the temples than the nose, as headset lenses are.
        [
            (XrEye::Left, -HALF_IPD_METERS, [-0.82, 0.72]),
            (XrEye::Right, HALF_IPD_METERS, [-0.72, 0.82]),
        ]
        .map(|(eye, offset, [left, right])| {
            let eye_pose = self.beside_viewer([offset, 0.0, 0.0]);
            XrNativeView {
                eye,
                position: eye_pose.position,
                orientation: eye_pose.orientation,
                projection_matrix: perspective_asymmetric(
                    left,
                    right,
                    0.78,
                    -0.78,
                    self.depth_near,
                    self.depth_far,
                ),
                viewport: self.swapchain.eye_viewport((eye == XrEye::Right) as usize),
                recommended_viewport_scale: Some(1.0),
            }
        })
        .to_vec()
    }
}

impl XrBackend for EmulatedXrBackend {
    fn is_session_supported(&mut self, _mode: XrSessionMode) -> bool {
        true
    }

    fn request_session(
        &mut self,
        session_id: u32,
        init: &XrSessionInit,
    ) -> Result<XrSessionInfo, XrError> {
        let mode = init.mode;
        let immersive = mode.is_immersive();
        let features = init.enable(if immersive {
            FEATURES.with(XrFeatures::WEBGPU)
        } else {
            FEATURES
        })?;
        let (width, height) = if immersive { (2048, 1024) } else { (1280, 720) };
        self.sessions.insert(
            session_id,
            EmulatedSession {
                mode,
                visibility_state: XrVisibilityState::Visible,
                features,
                depth_near: 0.1,
                depth_far: 1000.0,
                inline_vertical_fov: FRAC_PI_2,
                frame_rate: DEFAULT_FRAME_RATE,
                viewer: RigidTransform::identity(),
                swapchain: XrSwapchainInit {
                    width,
                    height,
                    images: XrSwapchainImages::SideBySide,
                },
                gpu: None,
                input_sources: Vec::new(),
                next_source_id: 1,
                events: Vec::new(),
                started_at: Instant::now(),
            },
        );
        Ok(XrSessionInfo {
            session_id,
            environment_blend_mode: if mode == XrSessionMode::ImmersiveAr {
                XrEnvironmentBlendMode::AlphaBlend
            } else {
                XrEnvironmentBlendMode::Opaque
            },
            interaction_mode: if immersive {
                XrInteractionMode::WorldSpace
            } else {
                XrInteractionMode::ScreenSpace
            },
            visibility_state: XrVisibilityState::Visible,
            features,
            recommended_width: width,
            recommended_height: height,
            renders_to_canvas: !immersive,
            frame_rate: immersive.then_some(DEFAULT_FRAME_RATE),
            supported_frame_rates: if immersive {
                SUPPORTED_FRAME_RATES.to_vec()
            } else {
                Vec::new()
            },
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
        if let Some(fov) = inline_vertical_fov {
            session.inline_vertical_fov = fov;
        }
        Ok(())
    }

    fn update_target_frame_rate(&mut self, session_id: u32, rate: f64) -> Result<f64, XrError> {
        let session = self.session(session_id)?;
        if !session.mode.is_immersive() {
            return Err(XrError::invalid_state(
                "updateTargetFrameRate is not supported on inline sessions",
            ));
        }
        let matched = SUPPORTED_FRAME_RATES
            .into_iter()
            .find(|supported| (supported - rate).abs() < 0.5)
            .ok_or_else(|| {
                XrError::invalid_state(format!("{rate} is not in supportedFrameRates"))
            })?;
        session.frame_rate = matched;
        session
            .events
            .push(XrNativeEvent::frame_rate_change(matched));
        Ok(matched)
    }

    fn bounds_geometry(&self, session_id: u32) -> Option<Vec<f64>> {
        self.sessions
            .get(&session_id)
            .filter(|session| session.features.contains(XrFeatures::BOUNDED_FLOOR))
            .map(|_| rectangle(1.0, 1.0))
    }

    fn create_swapchain(
        &mut self,
        session_id: u32,
        swapchain_id: u32,
        init: &XrSwapchainInit,
        binding: Option<XrGraphicsBinding>,
    ) -> Result<XrSwapchainInfo, XrError> {
        let session = self.session(session_id)?;
        session.swapchain = XrSwapchainInit {
            width: init.width.max(2),
            height: init.height.max(1),
            ..*init
        };
        session.drop_gpu();
        if let XrSwapchainImages::Layered { .. } = init.images {
            session.gpu = binding.map(|binding| (swapchain_id, binding));
        }
        Ok(XrSwapchainInfo {
            swapchain_id,
            width: session.swapchain.width,
            height: session.swapchain.height,
        })
    }

    fn destroy_swapchain(&mut self, session_id: u32, swapchain_id: u32) {
        if let Ok(session) = self.session(session_id) {
            if matches!(session.gpu, Some((id, _)) if id == swapchain_id) {
                session.drop_gpu();
            }
        }
    }

    fn end_frame(&mut self, session_id: u32, _rendered: bool) {
        if let Ok(session) = self.session(session_id) {
            if let Some((id, binding)) = &session.gpu {
                binding.image_drawn(*id, 0);
            }
        }
    }

    fn begin_frame(&mut self, session_id: u32) -> Option<XrNativeFrame> {
        let session = self.sessions.get(&session_id)?;
        let now = session.started_at.elapsed().as_secs_f64() * 1000.0;
        let mut frame = XrNativeFrame::hidden(now + 1000.0 / session.frame_rate);
        frame.floor_offset_y = FLOOR_EYE_HEIGHT;
        frame.input_sources = session.input_sources();
        frame.visibility_state = session.visibility_state;
        if session.visibility_state != XrVisibilityState::Hidden {
            frame.should_render = true;
            frame.viewer_pose = Some(pose(&session.viewer, !session.mode.is_immersive()));
            frame.views = session.views();
            frame.color_texture = session.gpu.is_some() as u32;
        }
        Some(frame)
    }

    fn poll_events(&mut self, session_id: u32, events: &mut Vec<XrNativeEvent>) {
        if let Ok(session) = self.session(session_id) {
            events.append(&mut session.events);
        }
    }

    fn input_profiles(&self, session_id: u32, source_id: u32) -> Vec<String> {
        self.sessions
            .get(&session_id)
            .and_then(|session| session.input_sources.iter().find(|s| s.id == source_id))
            .map(|source| source.profiles.clone())
            .unwrap_or_default()
    }

    fn set_inline_orientation(&mut self, session_id: u32, orientation: [f64; 4]) {
        if let (Ok(session), Ok(orientation)) =
            (self.session(session_id), normalize_quat(orientation))
        {
            session.viewer.orientation = orientation;
        }
    }
}

/// Clockwise from the front left, on the floor.
pub(crate) fn rectangle(half_width: f64, half_depth: f64) -> Vec<f64> {
    let (w, d) = (half_width, half_depth);
    [[-w, -d], [w, -d], [w, d], [-w, d]]
        .into_iter()
        .flat_map(|[x, z]| [x, 0.0, z, 1.0])
        .collect()
}
