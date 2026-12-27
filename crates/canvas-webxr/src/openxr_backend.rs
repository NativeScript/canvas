//! Immersive sessions through the OpenXR runtime. Its loader is opened at run time, so nothing
//! changes for an app on a machine without one.
//!
//! WebXR has a session before it has a WebGL context or WebGPU device, OpenXR the reverse. The
//! OpenXR session is therefore made by the first layer, whose context it is bound to. From then on
//! every call that may touch graphics runs where that context may be used.

use openxr as xr;
use parking_lot::Mutex;

use crate::backend::XrBackend;
use crate::emulated::rectangle;
use crate::graphics::{XrGraphicsBinding, XrGraphicsDevice};
use crate::math::perspective_asymmetric;
use crate::openxr_input::Input;
use crate::openxr_renderer::{create_session, NewSession, Passthrough, Renderer, Shown};
use crate::types::{
    XrEnvironmentBlendMode, XrError, XrEye, XrFeatures, XrInteractionMode, XrNativeEvent,
    XrNativeFrame, XrNativePose, XrNativeView, XrReferenceSpaceType, XrSessionInfo, XrSessionInit,
    XrSessionMode, XrSwapchainInfo, XrSwapchainInit, XrVisibilityState,
};

const STEREO: xr::ViewConfigurationType = xr::ViewConfigurationType::PRIMARY_STEREO;
/// For runtimes that don't say where the floor is.
const ESTIMATED_FLOOR_OFFSET: f64 = 1.6;
const FEATURES: XrFeatures = XrFeatures::VIEWER
    .with(XrFeatures::LOCAL)
    .with(XrFeatures::LOCAL_FLOOR)
    .with(XrFeatures::BOUNDED_FLOOR);

/// A GPU, as `VkPhysicalDevice`, and the device extensions the headset needs, space separated.
#[cfg(any(target_os = "linux", target_os = "android"))]
pub struct XrVulkanDevice {
    pub physical_device: *const std::ffi::c_void,
    pub extensions: String,
}

pub(crate) fn failed(what: &str) -> impl Fn(xr::sys::Result) -> XrError + '_ {
    move |error| XrError::operation(format!("OpenXR could not {what}: {error}"))
}

/// The loader stays open: closing it between uses would lose the Android loader's setup.
fn entry() -> Result<xr::Entry, XrError> {
    static ENTRY: Mutex<Option<xr::Entry>> = Mutex::new(None);
    let mut cached = ENTRY.lock();
    if let Some(entry) = &*cached {
        return Ok(entry.clone());
    }
    let unavailable = |error: String| XrError::not_supported(format!("No OpenXR runtime: {error}"));
    // Distributions put the unversioned name in the development package.
    #[cfg(target_os = "linux")]
    let entry = unsafe { xr::Entry::load_from("libopenxr_loader.so.1".as_ref()) };
    #[cfg(not(target_os = "linux"))]
    let entry = unsafe { xr::Entry::load() };
    let entry = entry.map_err(|error| unavailable(error.to_string()))?;
    #[cfg(target_os = "android")]
    {
        if !android::is_ready() {
            return Err(unavailable("nativeInitWebXR was not called".to_owned()));
        }
        entry
            .initialize_android_loader()
            .map_err(|error| unavailable(error.to_string()))?;
    }
    *cached = Some(entry.clone());
    Ok(entry)
}

#[cfg(target_os = "android")]
pub mod android {
    use std::ffi::c_void;
    use std::sync::atomic::{AtomicBool, Ordering};

    static READY: AtomicBool = AtomicBool::new(false);

    pub(super) fn is_ready() -> bool {
        READY.load(Ordering::Acquire)
    }

    /// Only the first Activity counts: the loader is set up once per process.
    ///
    /// # Safety
    /// `activity` must be a global reference that is never deleted.
    pub unsafe fn set_activity(vm: *mut c_void, activity: *mut c_void) {
        if !READY.load(Ordering::Acquire) {
            ndk_context::initialize_android_context(vm, activity);
            READY.store(true, Ordering::Release);
        }
    }
}

struct System {
    instance: xr::Instance,
    id: xr::SystemId,
    /// Which APIs its sessions can be drawn with.
    webgl: bool,
    webgpu: bool,
}

/// How the room is seen.
#[derive(Clone, Copy)]
enum Environment {
    Blend(xr::EnvironmentBlendMode),
    Passthrough,
}

