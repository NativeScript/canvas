#![cfg(any(target_os = "windows", target_os = "linux", target_os = "android"))]

use std::collections::VecDeque;
#[cfg(any(target_os = "linux", target_os = "android"))]
use std::ffi::c_void;
use std::time::Instant;

use openxr as xr;

use crate::backend::XrBackend;
use crate::math::perspective_asymmetric;
use crate::types::{
    XrEnvironmentBlendMode, XrError, XrEye, XrGraphicsBinding, XrHandedness, XrInteractionMode,
    XrNativeEvent, XrNativeFrame, XrNativeGamepad, XrNativeGamepadButton, XrNativeInputSource,
    XrNativePose, XrNativeView, XrNativeViewport, XrSessionInfo, XrSessionMode, XrSwapchainInfo,
    XrTargetRayMode, XrVisibilityState,
};

#[cfg(target_os = "windows")]
type XrGraphics = xr::D3D11;

#[cfg(target_os = "android")]
type XrGraphics = xr::OpenGlEs;

#[cfg(target_os = "linux")]
mod linux_egl {
    use openxr as xr;
    use std::ffi::c_void;
    use std::ptr;

    pub enum LinuxEglOpenGlEs {}

    pub struct SessionCreateInfo {
        pub display: *mut c_void,
        pub config: *mut c_void,
        pub context: *mut c_void,
    }

    fn load_egl_get_proc_address() -> Option<xr::sys::pfn::EglGetProcAddressMNDX> {
        use std::ffi::{c_char, c_int};
        use std::sync::OnceLock;

        const RTLD_LAZY: c_int = 0x00001;
        const RTLD_LOCAL: c_int = 0x00000;
        const RTLD_NOLOAD: c_int = 0x00004;

        extern "C" {
            fn dlopen(filename: *const c_char, flags: c_int) -> *mut c_void;
            fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void;
        }

        static EGL_GET_PROC: OnceLock<Option<xr::sys::pfn::EglGetProcAddressMNDX>> =
            OnceLock::new();
        *EGL_GET_PROC.get_or_init(|| unsafe {
            let candidates: [&[u8]; 3] = [b"libEGL.so.1\0", b"libEGL.so\0", b"libEGL.so.0\0"];
            let mut handle = ptr::null_mut();
            for lib in candidates {
                handle = dlopen(
                    lib.as_ptr() as *const c_char,
                    RTLD_LAZY | RTLD_LOCAL | RTLD_NOLOAD,
                );
                if !handle.is_null() {
                    break;
                }
            }
            if handle.is_null() {
                for lib in candidates {
                    handle = dlopen(lib.as_ptr() as *const c_char, RTLD_LAZY | RTLD_LOCAL);
                    if !handle.is_null() {
                        break;
                    }
                }
            }
            // Fall back to RTLD_DEFAULT (null handle on glibc) if libEGL was globally loaded.
            let sym = dlsym(handle, b"eglGetProcAddress\0".as_ptr() as *const c_char);
            if sym.is_null() {
                return None;
            }
            Some(std::mem::transmute::<
                *mut c_void,
                xr::sys::pfn::EglGetProcAddressMNDX,
            >(sym))
        })
    }

    impl xr::Graphics for LinuxEglOpenGlEs {
        type Requirements = xr::opengles::Requirements;
        type SessionCreateInfo = SessionCreateInfo;
        type Format = u32;
        type SwapchainImage = u32;

        fn raise_format(x: i64) -> u32 {
            x as u32
        }

        fn lower_format(x: u32) -> i64 {
            x.into()
        }

        fn requirements(inst: &xr::Instance, system: xr::SystemId) -> xr::Result<Self::Requirements> {
            <xr::OpenGlEs as xr::Graphics>::requirements(inst, system)
        }

        unsafe fn create_session(
            instance: &xr::Instance,
            system: xr::SystemId,
            info: &Self::SessionCreateInfo,
        ) -> xr::Result<xr::sys::Session> {
            let Some(get_proc_address) = load_egl_get_proc_address() else {
                return Err(xr::sys::Result::ERROR_INITIALIZATION_FAILED);
            };
            let binding = xr::sys::GraphicsBindingEGLMNDX {
                ty: xr::sys::GraphicsBindingEGLMNDX::TYPE,
                next: ptr::null(),
                get_proc_address: Some(get_proc_address),
                display: info.display,
                config: info.config,
                context: info.context,
            };
            let create_info = xr::sys::SessionCreateInfo {
                ty: xr::sys::SessionCreateInfo::TYPE,
                next: &binding as *const _ as *const c_void,
                create_flags: Default::default(),
                system_id: system,
            };
            let mut out = xr::sys::Session::NULL;
            let res = (instance.fp().create_session)(instance.as_raw(), &create_info, &mut out);
            if res.into_raw() >= 0 {
                Ok(out)
            } else {
                Err(res)
            }
        }

        fn enumerate_swapchain_images(
            swapchain: &xr::Swapchain<Self>,
        ) -> xr::Result<Vec<Self::SwapchainImage>> {
            let mut count = 0u32;
            let res = unsafe {
                (swapchain.instance().fp().enumerate_swapchain_images)(
                    swapchain.as_raw(),
                    0,
                    &mut count,
                    ptr::null_mut(),
                )
            };
            if res.into_raw() < 0 {
                return Err(res);
            }
            let mut images = vec![
                xr::sys::SwapchainImageOpenGLESKHR {
                    ty: xr::sys::SwapchainImageOpenGLESKHR::TYPE,
                    next: ptr::null_mut(),
                    image: 0,
                };
                count as usize
            ];
            let res = unsafe {
                (swapchain.instance().fp().enumerate_swapchain_images)(
                    swapchain.as_raw(),
                    count,
                    &mut count,
                    images.as_mut_ptr() as *mut _,
                )
            };
            if res.into_raw() < 0 {
                return Err(res);
            }
            Ok(images.into_iter().map(|i| i.image).collect())
        }
    }
}

#[cfg(target_os = "linux")]
type XrGraphics = linux_egl::LinuxEglOpenGlEs;

/// Process-lifetime cache for the dynamically loaded OpenXR loader library.
/// Keeping the `xr::Entry` resident prevents `dlclose`ing `libopenxr_loader.so`
/// between `xrInitializeLoaderKHR` (on Android), probing, and session creation.
static OPENXR_ENTRY: parking_lot::Mutex<Option<xr::Entry>> = parking_lot::Mutex::new(None);

fn load_openxr_entry() -> Result<xr::Entry, xr::LoadError> {
    let mut guard = OPENXR_ENTRY.lock();
    if let Some(ref entry) = *guard {
        return Ok(entry.clone());
    }
    let entry = unsafe { xr::Entry::load()? };
    *guard = Some(entry.clone());
    Ok(entry)
}

#[cfg(target_os = "android")]
mod android_loader {
    use parking_lot::Mutex;
    #[cfg(any(target_os = "linux", target_os = "android"))]
use std::ffi::c_void;

    #[derive(Clone, Copy)]
    pub struct AndroidLoaderHandles {
        pub vm: usize,
        pub activity: usize,
    }

    static HANDLES: Mutex<Option<AndroidLoaderHandles>> = Mutex::new(None);
    static INITIALIZED: Mutex<bool> = Mutex::new(false);

