use std::borrow::Cow;
use std::collections::BTreeMap;
use std::sync::Arc;

use canvas_webxr::graphics::{XrGraphicsContext, XrGraphicsDevice};
use canvas_webxr::types::{XrColorFormat, XrSwapchainInfo};
use wgpu_core::device::Device;
use wgpu_core::resource::Texture;

use super::enums::{CanvasTextureDimension, SurfaceGetCurrentTextureStatus};
use super::gpu::CanvasWebGPUInstance;
use super::gpu_device::{timeline_of, CanvasGPUDevice, ErrorSink};
use super::gpu_queue::QueueId;
use super::gpu_texture::CanvasGPUTexture;
use super::queue_thread::{with_scopes, ScopeSlot, ScopeSnapshot};

/// Not the `CanvasGPUDevice`: dropping that calls into JS, and this can go with the XR runtime
/// locked.
#[derive(Clone)]
pub(crate) struct XrGpuDevice {
    instance: Arc<CanvasWebGPUInstance>,
    device: Arc<Device>,
    queue: Arc<QueueId>,
    error_sink: ErrorSink,
}

struct Swapchain {
    device: XrGpuDevice,
    /// The runtime's. An emulated headset has none.
    images: Vec<u64>,
    descriptor: wgpu_core::resource::TextureDescriptor<'static>,
    current: Option<Arc<Texture>>,
}

static SWAPCHAINS: parking_lot::Mutex<BTreeMap<u32, Swapchain>> =
    parking_lot::Mutex::new(BTreeMap::new());

fn descriptor(
    info: &XrSwapchainInfo,
    format: XrColorFormat,
    usage: u32,
) -> wgpu_core::resource::TextureDescriptor<'static> {
    use wgt::TextureFormat as Format;
    let (format, view_formats) = match format {
        XrColorFormat::Rgba8Unorm => (Format::Rgba8Unorm, vec![Format::Rgba8UnormSrgb]),
        XrColorFormat::Bgra8Unorm => (Format::Bgra8Unorm, vec![Format::Bgra8UnormSrgb]),
        XrColorFormat::Rgba16Float => (Format::Rgba16Float, Vec::new()),
    };
    wgpu_core::resource::TextureDescriptor {
        label: Some(Cow::Borrowed("XRProjectionLayer")),
        size: wgt::Extent3d {
            width: info.width,
            height: info.height,
            depth_or_array_layers: info.layers,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgt::TextureDimension::D2,
        format,
        usage: wgt::TextureUsages::from_bits_truncate(usage),
        view_formats,
        texture_binding_view_dimension: None,
    }
}

impl XrGpuDevice {
    pub(crate) fn new(device: &CanvasGPUDevice) -> Self {
        Self {
            instance: Arc::clone(&device.instance),
            device: Arc::clone(&device.device),
            queue: Arc::clone(&device.queue.queue),
            error_sink: Arc::clone(&device.error_sink),
        }
    }

    pub(crate) fn add_swapchain(
        self,
        info: &XrSwapchainInfo,
        images: Vec<u64>,
        format: XrColorFormat,
        usage: u32,
    ) {
        SWAPCHAINS.lock().insert(
            info.swapchain_id,
            Swapchain {
                descriptor: descriptor(info, format, usage),
                device: self,
                images,
                current: None,
            },
        );
    }

