use canvas_core::ffi::ptr_into_slice;
use crate::webgpu::enums::{CanvasOptionalGPUTextureFormat, SurfaceGetCurrentTextureStatus};
use crate::webgpu::error::handle_error_fatal;
use crate::webgpu::gpu_adapter::CanvasGPUAdapter;
use crate::webgpu::gpu_device::ErrorSink;
use crate::webgpu::structs::{CanvasExtent3d, CanvasSurfaceCapabilities};
use parking_lot::lock_api::Mutex;
#[cfg(any(not(target_os = "linux"), target_env = "ohos"))]
use raw_window_handle::{RawDisplayHandle, RawWindowHandle};
#[cfg(target_os = "macos")]
use raw_window_handle::AppKitDisplayHandle;
use std::borrow::Cow;
use std::ffi::{CStr, CString};
use std::os::raw::c_char;
#[cfg(any(not(target_os = "linux"), target_env = "ohos"))]
use std::os::raw::c_void;
use std::sync::Arc;
use wgpu_core::present::SurfaceError;
use wgt::{SurfaceCapabilities, SurfaceStatus, TextureFormat};

use super::{
    enums::CanvasGPUTextureFormat, gpu::CanvasWebGPUInstance, gpu_device::CanvasGPUDevice,
    gpu_texture::CanvasGPUTexture,
};


#[derive(Copy, Clone, Debug)]
pub struct TextureData {
    pub usage: wgt::TextureUsages,
    pub dimension: wgt::TextureDimension,
    pub size: wgt::Extent3d,
    pub format: wgt::TextureFormat,
    pub mip_level_count: u32,
    pub sample_count: u32,
}

pub struct SurfaceData {
    pub(crate) device: Arc<CanvasGPUDevice>,
    pub(crate) error_sink: ErrorSink,
    pub texture_data: TextureData,
    pub(crate) previous_configuration: wgt::SurfaceConfiguration<Vec<wgt::TextureFormat>>,
    /// Not applied yet; frames go offscreen until it is.
    pub(crate) pending_configuration: Option<wgt::SurfaceConfiguration<Vec<wgt::TextureFormat>>>,
    pending_failed: bool,
    /// The last presented frame's submission, until the GPU finishes it.
    presented_submission: Option<wgpu_core::SubmissionIndex>,
    /// The page's view formats, for the textures it draws into.
    view_formats: Vec<TextureFormat>,
    /// The alpha mode the page configured.
    pub(crate) requested_alpha: wgt::CompositeAlphaMode,
    /// Opaque canvas on a surface that can't composite opaque: present drops alpha.
    force_opaque: bool,
    present_blit: Arc<parking_lot::Mutex<Option<super::present_blit::PresentBlit>>>,
}

#[derive(Copy, Clone, Debug)]
pub struct ViewData {
    pub width: u32,
    pub height: u32,
}

#[derive(Clone)]
pub struct ReadBackTexture {
    pub(crate) texture: Arc<wgpu_core::resource::Texture>,
    pub(crate) data: TextureData,
}

pub struct CanvasGPUCanvasContext {
    pub(crate) instance: Arc<CanvasWebGPUInstance>,
    pub(crate) surface: parking_lot::Mutex<Option<Arc<wgpu_core::instance::Surface>>>,
    pub(crate) read_back_texture: parking_lot::Mutex<Option<ReadBackTexture>>,
    pub(crate) has_surface_presented: Arc<std::sync::atomic::AtomicBool>,
    pub(crate) data: parking_lot::Mutex<Option<SurfaceData>>,
    pub(crate) view_data: parking_lot::Mutex<ViewData>,
    pub(crate) current_texture: parking_lot::Mutex<Option<Arc<CanvasGPUTexture>>>,
    pub(crate) offscreen_texture: parking_lot::Mutex<Option<ReadBackTexture>>,
    /// The texture the page draws into. Present copies it to the swapchain on the
    /// queue thread, so the page never waits on the swapchain.
    pub(crate) drawing: parking_lot::Mutex<Option<ReadBackTexture>>,
    /// Presents queued and not yet done; the page may run at most one frame ahead.
    pub(crate) presents_queued: Arc<PresentCount>,
    pub(crate) last_capabilities: parking_lot::Mutex<Option<SurfaceCapabilities>>,
    /// Android and HarmonyOS: the window `surface` was made for, held so its address can't pass to another window. Vulkan
    /// connects a window when it makes a surface for it, so a second surface on the same window fails with
    /// VK_ERROR_NATIVE_WINDOW_IN_USE_KHR; a resize reconfigures this surface instead.
    #[cfg(any(target_os = "android", target_env = "ohos"))]
    pub(crate) surface_window: parking_lot::Mutex<Option<HeldWindow>>,
    /// Windows: the SwapChainPanel stand-in wgpu binds its swapchain through (keeps the
    /// swapchain's DPI / fit transform ours).
    #[cfg(all(target_os = "windows", feature = "d3d"))]
    pub(crate) panel: Option<canvas_core::gpu::dxgi::PanelSurfaceTarget>,
    #[cfg(target_env = "ohos")]
    starvation: Starvation,
    /// Linux: frames go to the host's view instead of a surface.
    #[cfg(target_os = "linux")]
    pub(crate) linux: parking_lot::Mutex<Option<Arc<super::linux_frames::LinuxPresenter>>>,
}

/// Some OpenHarmony systems never return a texture's buffers. Every swapchain then runs dry after a
/// few frames, and the next one takes new buffers.
#[cfg(target_env = "ohos")]
#[derive(Default)]
struct Starvation {
    /// Frames of this swapchain.
    shown: std::sync::atomic::AtomicU32,
    /// Swapchains in a row that ran dry.
    dry: std::sync::atomic::AtomicU32,
    report: std::sync::OnceLock<Box<dyn Fn() + Send + Sync>>,
}

#[cfg(target_env = "ohos")]
impl Starvation {
    const FRAMES: u32 = 20;
    const SWAPCHAINS: u32 = 3;

    fn shown(&self) {
        use std::sync::atomic::Ordering::Relaxed;
        if self.shown.fetch_add(1, Relaxed) >= Self::FRAMES {
            self.dry.store(0, Relaxed);
        }
    }

    fn lost(&self) {
        use std::sync::atomic::Ordering::Relaxed;
        if (1..=Self::FRAMES).contains(&self.shown.swap(0, Relaxed))
            && self.dry.fetch_add(1, Relaxed) + 1 == Self::SWAPCHAINS
        {
            if let Some(report) = self.report.get() {
                report();
            }
        }
    }

    fn reset(&self) {
        use std::sync::atomic::Ordering::Relaxed;
        self.shown.store(0, Relaxed);
        self.dry.store(0, Relaxed);
    }
}

#[cfg(target_env = "ohos")]
impl CanvasGPUCanvasContext {
    /// Called on the queue thread once the window never gives buffers back.
    pub fn on_starved(&self, report: impl Fn() + Send + Sync + 'static) {
        let _ = self.starvation.report.set(Box::new(report));
    }
}

/// Presents queued on the device timeline for one context.
#[derive(Debug, Default)]
pub(crate) struct PresentCount {
    count: parking_lot::Mutex<usize>,
    done: parking_lot::Condvar,
}

impl PresentCount {
    fn queued(&self, behind: crate::webgl::thread::Behind) {
        let mut count = self.count.lock();
        let before = u32::try_from(*count).unwrap_or(u32::MAX);
        *count += 1;
        crate::webgl::thread::frame_queued(behind, before);
    }

    fn presented(&self, behind: crate::webgl::thread::Behind) {
        let mut count = self.count.lock();
        let before = u32::try_from(*count).unwrap_or(u32::MAX);
        *count -= 1;
        crate::webgl::thread::frame_presented(behind, before);
        self.done.notify_all();
    }

    /// Blocks until at most `limit` presents are queued.
    fn wait_for_at_most(&self, limit: usize) {
        let mut count = self.count.lock();
        while *count > limit {
            self.done.wait(&mut count);
        }
    }
}

/// A counted reference to a window. Both systems' windows are reference counted and thread-safe.
#[cfg(target_os = "android")]
pub(crate) struct HeldWindow(ndk::native_window::NativeWindow);

#[cfg(target_os = "android")]
impl HeldWindow {
    unsafe fn new(window: std::ptr::NonNull<c_void>) -> Self {
        Self(ndk::native_window::NativeWindow::clone_from_ptr(window.cast()))
    }

    fn ptr(&self) -> *mut c_void {
        self.0.ptr().as_ptr().cast()
    }
}

#[cfg(target_env = "ohos")]
pub(crate) struct HeldWindow(std::ptr::NonNull<c_void>);

#[cfg(target_env = "ohos")]
#[link(name = "native_window")]
extern "C" {
    fn OH_NativeWindow_NativeObjectReference(window: *mut c_void) -> i32;
    fn OH_NativeWindow_NativeObjectUnreference(window: *mut c_void) -> i32;
}

#[cfg(target_env = "ohos")]
impl HeldWindow {
    unsafe fn new(window: std::ptr::NonNull<c_void>) -> Self {
        OH_NativeWindow_NativeObjectReference(window.as_ptr());
        Self(window)
    }

    fn ptr(&self) -> *mut c_void {
        self.0.as_ptr()
    }
}

#[cfg(target_env = "ohos")]
impl Drop for HeldWindow {
    fn drop(&mut self) {
        unsafe { OH_NativeWindow_NativeObjectUnreference(self.0.as_ptr()) };
    }
}

#[cfg(any(target_os = "android", target_env = "ohos"))]
unsafe impl Send for HeldWindow {}

#[cfg(any(target_os = "android", target_env = "ohos"))]
unsafe impl Sync for HeldWindow {}

#[cfg(any(target_os = "android", target_env = "ohos"))]
fn window_handles(window: std::ptr::NonNull<c_void>) -> (RawDisplayHandle, RawWindowHandle) {
    #[cfg(target_os = "android")]
    return (
        RawDisplayHandle::Android(raw_window_handle::AndroidDisplayHandle::new()),
        RawWindowHandle::AndroidNdk(raw_window_handle::AndroidNdkWindowHandle::new(window)),
    );
    #[cfg(target_env = "ohos")]
    return (
        RawDisplayHandle::Ohos(raw_window_handle::OhosDisplayHandle::new()),
        RawWindowHandle::OhosNdk(raw_window_handle::OhosNdkWindowHandle::new(window)),
    );
}

