//! The WebXR runtime behind packages/canvas-webxr: sessions, frames and input, over whichever
//! device the platform has. canvas-c (iOS, Android) and canvas-napi (Windows, Linux) expose it.

pub mod backend;
pub mod device;
pub mod emulated;
pub mod graphics;
pub mod headset;
pub mod inline;
pub mod math;
#[cfg(any(target_os = "windows", target_os = "linux", target_os = "android"))]
pub mod openxr_backend;
#[cfg(target_os = "linux")]
mod openxr_egl;
#[cfg(any(target_os = "windows", target_os = "linux", target_os = "android"))]
mod openxr_input;
#[cfg(any(target_os = "windows", target_os = "linux", target_os = "android"))]
mod openxr_renderer;
mod orientation;
pub mod packed;
mod presses;
mod screen_input;
pub mod types;

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, OnceLock};

use parking_lot::Mutex;

use crate::backend::XrBackend;
use crate::device::DeviceArBackend;
use crate::emulated::EmulatedXrBackend;
use crate::graphics::XrGraphicsBinding;
use crate::headset::{HeadsetBackend, Pinch, XrHeadset};
use crate::inline::InlineBackend;
use crate::math::depth_from_zero;
#[cfg(any(target_os = "windows", target_os = "linux", target_os = "android"))]
use crate::openxr_backend::OpenXrBackend;
use crate::types::{
    XrError, XrFeatures, XrNativeEvent, XrNativeFrame, XrRuntimeInfo, XrSessionInfo, XrSessionInit,
    XrSessionMode, XrSwapchainInfo, XrSwapchainInit,
};

#[cfg(any(target_os = "linux", target_os = "android"))]
pub use openxr_backend::XrVulkanDevice;
#[cfg(target_os = "android")]
pub use orientation::set_screen_angle;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Owner {
    Inline,
    DeviceAr,
    Headset,
    #[cfg(any(target_os = "windows", target_os = "linux", target_os = "android"))]
    OpenXr,
    Emulated,
}

pub struct XrRuntimeManager {
    emulate: bool,
    next_session_id: u32,
    next_swapchain_id: u32,
    owners: HashMap<u32, Owner>,
    webgpu_sessions: HashSet<u32>,
    inline: InlineBackend,
    device_ar: DeviceArBackend,
    headset: HeadsetBackend,
    pub emulated: EmulatedXrBackend,
    #[cfg(any(target_os = "windows", target_os = "linux", target_os = "android"))]
    openxr: OpenXrBackend,
    /// The last frame, packed.
    frame: Vec<f64>,
    events: Vec<XrNativeEvent>,
}

impl Default for XrRuntimeManager {
    fn default() -> Self {
        Self::new()
    }
}

impl XrRuntimeManager {
    pub fn new() -> Self {
        let emulate = std::env::var("NSC_WEBXR_EMULATED")
            .is_ok_and(|value| value == "1" || value.eq_ignore_ascii_case("true"));
        Self {
            emulate,
            next_session_id: 1,
            next_swapchain_id: 1,
            owners: HashMap::new(),
            webgpu_sessions: HashSet::new(),
            inline: Default::default(),
            device_ar: Default::default(),
            headset: Default::default(),
            emulated: Default::default(),
            #[cfg(any(target_os = "windows", target_os = "linux", target_os = "android"))]
            openxr: Default::default(),
            frame: Vec::new(),
            events: Vec::new(),
        }
    }

    pub fn set_emulated(&mut self, enabled: bool) {
        self.emulate = enabled;
    }

    pub fn runtime_info(&mut self) -> XrRuntimeInfo {
        #[cfg(any(target_os = "windows", target_os = "linux", target_os = "android"))]
        let openxr_runtime = self.openxr.runtime_name();
        #[cfg(not(any(target_os = "windows", target_os = "linux", target_os = "android")))]
        let openxr_runtime = None;
        XrRuntimeInfo {
            backend: match self.owner_for(XrSessionMode::ImmersiveAr) {
                Some(Owner::Emulated) => "emulated",
                Some(Owner::DeviceAr) => "arkit",
                _ if openxr_runtime.is_some() => "openxr",
                _ if self.owner_for(XrSessionMode::ImmersiveVr) == Some(Owner::Headset) => {
                    "compositor-services"
                }
                _ => "inline",
            },
            openxr_runtime,
        }
    }