impl System {
    fn open() -> Result<Self, XrError> {
        let entry = entry()?;
        let unavailable =
            |error: xr::sys::Result| XrError::not_supported(format!("No headset: {error}"));
        let available = entry.enumerate_extensions().map_err(unavailable)?;
        let mut enabled = xr::ExtensionSet::default();
        enabled.fb_passthrough = available.fb_passthrough;
        #[cfg(target_os = "windows")]
        let (webgl, webgpu) = {
            enabled.khr_d3d11_enable = available.khr_d3d11_enable;
            enabled.khr_d3d12_enable = available.khr_d3d12_enable;
            (enabled.khr_d3d11_enable, enabled.khr_d3d12_enable)
        };
        #[cfg(target_os = "android")]
        let (webgl, webgpu) = {
            enabled.khr_android_create_instance = available.khr_android_create_instance;
            enabled.khr_opengl_es_enable = available.khr_opengl_es_enable;
            enabled.khr_vulkan_enable = available.khr_vulkan_enable;
            (enabled.khr_opengl_es_enable, enabled.khr_vulkan_enable)
        };
        #[cfg(target_os = "linux")]
        let (webgl, webgpu) = {
            let egl = available.khr_opengl_es_enable && available.mndx_egl_enable;
            enabled.khr_opengl_es_enable = egl;
            enabled.mndx_egl_enable = egl;
            enabled.khr_vulkan_enable = available.khr_vulkan_enable;
            (egl, enabled.khr_vulkan_enable)
        };
        if !webgl && !webgpu {
            return Err(XrError::not_supported(
                "The OpenXR runtime cannot be used from WebGL or WebGPU",
            ));
        }
        let app = xr::ApplicationInfo {
            application_name: "NativeScript",
            application_version: 1,
            engine_name: "canvas-webxr",
            engine_version: 1,
            api_version: xr::Version::new(1, 0, 0),
        };
        let instance = entry
            .create_instance(&app, &enabled, &[])
            .map_err(unavailable)?;
        let id = instance
            .system(xr::FormFactor::HEAD_MOUNTED_DISPLAY)
            .map_err(unavailable)?;
        Ok(Self {
            instance,
            id,
            webgl,
            webgpu,
        })
    }

    /// Meta's headsets show the room as a layer, not through a blend mode.
    fn has_passthrough(&self) -> bool {
        if self.instance.exts().fb_passthrough.is_none() {
            return false;
        }
        let mut passthrough = xr::sys::SystemPassthroughPropertiesFB {
            ty: xr::sys::SystemPassthroughPropertiesFB::TYPE,
            next: std::ptr::null(),
            supports_passthrough: xr::sys::FALSE,
        };
        let mut properties = xr::sys::SystemProperties::out(&mut passthrough as *mut _ as *mut _);
        let result = unsafe {
            (self.instance.fp().get_system_properties)(
                self.instance.as_raw(),
                self.id,
                properties.as_mut_ptr(),
            )
        };
        result.into_raw() >= 0 && passthrough.supports_passthrough == xr::sys::TRUE
    }

    fn environment(&self, mode: XrSessionMode) -> Option<Environment> {
        if let Some(blend) = self.blend_mode(mode) {
            return Some(Environment::Blend(blend));
        }
        (mode == XrSessionMode::ImmersiveAr && self.has_passthrough())
            .then_some(Environment::Passthrough)
    }

    fn blend_mode(&self, mode: XrSessionMode) -> Option<xr::EnvironmentBlendMode> {
        use xr::EnvironmentBlendMode as Blend;
        let wanted: &[Blend] = match mode {
            XrSessionMode::Inline => &[],
            // A see-through display shows black as nothing, so VR works there too.
            XrSessionMode::ImmersiveVr => &[Blend::OPAQUE, Blend::ADDITIVE],
            XrSessionMode::ImmersiveAr => &[Blend::ALPHA_BLEND, Blend::ADDITIVE],
        };
        let available = self
            .instance
            .enumerate_environment_blend_modes(self.id, STEREO)
            .unwrap_or_default();
        wanted.iter().copied().find(|mode| available.contains(mode))
    }

    /// Both eyes side by side.
    fn recommended_size(&self) -> (u32, u32) {
        self.instance
            .enumerate_view_configuration_views(self.id, STEREO)
            .ok()
            .and_then(|views| views.first().copied())
            .map_or((2048, 1024), |view| {
                (
                    view.recommended_image_rect_width.max(1) * 2,
                    view.recommended_image_rect_height.max(1),
                )
            })
    }
}

