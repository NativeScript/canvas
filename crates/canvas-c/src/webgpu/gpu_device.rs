use std::cmp::PartialEq;
use std::sync::Arc;
use std::{
    borrow::Cow,
    ffi::{CStr, CString},
    os::raw::{c_char, c_void},
};
use wgpu_core::binding_model::BufferBinding;
use wgpu_core::pipeline::RenderPipelineDescriptor;
use wgpu_core::resource::CreateBufferError;
use wgt::{Features, PrimitiveTopology};

use crate::buffers::StringBuffer;
use crate::webgpu::enums::{
    CanvasAddressMode, CanvasBindGroupEntry, CanvasBindGroupEntryResource,
    CanvasBindingArray, CanvasBindGroupLayoutEntry, CanvasBufferBinding,
    CanvasFilterMode, CanvasOptionalBool,
    CanvasOptionalCompareFunction, CanvasOptionalGPUTextureFormat, CanvasOptionalPrimitiveTopology,
    CanvasQueryType, SurfaceGetCurrentTextureStatus,
};
use crate::webgpu::error::{handle_error, CanvasGPUError, CanvasGPUErrorType};
use crate::webgpu::gpu_bind_group::CanvasGPUBindGroup;
use crate::webgpu::gpu_bind_group_layout::CanvasGPUBindGroupLayout;
use crate::webgpu::gpu_compute_pipeline::CanvasGPUComputePipeline;
use crate::webgpu::gpu_query_set::CanvasGPUQuerySet;
use crate::webgpu::gpu_render_bundle_encoder::CanvasGPURenderBundleEncoder;
use crate::webgpu::gpu_sampler::CanvasGPUSampler;

use super::{
    enums::{
        CanvasCullMode, CanvasFrontFace, CanvasGPUTextureFormat, CanvasOptionalIndexFormat,
        CanvasStencilFaceState, CanvasTextureDimension, CanvasVertexStepMode,
    },
    gpu::CanvasWebGPUInstance,
    gpu_buffer::CanvasGPUBuffer,
    gpu_command_encoder::CanvasGPUCommandEncoder,
    gpu_pipeline_layout::CanvasGPUPipelineLayout,
    gpu_queue::CanvasGPUQueue,
    gpu_render_pipeline::CanvasGPURenderPipeline,
    gpu_shader_module::CanvasGPUShaderModule,
    gpu_supported_limits::CanvasGPUSupportedLimits,
    gpu_texture::CanvasGPUTexture,
    prelude::*,
    structs::{CanvasColorTargetState, CanvasMultisampleState, CanvasVertexAttribute},
};

#[repr(C)]
#[derive(Clone, Copy, Debug, Eq, PartialEq, PartialOrd)]
pub enum CanvasGPUErrorFilter {
    /// Catch only out-of-memory errors.
    OutOfMemory,
    /// Catch only validation errors.
    Validation,
    /// Catch only internal errors.
    Internal,
}

impl From<CanvasGPUErrorFilter> for wgt::error::ErrorFilter {
    fn from(value: CanvasGPUErrorFilter) -> Self {
        match value {
            CanvasGPUErrorFilter::OutOfMemory => wgt::error::ErrorFilter::OutOfMemory,
            CanvasGPUErrorFilter::Validation => wgt::error::ErrorFilter::Validation,
            CanvasGPUErrorFilter::Internal => wgt::error::ErrorFilter::Internal,
        }
    }
}

pub(crate) type ErrorSink = Arc<parking_lot::Mutex<ErrorSinkRaw>>;

#[derive(Debug)]
struct ErrorScope {
    error: Option<CanvasGPUError>,
    filter: CanvasGPUErrorFilter,
}

#[derive(Debug)]
pub struct DeviceCallback<T> {
    callback: T,
    userdata: *mut c_void,
}
unsafe impl<T> Send for DeviceCallback<T> {}

pub type GPUErrorCallback =
    Option<unsafe extern "C" fn(CanvasGPUErrorType, *mut c_char, *mut c_void)>;
pub type GPUDeviceLostCallback = Option<unsafe extern "C" fn(i32, *mut c_char, *mut c_void)>;
pub type UncapturedErrorCallback = DeviceCallback<GPUErrorCallback>;
pub(crate) type DeviceLostCallback = DeviceCallback<GPUDeviceLostCallback>;

unsafe extern "C" fn default_uncaptured_error_handler(
    _typ: super::error::CanvasGPUErrorType,
    message: *mut ::std::os::raw::c_char,
    _userdata: *mut ::std::os::raw::c_void,
) {
    let message = if message.is_null() {
        "<null>"
    } else {
        unsafe { CStr::from_ptr(message) }
            .to_str()
            .unwrap_or("<invalid utf-8>")
    };

    #[cfg(target_os = "android")]
    log::warn!("Handling webgpu uncaptured errors as fatal by default");
    #[cfg(target_os = "android")]
    log::error!("webgpu uncaptured error:\n{message}\n");

    #[cfg(not(target_os = "android"))]
    println!("Handling webgpu uncaptured errors as fatal by default");
    #[cfg(not(target_os = "android"))]
    println!("webgpu uncaptured error:\n{message}\n");
}

const DEFAULT_UNCAPTURED_ERROR_HANDLER: UncapturedErrorCallback = UncapturedErrorCallback {
    callback: Some(default_uncaptured_error_handler),
    userdata: std::ptr::null_mut(),
};

pub(crate) unsafe extern "C" fn default_device_lost_handler(
    _reason: i32,
    message: *mut c_char,
    _userdata: *mut c_void,
) {
    let message = if message.is_null() {
        "<null>"
    } else {
        unsafe { CStr::from_ptr(message) }
            .to_str()
            .unwrap_or("<invalid utf-8>")
    };

    #[cfg(target_os = "android")]
    log::warn!("Handling webgpu device lost errors as fatal by default");
    #[cfg(target_os = "android")]
    log::error!("webgpu device lost error:\n{message}\n");

    #[cfg(not(target_os = "android"))]
    println!("Handling webgpu device lost errors as fatal by default");
    #[cfg(not(target_os = "android"))]
    println!("webgpu device lost error:\n{message}\n");
}
pub const DEFAULT_DEVICE_LOST_HANDLER: DeviceLostCallback = DeviceLostCallback {
    callback: Some(default_device_lost_handler),
    userdata: std::ptr::null_mut(),
};

#[derive(Debug)]
pub struct ErrorSinkRaw {
    view: Arc<DeviceView>,
    /// Every thread's view of the same device.
    views: DeviceViews,
    scopes: Vec<ErrorScope>,
    uncaptured_handler: UncapturedErrorCallback,
    device_lost_handler: DeviceLostCallback,
    pub(crate) timeline: Arc<super::queue_thread::Timeline>,
    /// Mirrors the JS thread's error scopes for work that runs on the queue thread.
    open_scopes: Vec<Arc<super::queue_thread::ScopeSlot>>,
}

/// How one JS thread sees a device: where its uncaptured errors go.
pub(crate) struct DeviceView {
    timeline: Arc<super::queue_thread::Timeline>,
    handler: parking_lot::Mutex<(GPUErrorCallback, usize)>,
    sink: std::sync::OnceLock<std::sync::Weak<parking_lot::Mutex<ErrorSinkRaw>>>,
}

impl std::fmt::Debug for DeviceView {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("DeviceView")
    }
}

type DeviceViews = Arc<parking_lot::Mutex<Vec<std::sync::Weak<DeviceView>>>>;

/// The device timeline every object of a device queues work on.
pub(crate) fn timeline_of(sink: &ErrorSink) -> Arc<super::queue_thread::Timeline> {
    Arc::clone(&sink.lock().timeline)
}

/// `timeline_of` and `scopes_of` under one lock, for per-call paths.
pub(crate) fn timeline_and_scopes_of(
    sink: &ErrorSink,
) -> (Arc<super::queue_thread::Timeline>, super::queue_thread::ScopeSnapshot) {
    let sink = sink.lock();
    (
        Arc::clone(&sink.timeline),
        super::queue_thread::ScopeSnapshot(sink.open_scopes.clone()),
    )
}

/// The error scopes open now, for work queued now.
pub(crate) fn scopes_of(sink: &ErrorSink) -> super::queue_thread::ScopeSnapshot {
    super::queue_thread::ScopeSnapshot(sink.lock().open_scopes.clone())
}