    fn backend(&mut self, owner: Owner) -> &mut dyn XrBackend {
        match owner {
            Owner::Inline => &mut self.inline,
            Owner::DeviceAr => &mut self.device_ar,
            Owner::Headset => &mut self.headset,
            #[cfg(any(target_os = "windows", target_os = "linux", target_os = "android"))]
            Owner::OpenXr => &mut self.openxr,
            Owner::Emulated => &mut self.emulated,
        }
    }

    fn owner_for(&mut self, mode: XrSessionMode) -> Option<Owner> {
        if self.emulate {
            return Some(Owner::Emulated);
        }
        [
            Owner::Inline,
            #[cfg(any(target_os = "windows", target_os = "linux", target_os = "android"))]
            Owner::OpenXr,
            Owner::DeviceAr,
            Owner::Headset,
        ]
        .into_iter()
        .find(|&owner| self.backend(owner).is_session_supported(mode))
    }

    fn owner_of(&mut self, session_id: u32) -> Result<&mut dyn XrBackend, XrError> {
        let owner = *self
            .owners
            .get(&session_id)
            .ok_or_else(|| XrError::invalid_state("The XRSession has ended"))?;
        Ok(self.backend(owner))
    }

    pub fn is_session_supported(&mut self, mode: XrSessionMode) -> bool {
        self.owner_for(mode).is_some()
    }

    pub fn request_session(&mut self, init: &XrSessionInit) -> Result<XrSessionInfo, XrError> {
        let owner = self.owner_for(init.mode).ok_or_else(|| {
            XrError::not_supported(format!(
                "'{}' sessions are not supported",
                init.mode.as_str()
            ))
        })?;
        let session_id = self.next_session_id;
        let info = self.backend(owner).request_session(session_id, init)?;
        self.next_session_id += 1;
        self.owners.insert(session_id, owner);
        if info.features.contains(XrFeatures::WEBGPU) {
            self.webgpu_sessions.insert(session_id);
        }
        Ok(info)
    }

    pub fn end_session(&mut self, session_id: u32) {
        self.webgpu_sessions.remove(&session_id);
        if let Some(owner) = self.owners.remove(&session_id) {
            self.backend(owner).end_session(session_id);
        }
    }

    pub fn update_render_state(
        &mut self,
        session_id: u32,
        depth_near: f64,
        depth_far: f64,
        inline_vertical_fov: Option<f64>,
    ) -> Result<(), XrError> {
        self.owner_of(session_id)?.update_render_state(
            session_id,
            depth_near,
            depth_far,
            inline_vertical_fov,
        )
    }

    pub fn update_target_frame_rate(&mut self, session_id: u32, rate: f64) -> Result<f64, XrError> {
        self.owner_of(session_id)?
            .update_target_frame_rate(session_id, rate)
    }

    pub fn bounds_geometry(&mut self, session_id: u32) -> Option<Vec<f64>> {
        self.owner_of(session_id).ok()?.bounds_geometry(session_id)
    }

    pub fn create_swapchain(
        &mut self,
        session_id: u32,
        init: &XrSwapchainInit,
        binding: Option<XrGraphicsBinding>,
    ) -> Result<XrSwapchainInfo, XrError> {
        let id = self.next_swapchain_id;
        let info = self
            .owner_of(session_id)?
            .create_swapchain(session_id, id, init, binding)?;
        self.next_swapchain_id += 1;
        Ok(info)
    }

    pub fn destroy_swapchain(&mut self, session_id: u32, swapchain_id: u32) {
        if let Ok(backend) = self.owner_of(session_id) {
            backend.destroy_swapchain(session_id, swapchain_id);
        }
    }

