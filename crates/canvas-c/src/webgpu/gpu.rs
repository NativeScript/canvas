////use wgpu_core::gfx_select;
use super::gpu_adapter::CanvasGPUAdapter;
use std::fmt::{Debug, Formatter};
use std::{os::raw::c_void, sync::Arc};
use wgpu_core::instance::{Instance, Surface};

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CanvasGPUPowerPreference {
    None,
    LowPower,
    HighPerformance,
}

impl Into<wgt::PowerPreference> for CanvasGPUPowerPreference {
    fn into(self) -> wgt::PowerPreference {
        match self {
            CanvasGPUPowerPreference::LowPower => wgt::PowerPreference::LowPower,
            CanvasGPUPowerPreference::HighPerformance => wgt::PowerPreference::HighPerformance,
            CanvasGPUPowerPreference::None => wgt::PowerPreference::None,
        }
    }
}

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CanvasGPUFeatureLevel {
    #[default]
    Core,
    Compatibility,
}

impl From<CanvasGPUFeatureLevel> for wgt::FeatureLevel {
    fn from(value: CanvasGPUFeatureLevel) -> Self {
        match value {
            CanvasGPUFeatureLevel::Core => wgt::FeatureLevel::Core,
            CanvasGPUFeatureLevel::Compatibility => wgt::FeatureLevel::Compatibility,
        }
    }
}

#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct CanvasGPURequestAdapterOptions {
    pub power_preference: CanvasGPUPowerPreference,
    pub force_fallback_adapter: bool,
    pub feature_level: CanvasGPUFeatureLevel,
    /// Report the backend's own limits, not the capped ones ([`browser_limits`]).
    pub native_limits: bool,
    /// The headset's GPU, for a device that can draw to an XR session.
    pub xr_compatible: bool,
}

impl Default for CanvasGPURequestAdapterOptions {
    fn default() -> Self {
        Self {
            power_preference: CanvasGPUPowerPreference::None,
            force_fallback_adapter: false,
            feature_level: CanvasGPUFeatureLevel::Core,
            native_limits: false,
            xr_compatible: false,
        }
    }
}

/// Binding limits capped as browsers cap them (1000 per group, 64 per stage and kind), so that
/// bind groups sized from them fit; wgpu reports the backend's (2048 samplers on D3D12).
pub(crate) fn browser_limits(mut limits: wgt::Limits) -> wgt::Limits {
    limits.max_bindings_per_bind_group = limits.max_bindings_per_bind_group.min(1000);
    let cap = (limits.max_bindings_per_bind_group / 10).min(64);
    for count in [
        &mut limits.max_sampled_textures_per_shader_stage,
        &mut limits.max_samplers_per_shader_stage,
        &mut limits.max_storage_buffers_per_shader_stage,
        &mut limits.max_storage_textures_per_shader_stage,
        &mut limits.max_uniform_buffers_per_shader_stage,
    ] {
        *count = (*count).min(cap);
    }
    limits
}

#[derive(Clone)]
struct CanvasWebGPUInstanceInner {
    pub(crate) instance: Arc<Instance>,
}

impl Debug for CanvasWebGPUInstanceInner {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CanvasWebGPUInstanceInner").finish()
    }
}

#[derive(Debug)]
pub struct CanvasWebGPUInstance(CanvasWebGPUInstanceInner);
impl Clone for CanvasWebGPUInstance {
    fn clone(&self) -> Self {
        Self(CanvasWebGPUInstanceInner {
            instance: Arc::clone(&self.0.instance),
        })
    }

    fn clone_from(&mut self, source: &Self) {
        self.0.instance = Arc::clone(&source.0.instance)
    }
}
impl CanvasWebGPUInstance {
    pub(crate) fn instance(&self) -> &Arc<Instance> {
        &self.0.instance
    }
}

unsafe impl Send for CanvasWebGPUInstance {}
pub type WebGPUInstance = Arc<CanvasWebGPUInstance>;

// wgpu loads dxcompiler.dll by name, which finds the exe's folder but not this module's. A copy next
// to the module (a Node host's addon folder) is loaded here first; Windows then returns it for the
// by-name load. Without one, wgpu falls back to FXC.
#[cfg(target_os = "windows")]
fn preload_dxc() {
    use std::os::windows::ffi::{OsStrExt, OsStringExt};
    use std::path::PathBuf;
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::HMODULE;
    use windows::Win32::System::LibraryLoader::{
        GetModuleFileNameW, GetModuleHandleExW, LoadLibraryExW,
        GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS, GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
        LOAD_WITH_ALTERED_SEARCH_PATH,
    };

    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| unsafe {
        let mut module = HMODULE::default();
        let address = preload_dxc as *const () as *const u16;
        if GetModuleHandleExW(
            GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
            PCWSTR(address),
            &mut module,
        )
        .is_err()
        {
            return;
        }
        let mut buffer = vec![0u16; 32768];
        let len = GetModuleFileNameW(Some(module), &mut buffer) as usize;
        if len == 0 || len >= buffer.len() {
            return;
        }
        let mut path = PathBuf::from(std::ffi::OsString::from_wide(&buffer[..len]));
        path.set_file_name("dxcompiler.dll");
        if !path.is_file() {
            return;
        }
        let wide: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
        // Kept loaded for the life of the process, like wgpu's own handle.
        let _ = LoadLibraryExW(PCWSTR(wide.as_ptr()), None, LOAD_WITH_ALTERED_SEARCH_PATH);
    });
}