    /// `image`, in the state the runtime hands it over: that of a colour attachment.
    fn wrap(
        &self,
        image: u64,
        desc: &wgpu_core::resource::TextureDescriptor<'static>,
    ) -> Option<Arc<Texture>> {
        #[cfg(any(target_os = "linux", target_os = "android"))]
        let texture = {
            use ash::vk::Handle;
            let hal = unsafe { Arc::clone(&self.device).as_hal::<wgpu_hal::api::Vulkan>() }?;
            let hal_desc = wgpu_hal::TextureDescriptor {
                label: None,
                size: desc.size,
                mip_level_count: desc.mip_level_count,
                sample_count: desc.sample_count,
                dimension: desc.dimension,
                format: desc.format,
                usage: wgt::TextureUses::COLOR_TARGET,
                memory_flags: wgpu_hal::MemoryFlags::empty(),
                view_formats: desc.view_formats.clone(),
                texture_binding_view_dimension: None,
            };
            unsafe {
                hal.texture_from_raw(
                    ash::vk::Image::from_raw(image),
                    &hal_desc,
                    // With a callback, wgpu leaves the image to its owner.
                    Some(Box::new(|| {})),
                    wgpu_hal::vulkan::TextureMemory::External,
                )
            }
        };
        #[cfg(target_os = "windows")]
        let texture = {
            use windows::core::Interface;
            use windows::Win32::Graphics::Direct3D12::ID3D12Resource;
            let image = image as *mut std::ffi::c_void;
            let resource = unsafe { ID3D12Resource::from_raw_borrowed(&image) }?;
            unsafe {
                wgpu_hal::dx12::Device::texture_from_raw(
                    resource.clone(),
                    desc.format,
                    desc.dimension,
                    desc.size,
                    desc.mip_level_count,
                    desc.sample_count,
                    None,
                )
            }
        };
        #[cfg(target_vendor = "apple")]
        let texture = {
            use objc2::rc::Retained;
            use objc2::runtime::ProtocolObject;
            use objc2_metal::MTLTexture;
            let image = image as *mut ProtocolObject<dyn MTLTexture>;
            let raw = unsafe { Retained::retain(image) }?;
            let raw_type = raw.textureType();
            unsafe {
                wgpu_hal::metal::Device::texture_from_raw(
                    raw,
                    desc.format,
                    raw_type,
                    desc.size.depth_or_array_layers,
                    desc.mip_level_count,
                    wgpu_hal::CopyExtent {
                        width: desc.size.width,
                        height: desc.size.height,
                        depth: 1,
                    },
                    None,
                )
            }
        };
        let (texture, error) = unsafe {
            self.device.create_texture_from_hal(
                Box::new(texture),
                desc,
                wgt::TextureUses::COLOR_TARGET,
                true,
            )
        };
        if let Some(error) = &error {
            log::error!("canvas: could not wrap an XR image: {error:?}");
        }
        error.is_none().then_some(texture)
    }

    /// The state the runtime wants its image back in.
    fn restore(&self, texture: &Arc<Texture>) {
        let encoder = self
            .device
            .create_command_encoder(&wgt::CommandEncoderDescriptor { label: None });
        encoder.transition_resources(
            std::iter::empty(),
            std::iter::once(wgt::TextureTransition {
                texture: Arc::clone(texture),
                selector: None,
                state: wgt::TextureUses::COLOR_TARGET,
            }),
        );
        let commands = encoder.finish(&wgt::CommandBufferDescriptor { label: None });
        self.queue.id.submit(&[commands]);
    }
}

/// The texture to draw into this frame, the same one all frame. `image` counts from 1.
pub(crate) fn frame_texture(swapchain: u32, image: u32) -> Option<CanvasGPUTexture> {
    let (device, desc, raw, current) = {
        let swapchains = SWAPCHAINS.lock();
        let swapchain = swapchains.get(&swapchain)?;
        let raw = match swapchain.images.as_slice() {
            [] => None,
            images => Some(*images.get(image.checked_sub(1)? as usize)?),
        };
        (
            swapchain.device.clone(),
            swapchain.descriptor.clone(),
            raw,
            swapchain.current.clone(),
        )
    };
    // Unlocked: an error here goes to JS, which may come back.
    let texture = match (current, raw) {
        (Some(texture), _) => texture,
        (None, Some(raw)) => device.wrap(raw, &desc)?,
        (None, None) => device.device.create_texture(&desc),
    };
    SWAPCHAINS.lock().get_mut(&swapchain)?.current = Some(Arc::clone(&texture));
    Some(CanvasGPUTexture {
        label: desc.label,
        instance: device.instance,
        texture,
        surface_id: None,
        owned: false,
        depth_or_array_layers: desc.size.depth_or_array_layers,
        dimension: CanvasTextureDimension::D2,
        format: desc.format.into(),
        mipLevelCount: 1,
        sampleCount: 1,
        width: desc.size.width,
        height: desc.size.height,
        usage: desc.usage.bits(),
        error_sink: device.error_sink,
        suboptimal: false,
        status: SurfaceGetCurrentTextureStatus::Success,
        has_surface_presented: Arc::default(),
    })
}

impl XrGraphicsContext for XrGpuDevice {
    fn device(&self) -> XrGraphicsDevice {
        #[cfg(any(target_os = "linux", target_os = "android"))]
        if let Some(hal) = unsafe { Arc::clone(&self.device).as_hal::<wgpu_hal::api::Vulkan>() } {
            use ash::vk::Handle;
            return XrGraphicsDevice::Vulkan {
                instance: hal.shared_instance().raw_instance().handle().as_raw() as _,
                physical_device: hal.raw_physical_device().as_raw() as _,
                device: hal.raw_device().handle().as_raw() as _,
                queue_family: hal.queue_family_index(),
                queue: hal.queue_index(),
            };
        }
        #[cfg(target_os = "windows")]
        if let Some(hal) = unsafe { Arc::clone(&self.device).as_hal::<wgpu_hal::api::Dx12>() } {
            use windows::core::Interface;
            return XrGraphicsDevice::D3D12 {
                device: hal.raw_device().as_raw(),
                queue: hal.raw_queue().as_raw(),
            };
        }
        #[cfg(target_vendor = "apple")]
        if let Some(hal) = unsafe { Arc::clone(&self.queue.id).as_hal::<wgpu_hal::api::Metal>() } {
            return XrGraphicsDevice::Metal {
                queue: hal.as_raw() as *const _ as *mut _,
            };
        }
        XrGraphicsDevice::Unshared
    }

