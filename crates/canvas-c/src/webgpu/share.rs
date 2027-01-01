//! Passing a device and its objects to another JS thread, by handle.
//!
//! The receiving thread gets its own `CanvasGPUDevice` over the same wgpu device: its own error
//! scopes, its own queue thread, and callbacks on its own loop. Sharing an object first waits for
//! what the sender queued, so the receiver never sees it ahead of its contents.

use std::collections::HashMap;
use std::os::raw::c_void;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, LazyLock};

use super::gpu_adapter::CanvasGPUAdapter;
use super::gpu_bind_group::CanvasGPUBindGroup;
use super::gpu_bind_group_layout::CanvasGPUBindGroupLayout;
use super::gpu_buffer::CanvasGPUBuffer;
use super::gpu_command_buffer::CanvasGPUCommandBuffer;
use super::gpu_compute_pipeline::CanvasGPUComputePipeline;
use super::gpu_device::{timeline_of, CanvasGPUDevice, ErrorSinkRaw};
use super::gpu_pipeline_layout::CanvasGPUPipelineLayout;
use super::gpu_queue::CanvasGPUQueue;
use super::gpu_render_bundle::CanvasGPURenderBundle;
use super::gpu_render_pipeline::CanvasGPURenderPipeline;
use super::gpu_sampler::CanvasGPUSampler;
use super::gpu_shader_module::CanvasGPUShaderModule;
use super::gpu_texture::CanvasGPUTexture;

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CanvasGPUSharedKind {
    None,
    Device,
    Buffer,
    Texture,
    Sampler,
    BindGroupLayout,
    BindGroup,
    PipelineLayout,
    ShaderModule,
    RenderPipeline,
    ComputePipeline,
    RenderBundle,
    CommandBuffer,
}

enum Shared {
    Device(Arc<CanvasGPUDevice>),
    Buffer(Arc<CanvasGPUBuffer>),
    Texture(Arc<CanvasGPUTexture>),
    Sampler(Arc<CanvasGPUSampler>),
    BindGroupLayout(Arc<CanvasGPUBindGroupLayout>),
    BindGroup(Arc<CanvasGPUBindGroup>),
    PipelineLayout(Arc<CanvasGPUPipelineLayout>),
    ShaderModule(Arc<CanvasGPUShaderModule>),
    RenderPipeline(Arc<CanvasGPURenderPipeline>),
    ComputePipeline(Arc<CanvasGPUComputePipeline>),
    RenderBundle(Arc<CanvasGPURenderBundle>),
    CommandBuffer(Arc<CanvasGPUCommandBuffer>),
}

struct Entry {
    shared: Shared,
    device: Arc<wgpu_core::device::Device>,
}

// The wgpu objects are thread-safe; what belongs to a JS thread is replaced on receiving.
unsafe impl Send for Entry {}

impl Shared {
    fn kind(&self) -> CanvasGPUSharedKind {
        match self {
            Shared::Device(_) => CanvasGPUSharedKind::Device,
            Shared::Buffer(_) => CanvasGPUSharedKind::Buffer,
            Shared::Texture(_) => CanvasGPUSharedKind::Texture,
            Shared::Sampler(_) => CanvasGPUSharedKind::Sampler,
            Shared::BindGroupLayout(_) => CanvasGPUSharedKind::BindGroupLayout,
            Shared::BindGroup(_) => CanvasGPUSharedKind::BindGroup,
            Shared::PipelineLayout(_) => CanvasGPUSharedKind::PipelineLayout,
            Shared::ShaderModule(_) => CanvasGPUSharedKind::ShaderModule,
            Shared::RenderPipeline(_) => CanvasGPUSharedKind::RenderPipeline,
            Shared::ComputePipeline(_) => CanvasGPUSharedKind::ComputePipeline,
            Shared::RenderBundle(_) => CanvasGPUSharedKind::RenderBundle,
            Shared::CommandBuffer(_) => CanvasGPUSharedKind::CommandBuffer,
        }
    }
}