/// Destroyed in this order.
struct Running {
    passthrough: Option<Passthrough>,
    input: Input,
    local: xr::Space,
    view: xr::Space,
    stage: Option<xr::Space>,
    waiter: xr::FrameWaiter,
    renderer: Box<dyn Renderer>,
    session: xr::Session<xr::AnyGraphics>,
}

impl Running {
    fn new(
        system: &System,
        environment: Environment,
        device: XrGraphicsDevice,
    ) -> Result<Self, XrError> {
        let NewSession {
            passthrough,
            session,
            waiter,
            renderer,
        } = create_session(
            &system.instance,
            system.id,
            device,
            matches!(environment, Environment::Passthrough),
        )?;
        let space = |kind| session.create_reference_space(kind, xr::Posef::IDENTITY);
        Ok(Self {
            passthrough,
            input: Input::new(&system.instance, &session)?,
            local: space(xr::ReferenceSpaceType::LOCAL).map_err(failed("create a local space"))?,
            view: space(xr::ReferenceSpaceType::VIEW).map_err(failed("create a view space"))?,
            // Not every runtime knows the room.
            stage: space(xr::ReferenceSpaceType::STAGE).ok(),
            waiter,
            renderer,
            session,
        })
    }

    /// Starts the frame and returns the image to draw into, or None to leave it empty.
    fn begin(&mut self, frame: &xr::FrameState) -> Option<usize> {
        if !self.renderer.begin_frame() {
            return None;
        }
        let image = frame
            .should_render
            .then(|| self.renderer.acquire_image())
            .flatten();
        if image.is_none() {
            self.end(frame, xr::EnvironmentBlendMode::OPAQUE, None);
        }
        image
    }

    fn end(
        &mut self,
        frame: &xr::FrameState,
        blend: xr::EnvironmentBlendMode,
        views: Option<&[xr::View]>,
    ) {
        self.renderer.end_frame(
            frame.predicted_display_time,
            blend,
            self.passthrough.as_ref().map(|room| &room.layer),
            views.map(|views| Shown {
                space: &self.local,
                views,
            }),
        );
    }
}

/// Destroys the swapchain of `running`, if there is one.
fn drop_swapchain(binding: &XrGraphicsBinding, running: &mut Running) {
    if let Some((id, _)) = running.renderer.swapchain() {
        binding.images_expired(id);
        binding.run(|| running.renderer.destroy_swapchain());
    }
}

/// None if the runtime doesn't know which way it faces.
pub(crate) fn native_pose(location: &xr::SpaceLocation) -> Option<XrNativePose> {
    use xr::SpaceLocationFlags as Flags;
    let flags = location.location_flags;
    flags
        .contains(Flags::ORIENTATION_VALID | Flags::POSITION_VALID)
        .then(|| pose(&location.pose, !flags.contains(Flags::POSITION_TRACKED)))
}

fn pose(pose: &xr::Posef, emulated_position: bool) -> XrNativePose {
    let (p, o) = (pose.position, pose.orientation);
    XrNativePose {
        position: [p.x, p.y, p.z].map(f64::from),
        orientation: [o.x, o.y, o.z, o.w].map(f64::from),
        emulated_position,
        velocity: None,
    }
}

struct Session {
    id: u32,
    system: System,
    environment: Environment,
    webgpu: bool,
    depth: (f64, f64),
    floor_offset: f64,
    /// The context the layers draw with, and what was made for it.
    running: Option<(XrGraphicsBinding, Running)>,
    begun: bool,
    /// What JS is drawing now, and into which image.
    frame: Option<(xr::FrameState, Vec<xr::View>, usize)>,
    visibility: XrVisibilityState,
    events: Vec<XrNativeEvent>,
    storage: xr::EventDataBuffer,
}

// Raw handles, used by one thread at a time.
unsafe impl Send for Session {}

impl Session {
    fn set_visibility(&mut self, state: XrVisibilityState) {
        if self.visibility != state {
            self.visibility = state;
            self.events.push(XrNativeEvent::visibility_change(state));
        }
    }

