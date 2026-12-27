//! What an OpenXR session does with its graphics API: WebGL's or WebGPU's on this platform.

use openxr as xr;

use crate::graphics::XrGraphicsDevice;
use crate::openxr_backend::failed;
use crate::types::{XrColorFormat, XrError, XrSwapchainImages, XrSwapchainInit};

/// The APIs of WebGL contexts and WebGPU devices.
trait Api: xr::Graphics + 'static {
    /// The ones to use, the best first.
    fn formats(color: XrColorFormat) -> [Self::Format; 2];

    fn image(image: Self::SwapchainImage) -> u64;
}

/// sRGB first: colours reach the swapchain encoded, as they do a canvas.
macro_rules! api {
    ($graphics:ty, rgba8: $rgba8:expr, bgra8: $bgra8:expr, rgba16f: $rgba16f:expr) => {
        impl Api for $graphics {
            fn formats(color: XrColorFormat) -> [u32; 2] {
                match color {
                    XrColorFormat::Rgba8Unorm => $rgba8,
                    XrColorFormat::Bgra8Unorm => $bgra8,
                    XrColorFormat::Rgba16Float => [$rgba16f; 2],
                }
            }

            fn image(image: Self::SwapchainImage) -> u64 {
                image as u64
            }
        }
    };
}

// GL has no BGRA: GL_SRGB8_ALPHA8, GL_RGBA8, GL_RGBA16F.
#[cfg(target_os = "android")]
api!(xr::OpenGlEs, rgba8: [0x8C43, 0x8058], bgra8: [0x8C43, 0x8058], rgba16f: 0x881A);
#[cfg(target_os = "linux")]
api!(crate::openxr_egl::LinuxEglOpenGlEs, rgba8: [0x8C43, 0x8058], bgra8: [0x8C43, 0x8058], rgba16f: 0x881A);
// VK_FORMAT_*_SRGB, _UNORM, VK_FORMAT_R16G16B16A16_SFLOAT.
#[cfg(any(target_os = "android", target_os = "linux"))]
api!(xr::Vulkan, rgba8: [43, 37], bgra8: [50, 44], rgba16f: 97);
// DXGI_FORMAT_*_UNORM_SRGB, _UNORM, DXGI_FORMAT_R16G16B16A16_FLOAT.
#[cfg(target_os = "windows")]
api!(xr::D3D11, rgba8: [29, 28], bgra8: [91, 87], rgba16f: 10);
#[cfg(target_os = "windows")]
api!(xr::D3D12, rgba8: [29, 28], bgra8: [91, 87], rgba16f: 10);

/// What a frame shows, all but the environment.
pub(crate) struct Shown<'a> {
    pub space: &'a xr::Space,
    pub views: &'a [xr::View],
}

pub(crate) trait Renderer {
    /// Replaces the swapchain, if there is one.
    fn create_swapchain(&mut self, id: u32, init: &XrSwapchainInit) -> Result<(), XrError>;
    fn destroy_swapchain(&mut self);
    fn swapchain(&self) -> Option<(u32, XrSwapchainInit)>;
    fn images(&self) -> &[u64];

    fn begin_frame(&mut self) -> bool;
    /// The number of the image to draw into, for `release_image`.
    fn acquire_image(&mut self) -> Option<usize>;
    fn release_image(&mut self);
    fn end_frame(
        &mut self,
        time: xr::Time,
        blend: xr::EnvironmentBlendMode,
        passthrough: Option<&xr::PassthroughLayer>,
        shown: Option<Shown>,
    );
}

/// The room, on headsets that show it as a layer.
pub(crate) struct Passthrough {
    pub layer: xr::PassthroughLayer,
    _handle: xr::Passthrough,
}

impl Passthrough {
    fn new<G: xr::Graphics>(session: &xr::Session<G>) -> xr::Result<Self> {
        // Passthrough::start would pause it (openxr 0.19).
        let running = xr::PassthroughFlagsFB::IS_RUNNING_AT_CREATION;
        let handle = session.create_passthrough(running)?;
        let layer = session.create_passthrough_layer(
            &handle,
            running,
            xr::PassthroughLayerPurposeFB::RECONSTRUCTION,
        )?;
        Ok(Self {
            layer,
            _handle: handle,
        })
    }
}

pub(crate) struct NewSession {
    pub passthrough: Option<Passthrough>,
    pub session: xr::Session<xr::AnyGraphics>,
    pub waiter: xr::FrameWaiter,
    pub renderer: Box<dyn Renderer>,
}