static HANDLES: LazyLock<parking_lot::Mutex<HashMap<u32, Entry>>> = LazyLock::new(Default::default);
static NEXT_HANDLE: AtomicU32 = AtomicU32::new(1);

unsafe fn retained<T>(object: *const c_void) -> Arc<T> {
    let object = object as *const T;
    Arc::increment_strong_count(object);
    Arc::from_raw(object)
}

/// A handle another thread can receive once, or 0 for an object that can't be shared.
/// `device` is the sender's, and for a device the object itself.
#[no_mangle]
pub unsafe extern "C" fn canvas_native_webgpu_share(
    device: *const CanvasGPUDevice,
    kind: CanvasGPUSharedKind,
    object: *const c_void,
) -> u32 {
    if device.is_null() || object.is_null() {
        return 0;
    }
    let shared = match kind {
        CanvasGPUSharedKind::None => return 0,
        CanvasGPUSharedKind::Device => Shared::Device(retained(object)),
        CanvasGPUSharedKind::Buffer => Shared::Buffer(retained(object)),
        CanvasGPUSharedKind::Texture => {
            let texture: Arc<CanvasGPUTexture> = retained(object);
            // A canvas takes its texture back when it presents.
            if texture.surface_id.is_some() {
                return 0;
            }
            Shared::Texture(texture)
        }
        CanvasGPUSharedKind::Sampler => Shared::Sampler(retained(object)),
        CanvasGPUSharedKind::BindGroupLayout => Shared::BindGroupLayout(retained(object)),
        CanvasGPUSharedKind::BindGroup => Shared::BindGroup(retained(object)),
        CanvasGPUSharedKind::PipelineLayout => Shared::PipelineLayout(retained(object)),
        CanvasGPUSharedKind::ShaderModule => Shared::ShaderModule(retained(object)),
        CanvasGPUSharedKind::RenderPipeline => Shared::RenderPipeline(retained(object)),
        CanvasGPUSharedKind::ComputePipeline => Shared::ComputePipeline(retained(object)),
        CanvasGPUSharedKind::RenderBundle => Shared::RenderBundle(retained(object)),
        CanvasGPUSharedKind::CommandBuffer => Shared::CommandBuffer(retained(object)),
    };
    let timeline = timeline_of(&(*device).error_sink);
    // Made here if it wasn't yet, so that the sender keeps its callbacks.
    timeline.get().drain();
    if let Shared::CommandBuffer(buffer) = &shared {
        buffer.command_buffer();
    }
    let handle = NEXT_HANDLE.fetch_add(1, Ordering::Relaxed);
    let device = Arc::clone(&(*device).device);
    HANDLES.lock().insert(handle, Entry { shared, device });
    handle
}

/// What `handle` refers to, `None` once it was received or released.
#[no_mangle]
pub extern "C" fn canvas_native_webgpu_shared_kind(handle: u32) -> CanvasGPUSharedKind {
    HANDLES
        .lock()
        .get(&handle)
        .map_or(CanvasGPUSharedKind::None, |entry| entry.shared.kind())
}