/// Routes wgpu errors raised on a queue thread to the scope that was open when the work was
/// queued, and uncaptured ones to the handler of the JS thread the work came from. Called once
/// per wgpu device, which has a single handler for all threads.
pub(crate) fn install_uncaptured_router(
    device: &Arc<wgpu_core::device::Device>,
    sink: &ErrorSink,
) {
    let views = Arc::clone(&sink.lock().views);
    device.on_uncaptured_error(Arc::new(move |error: wgt::error::Error| {
        let Err(error) = super::queue_thread::capture(error) else {
            return;
        };
        let typ = match error {
            wgt::error::Error::OutOfMemory { .. } => CanvasGPUErrorType::OutOfMemory,
            wgt::error::Error::Validation { .. } => CanvasGPUErrorType::Validation,
            _ => CanvasGPUErrorType::Internal,
        };
        let msg = error.to_string().replace('\0', "<NUL>");
        let view = {
            let views = views.lock();
            let mut live = views.iter().filter_map(std::sync::Weak::upgrade);
            let first = live.next();
            match first {
                Some(view) if view.timeline.serves_current_thread() => Some(view),
                _ => live
                    .find(|view| view.timeline.serves_current_thread())
                    .or(first),
            }
        };
        let Some(view) = view else {
            return;
        };
        let (handler, userdata) = *view.handler.lock();
        view.timeline.get().post_to_js(Box::new(move || {
            let msg = CString::new(msg).unwrap_or_else(|_| CString::new("webgpu error").unwrap());
            match handler {
                Some(callback) => unsafe { callback(typ, msg.into_raw(), userdata as *mut c_void) },
                None => unsafe {
                    default_uncaptured_error_handler(typ, msg.into_raw(), std::ptr::null_mut())
                },
            }
        }));
    }));
}

impl PartialEq for CanvasGPUError {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (CanvasGPUError::Internal, CanvasGPUError::Internal) => true,
            (CanvasGPUError::OutOfMemory, CanvasGPUError::OutOfMemory) => true,
            (CanvasGPUError::Lost, CanvasGPUError::Lost) => true,
            (CanvasGPUError::Validation(_), CanvasGPUError::Validation(_)) => true,
            _ => false,
        }
    }
}

impl ErrorSinkRaw {
    pub(crate) fn new(device_lost_handler: DeviceLostCallback) -> ErrorSinkRaw {
        Self::with_views(device_lost_handler, DeviceViews::default())
    }

    fn with_views(device_lost_handler: DeviceLostCallback, views: DeviceViews) -> ErrorSinkRaw {
        let timeline = Arc::<super::queue_thread::Timeline>::default();
        let view = Arc::new(DeviceView {
            timeline: Arc::clone(&timeline),
            handler: parking_lot::Mutex::new((None, 0)),
            sink: std::sync::OnceLock::new(),
        });
        {
            let mut views = views.lock();
            views.retain(|view| view.strong_count() > 0);
            views.push(Arc::downgrade(&view));
        }
        ErrorSinkRaw {
            view,
            views,
            scopes: Vec::new(),
            uncaptured_handler: DEFAULT_UNCAPTURED_ERROR_HANDLER,
            device_lost_handler,
            timeline,
            open_scopes: Vec::new(),
        }
    }

    pub(crate) fn into_sink(self) -> ErrorSink {
        let sink = Arc::new(parking_lot::Mutex::new(self));
        let _ = sink.lock().view.sink.set(Arc::downgrade(&sink));
        sink
    }

    /// Another thread's sink for the same device.
    pub(crate) fn view_of(sink: &ErrorSink) -> ErrorSink {
        let views = Arc::clone(&sink.lock().views);
        Self::with_views(DEFAULT_DEVICE_LOST_HANDLER, views).into_sink()
    }

    /// Only the first report counts: every later call on the device fails as lost too, and the
    /// handler frees `userdata`.
    fn report_lost(&mut self, reason: wgt::DeviceLostReason, message: &str) {
        let handler = std::mem::replace(
            &mut self.device_lost_handler,
            DeviceLostCallback {
                callback: None,
                userdata: std::ptr::null_mut(),
            },
        );
        if let Some(callback) = handler.callback {
            let message = CString::new(message.replace('\0', "<NUL>")).unwrap_or_default();
            unsafe { callback(reason as i32, message.into_raw(), handler.userdata) };
        }
    }

    /// The default handler only logs, and a deliberate destroy is no error.
    fn report_destroyed(&mut self) {
        if !self.device_lost_handler.userdata.is_null() {
            self.report_lost(wgt::DeviceLostReason::Destroyed, "Device was destroyed.");
        }
    }

    pub(crate) fn handle_error(&mut self, err: CanvasGPUError) {
        let (typ, filter) = match err {
            super::error::CanvasGPUError::Lost { .. } => {
                self.report_lost(wgt::DeviceLostReason::Unknown, &err.to_string());
                return;
            }
            CanvasGPUError::OutOfMemory { .. } => (
                super::error::CanvasGPUErrorType::OutOfMemory,
                CanvasGPUErrorFilter::OutOfMemory,
            ),
            super::error::CanvasGPUError::Validation { .. } => (
                super::error::CanvasGPUErrorType::Validation,
                CanvasGPUErrorFilter::Validation,
            ),
            super::error::CanvasGPUError::Internal { .. } => (
                super::error::CanvasGPUErrorType::Internal,
                CanvasGPUErrorFilter::Internal,
            ),
            super::error::CanvasGPUError::None { .. } => (
                super::error::CanvasGPUErrorType::None,
                CanvasGPUErrorFilter::Internal,
            ),
        };

        if typ == CanvasGPUErrorType::None {
            return;
        }

        match self
            .scopes
            .iter_mut()
            .rev()
            .find(|scope| scope.filter == filter)
        {
            Some(scope) => {
                if scope.error.is_none() {
                    scope.error = Some(err);
                }
            }
            None => {
                if let Some(callback) = self.uncaptured_handler.callback {
                    let userdata = self.uncaptured_handler.userdata as usize;
                    let err_str = err.to_string().replace('\0', "<NUL>");
                    self.timeline.get().post_to_js(Box::new(move || {
                        let msg = CString::new(err_str)
                            .unwrap_or_else(|_| CString::new("uncaptured error").unwrap());
                        unsafe { callback(typ, msg.into_raw(), userdata as *mut c_void) };
                    }));
                }
            }
        }
    }
}

pub const BUFFER_USAGE_BLAS_INPUT: u32 = 1 << 28;

pub struct CanvasGPUDevice {
    pub(crate) label: Option<Cow<'static, str>>,
    pub(crate) instance: Arc<CanvasWebGPUInstance>,
    pub(crate) device: Arc<wgpu_core::device::Device>,
    /// Kept so the surface can be negotiated against real capabilities at
    /// configure time. wgpu-core's Device::adapter is pub(crate), so this is
    /// the only way back to the adapter from a device we already own.
    pub(crate) adapter: Arc<wgpu_core::instance::Adapter>,
    pub(crate) queue: Arc<CanvasGPUQueue>,
    #[allow(dead_code)]
    pub(crate) user_data: *mut c_void,
    pub(crate) error_sink: ErrorSink,
    pub(crate) feature_level: wgt::FeatureLevel,
    pub(crate) pipeline_cache: Option<super::pipeline_cache::PipelineCache>,
}

unsafe impl Sync for CanvasGPUDevice {}
unsafe impl Send for CanvasGPUDevice {}

impl Drop for CanvasGPUDevice {
    fn drop(&mut self) {
        if !std::thread::panicking() {
            timeline_of(&self.error_sink).drain();
            // Still drain the device before releasing it; the release itself is
            // now the Arc going out of scope with this struct.
            if let Err(err) = self.device.poll(wgt::PollType::wait_indefinitely()) {
                log::error!("CanvasGPUDevice::drop: {err:?}");
            }
        }
    }
}

fn buffer_binding(buffer: &CanvasBufferBinding) -> BufferBinding {
    BufferBinding {
        buffer: Arc::clone(&unsafe { &*buffer.buffer }.buffer),
        offset: buffer.offset.try_into().unwrap_or_default(),
        // None is the rest of the buffer; wgpu rejects Some(0).
        size: (buffer.size > 0).then_some(buffer.size as u64),
    }
}

#[derive(Debug)]
struct MixedBindingArrayError(u32);

impl std::fmt::Display for MixedBindingArrayError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "The array at binding {} mixes kinds of resources, or has one that can't be in an array",
            self.0
        )
    }
}

impl std::error::Error for MixedBindingArrayError {}