    /// See `XrBackend::swapchain_images`.
    pub fn swapchain_images(&mut self, session_id: u32, swapchain_id: u32) -> Vec<u64> {
        match self.owner_of(session_id) {
            Ok(backend) => backend.swapchain_images(session_id, swapchain_id),
            Err(_) => Vec::new(),
        }
    }

    pub fn begin_frame(&mut self, session_id: u32) -> Option<XrNativeFrame> {
        let mut frame = self.owner_of(session_id).ok()?.begin_frame(session_id)?;
        if self.webgpu_sessions.contains(&session_id) {
            for view in &mut frame.views {
                view.projection_matrix = depth_from_zero(view.projection_matrix);
            }
        }
        Some(frame)
    }

    /// The GPU a headset is on, for an XR-compatible WebGPU adapter. None without a headset.
    #[cfg(any(target_os = "linux", target_os = "android"))]
    pub fn vulkan_device(&mut self, instance: *const std::ffi::c_void) -> Option<XrVulkanDevice> {
        self.openxr.vulkan_device(instance)
    }

    /// `vulkan_device` for Direct3D 12: the adapter's LUID.
    #[cfg(target_os = "windows")]
    pub fn d3d12_adapter(&mut self) -> Option<u64> {
        self.openxr.d3d12_adapter()
    }

    pub fn poll_events(&mut self, session_id: u32) -> Vec<XrNativeEvent> {
        let mut events = Vec::new();
        if let Ok(backend) = self.owner_of(session_id) {
            backend.poll_events(session_id, &mut events);
        }
        events
    }

    /// `begin_frame` and `poll_events`, packed. `packed_frame` has it until the next call.
    pub fn begin_frame_packed(&mut self, session_id: u32) -> &[f64] {
        let frame = self.begin_frame(session_id);
        let mut events = std::mem::take(&mut self.events);
        events.clear();
        if let Ok(backend) = self.owner_of(session_id) {
            backend.poll_events(session_id, &mut events);
        }
        packed::pack_frame(&mut self.frame, frame.as_ref(), &events);
        self.events = events;
        &self.frame
    }

    pub fn packed_frame(&self) -> &[f64] {
        &self.frame
    }

    pub fn end_frame(&mut self, session_id: u32, rendered: bool) {
        if let Ok(backend) = self.owner_of(session_id) {
            backend.end_frame(session_id, rendered);
        }
    }

    pub fn input_profiles(&mut self, session_id: u32, source_id: u32) -> Vec<String> {
        match self.owner_of(session_id) {
            Ok(backend) => backend.input_profiles(session_id, source_id),
            Err(_) => Vec::new(),
        }
    }

    pub fn set_inline_orientation(&mut self, session_id: u32, orientation: [f64; 4]) {
        if let Ok(backend) = self.owner_of(session_id) {
            backend.set_inline_orientation(session_id, orientation);
        }
    }

    /// See `ScreenInput::touch`.
    pub fn touch(&mut self, session_id: u32, pointer: i32, phase: u32, x: f64, y: f64) {
        match self.owners.get(&session_id) {
            Some(Owner::Inline) => self.inline.touch(session_id, pointer, phase, x, y),
            Some(Owner::DeviceAr) => self.device_ar.touch(session_id, pointer, phase, x, y),
            _ => {}
        }
    }

    /// See `headset`.
    pub fn set_headset(&mut self, headset: impl XrHeadset + 'static) {
        self.headset.headset = Some(Arc::new(headset));
    }

    /// A pinch seen by the headset: see `Presses::press`.
    pub fn pinch(&mut self, pointer: i32, phase: u32, pinch: Option<Pinch>) {
        self.headset.pinch(pointer, phase, pinch);
    }
}

pub fn runtime() -> &'static Mutex<XrRuntimeManager> {
    static RUNTIME: OnceLock<Mutex<XrRuntimeManager>> = OnceLock::new();
    RUNTIME.get_or_init(Default::default)
}