    pub fn set_handles(vm: *mut c_void, activity: *mut c_void) -> bool {
        if vm.is_null() || activity.is_null() {
            return false;
        }
        *HANDLES.lock() = Some(AndroidLoaderHandles {
            vm: vm as usize,
            activity: activity as usize,
        });
        try_init_loader()
    }

    pub fn get_handles() -> Option<AndroidLoaderHandles> {
        *HANDLES.lock()
    }

    pub fn try_init_loader() -> bool {
        let mut init_guard = INITIALIZED.lock();
        if *init_guard {
            return true;
        }
        let Some(handles) = *HANDLES.lock() else {
            return false;
        };
        let Ok(entry) = super::load_openxr_entry() else {
            return false;
        };
        let loader_info = openxr::sys::LoaderInitInfoAndroidKHR {
            ty: openxr::sys::StructureType::LOADER_INIT_INFO_ANDROID_KHR,
            next: std::ptr::null(),
            application_vm: handles.vm as *mut c_void,
            application_context: handles.activity as *mut c_void,
        };
        let mut init_fn: Option<openxr::sys::pfn::VoidFunction> = None;
        let name = b"xrInitializeLoaderKHR\0";
        let res = unsafe {
            (entry.fp().get_instance_proc_addr)(
                openxr::sys::Instance::NULL,
                name.as_ptr() as *const std::ffi::c_char,
                &mut init_fn,
            )
        };
        if res != openxr::sys::Result::SUCCESS {
            return false;
        }
        let Some(f) = init_fn else {
            return false;
        };
        type InitLoaderFn =
            unsafe extern "system" fn(*const openxr::sys::LoaderInitInfoBaseHeaderKHR) -> openxr::sys::Result;
        let init_loader: InitLoaderFn = unsafe { std::mem::transmute(f) };
        let res = unsafe {
            init_loader(&loader_info as *const _ as *const openxr::sys::LoaderInitInfoBaseHeaderKHR)
        };
        if res == openxr::sys::Result::SUCCESS {
            *init_guard = true;
            true
        } else {
            false
        }
    }
}

#[cfg(target_os = "android")]
pub fn init_android_loader(vm: *mut c_void, activity: *mut c_void) -> bool {
    android_loader::set_handles(vm, activity)
}

#[derive(Debug, Clone, Default)]
pub struct OpenXrProbeInfo {
    pub available: bool,
    pub runtime_name: Option<String>,
    pub supports_vr: bool,
    pub supports_ar: bool,
    pub recommended_width: u32,
    pub recommended_height: u32,
    pub recommended_sample_count: u32,
}

struct OpenXrSwapchain {
    id: u32,
    swapchain: xr::Swapchain<XrGraphics>,
    width: u32,
    height: u32,
    _sample_count: u32,
    color_textures: Vec<u32>,
    native_handles: Vec<u64>,
    acquired_index: Option<u32>,
}

struct OpenXrHandActions {
    id: u32,
    handedness: XrHandedness,
    aim_space: xr::Space,
    grip_space: xr::Space,
    select_action: xr::Action<f32>,
    squeeze_action: xr::Action<f32>,
    thumbstick_action: xr::Action<xr::Vector2f>,
    was_select_pressed: bool,
    was_squeeze_pressed: bool,
}

struct OpenXrActiveSession {
    session_id: u32,
    mode: XrSessionMode,
    blend_mode: xr::EnvironmentBlendMode,
    instance: xr::Instance,
    session: xr::Session<XrGraphics>,
    frame_waiter: xr::FrameWaiter,
    frame_stream: xr::FrameStream<XrGraphics>,
    local_space: xr::Space,
    _view_space: xr::Space,
    stage_space: Option<xr::Space>,
    action_set: xr::ActionSet,
    hands: Vec<OpenXrHandActions>,
    swapchain: Option<OpenXrSwapchain>,
    session_running: bool,
    session_state: xr::SessionState,
    visibility_state: XrVisibilityState,
    depth_near: f64,
    depth_far: f64,
    last_frame_state: Option<xr::FrameState>,
    last_views: Vec<xr::View>,
    events: VecDeque<XrNativeEvent>,
    event_storage: xr::EventDataBuffer,
    started_at: Instant,
}

// Safety: OpenXrActiveSession is only ever accessed behind `parking_lot::Mutex` in `XrRuntimeManager`.
unsafe impl Send for OpenXrActiveSession {}

pub struct OpenXrBackend {
    probe_cache: Option<OpenXrProbeInfo>,
    active: Option<OpenXrActiveSession>,
}

impl Default for OpenXrBackend {
    fn default() -> Self {
        Self::new()
    }
}

impl OpenXrBackend {
    pub fn new() -> Self {
        Self {
            probe_cache: None,
            active: None,
        }
    }

    pub fn probe(&mut self) -> OpenXrProbeInfo {
        if let Some(ref cached) = self.probe_cache {
            return cached.clone();
        }
        let info = Self::run_probe();
        self.probe_cache = Some(info.clone());
        info
    }

    pub fn invalidate_probe(&mut self) {
        self.probe_cache = None;
    }

    fn create_instance_with_graphics(
        entry: &xr::Entry,
    ) -> Result<(xr::Instance, xr::ExtensionSet), XrError> {
        let available = entry
            .enumerate_extensions()
            .map_err(|e| XrError::not_supported(format!("OpenXR enumerate_extensions failed: {e}")))?;

        let mut enabled = xr::ExtensionSet::default();

        #[cfg(target_os = "windows")]
        {
            if !available.khr_d3d11_enable {
                return Err(XrError::not_supported(
                    "OpenXR runtime does not expose XR_KHR_D3D11_enable",
                ));
            }
            enabled.khr_d3d11_enable = true;
        }

        #[cfg(target_os = "linux")]
        {
            if !available.mndx_egl_enable {
                return Err(XrError::not_supported(
                    "OpenXR runtime does not expose XR_MNDX_egl_enable",
                ));
            }
            if !available.khr_opengl_es_enable {
                return Err(XrError::not_supported(
                    "OpenXR runtime does not expose XR_KHR_opengl_es_enable",
                ));
            }
            enabled.mndx_egl_enable = true;
            enabled.khr_opengl_es_enable = true;
        }

        #[cfg(target_os = "android")]
        {
            android_loader::try_init_loader();
            if !available.khr_opengl_es_enable {
                return Err(XrError::not_supported(
                    "OpenXR runtime does not expose XR_KHR_opengl_es_enable",
                ));
            }
            enabled.khr_opengl_es_enable = true;
            if available.khr_android_create_instance {
                enabled.khr_android_create_instance = true;
            }
        }

        let app_info = xr::ApplicationInfo {
            application_name: "NativeScript Canvas WebXR",
            application_version: 1,
            engine_name: "canvas-webxr",
            engine_version: 1,
            api_version: xr::Version::new(1, 0, 0),
        };

        #[cfg(target_os = "android")]
        if enabled.khr_android_create_instance {
            if let Some(handles) = android_loader::get_handles() {
                let instance = Self::create_android_instance_raw(entry, &app_info, &enabled, handles)?;
                return Ok((instance, enabled));
            }
        }

        let instance = entry
            .create_instance(&app_info, &enabled, &[])
            .map_err(|e| XrError::not_supported(format!("OpenXR xrCreateInstance failed: {e}")))?;
        Ok((instance, enabled))
    }