impl wgt::error::WebGpuError for MixedBindingArrayError {
    fn webgpu_error_type(&self) -> wgt::error::ErrorType {
        wgt::error::ErrorType::Validation
    }
}

/// An array binding of the first element's kind, and whether elements of another were left out.
fn binding_array(
    array: &CanvasBindingArray,
) -> (wgpu_core::binding_model::BindingResource<'static>, bool) {
    use wgpu_core::binding_model::BindingResource;
    let elements: &[CanvasBindGroupEntryResource] = if array.size == 0 {
        &[]
    } else {
        ptr_into_slice(array.resources, array.size)
    };
    let (resource, len) = match elements.first() {
        Some(CanvasBindGroupEntryResource::Buffer(_)) => {
            let buffers: Vec<_> = elements
                .iter()
                .filter_map(|element| match element {
                    CanvasBindGroupEntryResource::Buffer(buffer) => Some(buffer_binding(buffer)),
                    _ => None,
                })
                .collect();
            let len = buffers.len();
            (BindingResource::BufferArray(Cow::Owned(buffers)), len)
        }
        Some(CanvasBindGroupEntryResource::Sampler(_)) => {
            let samplers: Vec<_> = elements
                .iter()
                .filter_map(|element| match element {
                    CanvasBindGroupEntryResource::Sampler(sampler) => {
                        Some(Arc::clone(&unsafe { &**sampler }.sampler))
                    }
                    _ => None,
                })
                .collect();
            let len = samplers.len();
            (BindingResource::SamplerArray(Cow::Owned(samplers)), len)
        }
        _ => {
            let views: Vec<_> = elements
                .iter()
                .filter_map(|element| match element {
                    CanvasBindGroupEntryResource::TextureView(view) => {
                        Some(Arc::clone(&unsafe { &**view }.texture_view))
                    }
                    _ => None,
                })
                .collect();
            let len = views.len();
            (BindingResource::TextureViewArray(Cow::Owned(views)), len)
        }
    };
    (resource, len != elements.len())
}

impl CanvasGPUDevice {
    pub fn label(&self) -> Option<Cow<'static, str>> {
        self.label.clone()
    }
    pub fn features(&self) -> Features {
        *self.device.features()
    }

    pub fn destroy(&self) {
        timeline_of(&self.error_sink).drain();
        self.device.destroy();
        let others: Vec<_> = {
            let mut sink = self.error_sink.lock();
            sink.report_destroyed();
            let views = sink.views.lock();
            let own = Arc::as_ptr(&sink.view);
            views
                .iter()
                .filter_map(std::sync::Weak::upgrade)
                .filter(|view| Arc::as_ptr(view) != own)
                .collect()
        };
        // Destroyed for every thread that shares it, each told on its own loop.
        for view in others {
            let Some(sink) = view.sink.get().and_then(std::sync::Weak::upgrade) else {
                continue;
            };
            let timeline = view.timeline.get();
            if timeline.has_js_loop() {
                timeline.post_to_js(Box::new(move || sink.lock().report_destroyed()));
            } else {
                // Its callbacks can be called from any thread there, and an idle one never
                // comes back for what was posted.
                sink.lock().report_destroyed();
            }
        }
    }

    pub fn create_bind_group(
        &self,
        label: Option<Cow<'static, str>>,
        layout: &CanvasGPUBindGroupLayout,
        entries: &[CanvasBindGroupEntry],
    ) -> *const CanvasGPUBindGroup {
        let layout_id = Arc::clone(&layout.group_layout);
        let entries = entries
            .iter()
            .map(|entry| wgpu_core::binding_model::BindGroupEntry {
                binding: entry.binding,
                resource: match &entry.resource {
                    CanvasBindGroupEntryResource::Buffer(buffer) => {
                        wgpu_core::binding_model::BindingResource::Buffer(buffer_binding(buffer))
                    }
                    CanvasBindGroupEntryResource::Sampler(sampler) => {
                        let sampler = unsafe { &**sampler };
                        wgpu_core::binding_model::BindingResource::Sampler(Arc::clone(&sampler.sampler))
                    }
                    CanvasBindGroupEntryResource::TextureView(view) => {
                        let view = unsafe { &**view };
                        wgpu_core::binding_model::BindingResource::TextureView(Arc::clone(&view.texture_view))
                    }
                    CanvasBindGroupEntryResource::ExternalTexture(texture) => {
                        unsafe { &**texture }.binding_resource()
                    }
                    CanvasBindGroupEntryResource::AccelerationStructure(tlas) => {
                        let tlas = unsafe { &**tlas };
                        if tlas.get().is_none() {
                            self.device.handle_error(
                                super::gpu_acceleration_structure::DestroyedTlasError(
                                    entry.binding,
                                ),
                                label.as_deref(),
                                "GPUDevice.createBindGroup",
                            );
                        }
                        wgpu_core::binding_model::BindingResource::AccelerationStructure(tlas.raw())
                    }
                    CanvasBindGroupEntryResource::Array(array) => {
                        let (resource, mixed) = binding_array(array);
                        if mixed {
                            self.device.handle_error(
                                MixedBindingArrayError(entry.binding),
                                label.as_deref(),
                                "GPUDevice.createBindGroup",
                            );
                        }
                        resource
                    }
                },
            })
            .collect::<Vec<_>>();
        let desc = wgpu_core::binding_model::BindGroupDescriptor {
            label: label.clone(),
            layout: layout_id,
            entries: Cow::from(entries),
        };
        let group = self.device.create_bind_group(&desc);


        Arc::into_raw(Arc::new(CanvasGPUBindGroup {
            label,
            instance: self.instance.clone(),
            group,
        }))
    }

    pub fn create_bind_group_layout(
        &self,
        label: Option<Cow<'static, str>>,
        entries: &[CanvasBindGroupLayoutEntry],
    ) -> *const CanvasGPUBindGroupLayout {
        let emulated = !self.device.features().contains(wgt::Features::EXTERNAL_TEXTURE);
        let wgpu_entries = entries
            .iter()
            .map(|entry| {
                let mut entry: wgt::BindGroupLayoutEntry = (*entry).into();
                if emulated && entry.ty == wgt::BindingType::ExternalTexture {
                    // As `lower_external_textures` declares it.
                    entry.ty = wgt::BindingType::Texture {
                        sample_type: wgt::TextureSampleType::Float { filterable: true },
                        view_dimension: wgt::TextureViewDimension::D2,
                        multisampled: false,
                    };
                }
                entry
            })
            .collect::<Vec<_>>();

        let desc = wgpu_core::binding_model::BindGroupLayoutDescriptor {
            label: label.clone(),
            entries: Cow::from(wgpu_entries),
        };
        let group_layout_id = self.device.create_bind_group_layout(&desc);
Arc::into_raw(Arc::new(CanvasGPUBindGroupLayout {
            label,
            instance: self.instance.clone(),
            group_layout: group_layout_id,
        }))
    }

    pub fn create_buffer(
        &self,
        label: *const c_char,
        size: u64,
        usage: u32,
        mapped_at_creation: bool,
    ) -> *const CanvasGPUBuffer {
        let label = ptr_into_label(label);

        // wgpu keeps BLAS_INPUT outside the WebGPU bits; JS passes it as bit 28.
        let blas_input = usage & BUFFER_USAGE_BLAS_INPUT != 0;
        match wgt::BufferUsagesWebGPU::from_bits(usage & !BUFFER_USAGE_BLAS_INPUT)
            .map(wgt::BufferUsages::from)
        {
            Some(mut flags) => {
                if blas_input {
                    flags |= wgt::BufferUsages::BLAS_INPUT;
                }
                let desc = wgt::BufferDescriptor {
                    label: label.clone(),
                    size,
                    usage: flags,
                    mapped_at_creation,
                };

                let buffer = self.device.create_buffer(&desc);
Arc::into_raw(Arc::new(CanvasGPUBuffer {
                    instance: self.instance.clone(),
                    label,
                    buffer,
                    usage,
                    size,
                    error_sink: self.error_sink.clone(),
                }))
            }
            None => {
                let err =
                    CreateBufferError::InvalidUsage(wgt::BufferUsages::from(
                        wgt::BufferUsagesWebGPU::from_bits_truncate(usage),
                    ));

                handle_error(
self.error_sink.as_ref(),
                    err,
                    "label",
                    label,
                    "canvas_native_webgpu_device_create_buffer",
                );

                std::ptr::null_mut()
            }
        }
    }
}

