use super::{
    gpu::CanvasWebGPUInstance,
    gpu_buffer::CanvasGPUBuffer,
    gpu_command_buffer::CanvasGPUCommandBuffer,
    gpu_command_encoder::CanvasImageCopyTexture,
    structs::{CanvasExtent3d, CanvasImageCopyExternalImage, CanvasImageDataLayout},
};
use crate::webgpu::enums::CanvasGPUTextureFormat;
use crate::webgpu::prelude::label_to_ptr;
use crate::webgpu::structs::{
    CanvasImageCopyCanvasRenderingContext2D, CanvasImageCopyGPUContext, CanvasImageCopyImageAsset,
    CanvasImageCopyWebGL,
};
use std::borrow::Cow;
use std::os::raw::{c_char, c_void};
use std::sync::{Arc, Mutex, OnceLock};

pub struct QueueId {
    pub(crate) instance: Arc<CanvasWebGPUInstance>,
    pub(crate) id: Arc<wgpu_core::device::queue::Queue>,
}

#[derive(Clone)]
pub struct CanvasGPUQueue {
    pub(super) label: Option<Cow<'static, str>>,
    pub(crate) device_id: Arc<wgpu_core::device::Device>,
    pub(crate) queue: Arc<QueueId>,
    pub(crate) error_sink: super::gpu_device::ErrorSink,
    /// Lazily built pipelines for the video blit, shared across clones of this handle.
    pub(crate) blit:
        Arc<parking_lot::Mutex<Option<crate::webgpu::gpu_native_texture::BlitCache>>>,
    #[cfg(target_os = "windows")]
    pub(crate) shared_frames:
        Arc<parking_lot::Mutex<crate::webgpu::gpu_shared_frame::SharedFrameCache>>,
    #[cfg(target_os = "linux")]
    pub(crate) linux_frames:
        Arc<parking_lot::Mutex<crate::webgpu::linux_video_frame::LinuxFrameCache>>,
    #[cfg(all(feature = "gl", target_os = "android"))]
    pub(crate) android_canvases:
        Arc<parking_lot::Mutex<crate::webgpu::android_canvas_copy::AndroidCanvasCache>>,
}

unsafe impl Send for CanvasGPUQueue {}

#[no_mangle]
pub unsafe extern "C" fn canvas_native_webgpu_queue_get_label(
    queue: *const CanvasGPUQueue,
) -> *mut c_char {
    if queue.is_null() {
        return std::ptr::null_mut();
    }

    let queue = &*queue;
    label_to_ptr(queue.label.clone())
}

#[no_mangle]
pub unsafe extern "C" fn canvas_native_webgpu_queue_reference(queue: *const CanvasGPUQueue) {
    if queue.is_null() {
        return;
    }

    Arc::increment_strong_count(queue);
}

#[no_mangle]
pub unsafe extern "C" fn canvas_native_webgpu_queue_release(queue: *const CanvasGPUQueue) {
    if queue.is_null() {
        return;
    }

    Arc::decrement_strong_count(queue);
}

#[cfg(test)]
fn prepare_external_image_upload(data: &[u8], width: u32, height: u32) -> (Vec<u8>, u32) {
    let mut bpp = 0usize;
    if width != 0 && height != 0 {
        bpp = data.len() / (width as usize * height as usize);
    }

    fn round_up_to_256_u32(v: u32) -> u32 { (v + 255) & !255 }

    if bpp == 4 {
        let bpr = round_up_to_256_u32(width * 4);
        if bpr as usize == (width as usize * 4) {
            return (data.to_vec(), bpr);
        }
        let mut out = vec![0u8; (bpr as usize) * (height as usize)];
        for row in 0..height as usize {
            let src_start = row * (width as usize) * 4;
            let dst_start = row * (bpr as usize);
            let len = (width as usize) * 4;
            out[dst_start..dst_start + len].copy_from_slice(&data[src_start..src_start + len]);
        }
        return (out, bpr);
    }

    if bpp == 3 || bpp == 2 || bpp == 1 {
        let bpr = round_up_to_256_u32(width * 4);
        let mut out = vec![0u8; (bpr as usize) * (height as usize)];
        let expected = (width as usize) * (height as usize) * bpp;
        if expected != data.len() {
            return (data.to_vec(), round_up_to_256_u32(width * (bpp as u32)));
        }
        for row in 0..height as usize {
            for col in 0..width as usize {
                let src_idx = (row * width as usize + col) * bpp;
                let dst_idx = row * (bpr as usize) + col * 4;
                match bpp {
                    3 => {
                        out[dst_idx] = data[src_idx];
                        out[dst_idx + 1] = data[src_idx + 1];
                        out[dst_idx + 2] = data[src_idx + 2];
                        out[dst_idx + 3] = 0xFF;
                    }
                    2 => {
                        let l = data[src_idx];
                        let a = data[src_idx + 1];
                        out[dst_idx] = l;
                        out[dst_idx + 1] = l;
                        out[dst_idx + 2] = l;
                        out[dst_idx + 3] = a;
                    }
                    1 => {
                        let l = data[src_idx];
                        out[dst_idx] = l;
                        out[dst_idx + 1] = l;
                        out[dst_idx + 2] = l;
                        out[dst_idx + 3] = 0xFF;
                    }
                    _ => {}
                }
            }
        }
        return (out, bpr);
    }

    let bpr = round_up_to_256_u32(width * if bpp == 0 { 1 } else { bpp as u32 });
    (data.to_vec(), bpr)
}