    fn id(&self) -> usize {
        Arc::as_ptr(&self.device) as usize
    }

    fn call(&self, call: &mut dyn FnMut()) {
        timeline_of(&self.error_sink).get().run(call);
    }

    fn image_ready(&self, swapchain: u32, raw: u64) {
        if let Some(swapchain) = SWAPCHAINS.lock().get_mut(&swapchain) {
            swapchain.images = vec![raw];
        }
    }

    fn image_drawn(&self, swapchain: u32, _image: usize) {
        let (texture, restore) = {
            let mut swapchains = SWAPCHAINS.lock();
            let Some(swapchain) = swapchains.get_mut(&swapchain) else {
                return;
            };
            let Some(texture) = swapchain.current.take() else {
                return;
            };
            // Only ever a colour attachment otherwise.
            let other_uses = swapchain.descriptor.usage != wgt::TextureUsages::RENDER_ATTACHMENT;
            (texture, other_uses && !swapchain.images.is_empty())
        };
        let device = self.clone();
        timeline_of(&self.error_sink).get().push(Box::new(move || {
            if restore {
                // Fails if the page destroyed the texture, which is not an error of its own.
                let ignored = ScopeSlot::new(wgt::error::ErrorFilter::Validation);
                with_scopes(&ScopeSnapshot(vec![ignored]), || device.restore(&texture));
            }
            texture.destroy();
        }));
    }

    fn images_expired(&self, swapchain: u32) {
        self.image_drawn(swapchain, 0);
        SWAPCHAINS.lock().remove(&swapchain);
        self.call(&mut || {
            if let Err(error) = self.device.poll(wgt::PollType::wait_indefinitely()) {
                log::error!("canvas: waiting for XR images failed: {error:?}");
            }
        });
    }
}

/// The adapter of the headset's GPU, and the device extensions the headset needs.
pub(crate) type HeadsetAdapter = (
    Arc<wgpu_core::instance::Adapter>,
    Vec<&'static std::ffi::CStr>,
);

/// None without a headset, when any adapter will do. Some(None) if WebGPU can't use its GPU.
pub(crate) fn headset_adapter(
    instance: &Arc<wgpu_core::instance::Instance>,
) -> Option<Option<HeadsetAdapter>> {
    #[cfg(any(target_os = "linux", target_os = "android"))]
    {
        use ash::vk::Handle;
        let raw = {
            let hal = unsafe { instance.as_hal::<wgpu_hal::api::Vulkan>() }?;
            hal.shared_instance().raw_instance().handle().as_raw()
        };
        let headset = canvas_webxr::runtime().lock().vulkan_device(raw as _)?;
        let adapter = instance
            .enumerate_adapters(wgt::Backends::VULKAN, false)
            .into_iter()
            .find(|adapter| {
                unsafe { Arc::clone(adapter).as_hal::<wgpu_hal::api::Vulkan>() }.is_some_and(
                    |hal| hal.raw_physical_device().as_raw() == headset.physical_device as u64,
                )
            });
        // wgpu-hal takes extension names that live forever.
        let extensions = headset
            .extensions
            .split_whitespace()
            .filter_map(|name| std::ffi::CString::new(name).ok())
            .map(|name| &*Box::leak(name.into_boxed_c_str()))
            .collect();
        return Some(adapter.map(|adapter| (adapter, extensions)));
    }
    #[cfg(target_os = "windows")]
    {
        let headset = canvas_webxr::runtime().lock().d3d12_adapter()?;
        let adapter = instance
            .enumerate_adapters(wgt::Backends::DX12, false)
            .into_iter()
            .find(|adapter| {
                let hal = unsafe { Arc::clone(adapter).as_hal::<wgpu_hal::api::Dx12>() };
                let desc = hal.and_then(|hal| unsafe { hal.as_raw().GetDesc() }.ok());
                desc.is_some_and(|desc| {
                    let luid = desc.AdapterLuid;
                    luid.LowPart as u64 | (luid.HighPart as u32 as u64) << 32 == headset
                })
            });
        return Some(adapter.map(|adapter| (adapter, Vec::new())));
    }
    #[allow(unreachable_code)]
    {
        let _ = instance;
        None
    }
}