#[cfg(all(target_os = "linux", not(feature = "webgpu-gles")))]
const LINUX_BACKENDS: wgt::Backends = wgt::Backends::VULKAN;
#[cfg(all(target_os = "linux", feature = "webgpu-gles"))]
const LINUX_BACKENDS: wgt::Backends = wgt::Backends::VULKAN.union(wgt::Backends::GL);

/// The app's Wayland connection.
#[cfg(target_os = "linux")]
#[derive(Debug)]
struct WaylandDisplay(std::ptr::NonNull<c_void>);

#[cfg(target_os = "linux")]
unsafe impl Send for WaylandDisplay {}
#[cfg(target_os = "linux")]
unsafe impl Sync for WaylandDisplay {}

#[cfg(target_os = "linux")]
impl raw_window_handle::HasDisplayHandle for WaylandDisplay {
    fn display_handle(&self) -> Result<raw_window_handle::DisplayHandle<'_>, raw_window_handle::HandleError> {
        let handle = raw_window_handle::WaylandDisplayHandle::new(self.0);
        Ok(unsafe { raw_window_handle::DisplayHandle::borrow_raw(handle.into()) })
    }
}

#[cfg(target_os = "linux")]
static WAYLAND_DISPLAY: std::sync::atomic::AtomicPtr<c_void> = std::sync::atomic::AtomicPtr::new(std::ptr::null_mut());

/// WebGPU on OpenGL ES can only share frames with the host when both use the same EGL display. Call
/// this with the app's `wl_display` before the instance is created.
#[cfg(target_os = "linux")]
pub fn set_wayland_display(display: *mut c_void) {
    WAYLAND_DISPLAY.store(display, std::sync::atomic::Ordering::Release);
}

#[no_mangle]
pub extern "C" fn canvas_native_webgpu_instance_create() -> *const CanvasWebGPUInstance {
    #[cfg(target_os = "windows")]
    preload_dxc();

    #[cfg(any(target_os = "ios", target_os = "macos", target_os = "visionos", target_os = "tvos"))]
    let backends = wgt::Backends::METAL;

    #[cfg(target_os = "android")]
    let backends =
        wgt::Backends::from_bits(wgt::Backends::VULKAN.bits() | wgt::Backends::GL.bits()).unwrap();

    #[cfg(target_os = "windows")]
    let backends = wgt::Backends::DX12;

    #[cfg(target_os = "linux")]
    let backends = LINUX_BACKENDS;

    let instance = Instance::new(
        "webgpu",
        wgt::InstanceDescriptor {
            backends,
            flags: Default::default(),
            memory_budget_thresholds: Default::default(),
            backend_options: Default::default(),
            #[cfg(target_os = "linux")]
            display: std::ptr::NonNull::new(WAYLAND_DISPLAY.load(std::sync::atomic::Ordering::Acquire))
                .map(|display| Box::new(WaylandDisplay(display)) as Box<dyn wgt::WgpuHasDisplayHandle>),
            #[cfg(not(target_os = "linux"))]
            display: None,
        },
        None,
    );

    let inner = CanvasWebGPUInstanceInner { instance };

    Arc::into_raw(Arc::new(CanvasWebGPUInstance(inner)))
}

#[no_mangle]
pub extern "C" fn canvas_native_webgpu_instance_release(instance: *const CanvasWebGPUInstance) {
    if instance.is_null() {
        return;
    }
    let _ = unsafe { Arc::decrement_strong_count(instance) };
}

#[no_mangle]
pub unsafe extern "C" fn canvas_native_webgpu_get_pointer_addr(
    instance: *const CanvasWebGPUInstance,
) -> i64 {
    if instance.is_null() {
        return 0;
    }

    instance as i64
}