// Global upload buffer pool to avoid per-upload allocations without
// relying on thread-local storage. We take the Vec from the pool,
// fill it, and return it to the pool after use.
static UPLOAD_POOL: OnceLock<Mutex<Vec<u8>>> = OnceLock::new();

fn take_upload_buf() -> Vec<u8> {
    let pool = UPLOAD_POOL.get_or_init(|| Mutex::new(Vec::new()));
    let mut guard = pool.lock().unwrap();
    std::mem::take(&mut *guard)
}

fn give_back_upload_buf(buf: Vec<u8>) {
    let pool = UPLOAD_POOL.get_or_init(|| Mutex::new(Vec::new()));
    let mut guard = pool.lock().unwrap();
    *guard = buf;
}

fn prepare_external_image_upload_reuse(data: &[u8], width: u32, height: u32) -> (Vec<u8>, u32) {
    let mut buf = take_upload_buf();

    let mut bpp = 0usize;
    if width != 0 && height != 0 {
        bpp = data.len() / (width as usize * height as usize);
    }

    fn round_up_to_256_u32(v: u32) -> u32 { (v + 255) & !255 }

    if bpp == 4 {
        let bpr = round_up_to_256_u32(width * 4);
        let total = (bpr as usize) * (height as usize);
        buf.clear();
        buf.resize(total, 0u8);
        if bpr as usize == (width as usize * 4) {
            buf.copy_from_slice(data);
        } else {
            for row in 0..height as usize {
                let src_start = row * (width as usize) * 4;
                let dst_start = row * (bpr as usize);
                let len = (width as usize) * 4;
                buf[dst_start..dst_start + len].copy_from_slice(&data[src_start..src_start + len]);
            }
        }
        return (buf, bpr);
    }

    if bpp == 3 || bpp == 2 || bpp == 1 {
        let bpr = round_up_to_256_u32(width * 4);
        let total = (bpr as usize) * (height as usize);
        buf.clear();
        buf.resize(total, 0u8);
        let expected = (width as usize) * (height as usize) * bpp;
        if expected != data.len() {
            buf.clear();
            buf.extend_from_slice(data);
            return (buf, round_up_to_256_u32(width * (bpp as u32)));
        }
        for row in 0..height as usize {
            for col in 0..width as usize {
                let src_idx = (row * width as usize + col) * bpp;
                let dst_idx = row * (bpr as usize) + col * 4;
                match bpp {
                    3 => {
                        buf[dst_idx] = data[src_idx];
                        buf[dst_idx + 1] = data[src_idx + 1];
                        buf[dst_idx + 2] = data[src_idx + 2];
                        buf[dst_idx + 3] = 0xFF;
                    }
                    2 => {
                        let l = data[src_idx];
                        let a = data[src_idx + 1];
                        buf[dst_idx] = l;
                        buf[dst_idx + 1] = l;
                        buf[dst_idx + 2] = l;
                        buf[dst_idx + 3] = a;
                    }
                    1 => {
                        let l = data[src_idx];
                        buf[dst_idx] = l;
                        buf[dst_idx + 1] = l;
                        buf[dst_idx + 2] = l;
                        buf[dst_idx + 3] = 0xFF;
                    }
                    _ => {}
                }
            }
        }
        return (buf, bpr);
    }

    let bpr = round_up_to_256_u32(width * if bpp == 0 { 1 } else { bpp as u32 });
    buf.clear();
    buf.extend_from_slice(data);
    (buf, bpr)
}

#[no_mangle]
pub unsafe extern "C" fn canvas_native_webgpu_queue_copy_webgl_to_texture(
    queue: *const CanvasGPUQueue,
    source: *const CanvasImageCopyWebGL,
    destination: *const CanvasImageCopyTexture,
    size: *const CanvasExtent3d,
) {
    if source.is_null() {
        return;
    }

    let source = &*source;
    if source.source.is_null() {
        return;
    }
    // An image: RGBA8, top row first (flip_y then flips it, as for the other sources).
    let (width, height, mut bytes) = (*source.source).read_drawing_buffer();

    {
        let destination = &*destination;
        let texture = &*destination.texture;
        match texture.format {
            CanvasGPUTextureFormat::Bgra8Unorm | CanvasGPUTextureFormat::Bgra8UnormSrgb => {
                canvas_core::image_asset::ImageAsset::rgba_to_bgra_in_place(bytes.as_mut_slice())
            }
            _ => {}
        }
    }

    let ext_source = CanvasImageCopyExternalImage {
        source: bytes.as_ptr(),
        source_size: bytes.len(),
        origin: source.origin,
        flip_y: source.flip_y,
        width: width as u32,
        height: height as u32,
    };

    canvas_native_webgpu_queue_copy_external_image_to_texture(
        queue,
        &ext_source,
        destination,
        size,
    );
}