impl Drop for CanvasGPUCanvasContext {
    fn drop(&mut self) {
        if !std::thread::panicking() {
            discard_current_texture(self, "CanvasGPUCanvasContext::drop");
        }
    }
}

/// Waits for the device's queued work; surface and readback calls must follow it.
fn drain_queue(context: &CanvasGPUCanvasContext) {
    let timeline = context
        .data
        .lock()
        .as_ref()
        .map(|data| super::gpu_device::timeline_of(&data.error_sink));
    if let Some(timeline) = timeline {
        timeline.drain();
    }
}

fn discard_current_texture(context: &CanvasGPUCanvasContext, operation: &'static str) {
    let current = context.current_texture.lock().take();
    if let Some(current) = current {
        if !context
            .has_surface_presented
            .load(std::sync::atomic::Ordering::SeqCst)
        {
            if let Some(surface) = current.surface_id.as_ref() {
                if let Err(cause) = surface.discard() {
                    log::warn!("{operation}: surface discard failed: {cause:?}");
                }
            }
            context
                .has_surface_presented
                .store(true, std::sync::atomic::Ordering::SeqCst);
        }
    }
}

/// Configuring waits for the GPU, and the last presented frame can wait on the compositor, which
/// waits on this (the UI) thread: so only once that frame is done. Never blocks.
fn presented_frame_done(surface_data: &mut SurfaceData) -> bool {
    let Some(index) = surface_data.presented_submission else {
        return true;
    };
    let done = surface_data
        .device
        .device
        .poll(wgt::PollType::Wait {
            submission_index: Some(index),
            timeout: Some(std::time::Duration::ZERO),
        })
        .is_ok();
    if done {
        surface_data.presented_submission = None;
    }
    done
}

/// A resize gets a new swapchain: `ResizeBuffers` fails while the page still holds a texture of the
/// old one, until it is garbage collected.
fn configure_surface(
    surface: &Arc<wgpu_core::instance::Surface>,
    device: &Arc<wgpu_core::device::Device>,
    previous: Option<&wgt::SurfaceConfiguration<Vec<wgt::TextureFormat>>>,
    config: &wgt::SurfaceConfiguration<Vec<wgt::TextureFormat>>,
) -> Result<(), wgpu_core::present::ConfigureSurfaceError> {
    #[cfg(all(target_os = "windows", feature = "d3d"))]
    if let Some(previous) = previous {
        let mut resized = previous.clone();
        resized.width = config.width;
        resized.height = config.height;
        if &resized == config {
            let raw = surface
                .raw(wgt::Backend::Dx12)
                .and_then(|raw| raw.as_any().downcast_ref::<wgpu_hal::dx12::Surface>());
            if let (Some(raw), Some(hal_device)) = (raw, unsafe { Arc::clone(device).as_hal::<wgpu_hal::api::Dx12>() }) {
                unsafe { wgpu_hal::Surface::unconfigure(raw, &*hal_device) };
            }
        }
    }
    #[cfg(not(all(target_os = "windows", feature = "d3d")))]
    let _ = previous;
    surface.configure(device, config)
}

/// Fits `config` to what `surface` supports. The page's format, usage and alpha mode
/// stay with the drawing buffer; present converts.
fn fit_to_surface(
    surface: &Arc<wgpu_core::instance::Surface>,
    data: &mut SurfaceData,
    config: &mut wgt::SurfaceConfiguration<Vec<wgt::TextureFormat>>,
) {
    let Ok(caps) = surface.get_capabilities(&data.device.adapter) else {
        return;
    };
    config.format = super::present_blit::swapchain_format(data.texture_data.format, &caps.formats);
    config.usage = (config.usage & caps.usages) | wgt::TextureUsages::RENDER_ATTACHMENT;
    config.alpha_mode = negotiate_alpha_mode(data.requested_alpha, &caps.alpha_modes);
    data.force_opaque = data.requested_alpha == wgt::CompositeAlphaMode::Opaque
        && config.alpha_mode != wgt::CompositeAlphaMode::Opaque;
}

/// `false` while pending: not safe to configure yet, or it failed (retried, reported once).
fn apply_pending_configuration(
    context: &CanvasGPUCanvasContext,
    surface: &Arc<wgpu_core::instance::Surface>,
    operation: &'static str,
) -> bool {
    let mut data = context.data.lock();
    let Some(surface_data) = data.as_mut() else {
        return true;
    };
    if surface_data.pending_configuration.is_none() {
        return true;
    }
    if !presented_frame_done(surface_data) {
        return false;
    }
    let Some(config) = surface_data.pending_configuration.take() else {
        return true;
    };
    match configure_surface(
        surface,
        &surface_data.device.device,
        Some(&surface_data.previous_configuration),
        &config,
    ) {
        Ok(()) => {
            surface_data.previous_configuration = config;
            surface_data.pending_failed = false;
            context
                .has_surface_presented
                .store(false, std::sync::atomic::Ordering::SeqCst);
            true
        }
        Err(cause) => {
            if !surface_data.pending_failed {
                surface_data.pending_failed = true;
                handle_error_fatal(cause, operation);
            }
            surface_data.pending_configuration = Some(config);
            false
        }
    }
}

fn copy_capabilities(capabilities: &SurfaceCapabilities) -> SurfaceCapabilities {
    SurfaceCapabilities {
        formats: capabilities.formats.clone(),
        format_capabilities: capabilities.format_capabilities.clone(),
        present_modes: capabilities.present_modes.clone(),
        alpha_modes: capabilities.alpha_modes.clone(),
        usages: capabilities.usages,
    }
}

fn surface_capabilities(
    context: &CanvasGPUCanvasContext,
    surface: Option<&Arc<wgpu_core::instance::Surface>>,
    adapter: &Arc<wgpu_core::instance::Adapter>,
) -> Result<SurfaceCapabilities, wgpu_core::instance::GetSurfaceSupportError> {
    let Some(surface) = surface else {
        if let Some(capabilities) = context.last_capabilities.lock().as_ref() {
            return Ok(copy_capabilities(capabilities));
        }
        #[cfg(not(any(target_os = "android", target_env = "ohos")))]
        let format = wgt::TextureFormat::Bgra8Unorm;
        #[cfg(any(target_os = "android", target_env = "ohos"))]
        let format = wgt::TextureFormat::Rgba8Unorm;
        return Ok(SurfaceCapabilities {
            formats: vec![format],
            present_modes: vec![wgt::PresentMode::Fifo],
            usages: wgt::TextureUsages::RENDER_ATTACHMENT
                | wgt::TextureUsages::COPY_SRC
                | wgt::TextureUsages::COPY_DST
                | wgt::TextureUsages::TEXTURE_BINDING,
            ..Default::default()
        });
    };
    let capabilities = surface.get_capabilities(adapter)?;
    *context.last_capabilities.lock() = Some(copy_capabilities(&capabilities));
    Ok(capabilities)
}

#[cfg_attr(not(any(target_os = "android", target_env = "ohos")), allow(dead_code))]
fn present_held_frame(
    context: &CanvasGPUCanvasContext,
    surface: &Arc<wgpu_core::instance::Surface>,
    data: &SurfaceData,
    frame: &ReadBackTexture,
) {
    let Ok(output) = surface.get_current_texture() else {
        return;
    };
    let Some(target) = output.texture else {
        return;
    };
    let copy = |texture| wgt::TexelCopyTextureInfo {
        texture,
        mip_level: 0,
        origin: wgt::Origin3d::ZERO,
        aspect: wgt::TextureAspect::All,
    };
    let device = &data.device.device;
    let encoder = device.create_command_encoder(&wgt::CommandEncoderDescriptor {
        label: wgpu_core::Label::from(Cow::Borrowed("HeldFrame:Encoder")),
    });
    encoder.copy_texture_to_texture(&copy(Arc::clone(&frame.texture)), &copy(target), &frame.data.size);
    let id = encoder.finish(&wgt::CommandBufferDescriptor { label: None });
    data.device.queue.queue.id.submit(&[id]);
    if surface.present().is_ok() {
        context
            .has_surface_presented
            .store(true, std::sync::atomic::Ordering::SeqCst);
    }
}

fn offscreen_current_texture(context: &CanvasGPUCanvasContext) -> *const CanvasGPUTexture {
    let data_guard = context.data.lock();
    let Some(surface_data) = data_guard.as_ref() else {
        return std::ptr::null();
    };
    let data = surface_data.texture_data;
    // present_surface copies it into the read-back texture; using the canvas as an image source
    // samples it.
    let usage = data.usage | wgt::TextureUsages::COPY_SRC | wgt::TextureUsages::TEXTURE_BINDING;

    #[cfg(target_os = "linux")]
    let shown = context
        .linux
        .lock()
        .clone()
        .and_then(|presenter| presenter.acquire(surface_data));
    #[cfg(not(target_os = "linux"))]
    let shown: Option<Arc<wgpu_core::resource::Texture>> = None;

    let texture = if let Some(texture) = shown {
        texture
    } else {
        let mut offscreen = context.offscreen_texture.lock();
        match offscreen.as_ref() {
            Some(offscreen)
                if offscreen.data.size == data.size
                    && offscreen.data.format == data.format
                    && offscreen.data.usage == usage =>
            {
                Arc::clone(&offscreen.texture)
            }
            _ => {
                let desc = wgt::TextureDescriptor {
                    label: Some(Cow::Borrowed("OffscreenCanvasTexture")),
                    size: data.size,
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgt::TextureDimension::D2,
                    format: data.format,
                    usage,
                    view_formats: surface_data.view_formats.clone(),
                    texture_binding_view_dimension: None,
                };
                let texture = surface_data.device.device.create_texture(&desc);
                *offscreen = Some(ReadBackTexture {
                    texture: Arc::clone(&texture),
                    data: TextureData { usage, ..data },
                });
                texture
            }
        }
    };

    context
        .has_surface_presented
        .store(false, std::sync::atomic::Ordering::SeqCst);

    let texture = Arc::new(CanvasGPUTexture {
        label: None,
        instance: context.instance.clone(),
        texture,
        surface_id: None,
        owned: false,
        depth_or_array_layers: 1,
        dimension: super::enums::CanvasTextureDimension::D2,
        format: data.format.into(),
        mipLevelCount: 1,
        sampleCount: 1,
        width: data.size.width,
        height: data.size.height,
        usage: usage.bits(),
        error_sink: surface_data.error_sink.clone(),
        suboptimal: false,
        status: SurfaceGetCurrentTextureStatus::Success,
        has_surface_presented: context.has_surface_presented.clone(),
    });
    let ret = Arc::into_raw(Arc::clone(&texture));
    *context.current_texture.lock() = Some(texture);
    ret
}