/// The object as the kind says, for use with `device` on this thread. `device` is ignored for a
/// device. Null if the handle is used up, or `device` is not the one the object was made with,
/// which leaves the handle as it was.
#[no_mangle]
pub unsafe extern "C" fn canvas_native_webgpu_receive(
    device: *const CanvasGPUDevice,
    handle: u32,
) -> *const c_void {
    let shared = {
        let mut handles = HANDLES.lock();
        let Some(entry) = handles.get(&handle) else {
            return std::ptr::null();
        };
        if !matches!(entry.shared, Shared::Device(_))
            && (device.is_null() || !Arc::ptr_eq(&entry.device, &(*device).device))
        {
            return std::ptr::null();
        }
        match handles.remove(&handle) {
            Some(entry) => entry.shared,
            None => return std::ptr::null(),
        }
    };
    if let Shared::Device(device) = &shared {
        return Arc::into_raw(Arc::new(device.view_for_this_thread())) as *const c_void;
    }
    let sink = &(*device).error_sink;
    match shared {
        Shared::Device(_) => unreachable!(),
        Shared::Buffer(buffer) => Arc::into_raw(Arc::new(CanvasGPUBuffer {
            instance: Arc::clone(&buffer.instance),
            label: buffer.label.clone(),
            buffer: Arc::clone(&buffer.buffer),
            size: buffer.size,
            usage: buffer.usage,
            error_sink: Arc::clone(sink),
        })) as *const c_void,
        Shared::Texture(texture) => {
            let mut received = CanvasGPUTexture::clone(&texture);
            received.error_sink = Arc::clone(sink);
            Arc::into_raw(Arc::new(received)) as *const c_void
        }
        Shared::RenderPipeline(pipeline) => Arc::into_raw(Arc::new(CanvasGPURenderPipeline {
            label: pipeline.label.clone(),
            instance: Arc::clone(&pipeline.instance),
            pipeline: Arc::clone(&pipeline.pipeline),
            error_sink: Arc::clone(sink),
        })) as *const c_void,
        Shared::ComputePipeline(pipeline) => Arc::into_raw(Arc::new(CanvasGPUComputePipeline {
            label: pipeline.label.clone(),
            instance: Arc::clone(&pipeline.instance),
            pipeline: Arc::clone(&pipeline.pipeline),
            error_sink: Arc::clone(sink),
        })) as *const c_void,
        Shared::Sampler(object) => Arc::into_raw(object) as *const c_void,
        Shared::BindGroupLayout(object) => Arc::into_raw(object) as *const c_void,
        Shared::BindGroup(object) => Arc::into_raw(object) as *const c_void,
        Shared::PipelineLayout(object) => Arc::into_raw(object) as *const c_void,
        Shared::ShaderModule(object) => Arc::into_raw(object) as *const c_void,
        Shared::RenderBundle(object) => Arc::into_raw(object) as *const c_void,
        Shared::CommandBuffer(object) => Arc::into_raw(object) as *const c_void,
    }
}

/// Drops a handle that won't be received. False if it was already used up.
#[no_mangle]
pub extern "C" fn canvas_native_webgpu_release_shared(handle: u32) -> bool {
    let entry = HANDLES.lock().remove(&handle);
    entry.is_some()
}

impl CanvasGPUDevice {
    fn view_for_this_thread(&self) -> CanvasGPUDevice {
        let error_sink = ErrorSinkRaw::view_of(&self.error_sink);
        // Callbacks go to the thread that first asks for it.
        timeline_of(&error_sink).get();
        let queue = CanvasGPUQueue {
            label: self.queue.label.clone(),
            device_id: Arc::clone(&self.queue.device_id),
            queue: Arc::clone(&self.queue.queue),
            error_sink: Arc::clone(&error_sink),
            blit: Arc::clone(&self.queue.blit),
            #[cfg(target_os = "windows")]
            shared_frames: Default::default(),
            #[cfg(target_os = "linux")]
            linux_frames: Default::default(),
            #[cfg(all(feature = "gl", target_os = "android"))]
            android_canvases: Default::default(),
        };
        CanvasGPUDevice {
            label: self.label.clone(),
            instance: Arc::clone(&self.instance),
            device: Arc::clone(&self.device),
            adapter: Arc::clone(&self.adapter),
            queue: Arc::new(queue),
            user_data: std::ptr::null_mut(),
            error_sink,
            feature_level: self.feature_level,
            pipeline_cache: self.pipeline_cache.clone(),
        }
    }
    /// What a canvas needs to be configured with a device that came without its adapter object.
    pub fn surface_adapter(&self) -> Arc<CanvasGPUAdapter> {
        Arc::new(CanvasGPUAdapter {
            instance: Arc::clone(&self.instance),
            limits: self.adapter.limits(),
            adapter: Arc::clone(&self.adapter),
            is_fallback_adapter: false,
            feature_level: self.feature_level,
            features: Vec::new(),
            xr_extensions: Vec::new(),
        })
    }
}