#[cfg(test)]
mod tests {
    use crate::types::{XrColorFormat, XrSwapchainImages};

    fn side_by_side(width: u32, height: u32) -> XrSwapchainInit {
        XrSwapchainInit {
            width,
            height,
            images: XrSwapchainImages::SideBySide,
        }
    }

    use super::*;
    use crate::math::{perspective_asymmetric, perspective_symmetric, RigidTransform};
    use crate::types::*;
    use std::f64::consts::{FRAC_PI_2, FRAC_PI_4};

    fn approx(a: f64, b: f64, eps: f64) -> bool {
        (a - b).abs() <= eps
    }

    #[test]
    fn rigid_transform_inverse_and_composition() {
        let angle = FRAC_PI_2;
        let q = [0.0, (angle / 2.0).sin(), 0.0, (angle / 2.0).cos()];
        let t = RigidTransform::new([1.0, 2.0, 3.0], q).unwrap();
        let inv = t.inverse();
        let prod = t.mul(&inv);
        for i in 0..3 {
            assert!(approx(prod.position[i], 0.0, 1e-9));
        }
        assert!(approx(prod.orientation[3].abs(), 1.0, 1e-9));
        let inv2 = inv.inverse();
        for i in 0..3 {
            assert!(approx(inv2.position[i], t.position[i], 1e-9));
        }
        let m = t.to_matrix_f32();
        assert!((m[12] - 1.0).abs() < 1e-6);
        assert!((m[13] - 2.0).abs() < 1e-6);
        assert!((m[14] - 3.0).abs() < 1e-6);
        assert!((m[15] - 1.0).abs() < 1e-6);
    }

    #[test]
    fn rigid_transform_rejects_zero_quaternion() {
        let err = RigidTransform::new([0.0, 0.0, 0.0], [0.0, 0.0, 0.0, 0.0]).unwrap_err();
        assert_eq!(err.name, "InvalidStateError");
    }

    #[test]
    fn projection_symmetric_matches_asymmetric() {
        let near = 0.1;
        let far = 100.0;
        let vfov = FRAC_PI_2;
        let sym = perspective_symmetric(vfov, 1.0, near, far);
        let asym = perspective_asymmetric(-FRAC_PI_4, FRAC_PI_4, FRAC_PI_4, -FRAC_PI_4, near, far);
        for i in 0..16 {
            assert!(
                approx(sym[i], asym[i], 1e-9),
                "mismatch at index {i}: sym={} asym={}",
                sym[i],
                asym[i]
            );
        }
        // Verify OpenGL NDC [-1, 1] depth mapping: z = -near -> -1, z = -far -> +1
        let z_near_clip = sym[10] * (-near) + sym[14];
        let w_near_clip = sym[11] * (-near);
        assert!(approx(z_near_clip / w_near_clip, -1.0, 1e-9));

        let z_far_clip = sym[10] * (-far) + sym[14];
        let w_far_clip = sym[11] * (-far);
        assert!(approx(z_far_clip / w_far_clip, 1.0, 1e-9));
    }

    fn init(mode: XrSessionMode, required: XrFeatures, optional: XrFeatures) -> XrSessionInit {
        XrSessionInit {
            mode,
            required,
            optional,
        }
    }

