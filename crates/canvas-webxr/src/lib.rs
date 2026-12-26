pub mod backend;
pub mod emulated;
pub mod inline;
pub mod math;
#[cfg(any(target_os = "windows", target_os = "linux", target_os = "android"))]
pub mod openxr_backend;
pub mod types;

use std::collections::HashMap;
use std::sync::OnceLock;

use parking_lot::Mutex;

use crate::backend::XrBackend;
use crate::emulated::EmulatedXrBackend;
use crate::inline::InlineBackend;
#[cfg(any(target_os = "windows", target_os = "linux", target_os = "android"))]
use crate::openxr_backend::OpenXrBackend;
use crate::types::{
    XrError, XrGraphicsBinding, XrHandedness, XrNativeEvent, XrNativeFrame, XrRuntimeInfo,
    XrSessionInfo, XrSessionMode, XrSwapchainInfo, XrTargetRayMode, XrVisibilityState,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SessionOwner {
    Inline,
    #[cfg(any(target_os = "windows", target_os = "linux", target_os = "android"))]
    OpenXr,
    Emulated,
}

pub struct XrRuntimeManager {
    emulated_enabled: bool,
    next_session_id: u32,
    next_swapchain_id: u32,
    active_immersive_session: Option<u32>,
    session_owners: HashMap<u32, SessionOwner>,
    inline: InlineBackend,
    emulated: EmulatedXrBackend,
    #[cfg(any(target_os = "windows", target_os = "linux", target_os = "android"))]
    openxr: OpenXrBackend,
}

impl Default for XrRuntimeManager {
    fn default() -> Self {
        Self::new()
    }
}

impl XrRuntimeManager {
    pub fn new() -> Self {
        let emulated_enabled = std::env::var("NSC_WEBXR_EMULATED")
            .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
            .unwrap_or(false);

        Self {
            emulated_enabled,
            next_session_id: 1,
            next_swapchain_id: 1,
            active_immersive_session: None,
            session_owners: HashMap::new(),
            inline: InlineBackend::new(),
            emulated: EmulatedXrBackend::new(),
            #[cfg(any(target_os = "windows", target_os = "linux", target_os = "android"))]
            openxr: OpenXrBackend::new(),
        }
    }

    pub fn set_emulated(&mut self, enabled: bool) {
        self.emulated_enabled = enabled;
    }

    pub fn is_emulated(&self) -> bool {
        self.emulated_enabled
    }

    pub fn runtime_info(&mut self) -> XrRuntimeInfo {
        #[cfg(any(target_os = "windows", target_os = "linux", target_os = "android"))]
        let (openxr_available, openxr_runtime_name) = {
            let probe = self.openxr.probe();
            (probe.available, probe.runtime_name)
        };

        #[cfg(not(any(target_os = "windows", target_os = "linux", target_os = "android")))]
        let (openxr_available, openxr_runtime_name): (bool, Option<String>) = (false, None);

        let backend = if self.emulated_enabled {
            "emulated"
        } else if openxr_available {
            "openxr"
        } else {
            "inline"
        };

        XrRuntimeInfo {
            backend: backend.to_string(),
            openxr_available,
            openxr_runtime_name,
            emulated: self.emulated_enabled,
        }
    }

    pub fn is_session_supported(&mut self, mode: XrSessionMode) -> bool {
        if self.emulated_enabled {
            return self.emulated.is_session_supported(mode);
        }
        match mode {
            XrSessionMode::Inline => self.inline.is_session_supported(mode),
            XrSessionMode::ImmersiveVr | XrSessionMode::ImmersiveAr => {
                #[cfg(any(target_os = "windows", target_os = "linux", target_os = "android"))]
                {
                    self.openxr.is_session_supported(mode)
                }
                #[cfg(not(any(target_os = "windows", target_os = "linux", target_os = "android")))]
                {
                    false
                }
            }
        }
    }

    pub fn request_session(
        &mut self,
        mode: XrSessionMode,
        required_features: &[String],
        optional_features: &[String],
        graphics_binding: Option<&XrGraphicsBinding>,
    ) -> Result<XrSessionInfo, XrError> {
        if mode.is_immersive() && self.active_immersive_session.is_some() {
            return Err(XrError::invalid_state(
                "An active immersive XRSession already exists",
            ));
        }

        let session_id = self.next_session_id;
        self.next_session_id = self.next_session_id.wrapping_add(1).max(1);

        let (owner, info) = if self.emulated_enabled {
            let info = self.emulated.request_session(
                session_id,
                mode,
                required_features,
                optional_features,
                graphics_binding,
            )?;
            (SessionOwner::Emulated, info)
        } else if mode == XrSessionMode::Inline {
            let info = self.inline.request_session(
                session_id,
                mode,
                required_features,
                optional_features,
                graphics_binding,
            )?;
            (SessionOwner::Inline, info)
        } else {
            #[cfg(any(target_os = "windows", target_os = "linux", target_os = "android"))]
            {
                let info = self.openxr.request_session(
                    session_id,
                    mode,
                    required_features,
                    optional_features,
                    graphics_binding,
                )?;
                (SessionOwner::OpenXr, info)
            }
            #[cfg(not(any(target_os = "windows", target_os = "linux", target_os = "android")))]
            {
                return Err(XrError::not_supported(format!(
                    "Immersive mode '{}' is not supported on this platform",
                    mode.as_str()
                )));
            }
        };

        self.session_owners.insert(session_id, owner);
        if mode.is_immersive() {
            self.active_immersive_session = Some(session_id);
        }
        Ok(info)
    }

    pub fn end_session(&mut self, session_id: u32) {
        if self.active_immersive_session == Some(session_id) {
            self.active_immersive_session = None;
        }
        let Some(owner) = self.session_owners.remove(&session_id) else {
            return;
        };
        match owner {
            SessionOwner::Inline => self.inline.end_session(session_id),
            #[cfg(any(target_os = "windows", target_os = "linux", target_os = "android"))]
            SessionOwner::OpenXr => self.openxr.end_session(session_id),
            SessionOwner::Emulated => self.emulated.end_session(session_id),
        }
    }

    pub fn update_render_state(
        &mut self,
        session_id: u32,
        depth_near: f64,
        depth_far: f64,
        inline_vertical_fov: Option<f64>,
    ) -> Result<(), XrError> {
        let Some(&owner) = self.session_owners.get(&session_id) else {
            return Err(XrError::invalid_state("XRSession not found or already ended"));
        };
        match owner {
            SessionOwner::Inline => {
                self.inline
                    .update_render_state(session_id, depth_near, depth_far, inline_vertical_fov)
            }
            #[cfg(any(target_os = "windows", target_os = "linux", target_os = "android"))]
            SessionOwner::OpenXr => {
                self.openxr
                    .update_render_state(session_id, depth_near, depth_far, inline_vertical_fov)
            }
            SessionOwner::Emulated => {
                self.emulated
                    .update_render_state(session_id, depth_near, depth_far, inline_vertical_fov)
            }
        }
    }

    pub fn update_target_frame_rate(&mut self, session_id: u32, rate: f64) -> Result<f64, XrError> {
        let Some(&owner) = self.session_owners.get(&session_id) else {
            return Err(XrError::invalid_state("XRSession not found or already ended"));
        };
        match owner {
            SessionOwner::Inline => self.inline.update_target_frame_rate(session_id, rate),
            #[cfg(any(target_os = "windows", target_os = "linux", target_os = "android"))]
            SessionOwner::OpenXr => self.openxr.update_target_frame_rate(session_id, rate),
            SessionOwner::Emulated => self.emulated.update_target_frame_rate(session_id, rate),
        }
    }

    pub fn get_bounds_geometry(&self, session_id: u32) -> Option<Vec<f64>> {
        let &owner = self.session_owners.get(&session_id)?;
        match owner {
            SessionOwner::Inline => self.inline.get_bounds_geometry(session_id),
            #[cfg(any(target_os = "windows", target_os = "linux", target_os = "android"))]
            SessionOwner::OpenXr => self.openxr.get_bounds_geometry(session_id),
            SessionOwner::Emulated => self.emulated.get_bounds_geometry(session_id),
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn create_swapchain(
        &mut self,
        session_id: u32,
        width: u32,
        height: u32,
        sample_count: u32,
        depth: bool,
        stencil: bool,
        alpha: bool,
    ) -> Result<XrSwapchainInfo, XrError> {
        let Some(&owner) = self.session_owners.get(&session_id) else {
            return Err(XrError::invalid_state("XRSession not found or already ended"));
        };
        let swapchain_id = self.next_swapchain_id;
        self.next_swapchain_id = self.next_swapchain_id.wrapping_add(1).max(1);
        match owner {
            SessionOwner::Inline => self.inline.create_swapchain(
                session_id,
                swapchain_id,
                width,
                height,
                sample_count,
                depth,
                stencil,
                alpha,
            ),
            #[cfg(any(target_os = "windows", target_os = "linux", target_os = "android"))]
            SessionOwner::OpenXr => self.openxr.create_swapchain(
                session_id,
                swapchain_id,
                width,
                height,
                sample_count,
                depth,
                stencil,
                alpha,
            ),
            SessionOwner::Emulated => self.emulated.create_swapchain(
                session_id,
                swapchain_id,
                width,
                height,
                sample_count,
                depth,
                stencil,
                alpha,
            ),
        }
    }

    pub fn destroy_swapchain(&mut self, session_id: u32, swapchain_id: u32) {
        let Some(&owner) = self.session_owners.get(&session_id) else {
            return;
        };
        match owner {
            SessionOwner::Inline => self.inline.destroy_swapchain(session_id, swapchain_id),
            #[cfg(any(target_os = "windows", target_os = "linux", target_os = "android"))]
            SessionOwner::OpenXr => self.openxr.destroy_swapchain(session_id, swapchain_id),
            SessionOwner::Emulated => self.emulated.destroy_swapchain(session_id, swapchain_id),
        }
    }

    pub fn begin_frame(&mut self, session_id: u32) -> Option<XrNativeFrame> {
        let &owner = self.session_owners.get(&session_id)?;
        match owner {
            SessionOwner::Inline => self.inline.begin_frame(session_id),
            #[cfg(any(target_os = "windows", target_os = "linux", target_os = "android"))]
            SessionOwner::OpenXr => self.openxr.begin_frame(session_id),
            SessionOwner::Emulated => self.emulated.begin_frame(session_id),
        }
    }

    pub fn end_frame(&mut self, session_id: u32, swapchain_id: u32) {
        let Some(&owner) = self.session_owners.get(&session_id) else {
            return;
        };
        match owner {
            SessionOwner::Inline => self.inline.end_frame(session_id, swapchain_id),
            #[cfg(any(target_os = "windows", target_os = "linux", target_os = "android"))]
            SessionOwner::OpenXr => self.openxr.end_frame(session_id, swapchain_id),
            SessionOwner::Emulated => self.emulated.end_frame(session_id, swapchain_id),
        }
    }

    pub fn poll_events(&mut self, session_id: u32) -> Vec<XrNativeEvent> {
        let Some(&owner) = self.session_owners.get(&session_id) else {
            return Vec::new();
        };
        match owner {
            SessionOwner::Inline => self.inline.poll_events(session_id),
            #[cfg(any(target_os = "windows", target_os = "linux", target_os = "android"))]
            SessionOwner::OpenXr => self.openxr.poll_events(session_id),
            SessionOwner::Emulated => self.emulated.poll_events(session_id),
        }
    }

    pub fn set_inline_orientation(&mut self, session_id: u32, quat: [f64; 4]) {
        let Some(&owner) = self.session_owners.get(&session_id) else {
            return;
        };
        match owner {
            SessionOwner::Inline => self.inline.set_inline_orientation(session_id, quat),
            #[cfg(any(target_os = "windows", target_os = "linux", target_os = "android"))]
            SessionOwner::OpenXr => self.openxr.set_inline_orientation(session_id, quat),
            SessionOwner::Emulated => self.emulated.set_inline_orientation(session_id, quat),
        }
    }

    // --- Emulated test mutation helpers ---

    pub fn emulated_set_viewer_pose(
        &mut self,
        session_id: u32,
        pos: [f64; 3],
        ori: [f64; 4],
    ) -> Result<(), XrError> {
        self.emulated.set_viewer_pose(session_id, pos, ori)
    }

    pub fn emulated_add_input_source(
        &mut self,
        session_id: u32,
        handedness: XrHandedness,
        target_ray_mode: XrTargetRayMode,
        profiles: Vec<String>,
    ) -> Result<u32, XrError> {
        self.emulated
            .add_input_source(session_id, handedness, target_ray_mode, profiles)
    }

    pub fn emulated_remove_input_source(&mut self, session_id: u32, source_id: u32) {
        self.emulated.remove_input_source(session_id, source_id);
    }

    pub fn emulated_trigger_select(&mut self, session_id: u32, source_id: u32, cancelled: bool) {
        self.emulated.trigger_select(session_id, source_id, cancelled);
    }

    pub fn emulated_trigger_squeeze(&mut self, session_id: u32, source_id: u32, cancelled: bool) {
        self.emulated
            .trigger_squeeze(session_id, source_id, cancelled);
    }

    pub fn emulated_set_visibility(&mut self, session_id: u32, state: XrVisibilityState) {
        self.emulated.set_visibility(session_id, state);
    }

    pub fn emulated_trigger_reset(&mut self, session_id: u32) {
        self.emulated.trigger_reset(session_id);
    }

    #[cfg(target_os = "android")]
    pub fn init_android_loader(&mut self, vm: *mut std::ffi::c_void, activity: *mut std::ffi::c_void) -> bool {
        let ok = openxr_backend::init_android_loader(vm, activity);
        self.openxr.invalidate_probe();
        ok
    }
}

static RUNTIME: OnceLock<Mutex<XrRuntimeManager>> = OnceLock::new();

pub fn runtime() -> &'static Mutex<XrRuntimeManager> {
    RUNTIME.get_or_init(|| Mutex::new(XrRuntimeManager::new()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::math::{perspective_asymmetric, perspective_symmetric, RigidTransform};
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

    #[test]
    fn default_production_mode_inline_only_without_hmd() {
        let mut mgr = XrRuntimeManager::new();
        mgr.set_emulated(false);
        assert!(!mgr.is_emulated());
        assert!(mgr.is_session_supported(XrSessionMode::Inline));

        let s1 = mgr
            .request_session(XrSessionMode::Inline, &[], &["local".into()], None)
            .unwrap();
        assert_eq!(s1.mode, "inline");
        assert_eq!(s1.environment_blend_mode, "opaque");
        assert_eq!(s1.interaction_mode, "screen-space");
        assert!(s1.enabled_features.contains(&"viewer".to_string()));
        assert!(s1.enabled_features.contains(&"local".to_string()));

        // Multiple concurrent inline sessions are allowed
        let s2 = mgr
            .request_session(XrSessionMode::Inline, &[], &[], None)
            .unwrap();
        assert_ne!(s1.session_id, s2.session_id);

        // Orientation update works
        let q = [0.0, 0.70710678, 0.0, 0.70710678];
        mgr.set_inline_orientation(s1.session_id, q);
        let frame = mgr.begin_frame(s1.session_id).unwrap();
        assert!(frame.should_render);
        assert_eq!(frame.views.len(), 1);
        assert_eq!(frame.views[0].eye, "none");
        let pose = frame.viewer_pose.unwrap();
        assert!(approx(pose.orientation[1], q[1], 1e-5));

        // Unsupported required feature on inline rejects with NotSupportedError
        let err = mgr
            .request_session(XrSessionMode::Inline, &["bounded-floor".into()], &[], None)
            .unwrap_err();
        assert_eq!(err.name, "NotSupportedError");

        mgr.end_session(s1.session_id);
        mgr.end_session(s2.session_id);
    }

    #[test]
    fn emulated_vr_ar_stereo_bounds_inputs_and_concurrency() {
        let mut mgr = XrRuntimeManager::new();
        mgr.set_emulated(true);
        assert!(mgr.is_session_supported(XrSessionMode::ImmersiveVr));
        assert!(mgr.is_session_supported(XrSessionMode::ImmersiveAr));

        let vr = mgr
            .request_session(
                XrSessionMode::ImmersiveVr,
                &["local-floor".into(), "bounded-floor".into()],
                &["unbounded".into(), "nonexistent-feature".into()],
                None,
            )
            .unwrap();
        assert_eq!(vr.environment_blend_mode, "opaque");
        assert_eq!(vr.interaction_mode, "world-space");
        assert_eq!(vr.frame_rate, Some(90.0));
        assert_eq!(vr.supported_frame_rates, Some(vec![72.0, 90.0, 120.0]));

        // Max 1 active immersive session enforced
        let dup = mgr
            .request_session(XrSessionMode::ImmersiveAr, &[], &[], None)
            .unwrap_err();
        assert_eq!(dup.name, "InvalidStateError");

        // Bounds geometry is 4 clockwise corners * 4 coords = 16 floats
        let bounds = mgr.get_bounds_geometry(vr.session_id).unwrap();
        assert_eq!(bounds.len(), 16);

        // Swapchain & stereo views
        let sc = mgr
            .create_swapchain(vr.session_id, 2048, 1024, 1, true, false, true)
            .unwrap();
        assert_eq!(sc.width, 2048);

        mgr.emulated_set_viewer_pose(vr.session_id, [1.0, 0.2, -0.5], [0.0, 0.0, 0.0, 1.0])
            .unwrap();
        let src_id = mgr
            .emulated_add_input_source(
                vr.session_id,
                XrHandedness::Right,
                XrTargetRayMode::TrackedPointer,
                vec!["oculus-touch-v3".into()],
            )
            .unwrap();
        mgr.emulated_trigger_select(vr.session_id, src_id, false);
        mgr.emulated_trigger_squeeze(vr.session_id, src_id, true);

        let frame = mgr.begin_frame(vr.session_id).unwrap();
        assert!(frame.should_render);
        assert_eq!(frame.views.len(), 2);
        assert_eq!(frame.views[0].eye, "left");
        assert_eq!(frame.views[1].eye, "right");
        assert!(approx(frame.views[1].position[0] - frame.views[0].position[0], 0.064, 1e-6));
        assert_eq!(frame.input_sources.len(), 1);
        assert_eq!(frame.input_sources[0].handedness, "right");
        assert!(frame.input_sources[0].gamepad.is_some());
        mgr.end_frame(vr.session_id, sc.swapchain_id);

        let events = mgr.poll_events(vr.session_id);
        let kinds: Vec<&str> = events.iter().map(|e| e.kind.as_str()).collect();
        assert_eq!(
            kinds,
            vec![
                "inputsourceschange",
                "selectstart",
                "select",
                "selectend",
                "squeezestart",
                "squeezeend"
            ]
        );

        // Frame rate change
        let applied = mgr.update_target_frame_rate(vr.session_id, 120.0).unwrap();
        assert_eq!(applied, 120.0);
        let ev2 = mgr.poll_events(vr.session_id);
        assert_eq!(ev2.len(), 1);
        assert_eq!(ev2[0].kind, "frameratechange");

        // Visibility hidden suppresses poses
        mgr.emulated_set_visibility(vr.session_id, XrVisibilityState::Hidden);
        let hidden_frame = mgr.begin_frame(vr.session_id).unwrap();
        assert!(!hidden_frame.should_render);
        assert!(hidden_frame.viewer_pose.is_none());

        // End VR, now AR can start
        mgr.end_session(vr.session_id);
        let ar = mgr
            .request_session(XrSessionMode::ImmersiveAr, &[], &[], None)
            .unwrap();
        assert_eq!(ar.environment_blend_mode, "alpha-blend");
        mgr.end_session(ar.session_id);
    }
}