    fn poll(&mut self) {
        let mut storage = std::mem::replace(&mut self.storage, xr::EventDataBuffer::new());
        while let Ok(Some(event)) = self.system.instance.poll_event(&mut storage) {
            match event {
                xr::Event::SessionStateChanged(change) => self.state_changed(change.state()),
                xr::Event::InteractionProfileChanged(_) => {
                    if let Some((_, running)) = &mut self.running {
                        running
                            .input
                            .profiles_changed(&self.system.instance, &running.session);
                    }
                }
                xr::Event::ReferenceSpaceChangePending(change) => {
                    let spaces: &[_] = match change.reference_space_type() {
                        xr::ReferenceSpaceType::LOCAL => &[
                            XrReferenceSpaceType::Local,
                            XrReferenceSpaceType::LocalFloor,
                        ],
                        xr::ReferenceSpaceType::STAGE => &[XrReferenceSpaceType::BoundedFloor],
                        _ => &[],
                    };
                    self.events.extend(
                        spaces
                            .iter()
                            .map(|&space| XrNativeEvent::reset(Some(space))),
                    );
                }
                xr::Event::InstanceLossPending(_) => self.events.push(XrNativeEvent::end()),
                _ => {}
            }
        }
        self.storage = storage;
    }

    fn state_changed(&mut self, state: xr::SessionState) {
        use xr::SessionState as State;
        match state {
            State::READY => {
                if let Some((_, running)) = &self.running {
                    self.begun = running.session.begin(STEREO).is_ok();
                }
            }
            State::SYNCHRONIZED => self.set_visibility(XrVisibilityState::Hidden),
            State::VISIBLE => self.set_visibility(XrVisibilityState::VisibleBlurred),
            State::FOCUSED => self.set_visibility(XrVisibilityState::Visible),
            State::STOPPING => {
                self.begun = false;
                self.set_visibility(XrVisibilityState::Hidden);
                if let Some((_, running)) = &self.running {
                    let _ = running.session.end();
                }
            }
            State::EXITING | State::LOSS_PENDING => {
                self.begun = false;
                self.events.push(XrNativeEvent::end());
            }
            _ => {}
        }
    }

    fn begin_frame(&mut self) -> Option<XrNativeFrame> {
        self.poll();
        if !self.begun || self.frame.is_some() {
            return None;
        }
        let depth = self.depth;
        let (binding, running) = self.running.as_mut()?;
        // Blocks until the runtime wants the next frame, so not on the context's thread.
        let state = running.waiter.wait().ok()?;
        let image = binding.run(|| running.begin(&state))?;
        let raw = running.renderer.images()[image];
        let time = state.predicted_display_time;

        let running = &*running;
        let (_, swapchain) = running.renderer.swapchain()?;
        let (flags, views) = running
            .session
            .locate_views(STEREO, time, &running.local)
            .unwrap_or_default();
        let tracked = flags
            .contains(xr::ViewStateFlags::ORIENTATION_VALID | xr::ViewStateFlags::POSITION_VALID);
        let viewer_pose = running
            .view
            .locate(&running.local, time)
            .ok()
            .and_then(|location| native_pose(&location))
            .filter(|_| tracked);
        if let Some(floor) = running
            .stage
            .as_ref()
            .and_then(|stage| running.local.locate(stage, time).ok())
            .and_then(|location| native_pose(&location))
        {
            self.floor_offset = floor.position[1];
        }

        let frame = XrNativeFrame {
            predicted_display_time: time.as_nanos() as f64 / 1e6,
            should_render: true,
            visibility_state: self.visibility,
            viewer_pose,
            floor_offset_y: self.floor_offset,
            views: views
                .iter()
                .enumerate()
                .filter(|_| tracked)
                .map(|(index, view)| {
                    let XrNativePose {
                        position,
                        orientation,
                        ..
                    } = pose(&view.pose, false);
                    let fov = view.fov;
                    XrNativeView {
                        eye: if index == 0 {
                            XrEye::Left
                        } else {
                            XrEye::Right
                        },
                        position,
                        orientation,
                        projection_matrix: perspective_asymmetric(
                            fov.angle_left as f64,
                            fov.angle_right as f64,
                            fov.angle_up as f64,
                            fov.angle_down as f64,
                            depth.0,
                            depth.1,
                        ),
                        viewport: swapchain.eye_viewport(index),
                        recommended_viewport_scale: None,
                    }
                })
                .collect(),
            input_sources: self
                .running
                .as_mut()
                .map(|(_, running)| {
                    let Running {
                        input,
                        session,
                        local,
                        ..
                    } = running;
                    input.sources(session, local, time, &mut self.events)
                })
                .unwrap_or_default(),
            color_texture: match (self.webgpu, cfg!(windows)) {
                (true, _) => image as u32 + 1,
                (false, true) => 0,
                (false, false) => raw as u32,
            },
            color_texture_d3d11: if cfg!(windows) && !self.webgpu {
                raw
            } else {
                0
            },
        };
        self.frame = Some((state, if tracked { views } else { Vec::new() }, image));
        Some(frame)
    }