#[no_mangle]
pub unsafe extern "C" fn canvas_native_webgpu_device_get_label(
    device: *const CanvasGPUDevice,
) -> *mut c_char {
    if device.is_null() {
        return std::ptr::null_mut();
    }

    let device = &*device;
    label_to_ptr(device.label.clone())
}

#[no_mangle]
pub extern "C" fn canvas_native_webgpu_device_get_features(
    device: *const CanvasGPUDevice,
) -> *mut StringBuffer {
    if device.is_null() {
        return std::ptr::null_mut();
    }
    let device = unsafe { &*device };
    let mut features = build_features(device.features(), &device.adapter);
    if device.feature_level != wgt::FeatureLevel::Compatibility {
        features.push("core-features-and-limits");
    }
    let buffer = StringBuffer::from(features);
    Box::into_raw(Box::new(buffer))
}

#[no_mangle]
pub extern "C" fn canvas_native_webgpu_device_get_limits(
    device: *const CanvasGPUDevice,
) -> *mut CanvasGPUSupportedLimits {
    if device.is_null() {
        return Box::into_raw(Box::new(wgt::Limits::default().into()));
    }
    let device = unsafe { &*device };
    let limits = device.device.limits();

    let limits: CanvasGPUSupportedLimits = limits.clone().into();
    Box::into_raw(Box::new(limits))
}

#[no_mangle]
pub extern "C" fn canvas_native_webgpu_device_get_queue(
    device: *const CanvasGPUDevice,
) -> *const CanvasGPUQueue {
    if device.is_null() {
        return std::ptr::null();
    }
    let device = unsafe { &*device };
    Arc::into_raw(Arc::clone(&device.queue))
}

#[no_mangle]
pub unsafe extern "C" fn canvas_native_webgpu_device_set_lost_callback(
    device: *const CanvasGPUDevice,
    callback: Option<unsafe extern "C" fn(i32, *mut c_char, *mut c_void)>,
    userdata: *mut c_void,
) {
    if device.is_null() {
        return;
    }

    let device = &*device;

    let mut error_sink = device.error_sink.lock();
    error_sink.device_lost_handler = DeviceLostCallback { callback, userdata };
    // let callback = callback as i64;
    // let callback_data = callback_data as i64;
    // let callback = Box::new(move |reason, message| {
    //     let callback = unsafe {
    //         std::mem::transmute::<*const i64, extern "C" fn(i32, *mut c_char, *mut c_void)>(
    //             callback as _,
    //         )
    //     };
    //     let callback_data = callback_data as *mut c_void;
    //     callback(
    //         reason as i32,
    //         CString::new(message).unwrap().into_raw(),
    //         callback_data,
    //     );
    // });
    //
    // let device_id = device.device;
    // let global = device.instance.global();
    //
    // gfx_select!(device_id => global.device_set_device_lost_closure(
    //     device_id,
    //     wgpu_core::device::DeviceLostClosure::from_rust(callback),
    // ));
}

/// The format a texture is stored in. wgpu's GL backend uploads BGRA through an
/// extension many GLES drivers lack, so BGRA is kept as RGBA there.
pub(crate) fn storage_format(
    device: &wgpu_core::device::Device,
    format: wgt::TextureFormat,
) -> wgt::TextureFormat {
    if device.backend() != wgt::Backend::Gl {
        return format;
    }
    match format {
        wgt::TextureFormat::Bgra8Unorm => wgt::TextureFormat::Rgba8Unorm,
        wgt::TextureFormat::Bgra8UnormSrgb => wgt::TextureFormat::Rgba8UnormSrgb,
        format => format,
    }
}

type PopErrorScopeCallback = unsafe extern "C" fn(CanvasGPUErrorType, *mut c_char, *mut c_void);

unsafe fn report_popped(
    callback: Option<PopErrorScopeCallback>,
    userdata: *mut c_void,
    popped: Option<wgt::error::Error>,
) {
    let Some(callback) = callback else {
        return;
    };
    match popped {
        Some(error) => {
            let typ = match error {
                wgt::error::Error::OutOfMemory { .. } => CanvasGPUErrorType::OutOfMemory,
                wgt::error::Error::Validation { .. } => CanvasGPUErrorType::Validation,
                _ => CanvasGPUErrorType::Internal,
            };
            let msg = error.to_string().replace('\0', "<NUL>");
            let msg = CString::new(msg).unwrap_or_else(|_| CString::new("webgpu error").unwrap());
            callback(typ, msg.into_raw(), userdata);
        }
        None => callback(CanvasGPUErrorType::None, std::ptr::null_mut(), userdata),
    }
}

/// Calls `callback` with the scope's error: at once on hosts without a JS loop,
/// else from the JS loop once the work queued inside the scope has run.
#[no_mangle]
pub unsafe extern "C" fn canvas_native_webgpu_device_pop_error_scope(
    device: *const CanvasGPUDevice,
    callback: Option<unsafe extern "C" fn(CanvasGPUErrorType, *mut c_char, *mut c_void)>,
    userdata: *mut ::std::os::raw::c_void,
) {
    let device = &*device;

    let slot = device.error_sink.lock().open_scopes.pop();

    // An empty stack is a JS-visible OperationError; wgpu signals it as Err.
    // An error raised on the JS thread itself comes first.
    let (now, slot) = match device.device.pop_error_scope() {
        Ok(Some(error)) => (Some(error), None),
        Ok(None) => (None, slot),
        Err(_) => (None, None),
    };

    let timeline = timeline_of(&device.error_sink);
    let thread = timeline.get();
    if !thread.has_js_loop() {
        if slot.is_some() {
            timeline.drain();
        }
        return report_popped(callback, userdata, now.or_else(|| slot.and_then(|slot| slot.take())));
    }

    // Every answer goes through the queue so pops resolve in call order.
    let userdata = userdata as usize;
    let reply = Arc::clone(&timeline);
    thread.enqueue(Box::new(move || {
        let error = now.or_else(|| slot.and_then(|slot| slot.take()));
        reply.get().post_to_js(Box::new(move || unsafe {
            report_popped(callback, userdata as *mut c_void, error)
        }));
    }));
}

#[no_mangle]
pub unsafe extern "C" fn canvas_native_webgpu_device_push_error_scope(
    device: *const CanvasGPUDevice,
    filter: CanvasGPUErrorFilter,
) {
    let device = &*device;
    // wgpu-core keeps a stack per thread: this one catches calls made on the JS
    // thread, the mirror catches work run on the queue thread.
    device.device.push_error_scope(filter.into());
    device
        .error_sink
        .lock()
        .open_scopes
        .push(super::queue_thread::ScopeSlot::new(filter.into()));
}

#[no_mangle]
pub unsafe extern "C" fn canvas_native_webgpu_device_set_uncaptured_error_callback(
    device: *const CanvasGPUDevice,
    callback: Option<unsafe extern "C" fn(CanvasGPUErrorType, *mut c_char, *mut c_void)>,
    userdata: *mut std::os::raw::c_void,
) {
    let device = &*device;

    // Keep our copy so the C API still reports what is registered, but the
    // handler wgpu actually calls is the one installed below.
    {
        let mut error_sink = device.error_sink.lock();
        error_sink.uncaptured_handler = UncapturedErrorCallback { callback, userdata };
    }

    let view = Arc::clone(&device.error_sink.lock().view);
    *view.handler.lock() = (callback, userdata as usize);
}

#[no_mangle]
pub extern "C" fn canvas_native_webgpu_device_destroy(device: *const CanvasGPUDevice) {
    if device.is_null() {
        return;
    }

    let device = unsafe { &*device };
    device.destroy();
}

#[no_mangle]
pub unsafe extern "C" fn canvas_native_webgpu_device_reference(device: *const CanvasGPUDevice) {
    if device.is_null() {
        return;
    }
    Arc::increment_strong_count(device);
}

#[no_mangle]
pub unsafe extern "C" fn canvas_native_webgpu_device_release(device: *const CanvasGPUDevice) {
    if device.is_null() {
        return;
    }

    Arc::decrement_strong_count(device);
}

#[no_mangle]
pub unsafe extern "C" fn canvas_native_webgpu_device_create_bind_group_layout(
    device: *const CanvasGPUDevice,
    label: *const c_char,
    entries: *const CanvasBindGroupLayoutEntry,
    size: usize,
) -> *const CanvasGPUBindGroupLayout {
    if device.is_null() {
        return std::ptr::null();
    }

    let device = unsafe { &*device };

    let entries = ptr_into_slice(entries, size);

    let label = ptr_into_label(label);

    device.create_bind_group_layout(label, entries)
}