    #[cfg(target_os = "android")]
    fn create_android_instance_raw(
        entry: &xr::Entry,
        app_info: &xr::ApplicationInfo,
        enabled: &xr::ExtensionSet,
        handles: android_loader::AndroidLoaderHandles,
    ) -> Result<xr::Instance, XrError> {
        let mut ext_ptrs: Vec<*const std::ffi::c_char> = Vec::new();
        if enabled.khr_opengl_es_enable {
            ext_ptrs.push(b"XR_KHR_opengl_es_enable\0".as_ptr() as *const std::ffi::c_char);
        }
        if enabled.khr_android_create_instance {
            ext_ptrs.push(b"XR_KHR_android_create_instance\0".as_ptr() as *const std::ffi::c_char);
        }

        let mut raw_app_info = xr::sys::ApplicationInfo {
            application_name: [0; xr::sys::MAX_APPLICATION_NAME_SIZE],
            application_version: app_info.application_version,
            engine_name: [0; xr::sys::MAX_ENGINE_NAME_SIZE],
            engine_version: app_info.engine_version,
            api_version: xr::Version::new(1, 0, 0),
        };
        for (dst, src) in raw_app_info
            .application_name
            .iter_mut()
            .zip(app_info.application_name.as_bytes())
        {
            *dst = *src as std::ffi::c_char;
        }
        for (dst, src) in raw_app_info
            .engine_name
            .iter_mut()
            .zip(app_info.engine_name.as_bytes())
        {
            *dst = *src as std::ffi::c_char;
        }

        let android_info = xr::sys::InstanceCreateInfoAndroidKHR {
            ty: xr::sys::StructureType::INSTANCE_CREATE_INFO_ANDROID_KHR,
            next: std::ptr::null(),
            application_vm: handles.vm as *mut c_void,
            application_activity: handles.activity as *mut c_void,
        };

        let create_info = xr::sys::InstanceCreateInfo {
            ty: xr::sys::StructureType::INSTANCE_CREATE_INFO,
            next: &android_info as *const _ as *const c_void,
            create_flags: xr::sys::InstanceCreateFlags::EMPTY,
            application_info: raw_app_info,
            enabled_api_layer_count: 0,
            enabled_api_layer_names: std::ptr::null(),
            enabled_extension_count: ext_ptrs.len() as u32,
            enabled_extension_names: ext_ptrs.as_ptr(),
        };

        let mut raw_instance = xr::sys::Instance::NULL;
        let res = unsafe { (entry.fp().create_instance)(&create_info, &mut raw_instance) };
        if res != xr::sys::Result::SUCCESS {
            return Err(XrError::not_supported(format!(
                "OpenXR Android xrCreateInstance failed: {res}"
            )));
        }
        let exts = unsafe { xr::InstanceExtensions::load(entry, raw_instance, enabled) }
            .map_err(|e| XrError::not_supported(format!("OpenXR InstanceExtensions::load failed: {e}")))?;
        unsafe { xr::Instance::from_raw(entry.clone(), raw_instance, exts) }
            .map_err(|e| XrError::not_supported(format!("OpenXR Instance::from_raw failed: {e}")))
    }

    fn run_probe() -> OpenXrProbeInfo {
        #[cfg(target_os = "android")]
        {
            android_loader::try_init_loader();
        }

        // Dynamic load only: safely returns Err if no openxr_loader DLL/SO exists.
        let Ok(entry) = load_openxr_entry() else {
            return OpenXrProbeInfo::default();
        };

        let Ok((instance, _exts)) = Self::create_instance_with_graphics(&entry) else {
            return OpenXrProbeInfo::default();
        };

        let runtime_name = instance
            .properties()
            .ok()
            .map(|p| p.runtime_name)
            .filter(|n| !n.is_empty());

        let Ok(system) = instance.system(xr::FormFactor::HEAD_MOUNTED_DISPLAY) else {
            return OpenXrProbeInfo {
                available: false,
                runtime_name,
                ..Default::default()
            };
        };

        let blend_modes = instance
            .enumerate_environment_blend_modes(system, xr::ViewConfigurationType::PRIMARY_STEREO)
            .unwrap_or_default();

        let supports_vr = blend_modes.contains(&xr::EnvironmentBlendMode::OPAQUE);
        let supports_ar = blend_modes.contains(&xr::EnvironmentBlendMode::ALPHA_BLEND)
            || blend_modes.contains(&xr::EnvironmentBlendMode::ADDITIVE);

        let views = instance
            .enumerate_view_configuration_views(system, xr::ViewConfigurationType::PRIMARY_STEREO)
            .unwrap_or_default();

        let (rec_w, rec_h, rec_samples) = if let Some(v) = views.first() {
            (
                v.recommended_image_rect_width.saturating_mul(2).max(2),
                v.recommended_image_rect_height.max(1),
                v.recommended_swapchain_sample_count.max(1),
            )
        } else {
            (2048, 1024, 1)
        };

        OpenXrProbeInfo {
            available: supports_vr || supports_ar,
            runtime_name,
            supports_vr,
            supports_ar,
            recommended_width: rec_w,
            recommended_height: rec_h,
            recommended_sample_count: rec_samples,
        }
    }

