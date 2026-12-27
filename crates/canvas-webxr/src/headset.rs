//! Immersive VR on a headset whose compositor belongs to the platform code (visionOS's Compositor
//! Services). It is drawn to with WebGPU, and gives a new texture for every frame.

use std::ffi::c_void;
use std::sync::Arc;

use crate::backend::XrBackend;
use crate::graphics::{XrGraphicsBinding, XrGraphicsDevice};
use crate::math::{facing, rotate_vec3, with_depth_range, RigidTransform};
use crate::orientation::recentring;
use crate::presses::Presses;
use crate::types::{
    XrColorFormat, XrEnvironmentBlendMode, XrError, XrEye, XrFeatures, XrHandedness,
    XrInteractionMode, XrNativeEvent, XrNativeFrame, XrNativeInputSource, XrNativePose,
    XrNativeView, XrNativeViewport, XrSessionInfo, XrSessionInit, XrSessionMode, XrSwapchainImages,
    XrSwapchainInfo, XrSwapchainInit, XrTargetRayMode, XrVisibilityState,
};

/// Poses are in the headset's space, y up, whose origin is on the floor.
#[derive(Debug, Clone, Copy)]
pub struct XrHeadsetView {
    pub pose: RigidTransform,
    /// In any depth range: the session's replaces it.
    pub projection: [f64; 16],
    pub viewport: XrNativeViewport,
}

#[derive(Debug, Clone)]
pub struct XrHeadsetFrame {
    /// Milliseconds.
    pub time: f64,
    /// None until the headset is tracked.
    pub head: Option<RigidTransform>,
    /// One, or the left eye's and the right eye's.
    pub views: Vec<XrHeadsetView>,
    /// An `MTLTexture`, `bgra8unorm`, with an array layer per view. Valid until `end_frame`.
    pub texture: *mut c_void,
}

/// What the headset draws for each view.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct XrHeadsetSize {
    pub views: u32,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum XrHeadsetState {
    Running,
    Paused,
    /// By the person wearing it. It doesn't come back.
    Closed,
}

pub trait XrHeadset: Send + Sync {
    fn supported(&self) -> bool;
    /// None if the headset's space isn't open.
    fn start(&self) -> Option<XrHeadsetSize>;
    /// Closes the space.
    fn stop(&self);
    fn state(&self) -> XrHeadsetState;
    /// None when it isn't time for one. Otherwise `end_frame` follows.
    fn begin_frame(&self) -> Option<XrHeadsetFrame>;
    /// `queue` is the `MTLCommandQueue` that drew the frame, or null. Black if nothing was drawn.
    fn end_frame(&self, queue: *mut c_void, drawn: bool);
}

#[derive(Debug, Clone, Copy)]
pub struct Pinch {
    pub handedness: XrHandedness,
    pub ray_origin: [f64; 3],
    pub ray_direction: [f64; 3],
    pub hand: Option<RigidTransform>,
}

const FEATURES: XrFeatures = XrFeatures::VIEWER
    .with(XrFeatures::LOCAL)
    .with(XrFeatures::LOCAL_FLOOR)
    .with(XrFeatures::WEBGPU)
    .with(XrFeatures::UNBOUNDED);

struct Session {
    id: u32,
    headset: Arc<dyn XrHeadset>,
    size: XrHeadsetSize,
    depth: (f64, f64),
    /// From the headset's space to the session's, which starts where the head first is, level and
    /// facing the way it does.
    origin: Option<RigidTransform>,
    eye_height: f64,
    visibility: XrVisibilityState,
    swapchain: Option<(u32, XrGraphicsBinding)>,
    in_frame: bool,
    pinches: Presses<Pinch>,
    events: Vec<XrNativeEvent>,
}

impl Session {
    fn set_visibility(&mut self, visibility: XrVisibilityState) {
        if self.visibility != visibility {
            self.visibility = visibility;
            self.events
                .push(XrNativeEvent::visibility_change(visibility));
        }
    }