#[no_mangle]
pub unsafe extern "C" fn canvas_native_webgpu_context_detach_surface(
    context: *const CanvasGPUCanvasContext,
) {
    if context.is_null() {
        return;
    }
    let context = &*context;
    drain_queue(context);
    let mut surface = context.surface.lock();
    discard_current_texture(context, "canvas_native_webgpu_context_detach_surface");
    *surface = None;
    #[cfg(any(target_os = "android", target_env = "ohos"))]
    {
        *context.surface_window.lock() = None;
    }
}

#[no_mangle]
pub unsafe extern "C" fn canvas_native_webgpu_to_data_url_with_fallback(
    context: *const CanvasGPUCanvasContext,
    format: *const c_char,
    quality: f32,
) -> *mut c_char {
    if context.is_null() {
        return CString::new("data:,").unwrap().into_raw();
    }
    drain_queue(&*context);

    let format = if format.is_null() {
        unsafe { CStr::from_bytes_with_nul_unchecked(b"image/png\0") }
    } else {
        CStr::from_ptr(format as *const c_char)
    };

    let quality: u32 = (quality.clamp(0.0, 1.0) * 100.) as u32;
    let texture = canvas_native_webgpu_context_has_current_texture(context);
    let ret = unsafe {
        if !texture.is_null() {
            let ret = canvas_native_webgpu_to_data_url_with_texture(
                context,
                texture,
                format.as_ptr(),
                quality,
            );
            super::gpu_texture::canvas_native_webgpu_texture_release(texture);
            ret
        } else {
            canvas_native_webgpu_to_data_url(context, format.as_ptr(), quality)
        }
    };
    if ret.is_null() {
        return CString::new("data:,").unwrap().into_raw();
    }
    ret
}

#[no_mangle]
pub unsafe extern "C" fn canvas_native_webgpu_to_data_url(
    context: *const CanvasGPUCanvasContext,
    format: *const c_char,
    quality: u32,
) -> *mut c_char {
    if context.is_null() {
        return std::ptr::null_mut();
    }
    let context = &*context;


    let (device, format_str, is_bgra) = {
        let data = context.data.lock();
        match data.as_ref() {
            None => return std::ptr::null_mut(),
            Some(data) => {
                if format.is_null() {
                    return std::ptr::null_mut();
                }
                let fmt = CStr::from_ptr(format as *const c_char)
                    .to_string_lossy()
                    .into_owned();
                let is_bgra = matches!(
                    data.texture_data.format,
                    TextureFormat::Bgra8Unorm | TextureFormat::Bgra8UnormSrgb
                );
                (Arc::clone(&data.device), fmt, is_bgra)
            }
        }
    };

    match to_data_url(context, &device, &format_str, quality, is_bgra) {
        Some(s) => CString::new(s).unwrap().into_raw(),
        None => std::ptr::null_mut(),
    }
}

#[no_mangle]
pub unsafe extern "C" fn canvas_native_webgpu_to_data_url_with_texture(
    context: *const CanvasGPUCanvasContext,
    texture: *const CanvasGPUTexture,
    format: *const c_char,
    quality: u32,
) -> *mut c_char {
    if context.is_null() || texture.is_null() {
        return std::ptr::null_mut();
    }
    let context = &*context;
    let texture = &*texture;

    let (device, format_str, is_bgra) = {
        let data = context.data.lock();
        match data.as_ref() {
            None => return std::ptr::null_mut(),
            Some(data) => {
                if format.is_null() {
                    return std::ptr::null_mut();
                }
                let fmt = CStr::from_ptr(format as *const c_char)
                    .to_string_lossy()
                    .into_owned();
                let is_bgra = matches!(
                    data.texture_data.format,
                    TextureFormat::Bgra8Unorm | TextureFormat::Bgra8UnormSrgb
                );
                (Arc::clone(&data.device), fmt, is_bgra)
            }
        }
    }; 

    match to_data_url_with_texture(
        context,
        &device,
        Arc::clone(&texture.texture),
        texture.width,
        texture.height,
        &format_str,
        quality,
        is_bgra,
    ) {
        Some(s) => CString::new(s).unwrap().into_raw(),
        None => std::ptr::null_mut(),
    }
}

fn to_data_url(
    context: &CanvasGPUCanvasContext,
    device: &CanvasGPUDevice,
    format: &str,
    quality: u32,
    is_bgra: bool,
) -> Option<String> {
    let (texture_id, width, height) = last_frame(context)?;
    to_data_url_with_texture(context, device, texture_id, width, height, format, quality, is_bgra)
}

/// Makes `read_back` a texture of the canvas's size and format, if it isn't one.
fn ensure_read_back(read_back: &mut Option<ReadBackTexture>, data: &SurfaceData) {
    let wanted = data.texture_data;
    if read_back
        .as_ref()
        .is_some_and(|frame| frame.data.size == wanted.size && frame.data.format == wanted.format)
    {
        return;
    }
    let usage = wgt::TextureUsages::COPY_SRC
        | wgt::TextureUsages::COPY_DST
        | wgt::TextureUsages::TEXTURE_BINDING;
    let texture = data.device.device.create_texture(&wgt::TextureDescriptor {
        label: Some(Cow::Borrowed("ContextReadBack")),
        size: wanted.size,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgt::TextureDimension::D2,
        format: wanted.format,
        usage,
        view_formats: vec![],
        texture_binding_view_dimension: None,
    });
    *read_back = Some(ReadBackTexture {
        texture,
        data: TextureData { usage, ..wanted },
    });
}

/// The last frame: the drawing buffer, else the presented copy. Before any frame
/// that is a blank texture of the canvas's size, made here.
pub(crate) fn last_frame(
    context: &CanvasGPUCanvasContext,
) -> Option<(Arc<wgpu_core::resource::Texture>, u32, u32)> {
    if let Some(drawing) = context.drawing.lock().as_ref() {
        return Some((
            Arc::clone(&drawing.texture),
            drawing.data.size.width,
            drawing.data.size.height,
        ));
    }
    let mut read_back = context.read_back_texture.lock();
    if read_back.is_none() {
        ensure_read_back(&mut read_back, context.data.lock().as_ref()?);
    }
    read_back.as_ref().map(|frame| {
        (
            Arc::clone(&frame.texture),
            frame.data.size.width,
            frame.data.size.height,
        )
    })
}

fn round_up_to_256(value: u32) -> u32 {
    (value + 255) & !255
}


fn to_data_url_with_texture(
    context: &CanvasGPUCanvasContext,
    device: &CanvasGPUDevice,
    texture: Arc<wgpu_core::resource::Texture>,
    width: u32,
    height: u32,
    format: &str,
    quality: u32,
    is_bgra: bool,
) -> Option<String> {
    let _ = context;
    with_mapped_texture(device, texture, width, height, |bytes, row_bytes| {
        #[cfg(feature = "2d")]
        let encoded = Some(canvas_2d::bytes_to_data_rgba8_url(
            width as i32,
            height as i32,
            bytes,
            row_bytes,
            is_bgra,
            format,
            quality,
        ));

        #[cfg(not(feature = "2d"))]
        let encoded = {
            let image_data: Vec<u8> = if is_bgra {
                let mut data = bytes.to_vec();
                canvas_core::image_asset::ImageAsset::bgra_to_rgba_in_place(&mut data);
                data
            } else {
                bytes.to_vec()
            };

            match image::ImageBuffer::<image::Rgba<u8>, Vec<u8>>::from_raw(
                width,
                height,
                image_data,
            ) {
                None => None,
                Some(img) => {
                    let dyn_image = image::DynamicImage::ImageRgba8(img);
                    let mut output = std::io::Cursor::new(Vec::new());
                    let mime = match format {
                        "image/jpg" | "image/jpeg" => {
                            let _ = dyn_image
                                .write_to(&mut output, image::ImageFormat::Jpeg);
                            "image/jpeg"
                        }
                        "image/webp" => {
                            let _ = dyn_image
                                .write_to(&mut output, image::ImageFormat::WebP);
                            "image/webp"
                        }
                        "image/gif" => {
                            let _ = dyn_image
                                .write_to(&mut output, image::ImageFormat::Gif);
                            "image/gif"
                        }
                        "image/heif"
                        | "image/heif-sequence"
                        | "image/heic"
                        | "image/heic-sequence" => {
                            let _ = dyn_image
                                .write_to(&mut output, image::ImageFormat::Avif);
                            "image/heif"
                        }
                        _ => {
                            let _ = dyn_image
                                .write_to(&mut output, image::ImageFormat::Png);
                            "image/png"
                        }
                    };
                    let encoded = base64::engine::general_purpose::STANDARD
                        .encode(output.get_ref());
                    Some(format!("data:{};base64,{}", mime, encoded))
                }
            }
        };

        encoded
    })
    .flatten()
}

/// Copies a 4-byte-per-pixel `texture` into a buffer and hands `f` the mapped bytes and their
/// row stride (rows are padded to 256 bytes).
fn with_mapped_texture<R>(
    device: &CanvasGPUDevice,
    texture: Arc<wgpu_core::resource::Texture>,
    width: u32,
    height: u32,
    f: impl FnOnce(&[u8], usize) -> R,
) -> Option<R> {
    super::gpu_device::timeline_of(&device.error_sink).drain();
    let queue = &device.queue;
    let row_bytes = round_up_to_256(4 * width);

    unsafe {
        let output_buffer = device.device.create_buffer(&wgt::BufferDescriptor {
            label: wgpu_core::Label::from(Cow::Borrowed("ReadBack:Buffer")),
            size: row_bytes as u64 * height as u64,
            usage: wgt::BufferUsages::COPY_DST | wgt::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });

        let texture_copy = wgt::TexelCopyTextureInfo {
            texture,
            mip_level: 0,
            origin: wgt::Origin3d::ZERO,
            aspect: wgt::TextureAspect::All,
        };
        let buffer_copy = wgt::TexelCopyBufferInfo {
            buffer: Arc::clone(&output_buffer),
            layout: wgt::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(row_bytes),
                rows_per_image: Some(height),
            },
        };
        let encoder = device.device.create_command_encoder(&wgt::CommandEncoderDescriptor {
            label: wgpu_core::Label::from(Cow::Borrowed("ReadBack:Encoder")),
        });
        encoder.copy_texture_to_buffer(
            &texture_copy,
            &buffer_copy,
            &wgt::Extent3d { width, height, depth_or_array_layers: 1 },
        );
        let id = encoder.finish(&wgt::CommandBufferDescriptor { label: None });
        queue.queue.id.submit(&[id]);

        output_buffer.map_async(wgt::MapMode::Read, 0, None, None);

        if device.device.poll(wgt::PollType::wait_indefinitely()).is_err() {
            output_buffer.destroy();
            return None;
        }

        let result = match output_buffer.get_mapped_range(0, None) {
            Ok(mapping) => Some(f(
                std::slice::from_raw_parts(mapping.ptr().as_ptr(), mapping.len() as usize),
                row_bytes as usize,
            )),
            Err(_) => None,
        };

        output_buffer.unmap();

        result
    }
}

