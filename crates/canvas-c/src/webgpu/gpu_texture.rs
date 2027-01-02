use std::borrow::Cow;
use std::os::raw::c_char;
use std::sync::Arc;

use crate::webgpu::enums::SurfaceGetCurrentTextureStatus;
//use wgpu_core::gfx_select;
use crate::webgpu::prelude::{label_to_ptr, ptr_into_label};

use super::{
    enums::{
        CanvasGPUTextureFormat, CanvasOptionalGPUTextureFormat, CanvasOptionalTextureViewDimension,
        CanvasTextureDimension,
    },
    gpu::CanvasWebGPUInstance,
    gpu_texture_view::CanvasGPUTextureView,
    structs::CanvasImageSubresourceRange,
};

#[derive(Clone)]
pub struct CanvasGPUTexture {
    pub(crate) label: Option<Cow<'static, str>>,
    pub(crate) instance: Arc<CanvasWebGPUInstance>,
    pub(crate) texture: Arc<wgpu_core::resource::Texture>,
    pub(crate) surface_id: Option<Arc<wgpu_core::instance::Surface>>,
    #[allow(dead_code)]
    pub(crate) owned: bool,
    pub(crate) depth_or_array_layers: u32,
    pub(crate) dimension: CanvasTextureDimension,
    pub(crate) format: CanvasGPUTextureFormat,
    pub(crate) mipLevelCount: u32,
    pub(crate) sampleCount: u32,
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) usage: u32,
    pub(crate) error_sink: super::gpu_device::ErrorSink,
    pub(crate) suboptimal: bool,
    pub(crate) status: SurfaceGetCurrentTextureStatus,
    pub(crate) has_surface_presented: Arc<std::sync::atomic::AtomicBool>,
}

impl Drop for CanvasGPUTexture {
    fn drop(&mut self) {
        if std::thread::panicking() {
            return;
        }
        // Releasing the texture itself is the Arc going out of scope with this
        // struct. What still has to happen by hand is handing an acquired but
        // never presented swapchain image back to the surface.
        if let Some(surface) = self.surface_id.take() {
            let has_surface_presented = self
                .has_surface_presented
                .load(std::sync::atomic::Ordering::SeqCst);

            if !has_surface_presented {
                if let Err(cause) = surface.discard() {
                    log::warn!("surface discard failed: {cause:?}");
                }
            }
        }
    }
}

#[repr(C)]
#[derive(Debug)]
pub struct CanvasCreateTextureViewDescriptor {
    pub label: *const c_char,
    pub format: CanvasOptionalGPUTextureFormat,
    pub dimension: CanvasOptionalTextureViewDimension,
    pub range: *const CanvasImageSubresourceRange,
    pub usage: u32
}

#[no_mangle]
pub unsafe extern "C" fn canvas_native_webgpu_texture_get_status(
    texture: *const CanvasGPUTexture,
) -> SurfaceGetCurrentTextureStatus {
    assert!(!texture.is_null());
    let texture = &*texture;
    texture.status
}

#[no_mangle]
pub unsafe extern "C" fn canvas_native_webgpu_texture_get_suboptimal(
    texture: *const CanvasGPUTexture,
) -> bool {
    assert!(!texture.is_null());
    let texture = &*texture;
    texture.suboptimal
}

#[no_mangle]
pub unsafe extern "C" fn canvas_native_webgpu_texture_get_label(
    texture: *const CanvasGPUTexture,
) -> *mut c_char {
    if texture.is_null() {
        return std::ptr::null_mut();
    }

    let texture = &*texture;
    label_to_ptr(texture.label.clone())
}

#[no_mangle]
pub unsafe extern "C" fn canvas_native_webgpu_texture_reference(texture: *const CanvasGPUTexture) {
    if texture.is_null() {
        return;
    }
    Arc::increment_strong_count(texture);
}

#[no_mangle]
pub unsafe extern "C" fn canvas_native_webgpu_texture_release(texture: *const CanvasGPUTexture) {
    if texture.is_null() {
        return;
    }
    Arc::decrement_strong_count(texture);
}