#[no_mangle]
pub unsafe extern "C" fn canvas_native_webgpu_device_create_bind_group(
    device: *const CanvasGPUDevice,
    label: *const c_char,
    layout: *const CanvasGPUBindGroupLayout,
    entries: *const CanvasBindGroupEntry,
    size: usize,
) -> *const CanvasGPUBindGroup {
    if device.is_null() || layout.is_null() || entries.is_null() || size == 0 {
        return std::ptr::null();
    }

    let device = unsafe { &*device };

    let entries = ptr_into_slice(entries, size);

    let label = ptr_into_label(label);

    let layout = &*layout;

    device.create_bind_group(label, layout, entries)
}

#[no_mangle]
pub extern "C" fn canvas_native_webgpu_device_create_command_encoder(
    device: *const CanvasGPUDevice,
    label: *const c_char,
) -> *const CanvasGPUCommandEncoder {
    if device.is_null() {
        return std::ptr::null_mut();
    }
    let label = ptr_into_label(label);

    let device = unsafe { &*device };
    let desc = wgt::CommandEncoderDescriptor {
        label: label.clone(),
    };
    let encoder = device.device.create_command_encoder(&desc);

    let encoder = CanvasGPUCommandEncoder {
        label,
        instance: device.instance.clone(),
        encoder,
        error_sink: device.error_sink.clone(),
        open: std::sync::atomic::AtomicBool::new(true),
    };

    Arc::into_raw(Arc::new(encoder))
}

#[repr(C)]
pub struct CanvasProgrammableStage {
    pub module: *const CanvasGPUShaderModule,
    pub entry_point: *const c_char,
    pub constants: *const CanvasConstants,
}

struct ProgrammableStage {
    pub module: CanvasGPUShaderModule,
    pub entry_point: Option<Cow<'static, str>>,
    pub constants: CanvasConstants,
}

unsafe fn parse_compute_pipeline_descriptor(
    label: *const c_char,
    layout: CanvasGPUPipelineLayoutOrGPUAutoLayoutMode,
    compute: *const CanvasProgrammableStage,
) -> (
    Option<Cow<'static, str>>,
    Option<Arc<wgpu_core::binding_model::PipelineLayout>>,
    ProgrammableStage,
) {
    let label = ptr_into_string(label);

    let pipeline_layout = match layout {
        CanvasGPUPipelineLayoutOrGPUAutoLayoutMode::Layout(layout) => {
            let layout = &*layout;
            Some(Arc::clone(&layout.layout))
        }
        CanvasGPUPipelineLayoutOrGPUAutoLayoutMode::Auto(CanvasGPUAutoLayoutMode::Auto) => None,
    };

    let compute = &*compute;
    let module = &*compute.module;

    let stage = ProgrammableStage {
        module: CanvasGPUShaderModule {
            label: label.clone(),
            instance: Arc::clone(&module.instance),
            module: Arc::clone(&module.module),
            compilation_info: module.compilation_info.clone(),
        },
        entry_point: ptr_into_string(compute.entry_point),
        constants: if !compute.constants.is_null() {
            let constants = &*compute.constants;
            constants.clone()
        } else {
            CanvasConstants::default()
        },
    };

    (label, pipeline_layout, stage)
}

unsafe fn create_compute_pipeline(
    device: *const CanvasGPUDevice,
    mut descriptor: wgpu_core::pipeline::ComputePipelineDescriptor,
) -> CanvasGPUComputePipeline {
    assert!(!device.is_null());

    let device = &*device;

    let label = descriptor
        .label
        .as_ref()
        .map(|label| Cow::Owned(label.to_string()));

    descriptor.cache = device.pipeline_cache.as_ref().map(|cache| cache.get());
    let pipeline = device.device.create_compute_pipeline(descriptor);
    if let Some(cache) = device.pipeline_cache.as_ref() {
        cache.pipeline_created();
    }

    let pipeline = CanvasGPUComputePipeline {
        label,
        instance: device.instance.clone(),
        pipeline,
        error_sink: device.error_sink.clone(),
    };

    pipeline
}

#[no_mangle]
pub unsafe extern "C" fn canvas_native_webgpu_device_create_compute_pipeline(
    device: *const CanvasGPUDevice,
    label: *const c_char,
    layout: CanvasGPUPipelineLayoutOrGPUAutoLayoutMode,
    compute: *const CanvasProgrammableStage,
) -> *const CanvasGPUComputePipeline {
    assert!(!compute.is_null());
    let (label, layout, stage) = parse_compute_pipeline_descriptor(label, layout, compute);

    let descriptor = wgpu_core::pipeline::ComputePipelineDescriptor {
        label: label.clone(),
        layout,
        stage: wgpu_core::pipeline::ProgrammableStageDescriptor {
            module: stage.module.module,
            entry_point: stage.entry_point,
            constants: wgpu_core::naga::back::PipelineConstants::from(stage.constants.0),
            zero_initialize_workgroup_memory: true,
        },
        cache: None,
    };

    let pipeline = create_compute_pipeline(device, descriptor);

    Arc::into_raw(Arc::new(pipeline))
}

// todo replace with create_compute_pipeline_async once implemented in wgpu-core
#[no_mangle]
pub unsafe extern "C" fn canvas_native_webgpu_device_create_compute_pipeline_async(
    device: *const CanvasGPUDevice,
    label: *const c_char,
    layout: CanvasGPUPipelineLayoutOrGPUAutoLayoutMode,
    compute: *const CanvasProgrammableStage,
    callback: unsafe extern "C" fn(
        *const CanvasGPUComputePipeline,
        CanvasGPUErrorType,
        *mut c_char,
        *mut c_void,
    ),
    callback_data: *mut c_void,
) {
    if device.is_null() || compute.is_null() {
        let error = CString::new("invalid device").unwrap();
        callback(
            std::ptr::null(),
            CanvasGPUErrorType::Internal,
            error.into_raw(),
            callback_data,
        );
        return;
    }

    let callback_data = callback_data as i64;
    let device = device as i64;
    let (label, layout, stage) = parse_compute_pipeline_descriptor(label, layout, compute);

    std::thread::scope(|s| {
        s.spawn(move || {
            let device = device as *const CanvasGPUDevice;

            let descriptor = wgpu_core::pipeline::ComputePipelineDescriptor {
                label: label.clone(),
                layout,
                stage: wgpu_core::pipeline::ProgrammableStageDescriptor {
                    module: stage.module.module,
                    entry_point: stage.entry_point,
                    constants: stage.constants.0,
                    zero_initialize_workgroup_memory: true,
                },
                cache: None,
            };

            let pipeline = create_compute_pipeline(device, descriptor);

            let callback = unsafe {
                std::mem::transmute::<
                    *const i64,
                    extern "C" fn(
                        *const CanvasGPUComputePipeline,
                        CanvasGPUErrorType,
                        *mut c_char,
                        *mut c_void,
                    ),
                >(callback as _)
            };

            let callback_data = callback_data as *mut c_void;

            let ret = Arc::into_raw(Arc::new(pipeline));


            callback(

            ret,

            CanvasGPUErrorType::None,

            std::ptr::null_mut(),

            callback_data,

            );
        });
    });
}

#[no_mangle]
pub unsafe extern "C" fn canvas_native_webgpu_device_create_pipeline_layout(
    device: *const CanvasGPUDevice,
    label: *const c_char,
    group_layouts: *const *const CanvasGPUBindGroupLayout,
    size: usize,
    immediate_size: u32,
) -> *const CanvasGPUPipelineLayout {
    if device.is_null() || (group_layouts.is_null() && size != 0) {
        return std::ptr::null_mut();
    }
    let label = ptr_into_label(label);

    let device = &*device;

    // A shader with no bindings has no group layouts.
    let group_layouts = if size == 0 {
        &[]
    } else {
        ptr_into_slice(group_layouts, size)
    };

    let group_layouts = group_layouts
        .iter()
        .map(|group| {
            if group.is_null() {
                None
            } else {
                let group = &**group;
                Some(Arc::clone(&group.group_layout))
            }
        })
        .collect::<Vec<_>>();

    let desc = wgpu_core::binding_model::PipelineLayoutDescriptor {
        label,
        bind_group_layouts: Cow::Owned(group_layouts),
        immediate_size,
    };

    let pipeline_layout = device.device.create_pipeline_layout(&desc);
Arc::into_raw(Arc::new(CanvasGPUPipelineLayout {
        label: desc.label,
        instance: device.instance.clone(),
        layout: pipeline_layout,
    }))
}