#[no_mangle]
pub unsafe extern "C" fn canvas_native_webgpu_queue_copy_context_to_texture(
    queue: *const CanvasGPUQueue,
    source: *const CanvasImageCopyCanvasRenderingContext2D,
    destination: *const CanvasImageCopyTexture,
    size: *const CanvasExtent3d,
) {
    if queue.is_null() || source.is_null() || destination.is_null() || size.is_null() {
        return;
    }

    let copy = &*source;
    let destination_texture = &*(*destination).texture;
    if copy.source.is_null() || (*destination).texture.is_null() {
        return;
    }

    #[cfg(all(
        feature = "metal",
        any(
            target_os = "ios",
            target_os = "macos",
            target_os = "visionos",
            target_os = "tvos"
        )
    ))]
    if copy_context_on_gpu(&*queue, copy, &*destination, *size) {
        return;
    }

    #[cfg(all(feature = "gl", target_os = "linux"))]
    if copy_context_on_gpu_linux(&*queue, copy, &*destination, *size) {
        return;
    }

    #[cfg(all(feature = "gl", target_os = "android"))]
    if super::android_canvas_copy::copy_context_on_gpu(&*queue, copy, &*destination, *size) {
        return;
    }

    let context = &mut *(copy.source as *mut crate::c2d::CanvasRenderingContext2D);

    // The whole canvas, in the destination's byte order; the origin / size window and flipY are
    // applied like for any other image.
    let (width, height) = context.context.dimensions();
    let (width, height) = (width as u32, height as u32);
    let mut data = vec![0u8; (width * height * 4) as usize];
    match destination_texture.format {
        CanvasGPUTextureFormat::Bgra8Unorm | CanvasGPUTextureFormat::Bgra8UnormSrgb => {
            context.read_pixels_format_into(
                data.as_mut_slice(),
                (0, 0),
                (width as i32, height as i32),
                canvas_2d::context::ColorType::BGRA8888,
            );
        }
        _ => {
            context.read_pixels_into(data.as_mut_slice(), (0, 0), (width as i32, height as i32));
        }
    }

    // The readback is unpremultiplied.
    if copy.premultiplied_alpha {
        for pixel in data.chunks_exact_mut(4) {
            let alpha = pixel[3] as u32;
            if alpha != 255 {
                for channel in &mut pixel[..3] {
                    *channel = ((*channel as u32 * alpha + 127) / 255) as u8;
                }
            }
        }
    }

    let image = CanvasImageCopyExternalImage {
        source: data.as_ptr(),
        source_size: data.len(),
        origin: copy.origin,
        flip_y: copy.flip_y,
        width,
        height,
    };
    canvas_native_webgpu_queue_copy_external_image_to_texture(queue, &image, destination, size);
}

/// Linux: the 2D canvas (GL) draws itself into an exportable Vulkan image of ours, as a video
/// frame producer does, and the submit sampling it waits for its semaphore. `false` leaves the
/// copy to the readback path.
#[cfg(all(feature = "gl", target_os = "linux"))]
unsafe fn copy_context_on_gpu_linux(
    queue: &CanvasGPUQueue,
    copy: &CanvasImageCopyCanvasRenderingContext2D,
    destination: &CanvasImageCopyTexture,
    size: CanvasExtent3d,
) -> bool {
    use crate::linux_video_frame::{CanvasLinuxFrameTarget, CanvasLinuxVideoFrame, KIND_GL};

    unsafe extern "C" fn draw(frame: *mut CanvasLinuxVideoFrame, target: *const CanvasLinuxFrameTarget) -> bool {
        let (Some(frame), Some(target)) = (frame.as_ref(), target.as_ref()) else {
            return false;
        };
        let context = &mut *(frame.user as *mut crate::c2d::CanvasRenderingContext2D);
        context
            .get_context_mut()
            .draw_into_vulkan_image(&canvas_2d::context::vulkan_interop::VulkanImageTarget {
                id: target.id,
                memory_fd: target.memory_fd,
                allocation_size: target.allocation_size,
                width: target.width as i32,
                height: target.height as i32,
                ready_fd: target.ready_fd,
                release_fd: target.release_fd,
                wait_release: target.wait_release != 0,
            })
    }

    let destination_texture = &(*destination.texture).texture;
    if !destination_texture
        .descriptor()
        .usage
        .contains(wgt::TextureUsages::RENDER_ATTACHMENT)
    {
        return false;
    }
    let size: wgt::Extent3d = size.into();
    let context = &mut *(copy.source as *mut crate::c2d::CanvasRenderingContext2D);
    if context.is_threaded() || context.engine() != crate::c2d::Engine::GL {
        return false;
    }
    let (width, height) = context.get_context().dimensions();
    let (width, height) = (width as u32, height as u32);
    if width == 0
        || height == 0
        || size.width == 0
        || size.height == 0
        || copy.origin.x + size.width > width
        || copy.origin.y + size.height > height
    {
        return false;
    }
    let Some(device_uuid) = context.get_context_mut().gl_device_uuid() else {
        return false;
    };
    let mut frame = CanvasLinuxVideoFrame {
        size: std::mem::size_of::<CanvasLinuxVideoFrame>() as u32,
        kind: KIND_GL,
        width,
        height,
        producer: context.get_context().vulkan_producer(),
        egl_display: std::ptr::null_mut(),
        egl_image: std::ptr::null_mut(),
        image_id: 0,
        data: std::ptr::null(),
        stride: 0,
        reserved: 0,
        device_uuid,
        copy_to: Some(draw),
        release_sync: std::ptr::null_mut(),
        user: context as *mut crate::c2d::CanvasRenderingContext2D as *mut c_void,
    };

    // Queued work goes first, so the semaphore wait lands on the blit's submit.
    super::gpu_device::timeline_of(&queue.error_sink).drain();
    let Some(source) = super::linux_video_frame::shared(queue, &mut frame, true) else {
        return false;
    };

    // Skia's surface is premultiplied.
    super::gpu_native_texture::blit_texture_with(
        queue,
        &source,
        width,
        height,
        copy.origin.x,
        copy.origin.y,
        copy.flip_y,
        !copy.premultiplied_alpha,
        destination_texture,
        destination.mip_level,
        destination.origin.z,
        (destination.origin.x, destination.origin.y),
        size,
    )
}