/// Runs where the device may be used.
pub(crate) fn create_session(
    instance: &xr::Instance,
    system: xr::SystemId,
    device: XrGraphicsDevice,
    passthrough: bool,
) -> Result<NewSession, XrError> {
    match device {
        #[cfg(target_os = "android")]
        XrGraphicsDevice::Egl {
            display,
            config,
            context,
        } => {
            let info = xr::opengles::SessionCreateInfo::Android {
                display: display as _,
                config: config as _,
                context: context as _,
            };
            session::<xr::OpenGlEs>(instance, system, &info, passthrough)
        }
        #[cfg(target_os = "linux")]
        XrGraphicsDevice::Egl {
            display,
            config,
            context,
        } => {
            let info = crate::openxr_egl::SessionCreateInfo {
                display,
                config,
                context,
            };
            session::<crate::openxr_egl::LinuxEglOpenGlEs>(instance, system, &info, passthrough)
        }
        #[cfg(any(target_os = "android", target_os = "linux"))]
        XrGraphicsDevice::Vulkan {
            instance: vk_instance,
            physical_device,
            device,
            queue_family,
            queue,
        } => {
            // Asked again for each session: a runtime may refuse one that didn't.
            let wanted = unsafe { instance.vulkan_graphics_device(system, vk_instance) }
                .map_err(failed("name the headset's GPU"))?;
            if wanted != physical_device {
                return Err(not_xr_compatible());
            }
            let info = xr::vulkan::SessionCreateInfo {
                instance: vk_instance,
                physical_device,
                device,
                queue_family_index: queue_family,
                queue_index: queue,
            };
            session::<xr::Vulkan>(instance, system, &info, passthrough)
        }
        #[cfg(target_os = "windows")]
        XrGraphicsDevice::D3D11 { device } => {
            let info = xr::d3d::SessionCreateInfoD3D11 {
                device: device as *mut _,
            };
            session::<xr::D3D11>(instance, system, &info, passthrough)
        }
        #[cfg(target_os = "windows")]
        XrGraphicsDevice::D3D12 { device, queue } => {
            let info = xr::d3d::SessionCreateInfoD3D12 {
                device: device as *mut _,
                queue: queue as *mut _,
            };
            session::<xr::D3D12>(instance, system, &info, passthrough)
        }
        _ => Err(not_xr_compatible()),
    }
}

fn not_xr_compatible() -> XrError {
    XrError::invalid_state("The headset is not on the layer's GPU")
}

fn session<G: Api>(
    instance: &xr::Instance,
    system: xr::SystemId,
    info: &G::SessionCreateInfo,
    passthrough: bool,
) -> Result<NewSession, XrError>
where
    G::Format: PartialEq,
{
    // Required before xrCreateSession, whatever the answer.
    instance
        .graphics_requirements::<G>(system)
        .map_err(failed("query its graphics requirements"))?;
    let (session, waiter, stream) = unsafe { instance.create_session::<G>(system, info) }
        .map_err(failed("create a session"))?;
    let passthrough = passthrough
        .then(|| Passthrough::new(&session))
        .transpose()
        .map_err(failed("show the room"))?;
    Ok(NewSession {
        passthrough,
        session: session.clone().into_any_graphics(),
        waiter,
        renderer: Box::new(GraphicsRenderer {
            swapchain: None,
            stream,
            session,
        }),
    })
}

struct Swapchain<G: xr::Graphics> {
    id: u32,
    init: XrSwapchainInit,
    handle: xr::Swapchain<G>,
    images: Vec<u64>,
}

/// Destroyed in this order.
struct GraphicsRenderer<G: xr::Graphics> {
    swapchain: Option<Swapchain<G>>,
    stream: xr::FrameStream<G>,
    session: xr::Session<G>,
}

fn usage_flags(images: XrSwapchainImages) -> xr::SwapchainUsageFlags {
    use xr::SwapchainUsageFlags as Flags;
    let base = Flags::COLOR_ATTACHMENT | Flags::SAMPLED;
    match images {
        XrSwapchainImages::SideBySide => base,
        // GPUTextureUsage: COPY_SRC 1, COPY_DST 2, STORAGE_BINDING 8. The textures are not sRGB,
        // the images behind them are.
        XrSwapchainImages::Layered { usage, .. } => [
            (1, Flags::TRANSFER_SRC),
            (2, Flags::TRANSFER_DST),
            (8, Flags::UNORDERED_ACCESS),
        ]
        .into_iter()
        .filter(|(bit, _)| usage & bit != 0)
        .fold(base | Flags::MUTABLE_FORMAT, |all, (_, flag)| all | flag),
    }
}