    #[test]
    fn only_inline_sessions_without_a_device() {
        let mut xr = XrRuntimeManager::new();
        xr.set_emulated(false);
        assert!(xr.is_session_supported(XrSessionMode::Inline));

        let none = XrFeatures::default();
        let first = xr
            .request_session(&init(XrSessionMode::Inline, none, XrFeatures::LOCAL))
            .unwrap();
        assert_eq!(first.environment_blend_mode, XrEnvironmentBlendMode::Opaque);
        assert_eq!(first.interaction_mode, XrInteractionMode::ScreenSpace);
        assert_eq!(first.features, XrFeatures::VIEWER.with(XrFeatures::LOCAL));
        assert!(first.renders_to_canvas);

        let second = xr
            .request_session(&XrSessionInit::new(XrSessionMode::Inline))
            .unwrap();
        assert_ne!(first.session_id, second.session_id);
        assert_eq!(second.features, XrFeatures::VIEWER);

        let q = [0.0, 0.70710678, 0.0, 0.70710678];
        xr.set_inline_orientation(first.session_id, q);
        let frame = xr.begin_frame(first.session_id).unwrap();
        assert!(frame.should_render);
        assert_eq!(frame.views.len(), 1);
        assert_eq!(frame.views[0].eye, XrEye::None);
        assert!(approx(
            frame.viewer_pose.unwrap().orientation[1],
            q[1],
            1e-5
        ));

        let error = xr
            .request_session(&init(
                XrSessionMode::Inline,
                XrFeatures::BOUNDED_FLOOR,
                none,
            ))
            .unwrap_err();
        assert_eq!(error.name, "NotSupportedError");

        xr.end_session(first.session_id);
        assert!(xr.begin_frame(first.session_id).is_none());
        assert!(xr.begin_frame(second.session_id).is_some());
    }

    fn emulated(mode: XrSessionMode, required: XrFeatures) -> (XrRuntimeManager, XrSessionInfo) {
        let mut xr = XrRuntimeManager::new();
        xr.set_emulated(true);
        let info = xr
            .request_session(&init(mode, required, XrFeatures::default()))
            .unwrap();
        (xr, info)
    }

    #[test]
    fn an_emulated_headset_has_two_views_and_bounds() {
        let (mut xr, info) = emulated(XrSessionMode::ImmersiveVr, XrFeatures::BOUNDED_FLOOR);
        let id = info.session_id;
        assert_eq!(info.environment_blend_mode, XrEnvironmentBlendMode::Opaque);
        assert_eq!(info.interaction_mode, XrInteractionMode::WorldSpace);
        assert_eq!(info.frame_rate, Some(90.0));
        assert_eq!(info.supported_frame_rates, [72.0, 90.0, 120.0]);
        assert!(info.features.contains(XrFeatures::LOCAL));
        assert!(!info.features.contains(XrFeatures::UNBOUNDED));
        assert_eq!(xr.bounds_geometry(id).unwrap().len(), 16);

        assert_eq!(
            xr.create_swapchain(id, &side_by_side(2048, 1024), None)
                .unwrap()
                .width,
            2048
        );
        xr.emulated
            .set_viewer_pose(id, [1.0, 0.2, -0.5], [0.0, 0.0, 0.0, 1.0])
            .unwrap();
        let frame = xr.begin_frame(id).unwrap();
        assert_eq!(frame.views.len(), 2);
        assert_eq!(
            [frame.views[0].eye, frame.views[1].eye],
            [XrEye::Left, XrEye::Right]
        );
        let ipd = frame.views[1].position[0] - frame.views[0].position[0];
        assert!(approx(ipd, 0.064, 1e-6));
        assert_eq!(frame.views[1].viewport.x, 1024);

        xr.emulated.set_visibility(id, XrVisibilityState::Hidden);
        let hidden = xr.begin_frame(id).unwrap();
        assert!(!hidden.should_render);
        assert!(hidden.viewer_pose.is_none());
    }