    fn create_graphics_session(
        instance: &xr::Instance,
        system: xr::SystemId,
        binding: Option<&XrGraphicsBinding>,
    ) -> Result<(xr::Session<XrGraphics>, xr::FrameWaiter, xr::FrameStream<XrGraphics>), XrError>
    {
        #[cfg(target_os = "windows")]
        {
            let reqs = instance
                .graphics_requirements::<xr::D3D11>(system)
                .map_err(|e| {
                    XrError::not_supported(format!("OpenXR D3D11 requirements failed: {e}"))
                })?;

            let binding = binding.ok_or_else(|| {
                XrError::invalid_state(
                    "OpenXR on Windows requires graphicsBinding.d3d11DevicePtr from WebGL/ANGLE context",
                )
            })?;

            if let (Some(low), Some(high)) = (binding.adapter_luid_low, binding.adapter_luid_high) {
                if reqs.adapter_luid.LowPart != low || reqs.adapter_luid.HighPart != high {
                    return Err(XrError::invalid_state(
                        "WebGL D3D11 adapter LUID does not match OpenXR HMD adapter LUID",
                    ));
                }
            }

            let device_ptr = binding.d3d11_device_ptr.ok_or_else(|| {
                XrError::invalid_state("graphicsBinding.d3d11DevicePtr is required for Windows OpenXR")
            })?;
            if device_ptr == 0 {
                return Err(XrError::invalid_state(
                    "graphicsBinding.d3d11DevicePtr cannot be null",
                ));
            }

            let info = xr::d3d::SessionCreateInfoD3D11 {
                device: device_ptr as *mut _,
            };
            unsafe { instance.create_session::<xr::D3D11>(system, &info) }
                .map_err(|e| XrError::operation(format!("OpenXR D3D11 create_session failed: {e}")))
        }

        #[cfg(target_os = "linux")]
        {
            let _reqs = instance
                .graphics_requirements::<XrGraphics>(system)
                .map_err(|e| {
                    XrError::not_supported(format!("OpenXR OpenGLES requirements failed: {e}"))
                })?;

            let binding = binding.ok_or_else(|| {
                XrError::invalid_state(
                    "OpenXR on Linux requires graphicsBinding EGL pointers (eglDisplayPtr, eglConfigPtr, eglContextPtr)",
                )
            })?;

            let display = binding.egl_display_ptr.unwrap_or(0) as *mut c_void;
            let config = binding.egl_config_ptr.unwrap_or(0) as *mut c_void;
            let context = binding.egl_context_ptr.unwrap_or(0) as *mut c_void;
            if display.is_null() || context.is_null() {
                return Err(XrError::invalid_state(
                    "OpenXR on Linux requires non-null eglDisplayPtr and eglContextPtr",
                ));
            }

            let info = linux_egl::SessionCreateInfo {
                display,
                config,
                context,
            };
            unsafe { instance.create_session::<XrGraphics>(system, &info) }.map_err(|e| {
                XrError::operation(format!("OpenXR Linux EGL create_session failed: {e}"))
            })
        }

        #[cfg(target_os = "android")]
        {
            let _reqs = instance
                .graphics_requirements::<xr::OpenGlEs>(system)
                .map_err(|e| {
                    XrError::not_supported(format!("OpenXR Android OpenGLES requirements failed: {e}"))
                })?;

            let binding = binding.ok_or_else(|| {
                XrError::invalid_state(
                    "OpenXR on Android requires graphicsBinding EGL pointers (eglDisplayPtr, eglConfigPtr, eglContextPtr)",
                )
            })?;

            let display = binding.egl_display_ptr.unwrap_or(0) as *mut c_void;
            let config = binding.egl_config_ptr.unwrap_or(0) as *mut c_void;
            let context = binding.egl_context_ptr.unwrap_or(0) as *mut c_void;
            if display.is_null() || context.is_null() {
                return Err(XrError::invalid_state(
                    "OpenXR on Android requires non-null eglDisplayPtr and eglContextPtr",
                ));
            }

            let info = xr::opengles::SessionCreateInfo::Android {
                display,
                config,
                context,
            };
            unsafe { instance.create_session::<xr::OpenGlEs>(system, &info) }.map_err(|e| {
                XrError::operation(format!("OpenXR Android create_session failed: {e}"))
            })
        }
    }

    fn setup_actions(
        instance: &xr::Instance,
        session: &xr::Session<XrGraphics>,
    ) -> Result<(xr::ActionSet, Vec<OpenXrHandActions>), XrError> {
        let action_set = instance
            .create_action_set("webxr", "WebXR Standard Actions", 0)
            .map_err(|e| XrError::operation(format!("create_action_set failed: {e}")))?;

        let left_path = instance
            .string_to_path("/user/hand/left")
            .map_err(|e| XrError::operation(format!("string_to_path failed: {e}")))?;
        let right_path = instance
            .string_to_path("/user/hand/right")
            .map_err(|e| XrError::operation(format!("string_to_path failed: {e}")))?;

        let aim_left = action_set
            .create_action::<xr::Posef>("aim_left", "Left Aim Pose", &[left_path])
            .map_err(|e| XrError::operation(format!("create_action aim_left failed: {e}")))?;
        let grip_left = action_set
            .create_action::<xr::Posef>("grip_left", "Left Grip Pose", &[left_path])
            .map_err(|e| XrError::operation(format!("create_action grip_left failed: {e}")))?;
        let select_left = action_set
            .create_action::<f32>("select_left", "Left Select", &[left_path])
            .map_err(|e| XrError::operation(format!("create_action select_left failed: {e}")))?;
        let squeeze_left = action_set
            .create_action::<f32>("squeeze_left", "Left Squeeze", &[left_path])
            .map_err(|e| XrError::operation(format!("create_action squeeze_left failed: {e}")))?;
        let stick_left = action_set
            .create_action::<xr::Vector2f>("thumbstick_left", "Left Thumbstick", &[left_path])
            .map_err(|e| XrError::operation(format!("create_action stick_left failed: {e}")))?;

        let aim_right = action_set
            .create_action::<xr::Posef>("aim_right", "Right Aim Pose", &[right_path])
            .map_err(|e| XrError::operation(format!("create_action aim_right failed: {e}")))?;
        let grip_right = action_set
            .create_action::<xr::Posef>("grip_right", "Right Grip Pose", &[right_path])
            .map_err(|e| XrError::operation(format!("create_action grip_right failed: {e}")))?;
        let select_right = action_set
            .create_action::<f32>("select_right", "Right Select", &[right_path])
            .map_err(|e| XrError::operation(format!("create_action select_right failed: {e}")))?;
        let squeeze_right = action_set
            .create_action::<f32>("squeeze_right", "Right Squeeze", &[right_path])
            .map_err(|e| XrError::operation(format!("create_action squeeze_right failed: {e}")))?;
        let stick_right = action_set
            .create_action::<xr::Vector2f>("thumbstick_right", "Right Thumbstick", &[right_path])
            .map_err(|e| XrError::operation(format!("create_action stick_right failed: {e}")))?;

        let to_path = |s: &str| -> Result<xr::Path, XrError> {
            instance
                .string_to_path(s)
                .map_err(|e| XrError::operation(format!("string_to_path('{s}') failed: {e}")))
        };

        // Suggest bindings for KHR simple controller (universally supported)
        if let Ok(simple_profile) =
            instance.string_to_path("/interaction_profiles/khr/simple_controller")
        {
            let bindings = [
                xr::Binding::new(&aim_left, to_path("/user/hand/left/input/aim/pose")?),
                xr::Binding::new(&grip_left, to_path("/user/hand/left/input/grip/pose")?),
                xr::Binding::new(&select_left, to_path("/user/hand/left/input/select/click")?),
                xr::Binding::new(&aim_right, to_path("/user/hand/right/input/aim/pose")?),
                xr::Binding::new(&grip_right, to_path("/user/hand/right/input/grip/pose")?),
                xr::Binding::new(
                    &select_right,
                    to_path("/user/hand/right/input/select/click")?,
                ),
            ];
            let _ = instance.suggest_interaction_profile_bindings(simple_profile, &bindings);
        }

        // Suggest bindings for Oculus Touch controller (adds squeeze + thumbstick)
        if let Ok(touch_profile) =
            instance.string_to_path("/interaction_profiles/oculus/touch_controller")
        {
            let bindings = [
                xr::Binding::new(&aim_left, to_path("/user/hand/left/input/aim/pose")?),
                xr::Binding::new(&grip_left, to_path("/user/hand/left/input/grip/pose")?),
                xr::Binding::new(&select_left, to_path("/user/hand/left/input/trigger/value")?),
                xr::Binding::new(
                    &squeeze_left,
                    to_path("/user/hand/left/input/squeeze/value")?,
                ),
                xr::Binding::new(&stick_left, to_path("/user/hand/left/input/thumbstick")?),
                xr::Binding::new(&aim_right, to_path("/user/hand/right/input/aim/pose")?),
                xr::Binding::new(&grip_right, to_path("/user/hand/right/input/grip/pose")?),
                xr::Binding::new(
                    &select_right,
                    to_path("/user/hand/right/input/trigger/value")?,
                ),
                xr::Binding::new(
                    &squeeze_right,
                    to_path("/user/hand/right/input/squeeze/value")?,
                ),
                xr::Binding::new(&stick_right, to_path("/user/hand/right/input/thumbstick")?),
            ];
            let _ = instance.suggest_interaction_profile_bindings(touch_profile, &bindings);
        }

        session
            .attach_action_sets(&[&action_set])
            .map_err(|e| XrError::operation(format!("attach_action_sets failed: {e}")))?;

        let aim_left_space = aim_left
            .create_space(session.clone(), left_path, xr::Posef::IDENTITY)
            .map_err(|e| XrError::operation(format!("create_space aim_left failed: {e}")))?;
        let grip_left_space = grip_left
            .create_space(session.clone(), left_path, xr::Posef::IDENTITY)
            .map_err(|e| XrError::operation(format!("create_space grip_left failed: {e}")))?;
        let aim_right_space = aim_right
            .create_space(session.clone(), right_path, xr::Posef::IDENTITY)
            .map_err(|e| XrError::operation(format!("create_space aim_right failed: {e}")))?;
        let grip_right_space = grip_right
            .create_space(session.clone(), right_path, xr::Posef::IDENTITY)
            .map_err(|e| XrError::operation(format!("create_space grip_right failed: {e}")))?;

        let hands = vec![
            OpenXrHandActions {
                id: 1,
                handedness: XrHandedness::Left,
                aim_space: aim_left_space,
                grip_space: grip_left_space,
                select_action: select_left,
                squeeze_action: squeeze_left,
                thumbstick_action: stick_left,
                was_select_pressed: false,
                was_squeeze_pressed: false,
            },
            OpenXrHandActions {
                id: 2,
                handedness: XrHandedness::Right,
                aim_space: aim_right_space,
                grip_space: grip_right_space,
                select_action: select_right,
                squeeze_action: squeeze_right,
                thumbstick_action: stick_right,
                was_select_pressed: false,
                was_squeeze_pressed: false,
            },
        ];

        Ok((action_set, hands))
    }