#[no_mangle]
pub unsafe extern "C" fn canvas_native_webgpu_device_create_query_set(
    device: *const CanvasGPUDevice,
    label: *const c_char,
    type_: CanvasQueryType,
    count: u32,
) -> *const CanvasGPUQuerySet {
    if device.is_null() {
        return std::ptr::null_mut();
    }
    let label = ptr_into_label(label);

    let device = &*device;

    let desc = wgt::QuerySetDescriptor {
        label: label.clone(),
        ty: type_.into(),
        count,
    };

    let query = device.device.create_query_set(&desc);
Arc::into_raw(Arc::new(CanvasGPUQuerySet {
        instance: device.instance.clone(),
        query,
        count,
        type_,
        label,
    }))
}

#[repr(C)]
pub struct CanvasCreateRenderBundleEncoderDescriptor {
    pub label: *const c_char,
    pub color_formats: *const CanvasGPUTextureFormat,
    pub color_formats_size: usize,
    pub depth_stencil_format: CanvasOptionalGPUTextureFormat,
    pub sample_count: u32,
    pub depth_read_only: bool,
    pub stencil_read_only: bool,
}

#[no_mangle]
pub unsafe extern "C" fn canvas_native_webgpu_device_create_render_bundle_encoder(
    device: *const CanvasGPUDevice,
    descriptor: *const CanvasCreateRenderBundleEncoderDescriptor,
) -> *const CanvasGPURenderBundleEncoder {
    if device.is_null() || descriptor.is_null() {
        return std::ptr::null_mut();
    }

    let descriptor = &*descriptor;

    let label = ptr_into_label(descriptor.label);

    let device = &*device;

    let depth_stencil = match descriptor.depth_stencil_format {
        CanvasOptionalGPUTextureFormat::None => None,
        CanvasOptionalGPUTextureFormat::Some(format) => Some(wgt::RenderBundleDepthStencil {
            format: format.into(),
            depth_read_only: descriptor.depth_read_only,
            stencil_read_only: descriptor.stencil_read_only,
        }),
    };

    let color_formats =
        ptr_into_slice(descriptor.color_formats, descriptor.color_formats_size)
            .iter()
            .copied()
            .map(|v| Some(v.into()))
            .collect::<Vec<_>>();

    let desc = wgpu_core::command::RenderBundleEncoderDescriptor {
        label,
        color_formats: Cow::Owned(color_formats),
        depth_stencil,
        sample_count: descriptor.sample_count,
        multiview: None,
    };

    let bundle = device.device.create_render_bundle_encoder(&desc);

    let encoder = Box::into_raw(Box::new(Some(Box::into_raw(bundle))));

    Arc::into_raw(Arc::new(CanvasGPURenderBundleEncoder {
        label: desc.label,
        instance: device.instance.clone(),
        encoder,
    }))
}

#[no_mangle]
pub extern "C" fn canvas_native_webgpu_device_create_shader_module(
    device: *const CanvasGPUDevice,
    label: *const c_char,
    source: *const c_char,
) -> *const CanvasGPUShaderModule {
    if device.is_null() {
        return std::ptr::null_mut();
    }
    let label = ptr_into_label(label);

    let src = unsafe { CStr::from_ptr(source) };
    let src = src.to_str().unwrap();
    let device = unsafe { &*device };
    let lowered = (!device
        .device
        .features()
        .contains(wgt::Features::EXTERNAL_TEXTURE))
    .then(|| crate::webgpu::gpu_external_texture::lower_external_textures(src))
    .flatten();
    let source = wgpu_core::pipeline::ShaderModuleSource::Wgsl(Cow::Owned(
        lowered.unwrap_or_else(|| src.to_string()),
    ));

    let desc = wgpu_core::pipeline::ShaderModuleDescriptor {
        label,
        runtime_checks: Default::default(),
    };
    let module = device.device.create_shader_module(&desc, source);

    // Messages hang off the module now instead of arriving with an error.
    let info = module.compilation_info();
    // As browsers do: the reason a module is invalid, in the console.
    for message in info
        .messages
        .iter()
        .filter(|m| m.message_type == wgt::CompilationMessageType::Error)
    {
        let line = message.location.map_or(0, |location| location.line_number);
        log::error!(
            "WGSL error in shader module '{}' (line {line}): {}",
            desc.label.as_deref().unwrap_or(""),
            message.message
        );
    }
    let msgs: Vec<crate::webgpu::gpu_shader_module::CanvasGPUCompilationMessage> = info
        .messages
        .iter()
        .map(|message| {
            crate::webgpu::gpu_shader_module::CanvasGPUCompilationMessage::from_compilation_message(
                message, src,
            )
        })
        .collect();

    let shader = CanvasGPUShaderModule {
        label: desc.label,
        module,
        instance: device.instance.clone(),
        compilation_info: crate::webgpu::gpu_shader_module::CanvasGPUCompilationInfo::new(msgs),
    };
    Arc::into_raw(Arc::new(shader))
}

#[no_mangle]
pub extern "C" fn canvas_native_webgpu_device_create_buffer(
    device: *const CanvasGPUDevice,
    label: *const c_char,
    size: u64,
    usage: u32,
    mapped_at_creation: bool,
) -> *const CanvasGPUBuffer {
    if device.is_null() {
        return std::ptr::null_mut();
    }

    let device = unsafe { &*device };

    device.create_buffer(label, size, usage, mapped_at_creation)
}

#[derive(Clone, Debug, Default)]
pub struct CanvasConstants(wgpu_core::naga::back::PipelineConstants);

#[no_mangle]
pub extern "C" fn canvas_native_webgpu_constants_create() -> *mut CanvasConstants {
    Box::into_raw(Box::new(CanvasConstants(
        wgpu_core::naga::back::PipelineConstants::default(),
    )))
}

#[no_mangle]
pub unsafe extern "C" fn canvas_native_webgpu_constants_insert(
    constants: *mut CanvasConstants,
    key: *const c_char,
    value: f64,
) {
    if constants.is_null() {
        return;
    }

    let constants = &mut *constants;
    let key = CStr::from_ptr(key);
    let key = key.to_str().unwrap();
    let key = key.to_string();
    constants.0.insert(key, value);
}

#[no_mangle]
pub unsafe extern "C" fn canvas_native_webgpu_constants_destroy(constants: *mut CanvasConstants) {
    if constants.is_null() {
        return;
    }

    let _ = Box::from_raw(constants);
}

#[repr(C)]
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct CanvasDepthStencilState {
    pub format: CanvasGPUTextureFormat,
    pub depth_write_enabled: CanvasOptionalBool,
    pub depth_compare: CanvasOptionalCompareFunction,
    pub stencil_front: CanvasStencilFaceState,
    pub stencil_back: CanvasStencilFaceState,
    pub stencil_read_mask: u32,
    pub stencil_write_mask: u32,
    pub depth_bias: i32,
    pub depth_bias_slope_scale: f32,
    pub depth_bias_clamp: f32,
}

impl From<wgt::DepthStencilState> for CanvasDepthStencilState {
    fn from(value: wgt::DepthStencilState) -> Self {
        Self {
            format: value.format.into(),
            depth_write_enabled: value.depth_write_enabled.into(),
            depth_compare: value.depth_compare.into(),
            stencil_front: value.stencil.front.into(),
            stencil_back: value.stencil.back.into(),
            stencil_read_mask: value.stencil.read_mask,
            stencil_write_mask: value.stencil.write_mask,
            depth_bias: value.bias.constant,
            depth_bias_slope_scale: value.bias.slope_scale,
            depth_bias_clamp: value.bias.clamp,
        }
    }
}

impl Into<wgt::DepthStencilState> for CanvasDepthStencilState {
    fn into(self) -> wgt::DepthStencilState {
        wgt::DepthStencilState {
            format: self.format.into(),
            depth_write_enabled: self.depth_write_enabled.into(),
            depth_compare: self.depth_compare.into(),
            stencil: wgt::StencilState {
                front: self.stencil_front.into(),
                back: self.stencil_back.into(),
                read_mask: self.stencil_read_mask,
                write_mask: self.stencil_write_mask,
            },
            bias: wgt::DepthBiasState {
                constant: self.depth_bias,
                slope_scale: self.depth_bias_slope_scale,
                clamp: self.depth_bias_clamp,
            },
        }
    }
}

#[repr(C)]
#[derive(Copy, Clone, Debug, Hash, Eq, PartialEq)]
pub struct CanvasPrimitiveState {
    pub topology: CanvasOptionalPrimitiveTopology,
    pub strip_index_format: CanvasOptionalIndexFormat,
    pub front_face: CanvasFrontFace,
    pub cull_mode: CanvasCullMode,
    pub unclipped_depth: bool,
}