/// The canvas's frame as tightly packed, unpremultiplied RGBA8 (alpha 255 for an `opaque`
/// canvas): the current texture if one is out, else the last presented frame. `None` before `configure` or for a non-8-bit format.
pub(crate) fn read_rgba8(context: &CanvasGPUCanvasContext) -> Option<(u32, u32, Vec<u8>)> {
    drain_queue(context);
    let (device, format, premultiplied, opaque) = {
        let data = context.data.lock();
        let data = data.as_ref()?;
        (
            Arc::clone(&data.device),
            data.texture_data.format,
            data.previous_configuration.alpha_mode == wgt::CompositeAlphaMode::PreMultiplied,
            data.requested_alpha == wgt::CompositeAlphaMode::Opaque,
        )
    };
    let is_bgra = match format {
        TextureFormat::Bgra8Unorm | TextureFormat::Bgra8UnormSrgb => true,
        TextureFormat::Rgba8Unorm | TextureFormat::Rgba8UnormSrgb => false,
        _ => return None,
    };

    let current = context.current_texture.lock().as_ref().map(Arc::clone);
    let (texture, width, height) = match current {
        Some(current) => (Arc::clone(&current.texture), current.width, current.height),
        None => last_frame(context)?,
    };

    let pixels = with_mapped_texture(&device, texture, width, height, |bytes, row_bytes| {
        let row = width as usize * 4;
        let mut pixels = Vec::with_capacity(row * height as usize);
        for y in 0..height as usize {
            pixels.extend_from_slice(&bytes[y * row_bytes..y * row_bytes + row]);
        }
        for px in pixels.chunks_exact_mut(4) {
            if is_bgra {
                px.swap(0, 2);
            }
            if opaque {
                px[3] = 255;
            } else if premultiplied && px[3] != 0 && px[3] != 255 {
                let a = px[3] as u32;
                for c in &mut px[..3] {
                    *c = ((*c as u32 * 255 + a / 2) / a).min(255) as u8;
                }
            }
        }
        pixels
    })?;
    Some((width, height, pixels))
}

/// No surface: getCurrentTexture hands out an offscreen texture.
#[no_mangle]
pub unsafe extern "C" fn canvas_native_webgpu_context_create_offscreen(
    instance: *const CanvasWebGPUInstance,
    width: u32,
    height: u32,
) -> *const CanvasGPUCanvasContext {
    if instance.is_null() {
        return std::ptr::null();
    }
    Arc::increment_strong_count(instance);
    let instance = Arc::from_raw(instance);
    Arc::into_raw(Arc::new(CanvasGPUCanvasContext {
        instance,
        surface: Mutex::new(None),
        has_surface_presented: Arc::default(),
        data: Mutex::default(),
        view_data: Mutex::new(ViewData { width, height }),
        read_back_texture: Mutex::default(),
        drawing: Default::default(),
        presents_queued: Default::default(),
        current_texture: Mutex::default(),
        offscreen_texture: Mutex::default(),
        last_capabilities: Mutex::default(),
        #[cfg(any(target_os = "android", target_env = "ohos"))]
        surface_window: Mutex::new(None),
        #[cfg(target_env = "ohos")]
        starvation: Default::default(),
        #[cfg(target_os = "linux")]
        linux: Default::default(),
        #[cfg(all(target_os = "windows", feature = "d3d"))]
        panel: None,
    }))
}

#[no_mangle]
pub unsafe extern "C" fn canvas_native_webgpu_context_resize_offscreen(
    context: *const CanvasGPUCanvasContext,
    width: u32,
    height: u32,
) {
    if context.is_null() || width == 0 || height == 0 {
        return;
    }
    let context = &*context;
    drain_queue(context);
    discard_current_texture(context, "canvas_native_webgpu_context_resize_offscreen");
    {
        let mut view_data = context.view_data.lock();
        view_data.width = width;
        view_data.height = height;
    }
    let mut data = context.data.lock();
    let Some(data) = data.as_mut() else {
        return;
    };
    data.texture_data.size.width = width;
    data.texture_data.size.height = height;
    data.previous_configuration.width = width;
    data.previous_configuration.height = height;

    context.read_back_texture.lock().take();
}

#[cfg(any(target_os = "android", target_env = "ohos"))]
#[no_mangle]
pub unsafe extern "C" fn canvas_native_webgpu_context_create(
    instance: *mut CanvasWebGPUInstance,
    window: *mut c_void,
    width: u32,
    height: u32,
) -> *const CanvasGPUCanvasContext {
    if instance.is_null() || width == 0 || height == 0 {
        return std::ptr::null_mut();
    }

    Arc::increment_strong_count(instance);
    let instance = Arc::from_raw(instance);

    let surface = match std::ptr::NonNull::new(window) {
        None => Ok(None),
        Some(window) => {
            let (display_handle, window_handle) = window_handles(window);
            instance
                .instance()
                .create_surface(Some(display_handle), window_handle)
                .map(Some)
        }
    };

    match surface {
        Ok(surface) => {
            let surface_window = surface
                .as_ref()
                .and_then(|_| std::ptr::NonNull::new(window))
                .map(|window| HeldWindow::new(window));
            let ctx = CanvasGPUCanvasContext {
                instance,
                surface: Mutex::new(surface),
                surface_window: Mutex::new(surface_window),
                has_surface_presented: Arc::default(),
                data: Default::default(),
                view_data: Mutex::new(ViewData { width, height }),
                read_back_texture: Mutex::default(),
                drawing: Default::default(),
                presents_queued: Default::default(),
                current_texture: Mutex::default(),
                offscreen_texture: Mutex::default(),
                last_capabilities: Mutex::default(),
                #[cfg(target_env = "ohos")]
                starvation: Default::default(),
                #[cfg(target_os = "linux")]
                linux: Default::default(),
            };

            Arc::into_raw(Arc::new(ctx))
        }
        Err(cause) => {
            handle_error_fatal(cause, "canvas_native_webgpu_context_create");
            std::ptr::null_mut()
        }
    }
}

#[cfg(any(target_os = "android", target_env = "ohos"))]
#[no_mangle]
pub unsafe extern "C" fn canvas_native_webgpu_context_resize(
    context: *mut CanvasGPUCanvasContext,
    window: *mut c_void,
    width: u32,
    height: u32,
) {
    if context.is_null() || window.is_null() || width == 0 || height == 0 {
        return;
    }

    let context = &*context;

    drain_queue(context);
    #[cfg(target_env = "ohos")]
    context.starvation.reset();

    let Some(window_handle_ptr) = std::ptr::NonNull::new(window) else {
        return;
    };
    let (display_handle, window_handle) = window_handles(window_handle_ptr);

    let mut surface = context.surface.lock();

    discard_current_texture(context, "canvas_native_webgpu_context_resize");

    let mut surface_data_lock = context.data.lock();

    let mut surface_window = context.surface_window.lock();
    let same_window = surface_window
        .as_ref()
        .is_some_and(|held| held.ptr() == window);
    let surface_result = match surface.as_ref() {
        Some(current) if same_window => Ok(Arc::clone(current)),
        _ => context
            .instance
            .instance()
            .create_surface(Some(display_handle), window_handle),
    };

    match surface_result {
        Ok(surface_id) => {
            *surface = Some(Arc::clone(&surface_id));
            if !same_window {
                *surface_window = Some(HeldWindow::new(window_handle_ptr));
            }
            let held_frame = context
                .offscreen_texture
                .lock()
                .take()
                .filter(|frame| frame.data.size.width == width && frame.data.size.height == height);
            // Guard stays held -- `surface_id.configure(..)` below still needs it.
            context
                .has_surface_presented
                .store(false, std::sync::atomic::Ordering::SeqCst);
            let mut view_data = context.view_data.lock();
            view_data.width = width;
            view_data.height = height;

            if let Some(surface_data) = surface_data_lock.as_mut() {
                surface_data.texture_data.size.width = width;
                surface_data.texture_data.size.height = height;

                let mut new_config = surface_data.previous_configuration.clone();
                new_config.width = width;
                new_config.height = height;

                context.read_back_texture.lock().take();

                let held_frame = held_frame.filter(|_| {
                    surface_id
                        .get_capabilities(&surface_data.device.adapter)
                        .is_ok_and(|caps| caps.usages.contains(wgt::TextureUsages::COPY_DST))
                });
                if held_frame.is_some() {
                    new_config.usage |= wgt::TextureUsages::COPY_DST;
                }

                fit_to_surface(&surface_id, surface_data, &mut new_config);

                if let Err(cause) =
                    surface_id.configure(&surface_data.device.device, &new_config)
                {
                    handle_error_fatal(cause, "canvas_native_webgpu_context_resize");
                } else {
                    surface_data.previous_configuration = new_config;
                    if let Some(frame) = held_frame {
                        present_held_frame(context, &surface_id, surface_data, &frame);
                    }
                }
            }
        }
        Err(cause) => {
            handle_error_fatal(cause, "canvas_native_webgpu_context_resize");
        }
    }
}

#[cfg(any(target_os = "ios", target_os = "macos", target_os = "visionos", target_os = "tvos"))]
#[no_mangle]
pub unsafe extern "C" fn canvas_native_webgpu_context_create(
    instance: *const CanvasWebGPUInstance,
    view: *mut c_void,
    width: u32,
    height: u32,
) -> *const CanvasGPUCanvasContext {
    if instance.is_null() {
        return std::ptr::null();
    }
    Arc::increment_strong_count(instance);
    let instance = Arc::from_raw(instance);

    match instance.instance().create_surface_metal(view) {
        Ok(surface_id) => {
            let ctx = CanvasGPUCanvasContext {
                instance,
                surface: Mutex::new(Some(surface_id)),
                data: Mutex::default(),
                has_surface_presented: Arc::default(),
                view_data: Mutex::new(ViewData { width, height }),
                read_back_texture: Mutex::default(),
                drawing: Default::default(),
                presents_queued: Default::default(),
                current_texture: Mutex::default(),
                offscreen_texture: Mutex::default(),
                last_capabilities: Mutex::default(),
                #[cfg(target_env = "ohos")]
                starvation: Default::default(),
                #[cfg(target_os = "linux")]
                linux: Default::default(),
            };
            Arc::into_raw(Arc::new(ctx))
        }
        Err(cause) => {
            handle_error_fatal(cause, "canvas_native_webgpu_context_create");
            std::ptr::null()
        }
    }
}