impl<G: Api> Renderer for GraphicsRenderer<G>
where
    G::Format: PartialEq,
{
    fn create_swapchain(&mut self, id: u32, init: &XrSwapchainInit) -> Result<(), XrError> {
        self.swapchain = None;
        let (layers, formats) = match init.images {
            XrSwapchainImages::SideBySide => {
                let [rgba_srgb, rgba] = G::formats(XrColorFormat::Rgba8Unorm);
                let [bgra_srgb, bgra] = G::formats(XrColorFormat::Bgra8Unorm);
                (1, vec![rgba_srgb, bgra_srgb, rgba, bgra])
            }
            XrSwapchainImages::Layered { format, .. } => (2, G::formats(format).to_vec()),
        };
        let available = self
            .session
            .enumerate_swapchain_formats()
            .map_err(failed("list its image formats"))?;
        let format = formats
            .into_iter()
            .find(|format| available.contains(format))
            .ok_or_else(|| XrError::not_supported("The headset has no images in this format"))?;
        let handle = self
            .session
            .create_swapchain(&xr::SwapchainCreateInfo {
                create_flags: xr::SwapchainCreateFlags::EMPTY,
                usage_flags: usage_flags(init.images),
                format,
                // The layer's framebuffer does the antialiasing.
                sample_count: 1,
                width: init.width,
                height: init.height,
                face_count: 1,
                array_size: layers,
                mip_count: 1,
            })
            .map_err(failed("create a swapchain"))?;
        let images = handle
            .enumerate_images()
            .map_err(failed("list the swapchain's images"))?
            .into_iter()
            .map(G::image)
            .collect();
        self.swapchain = Some(Swapchain {
            id,
            init: *init,
            handle,
            images,
        });
        Ok(())
    }

    fn destroy_swapchain(&mut self) {
        self.swapchain = None;
    }

    fn swapchain(&self) -> Option<(u32, XrSwapchainInit)> {
        self.swapchain
            .as_ref()
            .map(|swapchain| (swapchain.id, swapchain.init))
    }

    fn images(&self) -> &[u64] {
        self.swapchain
            .as_ref()
            .map_or(&[], |swapchain| &swapchain.images)
    }

    fn begin_frame(&mut self) -> bool {
        self.stream.begin().is_ok()
    }

    fn acquire_image(&mut self) -> Option<usize> {
        let swapchain = self.swapchain.as_mut()?;
        let index = swapchain.handle.acquire_image().ok()?;
        let ready = swapchain.handle.wait_image(xr::Duration::INFINITE).is_ok();
        if !ready {
            let _ = swapchain.handle.release_image();
        }
        ready.then_some(index as usize)
    }

    fn release_image(&mut self) {
        if let Some(swapchain) = &mut self.swapchain {
            let _ = swapchain.handle.release_image();
        }
    }

    fn end_frame(
        &mut self,
        time: xr::Time,
        blend: xr::EnvironmentBlendMode,
        passthrough: Option<&xr::PassthroughLayer>,
        shown: Option<Shown>,
    ) {
        let views: Vec<_> = match (&shown, &self.swapchain) {
            (Some(shown), Some(swapchain)) => shown
                .views
                .iter()
                .enumerate()
                .map(|(eye, view)| projection_view(swapchain, eye, view))
                .collect(),
            _ => Vec::new(),
        };
        let projection = shown.map(|shown| {
            // WebXR content has premultiplied alpha, so UNPREMULTIPLIED_ALPHA stays off.
            xr::CompositionLayerProjection::new()
                .layer_flags(xr::CompositionLayerFlags::BLEND_TEXTURE_SOURCE_ALPHA)
                .space(shown.space)
                .views(&views)
        });
        // The openxr crate can't make this layer.
        let passthrough = passthrough.map(|layer| xr::sys::CompositionLayerPassthroughFB {
            ty: xr::sys::CompositionLayerPassthroughFB::TYPE,
            next: std::ptr::null(),
            flags: xr::CompositionLayerFlags::BLEND_TEXTURE_SOURCE_ALPHA,
            space: xr::sys::Space::NULL,
            layer_handle: *layer.inner(),
        });
        let mut layers: Vec<&xr::CompositionLayerBase<G>> = Vec::with_capacity(2);
        if let Some(passthrough) = &passthrough {
            // A CompositionLayerBase is the header every layer starts with.
            layers.push(unsafe { &*(passthrough as *const _ as *const _) });
        }
        if let Some(projection) = &projection {
            if !views.is_empty() {
                layers.push(projection);
            }
        }
        let _ = self.stream.end(time, blend, &layers);
    }
}

fn projection_view<'a, G: Api>(
    swapchain: &'a Swapchain<G>,
    eye: usize,
    view: &xr::View,
) -> xr::CompositionLayerProjectionView<'a, G> {
    let area = swapchain.init.eye_viewport(eye);
    let layer = match swapchain.init.images {
        XrSwapchainImages::SideBySide => 0,
        XrSwapchainImages::Layered { .. } => eye as u32,
    };
    xr::CompositionLayerProjectionView::new()
        .pose(view.pose)
        .fov(view.fov)
        .sub_image(
            xr::SwapchainSubImage::new()
                .swapchain(&swapchain.handle)
                .image_array_index(layer)
                .image_rect(xr::Rect2Di {
                    offset: xr::Offset2Di {
                        x: area.x as i32,
                        y: area.y as i32,
                    },
                    extent: xr::Extent2Di {
                        width: area.width as i32,
                        height: area.height as i32,
                    },
                }),
        )
}