impl From<wgt::PrimitiveState> for CanvasPrimitiveState {
    fn from(value: wgt::PrimitiveState) -> Self {
        Self {
            topology: CanvasOptionalPrimitiveTopology::Some(value.topology.into()),
            strip_index_format: value.strip_index_format.into(),
            front_face: value.front_face.into(),
            cull_mode: value.cull_mode.into(),
            unclipped_depth: value.unclipped_depth,
        }
    }
}

impl Into<wgt::PrimitiveState> for CanvasPrimitiveState {
    fn into(self) -> wgt::PrimitiveState {
        wgt::PrimitiveState {
            topology: match self.topology {
                CanvasOptionalPrimitiveTopology::None => PrimitiveTopology::TriangleList,
                CanvasOptionalPrimitiveTopology::Some(value) => value.into(),
            },
            strip_index_format: self.strip_index_format.into(),
            front_face: self.front_face.into(),
            cull_mode: self.cull_mode.into(),
            unclipped_depth: self.unclipped_depth,
            polygon_mode: Default::default(), // native
            conservative: false,              // native
        }
    }
}

#[repr(C)]
#[derive(Debug)]
pub struct CanvasVertexBufferLayout {
    pub array_stride: u64,
    pub step_mode: CanvasVertexStepMode,
    pub attributes: *const CanvasVertexAttribute,
    pub attributes_size: usize,
}

#[repr(C)]
pub struct CanvasVertexState {
    pub module: *const CanvasGPUShaderModule,
    pub entry_point: *const c_char,
    pub constants: *const CanvasConstants,
    pub buffers: *const CanvasVertexBufferLayout,
    pub buffers_size: usize,
}

#[repr(C)]
pub struct CanvasFragmentState {
    pub targets: *const CanvasColorTargetState,
    pub targets_size: usize,
    pub module: *const CanvasGPUShaderModule,
    pub entry_point: *const c_char,
    pub constants: *const CanvasConstants,
}

#[repr(C)]
pub enum CanvasGPUAutoLayoutMode {
    Auto,
}

#[repr(C)]
pub enum CanvasGPUPipelineLayoutOrGPUAutoLayoutMode {
    Layout(*const CanvasGPUPipelineLayout),
    Auto(CanvasGPUAutoLayoutMode),
}

#[repr(C)]
pub struct CanvasCreateRenderPipelineDescriptor {
    pub label: *const c_char,
    pub layout: CanvasGPUPipelineLayoutOrGPUAutoLayoutMode,
    pub vertex: *const CanvasVertexState,
    pub primitive: *const CanvasPrimitiveState,
    pub depth_stencil: *const CanvasDepthStencilState,
    pub multisample: *const CanvasMultisampleState,
    pub fragment: *const CanvasFragmentState,
}

unsafe fn parse_render_pipeline_descriptor<'a>(
    descriptor: *const CanvasCreateRenderPipelineDescriptor,
) -> RenderPipelineDescriptor<'a> {
    let descriptor = &*descriptor;

    let label = ptr_into_label(descriptor.label);

    let layout = match descriptor.layout {
        CanvasGPUPipelineLayoutOrGPUAutoLayoutMode::Layout(value) => {
            if value.is_null() {
                None
            } else {
                let value = &*value;
                Some(Arc::clone(&value.layout))
            }
        }
        CanvasGPUPipelineLayoutOrGPUAutoLayoutMode::Auto(CanvasGPUAutoLayoutMode::Auto) => None,
    };

    let vertex = &*descriptor.vertex;

    let vertex_shader_module = &*vertex.module;

    let vertex_shader_module_id = Arc::clone(&vertex_shader_module.module);

    let fragment = if !descriptor.fragment.is_null() {
        let frag = &*descriptor.fragment;
        let module = &*frag.module;
        let module_id = Arc::clone(&module.module);

        let entry_point = if frag.entry_point.is_null() {
            None
        } else {
            ptr_into_label(frag.entry_point)
        };

        let targets = if !frag.targets.is_null() {
            ptr_into_slice(frag.targets, frag.targets_size)
                .iter()
                .map(|target| Some((*target).into()))
                .collect::<Vec<Option<wgt::ColorTargetState>>>()
        } else {
            vec![]
        };

        if frag.constants.is_null() {
            Some(wgpu_core::pipeline::FragmentState {
                stage: wgpu_core::pipeline::ProgrammableStageDescriptor {
                    module: module_id,
                    entry_point,
                    constants: wgpu_core::naga::back::PipelineConstants::default(),
                    zero_initialize_workgroup_memory: true,
                },
                targets: Cow::Owned(targets),
            })
        } else {
            let constants = &*frag.constants;
            Some(wgpu_core::pipeline::FragmentState {
                stage: wgpu_core::pipeline::ProgrammableStageDescriptor {
                    module: module_id,
                    entry_point,
                    constants: constants.0.clone(),
                    zero_initialize_workgroup_memory: true,
                },
                targets: Cow::Owned(targets),
            })
        }
    } else {
        None
    };
    let primitive: wgt::PrimitiveState = if !descriptor.primitive.is_null() {
        let primitive = *descriptor.primitive;
        primitive.into()
    } else {
        wgt::PrimitiveState::default()
    };

    let depth_stencil = if !descriptor.depth_stencil.is_null() {
        let depth_stencil = *descriptor.depth_stencil;
        let depth_stencil: wgt::DepthStencilState = depth_stencil.into();
        Some(depth_stencil)
    } else {
        None
    };

    let multisample: wgt::MultisampleState = if !descriptor.multisample.is_null() {
        let multisample = *descriptor.multisample;
        multisample.into()
    } else {
        wgt::MultisampleState::default()
    };

    let vertex_buffers = if !vertex.buffers.is_null() {
        let buffers = ptr_into_slice(vertex.buffers, vertex.buffers_size);
        buffers
            .iter()
            .map(|layout| {
                let attributes = if !layout.attributes.is_null() {
                    ptr_into_slice(layout.attributes, layout.attributes_size)
                        .iter()
                        .map(|attr| (*attr).into())
                        .collect::<Vec<wgt::VertexAttribute>>()
                } else {
                    vec![]
                };
                Some(wgpu_core::pipeline::VertexBufferLayout {
                    array_stride: layout.array_stride,
                    attributes: Cow::Owned(attributes),
                    step_mode: layout.step_mode.into(),
                })
            })
            .collect::<Vec<Option<wgpu_core::pipeline::VertexBufferLayout>>>()
    } else {
        vec![]
    };

    let entry_point = ptr_into_label(vertex.entry_point);

    let constants = if !vertex.constants.is_null() {
        let constants = &*vertex.constants;
        constants.0.clone()
    } else {
        wgpu_core::naga::back::PipelineConstants::default()
    };

    let vertex = wgpu_core::pipeline::VertexState {
        stage: wgpu_core::pipeline::ProgrammableStageDescriptor {
            module: vertex_shader_module_id,
            entry_point,
            constants,
            zero_initialize_workgroup_memory: true,
        },
        buffers: Cow::Owned(vertex_buffers),
    };

    RenderPipelineDescriptor {
        label: label.clone(),
        layout,
        vertex,
        primitive,
        depth_stencil,
        multisample,
        fragment,
        multiview_mask: None,
        cache: None,
    }
}

unsafe fn create_render_pipeline(
    device: &CanvasGPUDevice,
    mut descriptor: RenderPipelineDescriptor,
) -> Arc<wgpu_core::pipeline::RenderPipeline> {
    descriptor.cache = device.pipeline_cache.as_ref().map(|cache| cache.get());
    if let Some(fragment) = descriptor.fragment.as_mut() {
        for target in fragment.targets.to_mut().iter_mut().flatten() {
            target.format = storage_format(&device.device, target.format);
        }
    }
    // wgpu takes the general (mesh-or-vertex) form now; RenderPipelineDescriptor
    // converts into it.
    let pipeline = device.device.create_render_pipeline(descriptor.into());
    if let Some(cache) = device.pipeline_cache.as_ref() {
        cache.pipeline_created();
    }
    pipeline
}