/// Windows: a context presenting in a WinUI `SwapChainPanel` (any COM pointer to it). UI thread.
#[cfg(all(target_os = "windows", feature = "d3d"))]
#[no_mangle]
pub unsafe extern "C" fn canvas_native_webgpu_context_create_swap_chain_panel(
    instance: *const CanvasWebGPUInstance,
    panel: *mut c_void,
    width: u32,
    height: u32,
) -> *const CanvasGPUCanvasContext {
    // The queue thread presents, and so applies reconfigurations (resizes): wgpu binds the new
    // swapchain from there, and only this thread may hand it to the panel.
    let ui = match canvas_core::gpu::dxgi::UiThread::current() {
        Ok(ui) => Some(ui),
        Err(error) => {
            log::warn!("canvas_native_webgpu_context_create_swap_chain_panel: no UI thread handle: {error}");
            None
        }
    };
    create_swap_chain_panel(instance, panel, ui, width, height)
}

/// `ui`: where the panel lives, when called from another thread.
#[cfg(all(target_os = "windows", feature = "d3d"))]
pub(crate) unsafe fn create_swap_chain_panel(
    instance: *const CanvasWebGPUInstance,
    panel: *mut c_void,
    ui: Option<canvas_core::gpu::dxgi::UiThread>,
    width: u32,
    height: u32,
) -> *const CanvasGPUCanvasContext {
    if instance.is_null() || panel.is_null() {
        return std::ptr::null();
    }
    Arc::increment_strong_count(instance);
    let instance = Arc::from_raw(instance);

    let target = match canvas_core::gpu::dxgi::PanelSurfaceTarget::with_ui(panel, ui) {
        Ok(target) => target,
        Err(error) => {
            log::error!("canvas_native_webgpu_context_create_swap_chain_panel: not a SwapChainPanel: {error}");
            return std::ptr::null();
        }
    };
    match instance.instance().create_surface_from_swap_chain_panel(target.as_raw()) {
        Ok(surface) => Arc::into_raw(Arc::new(CanvasGPUCanvasContext {
            instance,
            surface: Mutex::new(Some(surface)),
            read_back_texture: Default::default(),
            drawing: Default::default(),
            presents_queued: Default::default(),
            has_surface_presented: Arc::default(),
            data: Mutex::default(),
            view_data: Mutex::new(ViewData { width, height }),
            current_texture: Mutex::default(),
            offscreen_texture: Mutex::default(),
            last_capabilities: Mutex::default(),
            #[cfg(target_env = "ohos")]
            starvation: Default::default(),
            #[cfg(target_os = "linux")]
            linux: Default::default(),
            panel: Some(target),
        })),
        Err(cause) => {
            handle_error_fatal(cause, "canvas_native_webgpu_context_create_swap_chain_panel");
            std::ptr::null()
        }
    }
}

/// Windows: maps the swapchain into its panel (DIPs = pixels * scale + offset).
#[cfg(all(target_os = "windows", feature = "d3d"))]
#[no_mangle]
pub unsafe extern "C" fn canvas_native_webgpu_context_set_swap_chain_transform(
    context: *const CanvasGPUCanvasContext,
    scale_x: f32,
    scale_y: f32,
    offset_x: f32,
    offset_y: f32,
) -> bool {
    if context.is_null() {
        return false;
    }
    let context = &*context;
    context
        .panel
        .as_ref()
        .is_some_and(|panel| panel.set_transform(scale_x, scale_y, offset_x, offset_y).is_ok())
}

/// Windows: a new drawing-buffer size. The surface is reconfigured in place (its swapchain is
/// resized), keeping the configuration the page chose.
#[cfg(all(target_os = "windows", feature = "d3d"))]
#[no_mangle]
pub unsafe extern "C" fn canvas_native_webgpu_context_resize_swap_chain_panel(
    context: *const CanvasGPUCanvasContext,
    width: u32,
    height: u32,
) {
    if context.is_null() || width == 0 || height == 0 {
        return;
    }
    let context = &*context;
    drain_queue(context);
    let surface = context.surface.lock();
    discard_current_texture(context, "canvas_native_webgpu_context_resize_swap_chain_panel");
    {
        let mut view_data = context.view_data.lock();
        view_data.width = width;
        view_data.height = height;
    }
    let mut surface_data_lock = context.data.lock();
    let Some(surface_data) = surface_data_lock.as_mut() else {
        // Not configured yet: configure() picks the new size up from view_data.
        return;
    };
    surface_data.texture_data.size.width = width;
    surface_data.texture_data.size.height = height;
    let mut new_config = surface_data
        .pending_configuration
        .take()
        .unwrap_or_else(|| surface_data.previous_configuration.clone());
    new_config.width = width;
    new_config.height = height;

    context.read_back_texture.lock().take();

    surface_data.pending_configuration = Some(new_config);
}

#[cfg(any(target_os = "ios", target_os = "visionos", target_os = "tvos"))]
#[no_mangle]
pub unsafe extern "C" fn canvas_native_webgpu_context_create_uiview(
    instance: *const CanvasWebGPUInstance,
    view: *mut c_void,
    width: u32,
    height: u32,
) -> *const CanvasGPUCanvasContext {
    if instance.is_null() {
        return std::ptr::null();
    }
    Arc::increment_strong_count(instance);
    let instance = Arc::from_raw(instance);

    let display_handle = RawDisplayHandle::UiKit(raw_window_handle::UiKitDisplayHandle::new());

    let handle = raw_window_handle::UiKitWindowHandle::new(std::ptr::NonNull::new_unchecked(view));
    let window_handle = RawWindowHandle::UiKit(handle);

    match instance.instance().create_surface(Some(display_handle), window_handle) {
        Ok(surface_id) => {
            let ctx = CanvasGPUCanvasContext {
                instance,
                surface: Mutex::new(Some(surface_id)),
                read_back_texture: Default::default(),
                drawing: Default::default(),
                presents_queued: Default::default(),
                has_surface_presented: Arc::default(),
                data: Mutex::default(),
                view_data: Mutex::new(ViewData { width, height }),
                current_texture: Mutex::default(),
                offscreen_texture: Mutex::default(),
                last_capabilities: Mutex::default(),
                #[cfg(target_env = "ohos")]
                starvation: Default::default(),
                #[cfg(target_os = "linux")]
                linux: Default::default(),
            };

            Arc::into_raw(Arc::new(ctx))
        }
        Err(cause) => {
            handle_error_fatal(cause, "canvas_native_webgpu_context_create_uiview");
            std::ptr::null()
        }
    }
}

#[cfg(any(target_os = "ios", target_os = "visionos", target_os = "tvos"))]
#[no_mangle]
pub unsafe extern "C" fn canvas_native_webgpu_context_resize_uiview(
    context: *const crate::webgpu::gpu_canvas_context::CanvasGPUCanvasContext,
    view: *mut c_void,
    width: u32,
    height: u32,
) {
    if context.is_null() {
        return;
    }
    let context = &*context;
    drain_queue(context);

    let mut surface = context.surface.lock();

    discard_current_texture(context, "canvas_native_webgpu_context_resize_uiview",
    );

    let mut surface_data_lock = context.data.lock();

    let display_handle = RawDisplayHandle::UiKit(raw_window_handle::UiKitDisplayHandle::new());

    let handle = raw_window_handle::UiKitWindowHandle::new(std::ptr::NonNull::new_unchecked(view));

    let window_handle = RawWindowHandle::UiKit(handle);

    match context.instance.instance().create_surface(Some(display_handle), window_handle) {
        Ok(surface_id) => {
            *surface = Some(Arc::clone(&surface_id));
            context
                .has_surface_presented
                .store(false, std::sync::atomic::Ordering::SeqCst);
            let mut view_data = context.view_data.lock();
            view_data.width = width;
            view_data.height = height;

            if let Some(surface_data) = surface_data_lock.as_mut() {
                surface_data.texture_data.size.width = width;
                surface_data.texture_data.size.height = height;

                let mut new_config = surface_data.previous_configuration.clone();
                new_config.width = width;
                new_config.height = height;

                context.read_back_texture.lock().take();

                fit_to_surface(&surface_id, surface_data, &mut new_config);

                if let Err(cause) =
                    surface_id.configure(&surface_data.device.device, &new_config)
                {
                    handle_error_fatal(cause, "canvas_native_webgpu_context_resize_uiview");
                } else {
                    surface_data.previous_configuration = new_config;
                }
            }
        }
        Err(cause) => {
            handle_error_fatal(cause, "canvas_native_webgpu_context_resize_uiview");
        }
    }
}

#[cfg(any(target_os = "macos"))]
#[no_mangle]
pub unsafe extern "C" fn canvas_native_webgpu_context_create_nsview(
    instance: *const CanvasWebGPUInstance,
    view: *mut c_void,
    width: u32,
    height: u32,
) -> *const CanvasGPUCanvasContext {
    use raw_window_handle::AppKitDisplayHandle;
    if instance.is_null() {
        return std::ptr::null();
    }
    Arc::increment_strong_count(instance);
    let instance = Arc::from_raw(instance);

    let display_handle = RawDisplayHandle::AppKit(AppKitDisplayHandle::new());

    let handle = raw_window_handle::AppKitWindowHandle::new(std::ptr::NonNull::new_unchecked(view));
    let window_handle = RawWindowHandle::AppKit(handle);

    match instance.instance().create_surface(Some(display_handle), window_handle) {
        Ok(surface_id) => {
            let ctx = CanvasGPUCanvasContext {
                instance,
                surface: Mutex::new(Some(surface_id)),
                has_surface_presented: Arc::default(),
                data: Mutex::default(),
                view_data: Mutex::new(ViewData { width, height }),
                read_back_texture: Mutex::default(),
                drawing: Default::default(),
                presents_queued: Default::default(),
                current_texture: Mutex::default(),
                offscreen_texture: Mutex::default(),
                last_capabilities: Mutex::default(),
                #[cfg(target_env = "ohos")]
                starvation: Default::default(),
                #[cfg(target_os = "linux")]
                linux: Default::default(),
            };

            Arc::into_raw(Arc::new(ctx))
        }
        Err(cause) => {
            handle_error_fatal(cause, "canvas_native_webgpu_context_create");
            std::ptr::null()
        }
    }
}