    #[test]
    fn emulated_input_reports_its_events_and_profiles() {
        let (mut xr, info) = emulated(XrSessionMode::ImmersiveAr, XrFeatures::default());
        let id = info.session_id;
        assert_eq!(
            info.environment_blend_mode,
            XrEnvironmentBlendMode::AlphaBlend
        );
        let source = xr
            .emulated
            .add_input_source(
                id,
                XrHandedness::Right,
                XrTargetRayMode::TrackedPointer,
                vec!["oculus-touch-v3".into()],
            )
            .unwrap();
        xr.emulated.trigger_select(id, source, false);
        xr.emulated.trigger_squeeze(id, source, true);

        let frame = xr.begin_frame(id).unwrap();
        assert_eq!(frame.input_sources.len(), 1);
        assert_eq!(frame.input_sources[0].handedness, XrHandedness::Right);
        assert!(frame.input_sources[0].gamepad.is_some());
        assert_eq!(xr.input_profiles(id, source), ["oculus-touch-v3"]);

        use XrEventKind::*;
        let kinds: Vec<_> = xr.poll_events(id).iter().map(|event| event.kind).collect();
        assert_eq!(
            kinds,
            [SelectStart, Select, SelectEnd, SqueezeStart, SqueezeEnd]
        );

        assert_eq!(xr.update_target_frame_rate(id, 120.0), Ok(120.0));
        assert_eq!(
            xr.poll_events(id),
            [XrNativeEvent::frame_rate_change(120.0)]
        );
        assert!(xr.update_target_frame_rate(id, 61.0).is_err());
    }

    #[test]
    fn a_packed_frame_is_as_long_as_its_counts_say() {
        let (mut xr, info) = emulated(XrSessionMode::ImmersiveVr, XrFeatures::default());
        let id = info.session_id;
        let source = xr
            .emulated
            .add_input_source(
                id,
                XrHandedness::Left,
                XrTargetRayMode::TrackedPointer,
                Vec::new(),
            )
            .unwrap();
        xr.emulated.trigger_select(id, source, false);
        let packed = xr.begin_frame_packed(id).to_vec();
        const POSE: usize = 15;
        const HEADER: usize = 7 + POSE + 3;
        const VIEW: usize = 1 + 7 + 16 + 4 + 1;
        const INPUT: usize = 3 + 2 * POSE + 2;
        assert_eq!(packed[HEADER - 3..HEADER], [2.0, 1.0, 3.0]);
        assert_eq!(packed.len(), HEADER + 2 * VIEW + INPUT + 4 * 3 + 4 + 3 * 2);
        assert_eq!(xr.packed_frame(), packed);

        let missing = xr.begin_frame_packed(99);
        assert_eq!(missing, vec![0.0; HEADER]);
    }

    #[test]
    fn enums_cross_as_their_position() {
        assert_eq!(XrSessionMode::from_code(2), Ok(XrSessionMode::ImmersiveAr));
        assert!(XrSessionMode::from_code(3).is_err());
        assert_eq!("screen".parse(), Ok(XrTargetRayMode::Screen));
        assert!("laser".parse::<XrTargetRayMode>().is_err());
    }

    #[test]
    fn webgpu_sessions_have_a_layer_per_eye_and_depth_from_zero() {
        let mut xr = XrRuntimeManager::new();
        xr.set_emulated(true);
        let init = XrSessionInit {
            required: XrFeatures::WEBGPU,
            ..XrSessionInit::new(XrSessionMode::Inline)
        };
        assert_eq!(
            xr.request_session(&init).unwrap_err().name,
            "NotSupportedError"
        );
        let init = XrSessionInit {
            mode: XrSessionMode::ImmersiveVr,
            ..init
        };
        let id = xr.request_session(&init).unwrap().session_id;
        xr.update_render_state(id, 0.5, 100.0, None).unwrap();
        let swapchain = XrSwapchainInit {
            images: XrSwapchainImages::Layered {
                format: XrColorFormat::Rgba8Unorm,
                usage: 0x10,
            },
            ..side_by_side(1024, 1024)
        };
        xr.create_swapchain(id, &swapchain, None).unwrap();
        let frame = xr.begin_frame(id).unwrap();
        for view in &frame.views {
            assert_eq!((view.viewport.x, view.viewport.width), (0, 1024));
            let m = view.projection_matrix;
            let depth = |z: f64| (m[10] * z + m[14]) / (m[11] * z + m[15]);
            assert!(depth(-0.5).abs() < 1e-9);
            assert!((depth(-100.0) - 1.0).abs() < 1e-9);
        }
    }
}