/// Metal objects are thread safe; these only cross to the 2D render thread.
#[cfg(all(
    feature = "metal",
    any(
        target_os = "ios",
        target_os = "macos",
        target_os = "visionos",
        target_os = "tvos"
    )
))]
#[derive(Clone, Copy)]
struct SendPtr(*const c_void);
#[cfg(all(
    feature = "metal",
    any(
        target_os = "ios",
        target_os = "macos",
        target_os = "visionos",
        target_os = "tvos"
    )
))]
unsafe impl Send for SendPtr {}

#[cfg(all(
    feature = "metal",
    any(
        target_os = "ios",
        target_os = "macos",
        target_os = "visionos",
        target_os = "tvos"
    )
))]
struct SendRetained<T: ?Sized>(objc2::rc::Retained<T>);
#[cfg(all(
    feature = "metal",
    any(
        target_os = "ios",
        target_os = "macos",
        target_os = "visionos",
        target_os = "tvos"
    )
))]
unsafe impl<T: ?Sized> Send for SendRetained<T> {}

/// The 2D canvas copied on the GPU, with no readback: its queue blits it into a new texture and
/// signals an `MTLEvent` that wgpu's queue waits on before sampling it. `false` leaves the copy
/// to the readback path.
#[cfg(all(
    feature = "metal",
    any(
        target_os = "ios",
        target_os = "macos",
        target_os = "visionos",
        target_os = "tvos"
    )
))]
unsafe fn copy_context_on_gpu(
    queue: &CanvasGPUQueue,
    copy: &CanvasImageCopyCanvasRenderingContext2D,
    destination: &CanvasImageCopyTexture,
    size: CanvasExtent3d,
) -> bool {
    use objc2::rc::Retained;
    use objc2::runtime::ProtocolObject;
    use objc2_metal::{
        MTLCommandBuffer, MTLCommandQueue, MTLDevice, MTLPixelFormat, MTLStorageMode,
        MTLTextureDescriptor, MTLTextureUsage,
    };

    let destination_texture = &(*destination.texture).texture;
    if !destination_texture
        .descriptor()
        .usage
        .contains(wgt::TextureUsages::RENDER_ATTACHMENT)
    {
        return false;
    }
    let size: wgt::Extent3d = size.into();
    if size.width == 0 || size.height == 0 {
        return false;
    }

    let device = {
        let Some(hal_device) = Arc::clone(&queue.device_id).as_hal::<wgpu_hal::api::Metal>()
        else {
            return false;
        };
        Retained::retain(Retained::as_ptr(hal_device.raw_device()) as *mut ProtocolObject<dyn MTLDevice>)
    };
    let Some(device) = device else {
        return false;
    };

    // One event per copy: canvases signal from their own queues, in no set order.
    let Some(event) = device.newEvent() else {
        return false;
    };
    let value = 1;

    let context = &mut *(copy.source as *mut crate::c2d::CanvasRenderingContext2D);
    if context.metal_device() != Retained::as_ptr(&device) as usize {
        return false;
    }
    let (width, height) = context.get_context().dimensions();
    let (width, height) = (width as u32, height as u32);
    if width == 0 || height == 0 || copy.origin.x + size.width > width || copy.origin.y + size.height > height {
        return false;
    }
    let descriptor = MTLTextureDescriptor::texture2DDescriptorWithPixelFormat_width_height_mipmapped(
        MTLPixelFormat::BGRA8Unorm,
        width as usize,
        height as usize,
        false,
    );
    descriptor.setUsage(MTLTextureUsage::ShaderRead);
    descriptor.setStorageMode(MTLStorageMode::Private);
    let Some(texture) = device.newTextureWithDescriptor(&descriptor) else {
        return false;
    };

    // Not waited for: wgpu's queue waits on the event instead.
    let target = SendPtr(Retained::as_ptr(&texture) as *const c_void);
    let signal = SendPtr(Retained::as_ptr(&event) as *const c_void);
    let (keep_texture, keep_event) = (SendRetained(texture.clone()), SendRetained(event.clone()));
    context.post_to_pixels_source(move |context| {
        let (target, signal) = (target, signal);
        context.copy_to_metal_texture(target.0, signal.0, value, false);
        drop((keep_texture, keep_event));
    });

    // Queued work goes first; then wgpu's queue waits for the copy before anything after it.
    super::gpu_device::timeline_of(&queue.error_sink).drain();
    {
        let Some(hal_queue) = Arc::clone(&queue.queue.id).as_hal::<wgpu_hal::api::Metal>() else {
            return false;
        };
        let Some(command_buffer) = hal_queue.as_raw().commandBuffer() else {
            return false;
        };
        command_buffer.encodeWaitForEvent_value(&event, value);
        command_buffer.commit();
    }

    let source = super::gpu_native_texture::import_platform_texture(
        &queue.device_id,
        Retained::as_ptr(&texture) as *mut c_void,
        width,
        height,
    );

    // Skia's surface is premultiplied.
    let copied = source.is_some_and(|source| {
        super::gpu_native_texture::blit_texture_with(
            queue,
            &source,
            width,
            height,
            copy.origin.x,
            copy.origin.y,
            copy.flip_y,
            !copy.premultiplied_alpha,
            destination_texture,
            destination.mip_level,
            destination.origin.z,
            (destination.origin.x, destination.origin.y),
            size,
        )
    });

    // Metal may not retain an event a command buffer waits on.
    let keep_event = SendRetained(event);
    queue
        .queue
        .id
        .on_submitted_work_done(Box::new(move || drop(keep_event)));
    copied
}