    fn start_at(&mut self, head: &RigidTransform) {
        let orientation = recentring(head.orientation);
        self.origin = Some(RigidTransform {
            position: rotate_vec3(orientation, head.position).map(|value| -value),
            orientation,
        });
        self.eye_height = head.position[1];
    }

    fn pose(&self, pose: RigidTransform) -> XrNativePose {
        let pose = self.origin.unwrap_or_default().mul(&pose);
        XrNativePose {
            position: pose.position,
            orientation: pose.orientation,
            emulated_position: false,
            velocity: None,
        }
    }

    fn input_sources(&mut self) -> Vec<XrNativeInputSource> {
        let pinches: Vec<_> = self.pinches.next_frame(&mut self.events).collect();
        pinches
            .into_iter()
            .map(|(id, pinch)| XrNativeInputSource {
                id,
                handedness: pinch.handedness,
                target_ray_mode: XrTargetRayMode::TransientPointer,
                target_ray_pose: Some(self.pose(RigidTransform {
                    position: pinch.ray_origin,
                    orientation: facing(pinch.ray_direction),
                })),
                grip_pose: pinch.hand.map(|hand| self.pose(hand)),
                gamepad: None,
            })
            .collect()
    }

    fn begin_frame(&mut self) -> Option<XrNativeFrame> {
        match self.headset.state() {
            XrHeadsetState::Running => self.set_visibility(XrVisibilityState::Visible),
            XrHeadsetState::Paused => {
                self.set_visibility(XrVisibilityState::Hidden);
                return None;
            }
            XrHeadsetState::Closed => {
                self.events.push(XrNativeEvent::end());
                return None;
            }
        }
        self.end_frame(false);
        let (swapchain, binding) = self.swapchain.as_ref()?;
        let frame = self.headset.begin_frame()?;
        binding.image_ready(*swapchain, frame.texture as u64);
        self.in_frame = true;
        if let (Some(head), None) = (&frame.head, &self.origin) {
            self.start_at(head);
        }
        let views = match frame.head {
            Some(_) => frame.views.as_slice(),
            None => &[],
        };
        let eyes = match views.len() {
            2 => [XrEye::Left, XrEye::Right],
            _ => [XrEye::None; 2],
        };
        Some(XrNativeFrame {
            predicted_display_time: frame.time,
            should_render: true,
            visibility_state: self.visibility,
            viewer_pose: frame.head.map(|head| self.pose(head)),
            floor_offset_y: self.eye_height,
            views: views
                .iter()
                .zip(eyes)
                .map(|(view, eye)| {
                    let pose = self.pose(view.pose);
                    XrNativeView {
                        eye,
                        position: pose.position,
                        orientation: pose.orientation,
                        projection_matrix: with_depth_range(
                            view.projection,
                            self.depth.0,
                            self.depth.1,
                        ),
                        viewport: view.viewport,
                        recommended_viewport_scale: None,
                    }
                })
                .collect(),
            input_sources: self.input_sources(),
            color_texture: 1,
            color_texture_d3d11: 0,
        })
    }

    fn end_frame(&mut self, drawn: bool) {
        if !std::mem::take(&mut self.in_frame) {
            return;
        }
        let Some((swapchain, binding)) = &self.swapchain else {
            return self.headset.end_frame(std::ptr::null_mut(), false);
        };
        let queue = match binding.device() {
            XrGraphicsDevice::Metal { queue } => queue,
            _ => std::ptr::null_mut(),
        };
        binding.image_drawn(*swapchain, 0);
        // The queue may only be used there.
        binding.run(|| self.headset.end_frame(queue, drawn));
    }

    fn drop_swapchain(&mut self) {
        self.end_frame(false);
        if let Some((swapchain, binding)) = self.swapchain.take() {
            binding.images_expired(swapchain);
        }
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        self.drop_swapchain();
        self.headset.stop();
    }
}