#[no_mangle]
pub unsafe extern "C" fn canvas_native_webgpu_texture_create_texture_view(
    texture: *const CanvasGPUTexture,
    descriptor: *const CanvasCreateTextureViewDescriptor,
) -> *const CanvasGPUTextureView {
    if texture.is_null() {
        return std::ptr::null_mut();
    }
    let texture = unsafe { &*texture };

    let desc = if descriptor.is_null() {
        wgpu_core::resource::TextureViewDescriptor::default()
    } else {
        let descriptor = &*descriptor;

        let label = ptr_into_label(descriptor.label);

        let range = *descriptor.range;

        wgpu_core::resource::TextureViewDescriptor {
            swizzle: Default::default(),
            label,
            format: descriptor.format.into(),
            dimension: descriptor.dimension.into(),
            usage: None,
            range: range.into(),
        }
    };

    let texture_view = texture.texture.create_view(&desc);
Arc::into_raw(Arc::new(CanvasGPUTextureView {
        label: desc.label,
        instance: texture.instance.clone(),
        texture_view,
    }))
}

impl CanvasGPUTexture {
    /// About how much GPU memory the texture takes, in bytes.
    pub fn memory_size(&self) -> u64 {
        let size = wgt::TextureDescriptor {
            label: (),
            size: wgt::Extent3d {
                width: self.width,
                height: self.height,
                depth_or_array_layers: self.depth_or_array_layers,
            },
            mip_level_count: self.mipLevelCount,
            sample_count: self.sampleCount,
            dimension: self.dimension.into(),
            format: self.format.into(),
            usage: wgt::TextureUsages::empty(),
            view_formats: (),
            texture_binding_view_dimension: None,
        }
        .theoretical_memory_footprint();
        size.saturating_mul(self.sampleCount as u64)
    }
}

#[no_mangle]
pub extern "C" fn canvas_native_webgpu_texture_get_depth_or_array_layers(
    texture: *const CanvasGPUTexture,
) -> u32 {
    if texture.is_null() {
        return 0;
    }
    let texture = unsafe { &*texture };
    texture.depth_or_array_layers
}

#[no_mangle]
pub extern "C" fn canvas_native_webgpu_texture_get_width(texture: *const CanvasGPUTexture) -> u32 {
    if texture.is_null() {
        return 0;
    }
    let texture = unsafe { &*texture };
    texture.width
}

#[no_mangle]
pub extern "C" fn canvas_native_webgpu_texture_get_height(texture: *const CanvasGPUTexture) -> u32 {
    if texture.is_null() {
        return 0;
    }
    let texture = unsafe { &*texture };
    texture.height
}

#[no_mangle]
pub extern "C" fn canvas_native_webgpu_texture_get_dimension(
    texture: *const CanvasGPUTexture,
) -> CanvasTextureDimension {
    if texture.is_null() {
        return CanvasTextureDimension::D2;
    }
    let texture = unsafe { &*texture };
    texture.dimension
}

#[no_mangle]
pub extern "C" fn canvas_native_webgpu_texture_get_format(
    texture: *const CanvasGPUTexture,
) -> CanvasGPUTextureFormat {
    if texture.is_null() {
        #[cfg(any(target_os = "ios", target_os = "macos", target_os = "visionos", target_os = "tvos"))]
        return CanvasGPUTextureFormat::Bgra8Unorm;

        #[cfg(not(any(target_os = "ios", target_os = "macos", target_os = "visionos", target_os = "tvos")))]
        return CanvasGPUTextureFormat::Rgba8Unorm;
    }
    let texture = unsafe { &*texture };
    texture.format
}

#[no_mangle]
pub extern "C" fn canvas_native_webgpu_texture_get_usage(texture: *const CanvasGPUTexture) -> u32 {
    if texture.is_null() {
        return 0;
    }
    let texture = unsafe { &*texture };
    texture.usage
}

#[no_mangle]
pub extern "C" fn canvas_native_webgpu_texture_get_mip_level_count(
    texture: *const CanvasGPUTexture,
) -> u32 {
    if texture.is_null() {
        return 0;
    }
    let texture = unsafe { &*texture };
    texture.mipLevelCount
}

#[no_mangle]
pub extern "C" fn canvas_native_webgpu_texture_get_sample_count(
    texture: *const CanvasGPUTexture,
) -> u32 {
    if texture.is_null() {
        return 0;
    }
    let texture = unsafe { &*texture };
    texture.sampleCount
}

#[no_mangle]
pub extern "C" fn canvas_native_webgpu_texture_destroy(texture: *const CanvasGPUTexture) {
    if texture.is_null() {
        return;
    }
    let texture = unsafe { &*texture };

    // After the queued work that may still use it.
    let target = Arc::clone(&texture.texture);
    super::gpu_device::timeline_of(&texture.error_sink)
        .get()
        .record(Box::new(move || target.destroy()));
}