#[no_mangle]
pub unsafe extern "C" fn canvas_native_webgpu_queue_copy_image_asset_to_texture(
    queue: *const CanvasGPUQueue,
    source: *const CanvasImageCopyImageAsset,
    destination: *const CanvasImageCopyTexture,
    size: *const CanvasExtent3d,
) {
    if source.is_null() {
        return;
    }

    let source = &*source;
    if source.source.is_null() {
        return;
    }
    let image_asset = &*source.source;
    image_asset.with_bytes_dimension(|bytes, dimension| {
        let mut ext_source = CanvasImageCopyExternalImage {
            source: bytes.as_ptr(),
            source_size: bytes.len(),
            origin: source.origin,
            flip_y: source.flip_y,
            width: dimension.0,
            height: dimension.1,
        };

        {
            let destination = &*destination;
            let texture = &*destination.texture;
            match texture.format {
                CanvasGPUTextureFormat::Bgra8Unorm | CanvasGPUTextureFormat::Bgra8UnormSrgb => {
                    let mut bytes = bytes.to_vec();
                    canvas_core::image_asset::ImageAsset::rgba_to_bgra_in_place(
                        bytes.as_mut_slice(),
                    );

                    ext_source.source = bytes.as_ptr();

                    canvas_native_webgpu_queue_copy_external_image_to_texture(
                        queue,
                        &ext_source,
                        destination,
                        size,
                    );
                }
                _ => {
                    canvas_native_webgpu_queue_copy_external_image_to_texture(
                        queue,
                        &ext_source,
                        destination,
                        size,
                    );
                }
            }
        }
    });
}