    fn end_frame(&mut self, rendered: bool) {
        let Some((state, views, image)) = self.frame.take() else {
            return;
        };
        let blend = match self.environment {
            Environment::Blend(blend) => blend,
            Environment::Passthrough => xr::EnvironmentBlendMode::OPAQUE,
        };
        let Some((binding, running)) = &mut self.running else {
            return;
        };
        if let Some((id, _)) = running.renderer.swapchain() {
            binding.image_drawn(id, image);
        }
        binding.run(|| {
            running.renderer.release_image();
            let shown = rendered && !views.is_empty();
            running.end(&state, blend, shown.then_some(views.as_slice()));
        });
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        self.end_frame(false);
        if let Some((binding, mut running)) = self.running.take() {
            drop_swapchain(&binding, &mut running);
            binding.run(|| drop(running));
        }
    }
}

struct Probe {
    runtime: String,
    vr: bool,
    ar: bool,
}

#[derive(Default)]
pub struct OpenXrBackend {
    /// Kept once a headset was found; until then every question looks again.
    probe: Option<Probe>,
    session: Option<Session>,
}

impl OpenXrBackend {
    fn probe(&mut self) -> Option<&Probe> {
        if self.probe.is_none() {
            let system = System::open().ok()?;
            self.probe = Some(Probe {
                runtime: system
                    .instance
                    .properties()
                    .map(|properties| properties.runtime_name)
                    .unwrap_or_default(),
                vr: system.environment(XrSessionMode::ImmersiveVr).is_some(),
                ar: system.environment(XrSessionMode::ImmersiveAr).is_some(),
            });
        }
        self.probe.as_ref()
    }

    /// Asks the running session's headset, if there is one: a runtime may allow only one instance.
    fn with_system<R>(&self, ask: impl FnOnce(&System) -> xr::Result<R>) -> Option<R> {
        let opened;
        let system = match &self.session {
            Some(session) => &session.system,
            None => {
                opened = System::open().ok()?;
                &opened
            }
        };
        system.webgpu.then(|| ask(system).ok()).flatten()
    }

    #[cfg(any(target_os = "linux", target_os = "android"))]
    pub fn vulkan_device(&self, instance: *const std::ffi::c_void) -> Option<XrVulkanDevice> {
        self.with_system(|system| {
            Ok(XrVulkanDevice {
                physical_device: unsafe {
                    system.instance.vulkan_graphics_device(system.id, instance)
                }?,
                extensions: system.instance.vulkan_legacy_device_extensions(system.id)?,
            })
        })
    }

    #[cfg(target_os = "windows")]
    pub fn d3d12_adapter(&self) -> Option<u64> {
        let luid = self.with_system(|system| {
            let requirements = system
                .instance
                .graphics_requirements::<xr::D3D12>(system.id)?;
            Ok(requirements.adapter_luid)
        })?;
        Some(luid.LowPart as u64 | (luid.HighPart as u32 as u64) << 32)
    }

    pub fn runtime_name(&mut self) -> Option<String> {
        self.probe().map(|probe| probe.runtime.clone())
    }

    fn session(&mut self, id: u32) -> Result<&mut Session, XrError> {
        self.session
            .as_mut()
            .filter(|session| session.id == id)
            .ok_or_else(|| XrError::invalid_state("The XRSession has ended"))
    }
}

impl XrBackend for OpenXrBackend {
    fn is_session_supported(&mut self, mode: XrSessionMode) -> bool {
        match mode {
            XrSessionMode::Inline => false,
            XrSessionMode::ImmersiveVr => self.probe().is_some_and(|probe| probe.vr),
            XrSessionMode::ImmersiveAr => self.probe().is_some_and(|probe| probe.ar),
        }
    }