#[derive(Default)]
pub struct HeadsetBackend {
    pub headset: Option<Arc<dyn XrHeadset>>,
    session: Option<Session>,
}

impl HeadsetBackend {
    fn session(&mut self, id: u32) -> Result<&mut Session, XrError> {
        self.session
            .as_mut()
            .filter(|session| session.id == id)
            .ok_or_else(|| XrError::invalid_state("The XRSession has ended"))
    }

    pub fn pinch(&mut self, pointer: i32, phase: u32, pinch: Option<Pinch>) {
        if let Some(session) = &mut self.session {
            session.pinches.press(pointer, phase, pinch);
        }
    }
}

impl XrBackend for HeadsetBackend {
    fn is_session_supported(&mut self, mode: XrSessionMode) -> bool {
        mode == XrSessionMode::ImmersiveVr
            && self
                .headset
                .as_ref()
                .is_some_and(|headset| headset.supported())
    }

    fn request_session(
        &mut self,
        session_id: u32,
        init: &XrSessionInit,
    ) -> Result<XrSessionInfo, XrError> {
        let headset = self
            .headset
            .clone()
            .ok_or_else(|| XrError::not_supported("There is no headset"))?;
        let start = || {
            let features = init.enable(FEATURES)?;
            if !features.contains(XrFeatures::WEBGPU) {
                return Err(XrError::not_supported(
                    "Sessions on this headset are drawn with WebGPU: request the 'webgpu' feature",
                ));
            }
            let size = headset
                .start()
                .ok_or_else(|| XrError::not_supported("The immersive space is not open"))?;
            Ok((features, size))
        };
        let (features, size) = start().inspect_err(|_| headset.stop())?;
        self.session = Some(Session {
            id: session_id,
            headset,
            size,
            depth: (0.1, 1000.0),
            origin: None,
            eye_height: 0.0,
            visibility: XrVisibilityState::Visible,
            swapchain: None,
            in_frame: false,
            pinches: Default::default(),
            events: Vec::new(),
        });
        Ok(XrSessionInfo {
            session_id,
            environment_blend_mode: XrEnvironmentBlendMode::Opaque,
            interaction_mode: XrInteractionMode::WorldSpace,
            visibility_state: XrVisibilityState::Visible,
            features,
            // Of two eyes, whatever the headset draws.
            recommended_width: size.width * 2,
            recommended_height: size.height,
            renders_to_canvas: false,
            frame_rate: None,
            supported_frame_rates: Vec::new(),
        })
    }

    fn end_session(&mut self, session_id: u32) {
        if self.session(session_id).is_ok() {
            self.session = None;
        }
    }

    fn update_render_state(
        &mut self,
        session_id: u32,
        depth_near: f64,
        depth_far: f64,
        _inline_vertical_fov: Option<f64>,
    ) -> Result<(), XrError> {
        self.session(session_id)?.depth = (depth_near, depth_far);
        Ok(())
    }

    /// The headset sets the size.
    fn create_swapchain(
        &mut self,
        session_id: u32,
        swapchain_id: u32,
        init: &XrSwapchainInit,
        binding: Option<XrGraphicsBinding>,
    ) -> Result<XrSwapchainInfo, XrError> {
        let session = self.session(session_id)?;
        let XrSwapchainImages::Layered { format, .. } = init.images else {
            return Err(XrError::not_supported(
                "This session is drawn with WebGPU: use an XRGPUBinding",
            ));
        };
        if format != XrColorFormat::Bgra8Unorm {
            return Err(XrError::not_supported(
                "The headset only has 'bgra8unorm' textures",
            ));
        }
        let binding = binding
            .filter(|binding| matches!(binding.device(), XrGraphicsDevice::Metal { .. }))
            .ok_or_else(|| XrError::invalid_state("The headset needs a Metal device"))?;
        session.drop_swapchain();
        session.swapchain = Some((swapchain_id, binding));
        Ok(XrSwapchainInfo {
            swapchain_id,
            width: session.size.width,
            height: session.size.height,
            layers: session.size.views,
        })
    }