    fn poll_openxr_events(active: &mut OpenXrActiveSession) {
        while let Ok(Some(event)) = active.instance.poll_event(&mut active.event_storage) {
            match event {
                xr::Event::SessionStateChanged(e) => {
                    active.session_state = e.state();
                    match e.state() {
                        xr::SessionState::READY => {
                            if !active.session_running
                                && active
                                    .session
                                    .begin(xr::ViewConfigurationType::PRIMARY_STEREO)
                                    .is_ok()
                            {
                                active.session_running = true;
                            }
                        }
                        xr::SessionState::SYNCHRONIZED => {
                            if active.visibility_state != XrVisibilityState::Hidden {
                                active.visibility_state = XrVisibilityState::Hidden;
                                active.events.push_back(XrNativeEvent::visibility_change(
                                    XrVisibilityState::Hidden,
                                ));
                            }
                        }
                        xr::SessionState::VISIBLE => {
                            if active.visibility_state != XrVisibilityState::VisibleBlurred {
                                active.visibility_state = XrVisibilityState::VisibleBlurred;
                                active.events.push_back(XrNativeEvent::visibility_change(
                                    XrVisibilityState::VisibleBlurred,
                                ));
                            }
                        }
                        xr::SessionState::FOCUSED => {
                            if active.visibility_state != XrVisibilityState::Visible {
                                active.visibility_state = XrVisibilityState::Visible;
                                active.events.push_back(XrNativeEvent::visibility_change(
                                    XrVisibilityState::Visible,
                                ));
                            }
                        }
                        xr::SessionState::STOPPING => {
                            if active.session_running {
                                let _ = active.session.end();
                                active.session_running = false;
                            }
                        }
                        xr::SessionState::EXITING | xr::SessionState::LOSS_PENDING => {
                            active.session_running = false;
                            active.events.push_back(XrNativeEvent::simple("end"));
                        }
                        _ => {}
                    }
                }
                xr::Event::ReferenceSpaceChangePending(e) => {
                    let space_name = match e.reference_space_type() {
                        xr::ReferenceSpaceType::VIEW => Some("viewer"),
                        xr::ReferenceSpaceType::LOCAL => Some("local"),
                        xr::ReferenceSpaceType::STAGE => Some("local-floor"),
                        _ => None,
                    };
                    active.events.push_back(XrNativeEvent::reset(space_name));
                }
                xr::Event::InstanceLossPending(_) => {
                    active.session_running = false;
                    active.events.push_back(XrNativeEvent::simple("end"));
                }
                _ => {}
            }
        }
    }

    fn pose_to_native(pose: &xr::Posef) -> XrNativePose {
        XrNativePose {
            position: [
                pose.position.x as f64,
                pose.position.y as f64,
                pose.position.z as f64,
            ],
            orientation: [
                pose.orientation.x as f64,
                pose.orientation.y as f64,
                pose.orientation.z as f64,
                pose.orientation.w as f64,
            ],
            emulated_position: false,
            linear_velocity: None,
            angular_velocity: None,
        }
    }
}