#[no_mangle]
pub unsafe extern "C" fn canvas_native_webgpu_device_create_render_pipeline(
    device: *const CanvasGPUDevice,
    descriptor: *const CanvasCreateRenderPipelineDescriptor,
) -> *const CanvasGPURenderPipeline {
    assert!(!device.is_null() && !descriptor.is_null());
    let descriptor = parse_render_pipeline_descriptor(descriptor);

    let label = descriptor.label.clone();

    let device = &*device;

    let pipeline = create_render_pipeline(device, descriptor);


    Arc::into_raw(Arc::new(CanvasGPURenderPipeline {
        label,
        instance: device.instance.clone(),
        pipeline,
        error_sink: device.error_sink.clone(),
    }))
}

// todo replace with create_render_pipeline_async once implemented in wgpu-core
#[no_mangle]
pub unsafe extern "C" fn canvas_native_webgpu_device_create_render_pipeline_async(
    device: *const CanvasGPUDevice,
    descriptor: *const CanvasCreateRenderPipelineDescriptor,
    callback: unsafe extern "C" fn(
        *const CanvasGPURenderPipeline,
        CanvasGPUErrorType,
        *mut c_char,
        *mut c_void,
    ),
    callback_data: *mut c_void,
) {
    if device.is_null() || descriptor.is_null() {
        let error = CString::new("invalid device").unwrap();
        callback(
            std::ptr::null(),
            CanvasGPUErrorType::Internal,
            error.into_raw(),
            callback_data,
        );
        return;
    }

    let callback_data = callback_data as i64;
    let descriptor = parse_render_pipeline_descriptor(descriptor);
    let device = &*device;
    let instance = Arc::clone(&device.instance);
    let error_sink = Arc::clone(&device.error_sink);
    let label = descriptor
        .label
        .as_ref()
        .map(|value| Cow::Owned(value.to_string()));
    std::thread::spawn(move || {
        let pipeline = create_render_pipeline(&*device, descriptor);

        let callback = unsafe {
            std::mem::transmute::<
                *const i64,
                extern "C" fn(
                    *const CanvasGPURenderPipeline,
                    CanvasGPUErrorType,
                    *mut c_char,
                    *mut c_void,
                ),
            >(callback as _)
        };

        let callback_data = callback_data as *mut c_void;

        let pipeline = CanvasGPURenderPipeline {

        label,

        instance,

        pipeline,

        error_sink,

        };

        let ret = Arc::into_raw(Arc::new(pipeline));

        callback(

        ret,

        CanvasGPUErrorType::None,

        std::ptr::null_mut(),

        callback_data,

        );
    });
}

#[repr(C)]
#[derive(Debug)]
pub struct CanvasCreateTextureDescriptor {
    pub label: *const c_char,
    pub dimension: CanvasTextureDimension,
    pub format: CanvasGPUTextureFormat,
    pub mipLevelCount: u32,
    pub sampleCount: u32,
    pub width: u32,
    pub height: u32,
    pub depthOrArrayLayers: u32,
    pub usage: u32,
    pub view_formats: *const CanvasGPUTextureFormat,
    pub view_formats_size: usize,
}

#[no_mangle]
pub extern "C" fn canvas_native_webgpu_device_create_texture(
    device: *const CanvasGPUDevice,
    descriptor: *const CanvasCreateTextureDescriptor,
) -> *const CanvasGPUTexture {
    if device.is_null() || descriptor.is_null() {
        return std::ptr::null_mut();
    }

    let device = unsafe { &*device };
    let descriptor = unsafe { &*descriptor };

    let label = ptr_into_label(descriptor.label);

    let view_formats =
        ptr_into_slice(descriptor.view_formats, descriptor.view_formats_size)
            .iter()
            .copied()
            .map(|v| v.into())
            .collect::<Vec<wgt::TextureFormat>>();

    let desc = wgpu_core::resource::TextureDescriptor {
        label,
        format: storage_format(&device.device, descriptor.format.into()),
        size: wgt::Extent3d {
            width: descriptor.width,
            height: descriptor.height,
            depth_or_array_layers: descriptor.depthOrArrayLayers,
        },
        mip_level_count: descriptor.mipLevelCount,
        sample_count: descriptor.sampleCount,
        dimension: descriptor.dimension.into(),
        usage: wgt::TextureUsages::from_bits_truncate(descriptor.usage),
        view_formats,
        texture_binding_view_dimension: None,
    };

    let texture_id = device.device.create_texture(&desc);
Arc::into_raw(Arc::new(CanvasGPUTexture {
        label: desc.label,
        instance: device.instance.clone(),
        texture: texture_id,
        surface_id: None,
        owned: true,
        depth_or_array_layers: descriptor.depthOrArrayLayers,
        dimension: descriptor.dimension,
        format: descriptor.format,
        mipLevelCount: descriptor.mipLevelCount,
        sampleCount: descriptor.sampleCount,
        width: descriptor.width,
        height: descriptor.height,
        usage: descriptor.usage,
        error_sink: device.error_sink.clone(),
        suboptimal: true,
        status: SurfaceGetCurrentTextureStatus::Success,
        has_surface_presented: Arc::default(),
    }))
}

#[repr(C)]
pub struct CanvasCreateSamplerDescriptor {
    pub label: *const c_char,
    pub address_mode_u: CanvasAddressMode,
    pub address_mode_v: CanvasAddressMode,
    pub address_mode_w: CanvasAddressMode,
    pub mag_filter: CanvasFilterMode,
    pub min_filter: CanvasFilterMode,
    pub mipmap_filter: CanvasFilterMode, // TODO: GPUMipmapFilterMode
    pub lod_min_clamp: f32,
    pub lod_max_clamp: f32,
    pub compare: CanvasOptionalCompareFunction,
    pub max_anisotropy: u16,
}

#[no_mangle]
pub extern "C" fn canvas_native_webgpu_device_create_sampler(
    device: *const CanvasGPUDevice,
    descriptor: *const CanvasCreateSamplerDescriptor,
) -> *const CanvasGPUSampler {
    if device.is_null() {
        return std::ptr::null_mut();
    }

    let device = unsafe { &*device };

    let mut label: wgpu_core::Label = None;

    let desc = if !descriptor.is_null() {
        let descriptor = unsafe { &*descriptor };

        label = ptr_into_label(descriptor.label);

        wgpu_core::resource::SamplerDescriptor {
            label: label.clone(),
            address_modes: [
                descriptor.address_mode_u.into(),
                descriptor.address_mode_v.into(),
                descriptor.address_mode_w.into(),
            ],
            mag_filter: descriptor.mag_filter.into(),
            min_filter: descriptor.min_filter.into(),
            mipmap_filter: match descriptor.mipmap_filter {
                CanvasFilterMode::Nearest => wgt::MipmapFilterMode::Nearest,
                CanvasFilterMode::Linear => wgt::MipmapFilterMode::Linear,
            },
            lod_min_clamp: descriptor.lod_min_clamp,
            lod_max_clamp: descriptor.lod_max_clamp,
            compare: descriptor.compare.into(),
            anisotropy_clamp: descriptor.max_anisotropy,
            border_color: None, // native-only
        }
    } else {
        wgpu_core::resource::SamplerDescriptor {
            label: None,
            address_modes: [
                wgt::AddressMode::ClampToEdge,
                wgt::AddressMode::ClampToEdge,
                wgt::AddressMode::ClampToEdge,
            ],
            mag_filter: wgt::FilterMode::Nearest,
            min_filter: wgt::FilterMode::Nearest,
            mipmap_filter: wgt::MipmapFilterMode::Nearest,
            lod_min_clamp: 0f32,
            lod_max_clamp: 32f32,
            compare: None,
            anisotropy_clamp: 1,
            border_color: None,
        }
    };

    let sampler_id = device.device.create_sampler(&desc);
Arc::into_raw(Arc::new(CanvasGPUSampler {
        instance: device.instance.clone(),
        sampler: sampler_id,
        label,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    unsafe extern "C" fn record_lost(reason: i32, message: *mut c_char, userdata: *mut c_void) {
        drop(unsafe { CString::from_raw(message) });
        unsafe { &mut *(userdata as *mut Vec<i32>) }.push(reason);
    }

    #[test]
    fn a_lost_device_is_reported_once_as_unknown() {
        let mut reasons: Vec<i32> = Vec::new();
        let mut sink = ErrorSinkRaw::new(DeviceLostCallback {
            callback: Some(record_lost),
            userdata: &mut reasons as *mut Vec<i32> as *mut c_void,
        });
        sink.handle_error(CanvasGPUError::Lost);
        sink.handle_error(CanvasGPUError::Lost);
        drop(sink);
        assert_eq!(reasons, [wgt::DeviceLostReason::Unknown as i32]);
    }
}