#[cfg(any(target_os = "macos"))]
#[no_mangle]
pub unsafe extern "C" fn canvas_native_webgpu_context_resize_nsview(
    context: *const CanvasGPUCanvasContext,
    view: *mut c_void,
    width: u32,
    height: u32,
) {
    if context.is_null() {
        return;
    }
    let context = &*context;
    drain_queue(context);

    let display_handle = RawDisplayHandle::AppKit(AppKitDisplayHandle::new());

    let handle = raw_window_handle::AppKitWindowHandle::new(std::ptr::NonNull::new_unchecked(view));
    let window_handle = RawWindowHandle::AppKit(handle);

    let mut surface = context.surface.lock();

    discard_current_texture(context, "canvas_native_webgpu_context_resize_nsview",
    );

    let mut surface_data_lock = context.data.lock();

    match context.instance.instance().create_surface(Some(display_handle), window_handle) {
        Ok(surface_id) => {
            *surface = Some(Arc::clone(&surface_id));
            context
                .has_surface_presented
                .store(false, std::sync::atomic::Ordering::SeqCst);

            let mut view_data = context.view_data.lock();
            view_data.width = width;
            view_data.height = height;

            if let Some(surface_data) = surface_data_lock.as_mut() {
                surface_data.texture_data.size.width = width;
                surface_data.texture_data.size.height = height;

                let mut new_config = surface_data.previous_configuration.clone();
                new_config.width = width;
                new_config.height = height;

                context.read_back_texture.lock().take();

                fit_to_surface(&surface_id, surface_data, &mut new_config);

                if let Err(cause) =
                    surface_id.configure(&surface_data.device.device, &new_config)
                {
                    handle_error_fatal(cause, "canvas_native_webgpu_context_resize_nsview");
                } else {
                    surface_data.previous_configuration = new_config;
                }
            }
        }
        Err(cause) => {
            handle_error_fatal(cause, "canvas_native_webgpu_context_resize_nsview");
        }
    }
}

#[cfg(any(target_os = "macos", target_os = "ios", target_os = "visionos", target_os = "tvos"))]
#[no_mangle]
pub unsafe extern "C" fn canvas_native_webgpu_context_resize_layer(
    context: *const CanvasGPUCanvasContext,
    layer: *mut c_void,
    width: u32,
    height: u32,
) {
    if context.is_null() {
        return;
    }
    let context = &*context;
    drain_queue(context);

    let mut surface = context.surface.lock();

    discard_current_texture(context, "canvas_native_webgpu_context_resize_layer",
    );

    let mut surface_data_lock = context.data.lock();

    match context.instance.instance().create_surface_metal(layer) {
        Ok(surface_id) => {
            *surface = Some(Arc::clone(&surface_id));
            context
                .has_surface_presented
                .store(false, std::sync::atomic::Ordering::SeqCst);

            let mut view_data = context.view_data.lock();
            view_data.width = width;
            view_data.height = height;

            if let Some(surface_data) = surface_data_lock.as_mut() {
                surface_data.texture_data.size.width = width;
                surface_data.texture_data.size.height = height;

                let mut new_config = surface_data.previous_configuration.clone();
                new_config.width = width;
                new_config.height = height;

                context.read_back_texture.lock().take();

                fit_to_surface(&surface_id, surface_data, &mut new_config);

                if let Err(cause) =
                    surface_id.configure(&surface_data.device.device, &new_config)
                {
                    handle_error_fatal(cause, "canvas_native_webgpu_context_resize_nsview");
                } else {
                    surface_data.previous_configuration = new_config;
                }
            }
        }
        Err(cause) => {
            handle_error_fatal(cause, "canvas_native_webgpu_context_resize_nsview");
        }
    }
}

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CanvasGPUSurfaceAlphaMode {
    Auto = 0,
    Opaque = 1,
    PreMultiplied = 2,
    PostMultiplied = 3,
    Inherit = 4,
}

impl Into<CanvasGPUSurfaceAlphaMode> for wgt::CompositeAlphaMode {
    fn into(self) -> CanvasGPUSurfaceAlphaMode {
        match self {
            wgt::CompositeAlphaMode::Auto => CanvasGPUSurfaceAlphaMode::Auto,
            wgt::CompositeAlphaMode::Opaque => CanvasGPUSurfaceAlphaMode::Opaque,
            wgt::CompositeAlphaMode::PreMultiplied => CanvasGPUSurfaceAlphaMode::PreMultiplied,
            wgt::CompositeAlphaMode::PostMultiplied => CanvasGPUSurfaceAlphaMode::PostMultiplied,
            wgt::CompositeAlphaMode::Inherit => CanvasGPUSurfaceAlphaMode::Inherit,
        }
    }
}

impl Into<wgt::CompositeAlphaMode> for CanvasGPUSurfaceAlphaMode {
    fn into(self) -> wgt::CompositeAlphaMode {
        match self {
            CanvasGPUSurfaceAlphaMode::Auto => wgt::CompositeAlphaMode::Auto,
            CanvasGPUSurfaceAlphaMode::Opaque => wgt::CompositeAlphaMode::Opaque,
            CanvasGPUSurfaceAlphaMode::PreMultiplied => wgt::CompositeAlphaMode::PreMultiplied,
            CanvasGPUSurfaceAlphaMode::PostMultiplied => wgt::CompositeAlphaMode::PostMultiplied,
            CanvasGPUSurfaceAlphaMode::Inherit => wgt::CompositeAlphaMode::Inherit,
        }
    }
}

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CanvasGPUPresentMode {
    AutoVsync = 0,
    AutoNoVsync = 1,
    Fifo = 2,
    FifoRelaxed = 3,
    Immediate = 4,
    Mailbox = 5,
}

impl Into<wgt::PresentMode> for CanvasGPUPresentMode {
    fn into(self) -> wgt::PresentMode {
        match self {
            CanvasGPUPresentMode::AutoVsync => wgt::PresentMode::AutoVsync,
            CanvasGPUPresentMode::AutoNoVsync => wgt::PresentMode::AutoNoVsync,
            CanvasGPUPresentMode::Fifo => wgt::PresentMode::Fifo,
            CanvasGPUPresentMode::FifoRelaxed => wgt::PresentMode::FifoRelaxed,
            CanvasGPUPresentMode::Immediate => wgt::PresentMode::Immediate,
            CanvasGPUPresentMode::Mailbox => wgt::PresentMode::Mailbox,
        }
    }
}

impl From<wgt::PresentMode> for CanvasGPUPresentMode {
    fn from(value: wgt::PresentMode) -> Self {
        match value {
            wgt::PresentMode::AutoVsync => Self::AutoVsync,
            wgt::PresentMode::AutoNoVsync => Self::AutoNoVsync,
            wgt::PresentMode::Fifo => Self::Fifo,
            wgt::PresentMode::FifoRelaxed => Self::FifoRelaxed,
            wgt::PresentMode::Immediate => Self::Immediate,
            wgt::PresentMode::Mailbox => Self::Mailbox,
        }
    }
}

#[repr(C)]
#[derive(Debug)]
pub struct CanvasGPUSurfaceConfiguration {
    pub alphaMode: CanvasGPUSurfaceAlphaMode,
    pub usage: u32,
    pub presentMode: CanvasGPUPresentMode,
    pub view_formats: *const CanvasGPUTextureFormat,
    pub view_formats_size: usize,
    pub size: *const CanvasExtent3d,
    pub format: CanvasOptionalGPUTextureFormat,
}


/// Pick an alpha mode the surface will actually accept.
///
/// Backends do not agree on how they name premultiplied compositing, and the
/// name can change between wgpu releases for the same physical behaviour --
/// Metal reported `PostMultiplied` up to wgpu v30.0.0 and reports
/// `PreMultiplied` after it. A caller that hardcodes either one is then one
/// wgpu bump away from a surface that fails validation and never presents, so
/// the requested mode is matched against the surface's real capabilities here
/// rather than passed straight through.
///
/// `Auto` is left alone: it is wgpu's own "you choose" value and is always
/// accepted.
fn negotiate_alpha_mode(
    requested: wgt::CompositeAlphaMode,
    supported: &[wgt::CompositeAlphaMode],
) -> wgt::CompositeAlphaMode {
    use wgt::CompositeAlphaMode as Mode;

    if requested == Mode::Auto || supported.is_empty() || supported.contains(&requested) {
        return requested;
    }

    // Pre/PostMultiplied are the same intent under two names, so accept the
    // other spelling before falling back to something visibly different.
    let alias = match requested {
        Mode::PreMultiplied => Some(Mode::PostMultiplied),
        Mode::PostMultiplied => Some(Mode::PreMultiplied),
        _ => None,
    };

    let chosen = alias
        .filter(|mode| supported.contains(mode))
        .or_else(|| supported.contains(&Mode::Opaque).then_some(Mode::Opaque))
        .unwrap_or(supported[0]);

    // An opaque canvas is honoured at present instead.
    if requested != Mode::Opaque {
        log::warn!(
            "webgpu: alpha mode {requested:?} is not supported by this surface \
             (supported: {supported:?}); using {chosen:?}"
        );
    }

    chosen
}