#[no_mangle]
pub unsafe extern "C" fn canvas_native_webgpu_queue_copy_external_image_to_texture(
    queue: *const CanvasGPUQueue,
    source: *const CanvasImageCopyExternalImage,
    destination: *const CanvasImageCopyTexture,
    size: *const CanvasExtent3d,
) {
    if queue.is_null() || source.is_null() || destination.is_null() || size.is_null() {
        return;
    }

    let queue = &*queue;
    // Runs here, not queued: wait for the queued work it must follow.
    super::gpu_device::timeline_of(&queue.error_sink).drain();

    let source = &*source;

    if source.source.is_null() || source.source_size == 0 || source.width == 0 || source.height == 0
    {
        return;
    }

    let destination = &*destination;

    let destination_texture = &*destination.texture;

    let destination_texture_id = Arc::clone(&destination_texture.texture);

    let size = *size;

    let size: wgt::Extent3d = size.into();

    let data = std::slice::from_raw_parts(source.source, source.source_size);

    let mut bpp = 0usize;
    if source.width != 0 && source.height != 0 {
        bpp = data.len() / (source.width as usize * source.height as usize);
    }

    let destination = wgt::TexelCopyTextureInfo {
        texture: destination_texture_id,
        mip_level: destination.mip_level,
        origin: destination.origin.into(),
        aspect: destination.aspect.into(),
    };

    // RGBA8, the whole image, not flipped: straight from the caller's buffer. (write_texture has
    // no row alignment requirement, unlike buffer-to-texture copies.)
    if bpp == 4
        && !source.flip_y
        && source.origin.x == 0
        && source.origin.y == 0
        && size.width == source.width
        && size.height == source.height
    {
        let data_layout = wgt::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(source.width * 4),
            rows_per_image: Some(source.height),
        };
        queue.queue.id.write_texture(destination, data, &data_layout, &size);
        return;
    }

    // Otherwise as RGBA8 rows (`bytes_per_row` apart), then the `origin` / `size` window of the
    // image, flipped first when `flip_y`, packed tightly. Texels outside the image stay zero.
    let (upload_data, bytes_per_row) = prepare_external_image_upload_reuse(data, source.width, source.height);
    let src_bpr = bytes_per_row as usize;
    let (out_w, out_h) = (size.width as usize, size.height as usize);
    let mut packed = vec![0u8; out_w * out_h * 4];
    let copy_w = (source.width.saturating_sub(source.origin.x) as usize).min(out_w);
    for row in 0..out_h {
        let image_row = source.origin.y as usize + row;
        if image_row >= source.height as usize || copy_w == 0 {
            break;
        }
        let src_row = if source.flip_y {
            source.height as usize - 1 - image_row
        } else {
            image_row
        };
        let src_start = src_row * src_bpr + source.origin.x as usize * 4;
        let dst_start = row * out_w * 4;
        if src_start + copy_w * 4 > upload_data.len() {
            break;
        }
        packed[dst_start..dst_start + copy_w * 4].copy_from_slice(&upload_data[src_start..src_start + copy_w * 4]);
    }
    give_back_upload_buf(upload_data);

    let data_layout = wgt::TexelCopyBufferLayout {
        offset: 0,
        bytes_per_row: Some(size.width * 4),
        rows_per_image: Some(size.height),
    };
    queue.queue.id.write_texture(destination, packed.as_slice(), &data_layout, &size);
}

#[no_mangle]
pub unsafe extern "C" fn canvas_native_webgpu_queue_copy_gpu_context_to_texture(
    queue: *const CanvasGPUQueue,
    source: *const CanvasImageCopyGPUContext,
    destination: *const CanvasImageCopyTexture,
    size: *const CanvasExtent3d,
) {
    if queue.is_null() || source.is_null() || destination.is_null() || size.is_null() {
        return;
    }

    let source = &*source;
    let destination = &*destination;

    if source.source.is_null() || destination.texture.is_null() {
        return;
    }
    let context =
        &mut *(source.source as *mut crate::webgpu::gpu_canvas_context::CanvasGPUCanvasContext);

    let mut texture = None;
    if let Some(current_texture) = context.current_texture.lock().as_ref() {
        texture = Some(Arc::clone(&current_texture.texture));
    } else if let Some((frame, _, _)) = crate::webgpu::gpu_canvas_context::last_frame(context) {
        texture = Some(frame);
    }

    if let Some(texture) = texture {
        let queue = &*queue;
        // Runs here, not queued: wait for the queued work it must follow.
        super::gpu_device::timeline_of(&queue.error_sink).drain();

        if let Some(data) = context.data.lock().as_ref() {
            let label = Cow::Borrowed("copyExternalImageToTexture:Encoder");
            let encoder = data.device.device.create_command_encoder(
                &wgt::CommandEncoderDescriptor {
                    label: wgpu_core::Label::from(label),
                },
            );

            let source = wgt::TexelCopyTextureInfo {
                texture,
                mip_level: data.texture_data.mip_level_count,
                origin: wgt::Origin3d {
                    x: source.origin.x,
                    y: source.origin.y,
                    z: 0,
                },
                aspect: Default::default(),
            };
            let destination_texture = unsafe { &*destination.texture };
            let dest = wgt::TexelCopyTextureInfo {
                texture: Arc::clone(&destination_texture.texture),
                mip_level: destination.mip_level,
                origin: destination.origin.into(),
                aspect: destination.aspect.into(),
            };

            let size = *size;

            let size: wgt::Extent3d = size.into();

            encoder.copy_texture_to_texture(&source, &dest, &size);

            // Submit, or the copy is recorded and dropped.
            let command_buffer = encoder.finish(&wgt::CommandBufferDescriptor {
                label: Some(Cow::Borrowed("copyGPUContextToTexture:CommandBuffer")),
            });

            queue.queue.id.submit(&[command_buffer]);
        }
    }
}

#[no_mangle]
pub unsafe extern "C" fn canvas_native_webgpu_queue_on_submitted_work_done(
    queue: *const CanvasGPUQueue,
    callback: extern "C" fn(*mut c_char, *mut c_void),
    callback_data: *mut c_void,
) {
    if queue.is_null() {
        return;
    }

    let queue = &*queue;

    let func = callback as i64;
    let data = callback_data as i64;
    let done = Box::new(move || {
        let callback: fn(*mut c_char, *mut c_void) = std::mem::transmute(func as *mut c_void);
        let callback_data = data as *mut c_void;
        callback(std::ptr::null_mut(), callback_data);
    });

    // Registered on the queue thread, after the submits queued before it.
    let target = Arc::clone(&queue.queue);
    super::gpu_device::timeline_of(&queue.error_sink)
        .get()
        .enqueue(Box::new(move || {
            super::queue_thread::flush_pending_submit();
            target.id.on_submitted_work_done(done);
            // The closure only runs when the device is polled; without a frame loop
            // (compute-only, headless) nothing else would.
            super::gpu_buffer::poll_mappings(Arc::clone(&target.instance));
        }));
}