impl XrBackend for OpenXrBackend {
    fn name(&self) -> &'static str {
        "openxr"
    }

    fn is_session_supported(&mut self, mode: XrSessionMode) -> bool {
        let info = self.probe();
        match mode {
            XrSessionMode::Inline => true,
            XrSessionMode::ImmersiveVr => info.supports_vr,
            XrSessionMode::ImmersiveAr => info.supports_ar,
        }
    }

    fn request_session(
        &mut self,
        session_id: u32,
        mode: XrSessionMode,
        required_features: &[String],
        optional_features: &[String],
        graphics_binding: Option<&XrGraphicsBinding>,
    ) -> Result<XrSessionInfo, XrError> {
        if self.active.is_some() {
            return Err(XrError::invalid_state(
                "An immersive OpenXR session is already active",
            ));
        }

        let probe = self.probe();
        let supported = match mode {
            XrSessionMode::ImmersiveVr => probe.supports_vr,
            XrSessionMode::ImmersiveAr => probe.supports_ar,
            XrSessionMode::Inline => false,
        };
        if !supported {
            return Err(XrError::not_supported(format!(
                "OpenXR runtime does not support mode '{}'",
                mode.as_str()
            )));
        }

        let entry = load_openxr_entry()
            .map_err(|e| XrError::not_supported(format!("Failed to load OpenXR loader: {e}")))?;
        let (instance, _exts) = Self::create_instance_with_graphics(&entry)?;
        let system = instance
            .system(xr::FormFactor::HEAD_MOUNTED_DISPLAY)
            .map_err(|e| XrError::not_supported(format!("OpenXR HMD system unavailable: {e}")))?;

        let blend_modes = instance
            .enumerate_environment_blend_modes(system, xr::ViewConfigurationType::PRIMARY_STEREO)
            .unwrap_or_default();

        let (xr_blend, webxr_blend) = match mode {
            XrSessionMode::ImmersiveAr => {
                if blend_modes.contains(&xr::EnvironmentBlendMode::ALPHA_BLEND) {
                    (
                        xr::EnvironmentBlendMode::ALPHA_BLEND,
                        XrEnvironmentBlendMode::AlphaBlend,
                    )
                } else if blend_modes.contains(&xr::EnvironmentBlendMode::ADDITIVE) {
                    (
                        xr::EnvironmentBlendMode::ADDITIVE,
                        XrEnvironmentBlendMode::Additive,
                    )
                } else {
                    return Err(XrError::not_supported(
                        "OpenXR runtime does not support AR environment blend modes",
                    ));
                }
            }
            XrSessionMode::ImmersiveVr => (
                xr::EnvironmentBlendMode::OPAQUE,
                XrEnvironmentBlendMode::Opaque,
            ),
            XrSessionMode::Inline => {
                return Err(XrError::not_supported("Inline handled by InlineBackend"));
            }
        };

        let (session, frame_waiter, frame_stream) =
            Self::create_graphics_session(&instance, system, graphics_binding)?;

        let ref_spaces = session
            .enumerate_reference_spaces()
            .unwrap_or_else(|_| vec![xr::ReferenceSpaceType::VIEW, xr::ReferenceSpaceType::LOCAL]);

        let has_stage = ref_spaces.contains(&xr::ReferenceSpaceType::STAGE);
        let is_feat_supported = |f: &str| match f {
            "viewer" | "local" => true,
            "local-floor" | "bounded-floor" => has_stage,
            _ => false,
        };

        let mut enabled = vec!["viewer".to_string(), "local".to_string()];
        for feat in required_features {
            if !is_feat_supported(feat) {
                return Err(XrError::not_supported(format!(
                    "OpenXR runtime does not support required feature '{feat}'"
                )));
            }
            if !enabled.iter().any(|e| e == feat) {
                enabled.push(feat.clone());
            }
        }
        for feat in optional_features {
            if is_feat_supported(feat) && !enabled.iter().any(|e| e == feat) {
                enabled.push(feat.clone());
            }
        }

        let local_space = session
            .create_reference_space(xr::ReferenceSpaceType::LOCAL, xr::Posef::IDENTITY)
            .map_err(|e| XrError::operation(format!("create LOCAL space failed: {e}")))?;
        let view_space = session
            .create_reference_space(xr::ReferenceSpaceType::VIEW, xr::Posef::IDENTITY)
            .map_err(|e| XrError::operation(format!("create VIEW space failed: {e}")))?;
        let stage_space = if has_stage {
            session
                .create_reference_space(xr::ReferenceSpaceType::STAGE, xr::Posef::IDENTITY)
                .ok()
        } else {
            None
        };

        let (action_set, hands) = Self::setup_actions(&instance, &session)?;

        let mut active = OpenXrActiveSession {
            session_id,
            mode,
            blend_mode: xr_blend,
            instance,
            session,
            frame_waiter,
            frame_stream,
            local_space,
            _view_space: view_space,
            stage_space,
            action_set,
            hands,
            swapchain: None,
            session_running: false,
            session_state: xr::SessionState::UNKNOWN,
            visibility_state: XrVisibilityState::Visible,
            depth_near: 0.1,
            depth_far: 1000.0,
            last_frame_state: None,
            last_views: Vec::new(),
            events: VecDeque::new(),
            event_storage: xr::EventDataBuffer::new(),
            started_at: Instant::now(),
        };

        Self::poll_openxr_events(&mut active);
        let initial_vis = active.visibility_state.as_str().to_string();
        self.active = Some(active);

        Ok(XrSessionInfo {
            session_id,
            mode: mode.as_str().to_string(),
            environment_blend_mode: webxr_blend.as_str().to_string(),
            interaction_mode: XrInteractionMode::WorldSpace.as_str().to_string(),
            visibility_state: initial_vis,
            enabled_features: enabled,
            recommended_width: probe.recommended_width,
            recommended_height: probe.recommended_height,
            frame_rate: None,
            supported_frame_rates: None,
        })
    }

    fn end_session(&mut self, session_id: u32) {
        if let Some(active) = self.active.take() {
            if active.session_id == session_id {
                if active.session_running {
                    let _ = active.session.end();
                }
            } else {
                self.active = Some(active);
            }
        }
    }

    fn update_render_state(
        &mut self,
        session_id: u32,
        depth_near: f64,
        depth_far: f64,
        inline_vertical_fov: Option<f64>,
    ) -> Result<(), XrError> {
        let Some(active) = self.active.as_mut().filter(|s| s.session_id == session_id) else {
            return Err(XrError::invalid_state("OpenXR session not found"));
        };
        if inline_vertical_fov.is_some() && active.mode.is_immersive() {
            return Err(XrError::invalid_state(
                "inlineVerticalFieldOfView cannot be set on an immersive session",
            ));
        }
        if depth_near.is_finite() && depth_near > 0.0 {
            active.depth_near = depth_near;
        }
        if depth_far > active.depth_near {
            active.depth_far = depth_far;
        }
        Ok(())
    }

    fn update_target_frame_rate(&mut self, _session_id: u32, _rate: f64) -> Result<f64, XrError> {
        Err(XrError::not_supported(
            "Dynamic display refresh rate switching is not enabled on this OpenXR runtime",
        ))
    }

    fn get_bounds_geometry(&self, session_id: u32) -> Option<Vec<f64>> {
        let active = self.active.as_ref().filter(|s| s.session_id == session_id)?;
        let bounds = active
            .session
            .reference_space_bounds_rect(xr::ReferenceSpaceType::STAGE)
            .ok()??;
        let hw = (bounds.width as f64) * 0.5;
        let hd = (bounds.height as f64) * 0.5;
        if hw <= 0.0 || hd <= 0.0 {
            return None;
        }
        Some(vec![
            -hw, 0.0, -hd, 1.0, hw, 0.0, -hd, 1.0, hw, 0.0, hd, 1.0, -hw, 0.0, hd, 1.0,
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
        let Some(active) = self.active.as_mut().filter(|s| s.session_id == session_id) else {
            return Err(XrError::invalid_state("OpenXR session not found"));
        };

        let formats = active
            .session
            .enumerate_swapchain_formats()
            .map_err(|e| XrError::operation(format!("enumerate_swapchain_formats failed: {e}")))?;

        #[cfg(target_os = "windows")]
        let preferred_format = {
            const DXGI_FORMAT_R8G8B8A8_UNORM_SRGB: u32 = 29;
            const DXGI_FORMAT_R8G8B8A8_UNORM: u32 = 28;
            if formats.contains(&DXGI_FORMAT_R8G8B8A8_UNORM_SRGB) {
                DXGI_FORMAT_R8G8B8A8_UNORM_SRGB
            } else if formats.contains(&DXGI_FORMAT_R8G8B8A8_UNORM) {
                DXGI_FORMAT_R8G8B8A8_UNORM
            } else {
                *formats.first().ok_or_else(|| {
                    XrError::operation("OpenXR runtime returned no swapchain formats")
                })?
            }
        };

        #[cfg(any(target_os = "linux", target_os = "android"))]
        let preferred_format = {
            const GL_SRGB8_ALPHA8: u32 = 0x8C43;
            const GL_RGBA8: u32 = 0x8058;
            if formats.contains(&GL_SRGB8_ALPHA8) {
                GL_SRGB8_ALPHA8
            } else if formats.contains(&GL_RGBA8) {
                GL_RGBA8
            } else {
                *formats.first().ok_or_else(|| {
                    XrError::operation("OpenXR runtime returned no swapchain formats")
                })?
            }
        };

        let create_info = xr::SwapchainCreateInfo {
            create_flags: xr::SwapchainCreateFlags::EMPTY,
            usage_flags: xr::SwapchainUsageFlags::COLOR_ATTACHMENT
                | xr::SwapchainUsageFlags::SAMPLED,
            format: preferred_format,
            sample_count: sample_count.max(1),
            width: width.max(2),
            height: height.max(1),
            face_count: 1,
            array_size: 1,
            mip_count: 1,
        };

        let swapchain = active
            .session
            .create_swapchain(&create_info)
            .map_err(|e| XrError::operation(format!("OpenXR create_swapchain failed: {e}")))?;

        let raw_images = swapchain
            .enumerate_images()
            .map_err(|e| XrError::operation(format!("enumerate_images failed: {e}")))?;

        #[cfg(target_os = "windows")]
        let (color_textures, native_handles): (Vec<u32>, Vec<u64>) = (
            vec![0; raw_images.len()],
            raw_images.into_iter().map(|ptr| ptr as usize as u64).collect(),
        );

        #[cfg(any(target_os = "linux", target_os = "android"))]
        let (color_textures, native_handles): (Vec<u32>, Vec<u64>) = {
            let handles = raw_images.iter().map(|&tex| tex as u64).collect();
            (raw_images, handles)
        };

        let first_tex = color_textures.first().copied().unwrap_or(0);
        let first_handle = native_handles.first().copied().unwrap_or(0) as f64;

        active.swapchain = Some(OpenXrSwapchain {
            id: swapchain_id,
            swapchain,
            width: create_info.width,
            height: create_info.height,
            _sample_count: create_info.sample_count,
            color_textures,
            native_handles,
            acquired_index: None,
        });

        Ok(XrSwapchainInfo {
            swapchain_id,
            width: create_info.width,
            height: create_info.height,
            sample_count: create_info.sample_count,
            color_texture: first_tex,
            depth_texture: 0,
            native_handle: first_handle,
        })
    }

    fn destroy_swapchain(&mut self, session_id: u32, swapchain_id: u32) {
        if let Some(active) = self.active.as_mut().filter(|s| s.session_id == session_id) {
            if active
                .swapchain
                .as_ref()
                .map(|sc| sc.id == swapchain_id)
                .unwrap_or(false)
            {
                active.swapchain = None;
            }
        }
    }

    fn begin_frame(&mut self, session_id: u32) -> Option<XrNativeFrame> {
        let active = self.active.as_mut().filter(|s| s.session_id == session_id)?;
        Self::poll_openxr_events(active);

        if !active.session_running {
            return Some(XrNativeFrame {
                predicted_display_time: active.started_at.elapsed().as_secs_f64() * 1000.0,
                should_render: false,
                visibility_state: active.visibility_state.as_str().to_string(),
                viewer_pose: None,
                floor_offset_y: 0.0,
                views: Vec::new(),
                input_sources: Vec::new(),
                swapchain_image_index: None,
                color_texture: 0,
                color_texture_native_handle: 0,
            });
        }

        let frame_state = active.frame_waiter.wait().ok()?;
        active.frame_stream.begin().ok()?;
        active.last_frame_state = Some(frame_state);

        let predicted_ms = frame_state.predicted_display_time.as_nanos() as f64 / 1_000_000.0;

        if !frame_state.should_render {
            return Some(XrNativeFrame {
                predicted_display_time: predicted_ms,
                should_render: false,
                visibility_state: active.visibility_state.as_str().to_string(),
                viewer_pose: None,
                floor_offset_y: 0.0,
                views: Vec::new(),
                input_sources: Vec::new(),
                swapchain_image_index: None,
                color_texture: 0,
                color_texture_native_handle: 0,
            });
        }

        let abort_frame = |active: &mut OpenXrActiveSession, release_image: bool| {
            if release_image {
                if let Some(sc) = active.swapchain.as_mut() {
                    sc.acquired_index = None;
                    let _ = sc.swapchain.release_image();
                }
            }
            if let Some(fs) = active.last_frame_state.take() {
                let _ = active
                    .frame_stream
                    .end(fs.predicted_display_time, active.blend_mode, &[]);
            }
        };

        // Sync controller actions
        let _ = active
            .session
            .sync_actions(&[xr::ActiveActionSet::new(&active.action_set)]);

        let Ok((_view_flags, xr_views)) = active.session.locate_views(
            xr::ViewConfigurationType::PRIMARY_STEREO,
            frame_state.predicted_display_time,
            &active.local_space,
        ) else {
            abort_frame(active, false);
            return None;
        };

        active.last_views = xr_views.clone();

        let (fb_w, fb_h, acquired_index, color_texture, color_texture_native_handle) =
            if let Some(sc) = active.swapchain.as_mut() {
                let Ok(idx) = sc.swapchain.acquire_image() else {
                    abort_frame(active, false);
                    return None;
                };
                if sc.swapchain.wait_image(xr::Duration::INFINITE).is_err() {
                    abort_frame(active, true);
                    return None;
                }
                sc.acquired_index = Some(idx);
                let tex = sc.color_textures.get(idx as usize).copied().unwrap_or(0);
                let native_handle = sc.native_handles.get(idx as usize).copied().unwrap_or(0);
                (sc.width, sc.height, Some(idx), tex, native_handle)
            } else {
                (2048, 1024, None, 0, 0)
            };

        let half_w = (fb_w / 2).max(1);
        let mut views = Vec::with_capacity(xr_views.len());
        for (i, v) in xr_views.iter().enumerate() {
            let eye = if i == 0 { XrEye::Left } else { XrEye::Right };
            let proj = perspective_asymmetric(
                v.fov.angle_left as f64,
                v.fov.angle_right as f64,
                v.fov.angle_up as f64,
                v.fov.angle_down as f64,
                active.depth_near,
                active.depth_far,
            );
            let vp = if i == 0 {
                XrNativeViewport {
                    x: 0,
                    y: 0,
                    width: half_w,
                    height: fb_h,
                }
            } else {
                XrNativeViewport {
                    x: half_w,
                    y: 0,
                    width: fb_w - half_w,
                    height: fb_h,
                }
            };
            views.push(XrNativeView {
                eye: eye.as_str().to_string(),
                position: [
                    v.pose.position.x as f64,
                    v.pose.position.y as f64,
                    v.pose.position.z as f64,
                ],
                orientation: [
                    v.pose.orientation.x as f64,
                    v.pose.orientation.y as f64,
                    v.pose.orientation.z as f64,
                    v.pose.orientation.w as f64,
                ],
                projection_matrix: proj,
                viewport: vp,
                recommended_viewport_scale: Some(1.0),
            });
        }

        // Compute midpoint viewer pose from stereo eyes
        let viewer_pose = if xr_views.len() >= 2 {
            let p0 = xr_views[0].pose.position;
            let p1 = xr_views[1].pose.position;
            let o0 = xr_views[0].pose.orientation;
            Some(XrNativePose {
                position: [
                    ((p0.x + p1.x) * 0.5) as f64,
                    ((p0.y + p1.y) * 0.5) as f64,
                    ((p0.z + p1.z) * 0.5) as f64,
                ],
                orientation: [o0.x as f64, o0.y as f64, o0.z as f64, o0.w as f64],
                emulated_position: false,
                linear_velocity: None,
                angular_velocity: None,
            })
        } else {
            xr_views.first().map(|v| Self::pose_to_native(&v.pose))
        };

        // Estimate floor offset from STAGE space if available
        let floor_offset_y = if let Some(ref stage) = active.stage_space {
            active
                .local_space
                .locate(stage, frame_state.predicted_display_time)
                .ok()
                .map(|loc| loc.pose.position.y as f64)
                .unwrap_or(0.0)
        } else {
            0.0
        };

        // Sample tracked controllers
        let mut input_sources = Vec::new();
        for hand in &mut active.hands {
            let aim_loc = hand
                .aim_space
                .locate(&active.local_space, frame_state.predicted_display_time)
                .ok();
            let grip_loc = hand
                .grip_space
                .locate(&active.local_space, frame_state.predicted_display_time)
                .ok();

            let aim_pose = aim_loc
                .filter(|l| l.location_flags.contains(xr::SpaceLocationFlags::ORIENTATION_VALID))
                .map(|l| Self::pose_to_native(&l.pose));
            let grip_pose = grip_loc
                .filter(|l| l.location_flags.contains(xr::SpaceLocationFlags::ORIENTATION_VALID))
                .map(|l| Self::pose_to_native(&l.pose));

            if aim_pose.is_none() && grip_pose.is_none() {
                continue;
            }

            let select_val = hand
                .select_action
                .state(&active.session, xr::Path::NULL)
                .map(|s| s.current_state as f64)
                .unwrap_or(0.0);
            let squeeze_val = hand
                .squeeze_action
                .state(&active.session, xr::Path::NULL)
                .map(|s| s.current_state as f64)
                .unwrap_or(0.0);
            let stick = hand
                .thumbstick_action
                .state(&active.session, xr::Path::NULL)
                .map(|s| (s.current_state.x as f64, s.current_state.y as f64))
                .unwrap_or((0.0, 0.0));

            let select_pressed = select_val > 0.5;
            if select_pressed && !hand.was_select_pressed {
                active
                    .events
                    .push_back(XrNativeEvent::input_action("selectstart", hand.id));
            } else if !select_pressed && hand.was_select_pressed {
                active
                    .events
                    .push_back(XrNativeEvent::input_action("select", hand.id));
                active
                    .events
                    .push_back(XrNativeEvent::input_action("selectend", hand.id));
            }
            hand.was_select_pressed = select_pressed;

            let squeeze_pressed = squeeze_val > 0.5;
            if squeeze_pressed && !hand.was_squeeze_pressed {
                active
                    .events
                    .push_back(XrNativeEvent::input_action("squeezestart", hand.id));
            } else if !squeeze_pressed && hand.was_squeeze_pressed {
                active
                    .events
                    .push_back(XrNativeEvent::input_action("squeeze", hand.id));
                active
                    .events
                    .push_back(XrNativeEvent::input_action("squeezeend", hand.id));
            }
            hand.was_squeeze_pressed = squeeze_pressed;

            input_sources.push(XrNativeInputSource {
                id: hand.id,
                handedness: hand.handedness.as_str().to_string(),
                target_ray_mode: XrTargetRayMode::TrackedPointer.as_str().to_string(),
                profiles: vec!["generic-trigger-squeeze-thumbstick".to_string()],
                target_ray_pose: aim_pose,
                grip_pose,
                gamepad: Some(XrNativeGamepad {
                    connected: true,
                    buttons: vec![
                        XrNativeGamepadButton {
                            pressed: select_pressed,
                            touched: select_val > 0.05,
                            value: select_val,
                        },
                        XrNativeGamepadButton {
                            pressed: squeeze_pressed,
                            touched: squeeze_val > 0.05,
                            value: squeeze_val,
                        },
                        XrNativeGamepadButton {
                            pressed: false,
                            touched: false,
                            value: 0.0,
                        },
                        XrNativeGamepadButton {
                            pressed: false,
                            touched: stick.0.abs() > 0.05 || stick.1.abs() > 0.05,
                            value: 0.0,
                        },
                    ],
                    axes: vec![0.0, 0.0, stick.0, stick.1],
                }),
            });
        }

        Some(XrNativeFrame {
            predicted_display_time: predicted_ms,
            should_render: true,
            visibility_state: active.visibility_state.as_str().to_string(),
            viewer_pose,
            floor_offset_y,
            views,
            input_sources,
            swapchain_image_index: acquired_index,
            color_texture,
            color_texture_native_handle,
        })
    }

    fn end_frame(&mut self, session_id: u32, _swapchain_id: u32) {
        let Some(active) = self.active.as_mut().filter(|s| s.session_id == session_id) else {
            return;
        };
        let Some(frame_state) = active.last_frame_state.take() else {
            return;
        };

        if let Some(sc) = active.swapchain.as_mut() {
            if sc.acquired_index.take().is_some() {
                let _ = sc.swapchain.release_image();
            }
            if frame_state.should_render && active.last_views.len() >= 2 {
                let half_w = (sc.width / 2) as i32;
                let h = sc.height as i32;
                let proj_views = [
                    xr::CompositionLayerProjectionView::new()
                        .pose(active.last_views[0].pose)
                        .fov(active.last_views[0].fov)
                        .sub_image(
                            xr::SwapchainSubImage::new()
                                .swapchain(&sc.swapchain)
                                .image_rect(xr::Rect2Di {
                                    offset: xr::Offset2Di { x: 0, y: 0 },
                                    extent: xr::Extent2Di {
                                        width: half_w,
                                        height: h,
                                    },
                                }),
                        ),
                    xr::CompositionLayerProjectionView::new()
                        .pose(active.last_views[1].pose)
                        .fov(active.last_views[1].fov)
                        .sub_image(
                            xr::SwapchainSubImage::new()
                                .swapchain(&sc.swapchain)
                                .image_rect(xr::Rect2Di {
                                    offset: xr::Offset2Di { x: half_w, y: 0 },
                                    extent: xr::Extent2Di {
                                        width: sc.width as i32 - half_w,
                                        height: h,
                                    },
                                }),
                        ),
                ];
                let layer = xr::CompositionLayerProjection::new()
                    .space(&active.local_space)
                    .views(&proj_views);
                let _ = active.frame_stream.end(
                    frame_state.predicted_display_time,
                    active.blend_mode,
                    &[&layer],
                );
                return;
            }
        }

        let _ = active
            .frame_stream
            .end(frame_state.predicted_display_time, active.blend_mode, &[]);
    }

    fn poll_events(&mut self, session_id: u32) -> Vec<XrNativeEvent> {
        let Some(active) = self.active.as_mut().filter(|s| s.session_id == session_id) else {
            return Vec::new();
        };
        Self::poll_openxr_events(active);
        active.events.drain(..).collect()
    }

    fn set_inline_orientation(&mut self, _session_id: u32, _quat: [f64; 4]) {}
}