#[no_mangle]
pub unsafe extern "C" fn canvas_native_webgpu_request_adapter(
    instance: *const CanvasWebGPUInstance,
    options: *const CanvasGPURequestAdapterOptions,
    callback: extern "C" fn(*const CanvasGPUAdapter, *mut c_void),
    callback_data: *mut c_void,
) {
    use super::prelude::build_features;
    Arc::increment_strong_count(instance);
    let options = if options.is_null() {
        CanvasGPURequestAdapterOptions::default()
    } else {
        *options
    };

    #[allow(unused_mut)]
    let mut power_preference: wgt::PowerPreference = options.power_preference.into();
    // A request without powerPreference follows the process's GPU preference.
    #[cfg(all(target_os = "windows", any(feature = "gl", feature = "d3d")))]
    if matches!(options.power_preference, CanvasGPUPowerPreference::None) {
        use canvas_core::gpu::adapter::{preference, GpuPreference};
        match preference() {
            GpuPreference::Default => {}
            GpuPreference::LowPower => power_preference = wgt::PowerPreference::LowPower,
            GpuPreference::HighPerformance => power_preference = wgt::PowerPreference::HighPerformance,
        }
    }

    let opts: wgt::RequestAdapterOptions<&Surface> = wgt::RequestAdapterOptions {
        power_preference,
        force_fallback_adapter: options.force_fallback_adapter,
        compatible_surface: None,
        apply_limit_buckets: false,
    };

    let callback = callback as i64;
    let callback_data = callback_data as i64;
    let instance = Arc::from_raw(instance);
    let inner = Arc::clone(instance.instance());
    std::thread::spawn(move || {
        let any_adapter = || {
            #[cfg(any(target_os = "ios", target_os = "macos", target_os = "visionos", target_os = "tvos"))]
            {
                inner.request_adapter(&opts, wgt::Backends::METAL)
            }

            // Compatibility requests may get a core adapter: hardware Vulkan first, GL
            // only without it.
            #[cfg(target_os = "android")]
            {
                let vulkan_adapter = inner.request_adapter(&opts, wgt::Backends::VULKAN);

                let is_hardware_vulkan = vulkan_adapter.as_ref().map_or(false, |adapter| {
                    adapter.get_info().device_type != wgt::DeviceType::Cpu
                });

                if is_hardware_vulkan {
                    vulkan_adapter
                } else {
                    let gl_adapter = inner.request_adapter(&opts, wgt::Backends::GL);
                    if gl_adapter.is_ok() {
                        // dropping the Arc releases it; there is no adapter_drop any more
                        drop(vulkan_adapter);
                        gl_adapter
                    } else {
                        vulkan_adapter
                    }
                }
            }

            #[cfg(target_os = "windows")]
            {
                inner.request_adapter(&opts, wgt::Backends::DX12)
            }

            #[cfg(target_os = "linux")]
            {
                inner.request_adapter(&opts, LINUX_BACKENDS)
            }
        };

        let headset = if options.xr_compatible {
            super::xr::headset_adapter(&inner)
        } else {
            None
        };
        let found = headset.unwrap_or_else(|| Some((any_adapter().ok()?, Vec::new())));

        let adapter = found.map(|(adapter, xr_extensions)| {
            let mut features = build_features(adapter.features(), &adapter);
            // Only the GL backend is limited to compatibility.
            let feature_level = if adapter.get_info().backend == wgt::Backend::Gl {
                options.feature_level
            } else {
                CanvasGPUFeatureLevel::Core
            };
            if feature_level != CanvasGPUFeatureLevel::Compatibility {
                features.push("core-features-and-limits");
            }
            let limits = if options.native_limits {
                adapter.limits()
            } else {
                browser_limits(adapter.limits())
            };
            let ret = CanvasGPUAdapter {
                instance,
                adapter,
                is_fallback_adapter: options.force_fallback_adapter,
                feature_level: feature_level.into(),
                features,
                limits,
                xr_extensions,
            };
            Arc::into_raw(Arc::new(ret))
        });

        let callback = unsafe {
            std::mem::transmute::<*const i64, fn(*const CanvasGPUAdapter, *mut c_void)>(
                callback as _,
            )
        };
        let callback_data = callback_data as *mut c_void;
        callback(adapter.unwrap_or(std::ptr::null()), callback_data);
    });
}

#[cfg(test)]
mod tests {
    use super::browser_limits;

    fn per_stage_bindings(limits: &wgt::Limits) -> u32 {
        limits.max_sampled_textures_per_shader_stage
            + limits.max_samplers_per_shader_stage
            + limits.max_storage_buffers_per_shader_stage
            + limits.max_storage_textures_per_shader_stage
            + limits.max_uniform_buffers_per_shader_stage
    }

    #[test]
    fn browser_limits_fit_bind_groups() {
        // What wgpu reports on D3D12 (Intel Iris Xe).
        let d3d12 = wgt::Limits {
            max_bindings_per_bind_group: u32::MAX,
            max_sampled_textures_per_shader_stage: 786_424,
            max_samplers_per_shader_stage: 2048,
            max_storage_buffers_per_shader_stage: 262_144,
            ..wgt::Limits::default()
        };
        let limits = browser_limits(d3d12);
        assert_eq!(limits.max_bindings_per_bind_group, 1000);
        assert_eq!(limits.max_samplers_per_shader_stage, 64);
        assert_eq!(limits.max_sampled_textures_per_shader_stage, 64);
        assert!(2 * per_stage_bindings(&limits) <= limits.max_bindings_per_bind_group);
    }

    #[test]
    fn browser_limits_keep_smaller_counts() {
        let defaults = wgt::Limits::default();
        assert_eq!(browser_limits(defaults.clone()), defaults);
    }
}