    fn destroy_swapchain(&mut self, session_id: u32, swapchain_id: u32) {
        if let Ok(session) = self.session(session_id) {
            if matches!(session.swapchain, Some((id, _)) if id == swapchain_id) {
                session.drop_swapchain();
            }
        }
    }

    fn begin_frame(&mut self, session_id: u32) -> Option<XrNativeFrame> {
        self.session(session_id).ok()?.begin_frame()
    }

    fn end_frame(&mut self, session_id: u32, rendered: bool) {
        if let Ok(session) = self.session(session_id) {
            session.end_frame(rendered);
        }
    }

    fn poll_events(&mut self, session_id: u32, events: &mut Vec<XrNativeEvent>) {
        if let Ok(session) = self.session(session_id) {
            events.append(&mut session.events);
        }
    }

    fn input_profiles(&self, _session_id: u32, _source_id: u32) -> Vec<String> {
        vec!["generic-hand-select".to_owned(), "generic-hand".to_owned()]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graphics::XrGraphicsContext;
    use crate::math::perspective_symmetric;
    use crate::types::XrEventKind;
    use parking_lot::Mutex;

    fn at(position: [f64; 3]) -> RigidTransform {
        RigidTransform {
            position,
            ..Default::default()
        }
    }

    #[derive(Clone)]
    struct Fake(Arc<Mutex<State>>);

    struct State {
        state: XrHeadsetState,
        views: usize,
        head: RigidTransform,
        calls: Vec<String>,
    }

    impl Fake {
        fn new(views: usize) -> Self {
            Self(Arc::new(Mutex::new(State {
                state: XrHeadsetState::Running,
                views,
                head: at([2.0, 1.5, 0.0]),
                calls: Vec::new(),
            })))
        }

        fn log(&self, call: impl Into<String>) {
            self.0.lock().calls.push(call.into());
        }

        fn calls(&self) -> Vec<String> {
            std::mem::take(&mut self.0.lock().calls)
        }
    }

    impl XrHeadset for Fake {
        fn supported(&self) -> bool {
            true
        }

        fn start(&self) -> Option<XrHeadsetSize> {
            Some(XrHeadsetSize {
                views: self.0.lock().views as u32,
                width: 40,
                height: 30,
            })
        }

        fn stop(&self) {
            self.log("stop");
        }

        fn state(&self) -> XrHeadsetState {
            self.0.lock().state
        }

        fn begin_frame(&self) -> Option<XrHeadsetFrame> {
            let state = self.0.lock();
            let view = |eye| XrHeadsetView {
                pose: state.head.mul(&at([eye as f64 * 0.5 - 0.25, 0.0, 0.0])),
                projection: perspective_symmetric(1.0, 1.0, 5.0, 6.0),
                viewport: XrNativeViewport {
                    x: 0,
                    y: 0,
                    width: 40,
                    height: 30,
                },
            };
            Some(XrHeadsetFrame {
                time: 16.0,
                head: Some(state.head),
                views: (0..state.views).map(view).collect(),
                texture: 0x10 as *mut c_void,
            })
        }

        fn end_frame(&self, queue: *mut c_void, drawn: bool) {
            self.log(format!("present {:?} {drawn}", queue as usize));
        }
    }

    impl XrGraphicsContext for Fake {
        fn device(&self) -> XrGraphicsDevice {
            XrGraphicsDevice::Metal {
                queue: 7 as *mut c_void,
            }
        }

        fn id(&self) -> usize {
            Arc::as_ptr(&self.0) as usize
        }

        fn call(&self, call: &mut dyn FnMut()) {
            call();
        }

        fn image_ready(&self, swapchain: u32, raw: u64) {
            self.log(format!("ready {swapchain} {raw}"));
        }

        fn image_drawn(&self, swapchain: u32, _image: usize) {
            self.log(format!("drawn {swapchain}"));
        }

        fn images_expired(&self, swapchain: u32) {
            self.log(format!("expired {swapchain}"));
        }
    }

    const LAYER: XrSwapchainInit = XrSwapchainInit {
        width: 10,
        height: 10,
        images: XrSwapchainImages::Layered {
            format: XrColorFormat::Bgra8Unorm,
            usage: 0x10,
        },
    };

    fn request(features: XrFeatures) -> XrSessionInit {
        XrSessionInit {
            required: features,
            ..XrSessionInit::new(XrSessionMode::ImmersiveVr)
        }
    }

    fn backend(headset: &Fake) -> HeadsetBackend {
        HeadsetBackend {
            headset: Some(Arc::new(headset.clone())),
            session: None,
        }
    }

    #[test]
    fn a_frame_goes_from_the_headset_to_the_layer_and_back() {
        let headset = Fake::new(2);
        let mut xr = backend(&headset);
        assert!(xr.is_session_supported(XrSessionMode::ImmersiveVr));
        assert!(!xr.is_session_supported(XrSessionMode::ImmersiveAr));
        let info = xr.request_session(1, &request(XrFeatures::WEBGPU)).unwrap();
        assert_eq!((info.recommended_width, info.recommended_height), (80, 30));
        assert!(xr.begin_frame(1).is_none(), "there is no layer yet");

        let binding = XrGraphicsBinding::new(headset.clone());
        let layer = xr.create_swapchain(1, 5, &LAYER, Some(binding)).unwrap();
        assert_eq!((layer.width, layer.height, layer.layers), (40, 30, 2));
        xr.update_render_state(1, 0.5, 50.0, None).unwrap();

        let frame = xr.begin_frame(1).unwrap();
        assert_eq!(frame.color_texture, 1);
        assert_eq!(frame.floor_offset_y, 1.5);
        assert_eq!(frame.viewer_pose.unwrap().position, [0.0; 3]);
        assert_eq!(frame.views[0].eye, XrEye::Left);
        assert_eq!(frame.views[1].eye, XrEye::Right);
        assert_eq!(frame.views[1].position, [0.25, 0.0, 0.0]);
        assert_eq!(
            frame.views[0].projection_matrix,
            with_depth_range(perspective_symmetric(1.0, 1.0, 1.0, 2.0), 0.5, 50.0)
        );
        xr.end_frame(1, true);
        assert_eq!(headset.calls(), ["ready 5 16", "drawn 5", "present 7 true"]);

        // The origin stays where the head was first.
        headset.0.lock().head = at([2.0, 1.0, 0.0]);
        let frame = xr.begin_frame(1).unwrap();
        assert_eq!(frame.viewer_pose.unwrap().position, [0.0, -0.5, 0.0]);
        xr.end_session(1);
        assert_eq!(
            headset.calls(),
            [
                "ready 5 16",
                "drawn 5",
                "present 7 false",
                "expired 5",
                "stop"
            ]
        );
    }

    #[test]
    fn a_session_starts_where_the_head_is() {
        let headset = Fake::new(1);
        let mut xr = backend(&headset);
        xr.request_session(1, &request(XrFeatures::WEBGPU)).unwrap();
        let binding = XrGraphicsBinding::new(headset.clone());
        xr.create_swapchain(1, 5, &LAYER, Some(binding)).unwrap();
        // Facing +x, a quarter turn to the right.
        let right = facing([1.0, 0.0, 0.0]);
        let mut head = |position| {
            headset.0.lock().head = RigidTransform {
                position,
                orientation: right,
            };
            xr.begin_frame(1).unwrap().viewer_pose.unwrap()
        };
        let close = |a: &[f64], b: &[f64]| a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-9);
        let pose = head([2.0, 1.5, 3.0]);
        assert!(close(&pose.position, &[0.0; 3]));
        assert!(close(&pose.orientation, &[0.0, 0.0, 0.0, 1.0]));
        assert!(close(&head([3.0, 1.5, 3.0]).position, &[0.0, 0.0, -1.0]));
    }