    fn request_session(
        &mut self,
        session_id: u32,
        init: &XrSessionInit,
    ) -> Result<XrSessionInfo, XrError> {
        if self.session.is_some() {
            return Err(XrError::invalid_state(
                "There is already an immersive XRSession",
            ));
        }
        let system = System::open()?;
        let features = init.enable(if system.webgpu {
            FEATURES.with(XrFeatures::WEBGPU)
        } else {
            FEATURES
        })?;
        let webgpu = features.contains(XrFeatures::WEBGPU);
        if !webgpu && !system.webgl {
            return Err(XrError::not_supported(
                "This headset needs the 'webgpu' feature",
            ));
        }
        let environment = system.environment(init.mode).ok_or_else(|| {
            XrError::not_supported(format!("No headset for '{}'", init.mode.as_str()))
        })?;
        let (recommended_width, recommended_height) = system.recommended_size();
        self.session = Some(Session {
            id: session_id,
            system,
            environment,
            webgpu,
            depth: (0.1, 1000.0),
            floor_offset: ESTIMATED_FLOOR_OFFSET,
            running: None,
            begun: false,
            frame: None,
            visibility: XrVisibilityState::Visible,
            events: Vec::new(),
            storage: xr::EventDataBuffer::new(),
        });
        Ok(XrSessionInfo {
            session_id,
            environment_blend_mode: match environment {
                Environment::Passthrough
                | Environment::Blend(xr::EnvironmentBlendMode::ALPHA_BLEND) => {
                    XrEnvironmentBlendMode::AlphaBlend
                }
                Environment::Blend(xr::EnvironmentBlendMode::ADDITIVE) => {
                    XrEnvironmentBlendMode::Additive
                }
                _ => XrEnvironmentBlendMode::Opaque,
            },
            interaction_mode: XrInteractionMode::WorldSpace,
            visibility_state: XrVisibilityState::Visible,
            features,
            recommended_width,
            recommended_height,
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

    fn bounds_geometry(&self, session_id: u32) -> Option<Vec<f64>> {
        let session = self.session.as_ref().filter(|s| s.id == session_id)?;
        let (_, running) = session.running.as_ref()?;
        let bounds = running
            .session
            .reference_space_bounds_rect(xr::ReferenceSpaceType::STAGE)
            .ok()??;
        (bounds.width > 0.0 && bounds.height > 0.0)
            .then(|| rectangle(bounds.width as f64 / 2.0, bounds.height as f64 / 2.0))
    }

    fn create_swapchain(
        &mut self,
        session_id: u32,
        swapchain_id: u32,
        init: &XrSwapchainInit,
        binding: Option<XrGraphicsBinding>,
    ) -> Result<XrSwapchainInfo, XrError> {
        let session = self.session(session_id)?;
        let binding = binding
            .ok_or_else(|| XrError::invalid_state("The layer's context has no native device"))?;
        if let Some((current, _)) = &session.running {
            if !current.is_same_context(&binding) {
                return Err(XrError::invalid_state(
                    "The XRSession already renders with another context or device",
                ));
            }
        }
        // An image can't be swapped from under the frame being drawn.
        session.end_frame(false);
        let init = XrSwapchainInit {
            width: init.width.max(2),
            height: init.height.max(1),
            ..*init
        };
        if session.running.is_none() {
            let device = binding.device();
            let running =
                binding.run(|| Running::new(&session.system, session.environment, device))?;
            session.running = Some((binding, running));
        }
        let (binding, running) = session.running.as_mut().expect("set above");
        drop_swapchain(binding, running);
        binding.run(|| running.renderer.create_swapchain(swapchain_id, &init))?;
        Ok(XrSwapchainInfo {
            swapchain_id,
            width: init.width,
            height: init.height,
        })
    }

    fn swapchain_images(&self, session_id: u32, swapchain_id: u32) -> Vec<u64> {
        self.session
            .as_ref()
            .filter(|session| session.id == session_id)
            .and_then(|session| session.running.as_ref())
            .filter(|(_, running)| {
                matches!(running.renderer.swapchain(), Some((id, _)) if id == swapchain_id)
            })
            .map(|(_, running)| running.renderer.images().to_vec())
            .unwrap_or_default()
    }

    fn destroy_swapchain(&mut self, session_id: u32, swapchain_id: u32) {
        let Ok(session) = self.session(session_id) else {
            return;
        };
        let current = session.running.as_ref().is_some_and(|(_, running)| {
            matches!(running.renderer.swapchain(), Some((id, _)) if id == swapchain_id)
        });
        if current {
            session.end_frame(false);
            if let Some((binding, running)) = &mut session.running {
                drop_swapchain(binding, running);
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

    fn input_profiles(&self, session_id: u32, source_id: u32) -> Vec<String> {
        self.session
            .as_ref()
            .filter(|session| session.id == session_id)
            .and_then(|session| session.running.as_ref())
            .map(|(_, running)| running.input.profiles(source_id))
            .unwrap_or_default()
    }
}