#[no_mangle]
pub unsafe extern "C" fn canvas_native_webgpu_queue_submit(
    queue: *const CanvasGPUQueue,
    command_buffers: *const *const CanvasGPUCommandBuffer,
    command_buffers_size: usize,
) {
    if queue.is_null() || command_buffers.is_null() || command_buffers_size == 0 {
        return;
    }

    let queue = &*queue;

    let buffers = std::slice::from_raw_parts(command_buffers, command_buffers_size)
        .iter()
        .map(|&buffer| {
            (*buffer)
                .open
                .store(false, std::sync::atomic::Ordering::SeqCst);
            Arc::increment_strong_count(buffer);
            Arc::from_raw(buffer)
        })
        .collect::<Vec<_>>();

    let target = Arc::clone(&queue.queue);
    let scopes = super::gpu_device::scopes_of(&queue.error_sink);
    super::gpu_device::timeline_of(&queue.error_sink)
        .get()
        .enqueue(Box::new(move || {
            let command_buffers = buffers
                .iter()
                .map(|buffer| buffer.command_buffer())
                .collect::<Vec<_>>();
            super::queue_thread::defer_submit(Arc::clone(&target.id), scopes, command_buffers);
        }));
}

enum WritePayload {
    Inline([u8; 128], u8),
    Heap(Vec<u8>),
}

impl WritePayload {
    fn from_aligned(data: &[u8]) -> Self {
        const ALIGNMENT: usize = wgt::COPY_BUFFER_ALIGNMENT as usize;
        let aligned_len = (data.len() + ALIGNMENT - 1) & !(ALIGNMENT - 1);
        if aligned_len <= 128 {
            let mut inline = [0u8; 128];
            inline[..data.len()].copy_from_slice(data);
            Self::Inline(inline, aligned_len as u8)
        } else {
            let mut bytes = Vec::with_capacity(aligned_len);
            bytes.extend_from_slice(data);
            bytes.resize(aligned_len, 0);
            Self::Heap(bytes)
        }
    }

    fn as_slice(&self) -> &[u8] {
        match self {
            Self::Inline(bytes, len) => &bytes[..*len as usize],
            Self::Heap(bytes) => bytes.as_slice(),
        }
    }
}

unsafe fn write_buffer_size(
    queue: *const CanvasGPUQueue,
    buffer: *const CanvasGPUBuffer,
    buffer_offset: u64,
    data: *const u8,
    data_size: usize,
    data_offset: usize,
    size: Option<usize>,
) {
    if queue.is_null() || buffer.is_null() || data.is_null() || data_size == 0 {
        return;
    }

    let queue = &*queue;

    let buffer = &*buffer;
    let buffer_id = Arc::clone(&buffer.buffer);

    let data = std::slice::from_raw_parts(data, data_size);

    let data = match size {
        Some(size) => &data[data_offset..(data_offset + size)],
        None => &data[data_offset..],
    };

    // The page may reuse `data` once this returns, so the queue thread gets a copy.
    let payload = WritePayload::from_aligned(data);

    let target = Arc::clone(&queue.queue);
    let scopes = super::gpu_device::scopes_of(&queue.error_sink);
    super::gpu_device::timeline_of(&queue.error_sink)
        .get()
        .record(Box::new(move || {
            // `wgpu-core` executes `pending_writes` ahead of the next `Queue::submit`, so flush
            // any deferred submits before staging this write.
            super::queue_thread::flush_pending_submit();
            super::queue_thread::with_scopes(&scopes, || {
                target
                    .id
                    .write_buffer(buffer_id, buffer_offset, payload.as_slice())
            });
        }));
}

#[no_mangle]
pub unsafe extern "C" fn canvas_native_webgpu_queue_write_buffer(
    queue: *const CanvasGPUQueue,
    buffer: *const CanvasGPUBuffer,
    buffer_offset: u64,
    data: *const u8,
    data_size: usize,
    data_offset: usize,
) {
    write_buffer_size(
        queue,
        buffer,
        buffer_offset,
        data,
        data_size,
        data_offset,
        None,
    );
}

#[no_mangle]
pub unsafe extern "C" fn canvas_native_webgpu_queue_write_buffer_size(
    queue: *const CanvasGPUQueue,
    buffer: *const CanvasGPUBuffer,
    buffer_offset: u64,
    data: *const u8,
    data_size: usize,
    data_offset: usize,
    size: usize,
) {
    write_buffer_size(
        queue,
        buffer,
        buffer_offset,
        data,
        data_size,
        data_offset,
        Some(size),
    )
}