    #[test]
    fn one_view_has_no_eye() {
        let headset = Fake::new(1);
        let mut xr = backend(&headset);
        xr.request_session(1, &request(XrFeatures::WEBGPU)).unwrap();
        let binding = XrGraphicsBinding::new(headset.clone());
        let layer = xr.create_swapchain(1, 5, &LAYER, Some(binding)).unwrap();
        assert_eq!(layer.layers, 1);
        let frame = xr.begin_frame(1).unwrap();
        assert_eq!(frame.views.len(), 1);
        assert_eq!(frame.views[0].eye, XrEye::None);
    }

    #[test]
    fn a_session_that_cannot_start_closes_the_space() {
        let headset = Fake::new(2);
        let mut xr = backend(&headset);
        for features in [
            XrFeatures::VIEWER,
            XrFeatures::WEBGPU.with(XrFeatures::BOUNDED_FLOOR),
        ] {
            let error = xr.request_session(1, &request(features)).unwrap_err();
            assert_eq!(error.name, "NotSupportedError");
            assert_eq!(headset.calls(), ["stop"]);
        }
    }

    #[test]
    fn the_person_can_pause_and_close_the_space() {
        let headset = Fake::new(2);
        let mut xr = backend(&headset);
        xr.request_session(1, &request(XrFeatures::WEBGPU)).unwrap();
        let mut step = |state| {
            headset.0.lock().state = state;
            let mut events = Vec::new();
            xr.begin_frame(1);
            xr.poll_events(1, &mut events);
            events
        };
        let changed = |state| vec![XrNativeEvent::visibility_change(state)];
        assert_eq!(step(XrHeadsetState::Running), []);
        assert_eq!(
            step(XrHeadsetState::Paused),
            changed(XrVisibilityState::Hidden)
        );
        assert_eq!(step(XrHeadsetState::Paused), []);
        assert_eq!(
            step(XrHeadsetState::Running),
            changed(XrVisibilityState::Visible)
        );
        assert_eq!(step(XrHeadsetState::Closed), [XrNativeEvent::end()]);
    }