#[no_mangle]
pub unsafe extern "C" fn canvas_native_webgpu_context_configure(
    context: *const CanvasGPUCanvasContext,
    device: *const CanvasGPUDevice,
    config: *const CanvasGPUSurfaceConfiguration,
) {
    if context.is_null() || device.is_null() {
        return;
    }
    Arc::increment_strong_count(context);
    let context = Arc::from_raw(context);
    drain_queue(&context);
    super::gpu_device::timeline_of(&(*device).error_sink).drain();
    let surface_id = context.surface.lock();
    let device_ref = unsafe { &*device };
    let device_id = Arc::clone(&device_ref.device);

    let config = unsafe { &*config };

    let view_formats =
        ptr_into_slice(config.view_formats, config.view_formats_size)
            .iter()
            .copied()
            .map(|v| v.into())
            .collect::<Vec<TextureFormat>>();

    #[cfg(not(any(target_os = "android", target_env = "ohos")))]
    let mut format = wgt::TextureFormat::Bgra8Unorm;

    #[cfg(any(target_os = "android", target_env = "ohos"))]
    let mut format = wgt::TextureFormat::Rgba8Unorm;

    match config.format {
        CanvasOptionalGPUTextureFormat::None => {}
        CanvasOptionalGPUTextureFormat::Some(value) => {
            format = value.into();
        }
    }
    let format = super::gpu_device::storage_format(&device_ref.device, format);

    let usage = wgt::TextureUsages::from_bits_truncate(config.usage);

    let (width, height) = if !config.size.is_null() {
        let size = &*config.size;
        (size.width, size.height)
    } else {
        let view_data = context.view_data.lock();
        (view_data.width, view_data.height)
    };

    // The page draws into a texture of its own format and usage; the swapchain only
    // receives the frame, so it takes what the surface has.
    let capabilities =
        surface_capabilities(&context, surface_id.as_ref(), &device_ref.adapter).ok();
    let requested_alpha: wgt::CompositeAlphaMode = config.alphaMode.into();
    let (surface_format, surface_usage, alpha_mode) = match capabilities.as_ref() {
        Some(caps) => (
            super::present_blit::swapchain_format(format, &caps.formats),
            (wgt::TextureUsages::COPY_DST & caps.usages) | wgt::TextureUsages::RENDER_ATTACHMENT,
            negotiate_alpha_mode(requested_alpha, &caps.alpha_modes),
        ),
        None => (
            format,
            wgt::TextureUsages::COPY_DST | wgt::TextureUsages::RENDER_ATTACHMENT,
            requested_alpha,
        ),
    };
    let force_opaque = requested_alpha == wgt::CompositeAlphaMode::Opaque
        && alpha_mode != wgt::CompositeAlphaMode::Opaque;
    let page_view_formats = view_formats;

    let config = wgt::SurfaceConfiguration::<Vec<TextureFormat>> {
        desired_maximum_frame_latency: 2,
        usage: surface_usage,
        format: surface_format,
        width,
        height,
        present_mode: config.presentMode.into(),
        alpha_mode,
        // Auto is wgpu 30's default and reproduces the pre-30 behaviour: sRGB,
        // or extended-sRGB-linear for fp16 surfaces that support it.
        color_space: wgt::SurfaceColorSpace::Auto,
        view_formats: vec![],
    };

    context.read_back_texture.lock().take();

    let (presented_submission, previous) = context
        .data
        .lock()
        .as_mut()
        .filter(|data| Arc::ptr_eq(&data.device.device, &device_id))
        .map(|data| {
            let busy = !presented_frame_done(data);
            (data.presented_submission.filter(|_| busy), Some(data.previous_configuration.clone()))
        })
        .unwrap_or_default();
    let error = match (presented_submission, surface_id.as_ref()) {
        (None, Some(surface)) => {
            discard_current_texture(&context, "canvas_native_webgpu_context_configure");
            configure_surface(surface, &device_id, previous.as_ref(), &config)
        }
        _ => Ok(()),
    };
    if let Err(cause) = error {
        handle_error_fatal(cause, "canvas_native_webgpu_context_configure");
        let mut lock = context.data.lock();
        *lock = None;
    } else {
        let mut lock = context.data.lock();

        Arc::increment_strong_count(device);
        let device = Arc::from_raw(device);
        let error_sink = device.error_sink.clone();
        *lock = Some(SurfaceData {
            device,
            error_sink,
            texture_data: TextureData {
                usage,
                dimension: wgt::TextureDimension::D2,
                size: wgt::Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
                format,
                mip_level_count: 1,
                sample_count: 1,
            },
            pending_configuration: presented_submission.map(|_| config.clone()),
            pending_failed: false,
            presented_submission,
            previous_configuration: config,
            view_formats: page_view_formats,
            requested_alpha,
            force_opaque,
            present_blit: Arc::default(),
        });
        {
            let mut current_texture = context.current_texture.lock();
            *current_texture = None;
        }
        context
            .has_surface_presented
            .store(false, std::sync::atomic::Ordering::SeqCst);
    }
}

#[no_mangle]
#[allow(unused)]
pub unsafe extern "C" fn canvas_native_webgpu_context_unconfigure(
    context: *const CanvasGPUCanvasContext,
) {
    if context.is_null() {
        return;
    }
    let context = &*context;
    drain_queue(context);

    let mut lock = context.data.lock();
    *lock = None;
}

#[no_mangle]
pub extern "C" fn canvas_native_webgpu_context_has_current_texture(
    context: *const CanvasGPUCanvasContext,
) -> *const CanvasGPUTexture {
    if context.is_null() {
        return std::ptr::null();
    }

    let context = unsafe { &*context };
    let current_texture = context.current_texture.lock();
    match current_texture.as_ref() {
        Some(texture) => Arc::into_raw(Arc::clone(texture)),
        None => std::ptr::null(),
    }
}

#[no_mangle]
pub extern "C" fn canvas_native_webgpu_context_has_surface_presented(
    context: *const CanvasGPUCanvasContext,
) -> bool {
    if context.is_null() {
        return true;
    }

    let context = unsafe { &*context };
    context
        .has_surface_presented
        .load(std::sync::atomic::Ordering::SeqCst)
}

#[no_mangle]
pub extern "C" fn canvas_native_webgpu_context_get_current_texture(
    context: *const CanvasGPUCanvasContext,
) -> *const CanvasGPUTexture {
    if context.is_null() {
        return std::ptr::null();
    }

    let context = unsafe { &*context };
    {
        let current_texture = context.current_texture.lock();
        if let Some(current_texture) = current_texture.as_ref() {
            return Arc::into_raw(Arc::clone(current_texture));
        }
    }

    #[cfg(any(not(target_os = "linux"), target_env = "ohos"))]
    if let Some(texture) = drawing_current_texture(context) {
        return texture;
    }

    // One image can be acquired at a time: the queued present of the last one goes first.
    drain_queue(context);

    let surface_guard = context.surface.lock();
    let Some(surface_id) = surface_guard.as_ref() else {
        drop(surface_guard);
        return offscreen_current_texture(context);
    };

    if !apply_pending_configuration(context, surface_id, "canvas_native_webgpu_context_get_current_texture") {
        return offscreen_current_texture(context);
    }

    let result = surface_id.get_current_texture();

    match result {
        Ok(texture) => {
            match texture.status {
                SurfaceStatus::Good | SurfaceStatus::Suboptimal | SurfaceStatus::Outdated => {}
                // No image this frame: draw offscreen rather than hand the page nothing.
                status => {
                    if matches!(status, SurfaceStatus::Lost) {
                        if let Some(data) = context.data.lock().as_mut() {
                            if data.pending_configuration.is_none() {
                                data.pending_configuration = Some(data.previous_configuration.clone());
                            }
                        }
                    }
                    return offscreen_current_texture(context);
                }
            }

            let mut suboptimal = false;
            let status = match texture.status {
                SurfaceStatus::Good => SurfaceGetCurrentTextureStatus::Success,
                SurfaceStatus::Suboptimal => {
                    suboptimal = true;
                    SurfaceGetCurrentTextureStatus::Success
                }
                SurfaceStatus::Outdated => SurfaceGetCurrentTextureStatus::Outdated,
                SurfaceStatus::Timeout => SurfaceGetCurrentTextureStatus::Timeout,
                SurfaceStatus::Lost => SurfaceGetCurrentTextureStatus::Lost,
                SurfaceStatus::Validation => SurfaceGetCurrentTextureStatus::Validation,
                SurfaceStatus::Occluded => SurfaceGetCurrentTextureStatus::Occluded,
            };

            context
                .has_surface_presented
                .store(false, std::sync::atomic::Ordering::SeqCst);

            let data_guard = context.data.lock();

            let surface_data = match data_guard.as_ref() {
                Some(surface_data) => surface_data,
                None => {
                    return std::ptr::null();
                }
            };

            let texture = Arc::new(CanvasGPUTexture {
                label: None,
                instance: context.instance.clone(),
                texture: texture.texture.unwrap(),
                surface_id: Some(Arc::clone(surface_id)),
                owned: false,
                depth_or_array_layers: 1,
                dimension: super::enums::CanvasTextureDimension::D2,
                format: surface_data.texture_data.format.into(),
                mipLevelCount: 1,
                sampleCount: 1,
                width: surface_data.texture_data.size.width,
                height: surface_data.texture_data.size.height,
                usage: surface_data.texture_data.usage.bits(),
                error_sink: surface_data.error_sink.clone(),
                suboptimal,
                status,
                has_surface_presented: context.has_surface_presented.clone(),
            });

            let ret = Arc::into_raw(Arc::clone(&texture));

            *context.current_texture.lock() = Some(texture);

            ret
        }
        Err(cause) => {
            handle_error_fatal(cause,
                "canvas_native_webgpu_context_get_current_texture",
            );
            offscreen_current_texture(context)
        }
    }
}

#[no_mangle]
pub unsafe extern "C" fn canvas_native_webgpu_context_present_surface(
    context: *const CanvasGPUCanvasContext,
    texture: *const CanvasGPUTexture,
) {
    if context.is_null() || texture.is_null() {
        return;
    }

    Arc::increment_strong_count(context);
    let context = Arc::from_raw(context);
    // Takes over the caller's reference.
    let texture = Arc::from_raw(texture);

    // Presented as far as the page can tell; the GPU work follows the frame's submits.
    context
        .has_surface_presented
        .store(true, std::sync::atomic::Ordering::SeqCst);
    {
        let mut current_texture = context.current_texture.lock();
        if current_texture
            .as_ref()
            .is_some_and(|current| Arc::ptr_eq(&current.texture, &texture.texture))
        {
            *current_texture = None;
        }
    }

    let timeline = context
        .data
        .lock()
        .as_ref()
        .map(|data| super::gpu_device::timeline_of(&data.error_sink));
    let behind = is_drawing_buffer(&context, &texture).then(|| {
        let behind = crate::webgl::thread::behind_counter();
        context.presents_queued.queued(behind);
        behind
    });
    let present = move || {
        if let Some(behind) = behind {
            present_drawing_buffer(&context, &texture);
            context.presents_queued.presented(behind);
        } else {
            present_now(&context, &texture);
        }
    };
    match timeline {
        Some(timeline) => timeline.get().enqueue(Box::new(present)),
        None => present(),
    }
}