#[no_mangle]
pub unsafe extern "C" fn canvas_native_webgpu_queue_write_texture(
    queue: *const CanvasGPUQueue,
    destination: *const CanvasImageCopyTexture,
    data_layout: *const CanvasImageDataLayout,
    size: *const CanvasExtent3d,
    buf: *const u8,
    buf_size: usize,
) {
    if queue.is_null() || destination.is_null() || data_layout.is_null() || buf.is_null() {
        return;
    }

    let queue = &*queue;

    let destination = &*destination;

    let destination_texture = &*destination.texture;
    let destination_texture_id = Arc::clone(&destination_texture.texture);

    let destination = wgt::TexelCopyTextureInfo {
        texture: destination_texture_id,
        mip_level: destination.mip_level,
        origin: destination.origin.into(),
        aspect: destination.aspect.into(),
    };

    let data_layout = *data_layout;

    let data_layout: wgt::TexelCopyBufferLayout = data_layout.into();

    let data = std::slice::from_raw_parts(buf, buf_size);

    let size = *size;

    let size: wgt::Extent3d = size.into();

    let bytes = data.to_vec();
    let target = Arc::clone(&queue.queue);
    let scopes = super::gpu_device::scopes_of(&queue.error_sink);
    super::gpu_device::timeline_of(&queue.error_sink)
        .get()
        .record(Box::new(move || {
            super::queue_thread::flush_pending_submit();
            super::queue_thread::with_scopes(&scopes, || {
                target.id.write_texture(destination, &bytes, &data_layout, &size)
            });
        }));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prepare_rgba_input_aligns_and_preserves_pixels() {
        let width = 3u32;
        let height = 2u32;
        // RGBA input: 4 bytes per pixel, simple pattern
        let mut data = Vec::new();
        for i in 0..(width * height) {
            data.push((i & 0xFF) as u8);
            data.push(((i + 1) & 0xFF) as u8);
            data.push(((i + 2) & 0xFF) as u8);
            data.push(0xAAu8);
        }

        let (upload, bpr) = prepare_external_image_upload(&data, width, height);
        assert_eq!(upload.len(), (bpr as usize) * (height as usize));
        assert_eq!((bpr as usize) % 256, 0);

        // Check first pixel preserved
        assert_eq!(upload[0], data[0]);
        assert_eq!(upload[1], data[1]);
        assert_eq!(upload[2], data[2]);
        assert_eq!(upload[3], data[3]);
    }

    #[test]
    fn prepare_rgb_input_expands_to_rgba() {
        let width = 4u32;
        let height = 1u32;
        // RGB: 3 bytes per pixel, colors: R,G,B increasing
        let mut data = Vec::new();
        for i in 0..(width * height) {
            data.push((i * 3 + 0) as u8);
            data.push((i * 3 + 1) as u8);
            data.push((i * 3 + 2) as u8);
        }

        let (upload, bpr) = prepare_external_image_upload(&data, width, height);
        assert_eq!(upload.len(), (bpr as usize) * (height as usize));
        // Each pixel should be expanded to 4 bytes; check first pixel
        assert_eq!(upload[0], data[0]);
        assert_eq!(upload[1], data[1]);
        assert_eq!(upload[2], data[2]);
        assert_eq!(upload[3], 0xFFu8);
    }

    #[test]
    fn prepare_gray_input_expands_to_rgba() {
        let width = 2u32;
        let height = 2u32;
        // Grayscale: 1 byte per pixel
        let data = vec![10u8, 20u8, 30u8, 40u8];
        let (upload, _bpr) = prepare_external_image_upload(&data, width, height);
        // First pixel
        assert_eq!(upload[0], 10u8);
        assert_eq!(upload[1], 10u8);
        assert_eq!(upload[2], 10u8);
        assert_eq!(upload[3], 0xFFu8);
        // Second pixel
        assert_eq!(upload[4], 20u8);
    }

    #[test]
    fn write_payload_inlines_up_to_128_bytes_with_alignment() {
        let empty = WritePayload::from_aligned(&[]);
        assert!(matches!(empty, WritePayload::Inline(_, 0)));
        assert_eq!(empty.as_slice(), &[]);

        let small = [1u8, 2, 3, 4, 5];
        let small_payload = WritePayload::from_aligned(&small);
        assert!(matches!(small_payload, WritePayload::Inline(_, 8)));
        assert_eq!(small_payload.as_slice(), &[1, 2, 3, 4, 5, 0, 0, 0]);

        let boundary = [0x5Au8; 128];
        let boundary_payload = WritePayload::from_aligned(&boundary);
        assert!(matches!(boundary_payload, WritePayload::Inline(_, 128)));
        assert_eq!(boundary_payload.as_slice(), &boundary);

        let large = [0x33u8; 129];
        let large_payload = WritePayload::from_aligned(&large);
        assert!(matches!(large_payload, WritePayload::Heap(_)));
        assert_eq!(large_payload.as_slice().len(), 132);
        assert_eq!(&large_payload.as_slice()[..129], &large);
        assert_eq!(&large_payload.as_slice()[129..], &[0, 0, 0]);
    }
}