    #[test]
    fn a_pinch_is_a_transient_pointer() {
        let headset = Fake::new(2);
        let mut xr = backend(&headset);
        xr.request_session(1, &request(XrFeatures::WEBGPU)).unwrap();
        let binding = XrGraphicsBinding::new(headset.clone());
        xr.create_swapchain(1, 5, &LAYER, Some(binding)).unwrap();
        let pinch = Pinch {
            handedness: XrHandedness::Left,
            ray_origin: [2.0, 1.5, 0.0],
            ray_direction: [1.0, 0.0, 0.0],
            hand: None,
        };
        xr.pinch(9, 0, Some(pinch));
        xr.pinch(9, 2, None);
        let mut step = || {
            let mut events = Vec::new();
            let sources = xr.begin_frame(1).unwrap().input_sources;
            xr.poll_events(1, &mut events);
            let kinds: Vec<_> = events.iter().map(|event| event.kind).collect();
            (sources, kinds)
        };
        let (sources, events) = step();
        assert_eq!(events, [XrEventKind::SelectStart]);
        assert_eq!(
            sources[0].target_ray_mode,
            XrTargetRayMode::TransientPointer
        );
        assert_eq!(sources[0].handedness, XrHandedness::Left);
        let ray = sources[0].target_ray_pose.unwrap();
        assert_eq!(ray.position, [0.0; 3]);
        let ahead = crate::math::rotate_vec3(ray.orientation, [0.0, 0.0, -1.0]);
        assert!((ahead[0] - 1.0).abs() < 1e-9);
        assert_eq!(step().1, [XrEventKind::Select, XrEventKind::SelectEnd]);
        assert!(step().0.is_empty());
    }
}