/// The drawing buffer as the frame's texture, when a surface is configured.
#[cfg(any(not(target_os = "linux"), target_env = "ohos"))]
fn drawing_current_texture(context: &CanvasGPUCanvasContext) -> Option<*const CanvasGPUTexture> {
    if context.surface.lock().is_none() {
        return None;
    }
    let (texture, data, error_sink) = {
        let data_guard = context.data.lock();
        let surface_data = data_guard.as_ref()?;
        let data = surface_data.texture_data;
        // Present copies it, or draws it when the swapchain differs.
        let usage = data.usage | wgt::TextureUsages::COPY_SRC | wgt::TextureUsages::TEXTURE_BINDING;
        let mut drawing = context.drawing.lock();
        let texture = match drawing.as_ref() {
            Some(drawing)
                if drawing.data.size == data.size
                    && drawing.data.format == data.format
                    && drawing.data.usage == usage =>
            {
                Arc::clone(&drawing.texture)
            }
            _ => {
                let desc = wgt::TextureDescriptor {
                    label: Some(Cow::Borrowed("CanvasDrawingBuffer")),
                    size: data.size,
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgt::TextureDimension::D2,
                    format: data.format,
                    usage,
                    view_formats: surface_data.view_formats.clone(),
                    texture_binding_view_dimension: None,
                };
                let texture = surface_data.device.device.create_texture(&desc);
                *drawing = Some(ReadBackTexture {
                    texture: Arc::clone(&texture),
                    data: TextureData { usage, ..data },
                });
                texture
            }
        };
        (texture, TextureData { usage, ..data }, surface_data.error_sink.clone())
    };

    // At most one frame ahead of the queue thread: wait for the older present
    // only, so this frame records while the queue thread presents the last one.
    context.presents_queued.wait_for_at_most(1);
    let timeline = super::gpu_device::timeline_of(&error_sink);
    // A new frame starts transparent black: after the last frame's work, in order.
    let discard = Arc::clone(&texture);
    timeline.get().record(Box::new(move || discard.discard_contents()));

    context
        .has_surface_presented
        .store(false, std::sync::atomic::Ordering::SeqCst);
    let texture = Arc::new(CanvasGPUTexture {
        label: None,
        instance: context.instance.clone(),
        texture,
        surface_id: None,
        owned: false,
        depth_or_array_layers: 1,
        dimension: super::enums::CanvasTextureDimension::D2,
        format: data.format.into(),
        mipLevelCount: 1,
        sampleCount: 1,
        width: data.size.width,
        height: data.size.height,
        usage: data.usage.bits(),
        error_sink,
        suboptimal: false,
        status: SurfaceGetCurrentTextureStatus::Success,
        has_surface_presented: context.has_surface_presented.clone(),
    });
    let ret = Arc::into_raw(Arc::clone(&texture));
    *context.current_texture.lock() = Some(texture);
    Some(ret)
}

fn is_drawing_buffer(context: &CanvasGPUCanvasContext, texture: &CanvasGPUTexture) -> bool {
    context
        .drawing
        .lock()
        .as_ref()
        .is_some_and(|drawing| Arc::ptr_eq(&drawing.texture, &texture.texture))
}

/// Queue thread: copies the drawing buffer into the next swapchain image and presents it.
fn present_drawing_buffer(context: &CanvasGPUCanvasContext, texture: &CanvasGPUTexture) {
    let Some(surface) = context.surface.lock().as_ref().map(Arc::clone) else {
        return;
    };
    if !apply_pending_configuration(context, &surface, "canvas_native_webgpu_context_present_surface") {
        return;
    }
    let output = match surface.get_current_texture() {
        Ok(output) => output,
        Err(cause) => {
            handle_error_fatal(cause, "canvas_native_webgpu_context_present_surface");
            return;
        }
    };
    let target = match (output.status, output.texture) {
        (SurfaceStatus::Good | SurfaceStatus::Suboptimal, Some(target)) => target,
        (status, target) => {
            if target.is_some() {
                let _ = surface.discard();
            }
            if matches!(status, SurfaceStatus::Lost | SurfaceStatus::Outdated) {
                #[cfg(target_env = "ohos")]
                context.starvation.lost();
                if let Some(data) = context.data.lock().as_mut() {
                    if data.pending_configuration.is_none() {
                        data.pending_configuration = Some(data.previous_configuration.clone());
                    }
                }
            }
            return;
        }
    };

    let Some((device, present_blit, target_size, force_opaque)) = ({
        let data_guard = context.data.lock();
        data_guard.as_ref().map(|data| {
            (
                Arc::clone(&data.device),
                Arc::clone(&data.present_blit),
                data.texture_data.size,
                data.force_opaque,
            )
        })
    }) else {
        let _ = surface.discard();
        return;
    };

    let copy = |texture| wgt::TexelCopyTextureInfo {
        texture,
        mip_level: 0,
        origin: wgt::Origin3d::ZERO,
        aspect: wgt::TextureAspect::All,
    };
    let size = wgt::Extent3d {
        width: texture.width.min(target_size.width),
        height: texture.height.min(target_size.height),
        depth_or_array_layers: 1,
    };
    let encoder = device.device.create_command_encoder(&wgt::CommandEncoderDescriptor {
        label: wgpu_core::Label::from(Cow::Borrowed("PresentDrawingBuffer")),
    });
    let source_format = texture.texture.descriptor().format;
    let target_format = target.descriptor().format;
    if super::present_blit::needs_blit(source_format, target_format, force_opaque) {
        let mut blit = present_blit.lock();
        super::present_blit::PresentBlit::for_device(&mut *blit, &device.device).record(
            &encoder,
            &texture.texture,
            &target,
            force_opaque,
        );
    } else {
        encoder.copy_texture_to_texture(
            &copy(Arc::clone(&texture.texture)),
            &copy(target),
            &size,
        );
    }
    let id = encoder.finish(&wgt::CommandBufferDescriptor { label: None });
    let index = device.queue.queue.id.submit(&[id]);
    if let Some(data) = context.data.lock().as_mut() {
        data.presented_submission = index;
    }

    if let Err(cause) = surface.present() {
        handle_error_fatal(cause, "canvas_native_webgpu_context_present_surface");
    }
    #[cfg(target_env = "ohos")]
    context.starvation.shown();
}

fn present_now(context: &CanvasGPUCanvasContext, texture: &CanvasGPUTexture) {
    let surface = context.surface.lock().as_ref().map(Arc::clone);

    let copy_info = {
        let mut lock = context.read_back_texture.lock();
        let surface_lock = context.data.lock();
        // Keeps a presented frame readable. Made on first use: contexts with a drawing
        // buffer read that instead and never come here.
        if let Some(data) = surface_lock.as_ref() {
            ensure_read_back(&mut lock, data);
        }
        match (lock.as_ref(), surface_lock.as_ref()) {
            (Some(dst_texture), Some(data)) => Some((
                Arc::clone(&data.device),
                Arc::clone(&dst_texture.texture),
                wgt::Extent3d {
                    width: dst_texture.data.size.width,
                    height: dst_texture.data.size.height,
                    depth_or_array_layers: 1,
                },
            )),
            _ => None,
        }
    };

    #[cfg_attr(not(target_os = "linux"), allow(unused_variables))]
    let submitted = copy_info.and_then(|(device, dst_texture, texture_extent)| {
        let copy = |texture| wgt::TexelCopyTextureInfo {
            texture,
            mip_level: 0,
            origin: wgt::Origin3d::ZERO,
            aspect: wgt::TextureAspect::All,
        };
        let encoder = device.device.create_command_encoder(&wgt::CommandEncoderDescriptor {
            label: wgpu_core::Label::from(Cow::Borrowed("PresentSurface:Encoder")),
        });
        encoder.copy_texture_to_texture(
            &copy(Arc::clone(&texture.texture)),
            &copy(dst_texture),
            &texture_extent,
        );
        let id = encoder.finish(&wgt::CommandBufferDescriptor { label: None });
        let index = device.queue.queue.id.submit(&[id]);
        if texture.surface_id.is_some() {
            if let Some(data) = context.data.lock().as_mut() {
                data.presented_submission = index;
            }
        }
        index
    });

    #[cfg(target_os = "linux")]
    if texture.surface_id.is_none() {
        let presenter = context.linux.lock().clone();
        if let (Some(presenter), Some(data)) = (presenter, context.data.lock().as_ref()) {
            presenter.present(data, &texture.texture, submitted);
        }
    }

    let presented = match (texture.surface_id.is_some(), surface.as_ref()) {
        (true, Some(surface)) => surface.present().map(|_| ()),
        _ => Ok(()),
    };

    if let Err(cause) = presented {
        match cause {
            SurfaceError::AlreadyAcquired => {
                log::warn!("present_surface: no acquired texture in wgpu (cache was stale), skipping");
            }
            _ => {
                handle_error_fatal(cause, "canvas_native_webgpu_context_present_surface");
            }
        }
    }
}

#[no_mangle]
pub extern "C" fn canvas_native_webgpu_context_get_capabilities(
    context: *const CanvasGPUCanvasContext,
    adapter: *const CanvasGPUAdapter,
) -> *mut CanvasSurfaceCapabilities {
    if context.is_null() || adapter.is_null() {
        return std::ptr::null_mut();
    }

    let adapter = unsafe { &*adapter };
    let adapter_id = Arc::clone(&adapter.adapter);
    let context = unsafe { &*context };

    let surface = context.surface.lock();

    match surface_capabilities(context, surface.as_ref(), &adapter_id) {
        Ok(capabilities) => {
            let cap: CanvasSurfaceCapabilities = capabilities.into();
            Box::into_raw(Box::new(cap))
        }
        Err(cause) => {
            handle_error_fatal(cause,
                "canvas_native_webgpu_context_get_capabilities",
            );
            std::ptr::null_mut()
        }
    }
}

pub fn canvas_native_webgpu_context_get_capabilities_rust(
    context: &Arc<CanvasGPUCanvasContext>,
    adapter: &Arc<CanvasGPUAdapter>,
) -> Option<SurfaceCapabilities> {
    let adapter_id = Arc::clone(&adapter.adapter);

    let surface = context.surface.lock();

    match surface_capabilities(context, surface.as_ref(), &adapter_id) {
        Ok(capabilities) => Some(capabilities),
        Err(cause) => {
            handle_error_fatal(cause,
                "canvas_native_webgpu_context_get_capabilities",
            );
            None
        }
    }
}

#[no_mangle]
pub unsafe extern "C" fn canvas_native_webgpu_context_reference(
    context: *const CanvasGPUCanvasContext,
) {
    if context.is_null() {
        return;
    }

    Arc::increment_strong_count(context);
}

#[no_mangle]
pub unsafe extern "C" fn canvas_native_webgpu_context_release(
    context: *const CanvasGPUCanvasContext,
) {
    if context.is_null() {
        return;
    }

    Arc::decrement_strong_count(context);
}
