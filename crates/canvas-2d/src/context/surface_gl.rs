use crate::context::paths::path::Path;
use crate::context::text_styles::text_direction::TextDirection;
use crate::context::{ColorSpace, Context, State, SurfaceData, SurfaceEngine, SurfaceState};
use canvas_core::context_attributes::PowerPreference;
use skia_safe::gpu::gl::Interface;
use skia_safe::{gpu, surfaces, AlphaType, Color, ColorType, ISize, ImageInfo, PixelGeometry};
use std::ffi::c_void;
use std::ptr::NonNull;

#[cfg(all(feature = "gl", target_os = "android"))]
const RESOURCE_CACHE_LIMIT: usize = 32 << 20;

#[cfg(feature = "gl")]
pub enum GlContext {
    Owned(canvas_core::gpu::gl::GLContext),
    #[cfg(target_os = "android")]
    Shared(shared_offscreen::SharedGlRef),
}

#[cfg(feature = "gl")]
impl std::ops::Deref for GlContext {
    type Target = canvas_core::gpu::gl::GLContext;

    fn deref(&self) -> &Self::Target {
        match self {
            Self::Owned(gl) => gl,
            #[cfg(target_os = "android")]
            Self::Shared(gl) => &gl.0,
        }
    }
}

#[cfg(feature = "gl")]
impl GlContext {
    pub fn is_shared(&self) -> bool {
        #[cfg(target_os = "android")]
        if matches!(self, Self::Shared(_)) {
            return true;
        }
        false
    }

    pub fn as_owned_mut(&mut self) -> Option<&mut canvas_core::gpu::gl::GLContext> {
        match self {
            Self::Owned(gl) => Some(gl),
            #[cfg(target_os = "android")]
            Self::Shared(_) => None,
        }
    }
}

/// Skia's GL entry points. On Windows (ANGLE) and Linux (Mesa) GL is EGL's GLES, so they come
/// from its `eglGetProcAddress`; `new_native` would bind WGL / GLX desktop GL.
fn gl_interface() -> Option<Interface> {
    #[cfg(any(target_os = "windows", target_os = "linux"))]
    {
        Interface::new_load_with(|name| canvas_core::gpu::gl::get_proc_address(name))
    }
    #[cfg(not(any(target_os = "windows", target_os = "linux")))]
    {
        Interface::new_native()
    }
}

#[cfg(feature = "gl")]
fn make_direct_context() -> Option<gpu::DirectContext> {
    let interface = gl_interface()?;
    gpu::direct_contexts::make_gl(interface, None)
}

#[cfg(all(feature = "gl", target_os = "android"))]
mod shared_offscreen {
    use super::*;
    use canvas_core::gpu::gl::GLContext;
    use std::cell::{Cell, RefCell};
    use std::rc::Rc;
    use std::time::{Duration, Instant};

    struct SharedGl {
        direct_context: gpu::DirectContext,
        gl_context: Rc<GLContext>,
    }

    impl Drop for SharedGl {
        fn drop(&mut self) {
            // GrDirectContext tears down GL objects on whichever context is current.
            let _ = self.gl_context.make_current();
        }
    }

    thread_local! {
        static SHARED_GL: RefCell<Option<SharedGl>> = const { RefCell::new(None) };
        static LAST_PURGE: Cell<Option<Instant>> = const { Cell::new(None) };
    }

    /// The last one dropped frees the thread's shared context and its Skia cache, so it must drop
    /// after the canvas's surface and `DirectContext`.
    pub struct SharedGlRef(pub(super) Rc<GLContext>);

    impl Drop for SharedGlRef {
        fn drop(&mut self) {
            let shared = SHARED_GL.try_with(|cell| {
                let mut slot = cell.borrow_mut();
                let last = slot.as_ref().is_some_and(|shared| {
                    Rc::ptr_eq(&shared.gl_context, &self.0) && Rc::strong_count(&self.0) == 2
                });
                if last {
                    slot.take()
                } else {
                    None
                }
            });
            drop(shared);
        }
    }

    pub(super) fn get() -> Option<(SharedGlRef, gpu::DirectContext)> {
        SHARED_GL.with(|cell| {
            let mut slot = cell.borrow_mut();
            if let Some(shared) = slot.as_mut() {
                if !shared.direct_context.abandoned() && shared.gl_context.make_current() {
                    return Some((
                        SharedGlRef(Rc::clone(&shared.gl_context)),
                        shared.direct_context.clone(),
                    ));
                }
            }
            *slot = None;

            let mut attr = canvas_core::context_attributes::ContextAttributes::new(
                true,
                false,
                false,
                false,
                PowerPreference::Default,
                true,
                false,
                false,
                false,
                false,
                true,
                false,
                ColorSpace::Srgb,
            );
            let gl_context = GLContext::create_offscreen_context(&mut attr, 1, 1)?;
            if !gl_context.make_current() {
                return None;
            }
            // Shared by every offscreen canvas on the thread; on-screen canvases keep Skia's default.
            let mut direct_context = make_direct_context()?;
            direct_context.set_resource_cache_limit(RESOURCE_CACHE_LIMIT);
            let gl_context = Rc::new(gl_context);
            *slot = Some(SharedGl {
                direct_context: direct_context.clone(),
                gl_context: Rc::clone(&gl_context),
            });
            Some((SharedGlRef(gl_context), direct_context))
        })
    }

    pub(super) fn purge_idle_resources(context: &mut gpu::DirectContext) {
        let now = Instant::now();
        if LAST_PURGE.with(|last| last.get().is_some_and(|at| now - at < Duration::from_secs(1))) {
            return;
        }
        LAST_PURGE.with(|last| last.set(Some(now)));
        context.perform_deferred_cleanup(Duration::from_secs(5), None);
    }
}

#[cfg(all(feature = "gl", target_os = "android"))]
pub(crate) fn purge_shared_idle_resources(context: &mut gpu::DirectContext) {
    shared_offscreen::purge_idle_resources(context);
}

#[cfg(all(feature = "gl", target_os = "android"))]
fn offscreen_render_target(
    ctx: &mut gpu::DirectContext,
    width: i32,
    height: i32,
    alpha: bool,
    color_space: Option<skia_safe::ColorSpace>,
) -> Option<skia_safe::Surface> {
    let color_type = color_type_for(alpha);
    let alpha_type = if alpha { AlphaType::Premul } else { AlphaType::Opaque };
    let info = ImageInfo::new(ISize::new(width, height), color_type, alpha_type, color_space);
    let surface_props = skia_safe::SurfaceProps::new(
        skia_safe::SurfacePropsFlags::default(),
        PixelGeometry::Unknown,
    );
    let mut surface = gpu::surfaces::render_target(
        ctx,
        gpu::Budgeted::No,
        &info,
        Some(0),
        gpu::SurfaceOrigin::TopLeft,
        Some(&surface_props),
        false,
        false,
    )?;
    surface.canvas().clear(Color::TRANSPARENT);
    Some(surface)
}

#[cfg(feature = "gl")]
fn wrap_gl_render_target(
    ctx: &mut gpu::DirectContext,
    width: i32,
    height: i32,
    buffer_id: u32,
    samples: usize,
    alpha: bool,
    color_space: Option<skia_safe::ColorSpace>,
) -> Option<skia_safe::Surface> {
    let mut frame_buffer = gpu::gl::FramebufferInfo::from_fboid(buffer_id);
    frame_buffer.format = if alpha { GR_GL_RGBA8 } else { GR_GL_RGB8 };

    let target = gpu::backend_render_targets::make_gl((width, height), Some(samples), 0, frame_buffer);
    let surface_props = skia_safe::SurfaceProps::new(
        skia_safe::SurfacePropsFlags::default(),
        PixelGeometry::Unknown,
    );
    gpu::surfaces::wrap_backend_render_target(
        ctx,
        &target,
        gpu::SurfaceOrigin::BottomLeft,
        color_type_for(alpha),
        color_space,
        Some(&surface_props),
    )
}

/// 8 bits a channel even when opaque, as on the web: at 5-6 bits (RGB565) a translucent fill never
/// converges on its colour, so a trail fading out leaves a permanent tint. Opaque is RGB888x, whose
/// alpha reads back as 255 whatever was drawn.
fn color_type_for(alpha: bool) -> ColorType {
    if alpha {
        ColorType::RGBA8888
    } else {
        ColorType::RGB888x
    }
}

fn with_offscreen(
    ctx: &mut gpu::DirectContext,
    window: skia_safe::Surface,
    alpha: bool,
    color_space: Option<skia_safe::ColorSpace>,
) -> (skia_safe::Surface, Option<skia_safe::Surface>) {
    #[cfg(any(target_os = "android", feature = "multisample"))]
    {
        let color_type = color_type_for(alpha);
        let alpha_type = if alpha { AlphaType::Premul } else { AlphaType::Opaque };
        let info = ImageInfo::new(
            ISize::new(window.width(), window.height()),
            color_type,
            alpha_type,
            color_space,
        );
        let props = window.props().clone();
        // Multisampled, so Skia draws antialiased paths on the GPU instead of rasterizing their
        // coverage on this thread and uploading it every frame; on a tiled GPU the samples mostly
        // stay in tile memory.
        let samples = ctx.max_surface_sample_count_for_color_type(color_type).min(4);
        if let Some(offscreen) = gpu::surfaces::render_target(
            ctx,
            gpu::Budgeted::Yes,
            &info,
            Some(samples),
            gpu::SurfaceOrigin::TopLeft,
            Some(&props),
            false,
            false,
        ) {
            return (offscreen, Some(window));
        }
    }
    #[cfg(not(any(target_os = "android", feature = "multisample")))]
    let _ = (ctx, alpha, color_space);
    (window, None)
}

/// A pbuffer keeps its contents across swaps; a window does not. With `multisample`
/// nothing is drawn into the pbuffer, and hosts show `frame_texture` instead.
fn draws_to_window(gl: &canvas_core::gpu::gl::GLContext) -> bool {
    #[cfg(target_os = "android")]
    return !gl.is_pbuffer();
    #[cfg(not(target_os = "android"))]
    {
        let _ = gl;
        cfg!(feature = "multisample")
    }
}

const GR_GL_RGBA8: u32 = 0x8058;
/// An opaque config's buffer, which RGB888x wraps.
const GR_GL_RGB8: u32 = 0x8051;

/// Divides each colour by its alpha. Drawn with `BlendMode::Src` into an 8-bit target, Skia
/// writes what the filter returns, so the texture holds straight alpha.
#[cfg(any(all(feature = "gl", any(target_os = "linux", target_os = "android")), all(feature = "d3d", target_os = "windows")))]
pub(crate) fn unpremultiply() -> Option<skia_safe::ColorFilter> {
    thread_local! {
        static FILTER: Option<skia_safe::ColorFilter> =
            skia_safe::RuntimeEffect::make_for_color_filter("half4 main(half4 color) { return unpremul(color); }", None)
                .ok()
                .and_then(|effect| {
                    effect.make_color_filter(skia_safe::Data::new_empty(), None::<&[skia_safe::runtime_effect::ChildPtr]>)
                });
    }
    FILTER.with(Clone::clone)
}

#[cfg(feature = "gl")]
fn new_gl_owned(
    view: *mut c_void,
    width: f32,
    height: f32,
    alpha: bool,
    color_space: ColorSpace,
    zero_size: bool,
) -> Option<(GlContext, gpu::DirectContext, skia_safe::Surface, Option<skia_safe::Surface>)> {
    let mut attr = canvas_core::context_attributes::ContextAttributes::new(
        alpha,
        false,
        false,
        false,
        PowerPreference::Default,
        true,
        false,
        false,
        false,
        false,
        true,
        false,
        color_space,
    );

    let gl_context = if zero_size {
        canvas_core::gpu::gl::GLContext::create_offscreen_context(&mut attr, width as i32, height as i32)
    } else if let Some(view) = NonNull::new(view) {
        #[cfg(target_os = "android")]
        {
            let handle = raw_window_handle::AndroidNdkWindowHandle::new(view);
            let handle = raw_window_handle::RawWindowHandle::AndroidNdk(handle);
            canvas_core::gpu::gl::GLContext::create_window_context(&mut attr, width as i32, height as i32, handle)
        }
        #[cfg(any(target_os = "ios", target_os = "macos", target_os = "visionos", target_os = "tvos"))]
        {
            canvas_core::gpu::gl::GLContext::create_window_context(&mut attr, view)
        }
        #[cfg(not(any(target_os = "android", target_os = "ios", target_os = "macos", target_os = "visionos", target_os = "tvos")))]
        {
            let _ = view;
            canvas_core::gpu::gl::GLContext::create_offscreen_context(&mut attr, width as i32, height as i32)
        }
    } else {
        canvas_core::gpu::gl::GLContext::create_offscreen_context(&mut attr, width as i32, height as i32)
    }?;

    if !gl_context.make_current() {
        return None;
    }

    let mut buffer_id = [0i32];
    unsafe { gl_bindings::GetIntegerv(gl_bindings::FRAMEBUFFER_BINDING, buffer_id.as_mut_ptr()) }

    let mut ctx = make_direct_context()?;
    let surface = wrap_gl_render_target(
        &mut ctx,
        width as i32,
        height as i32,
        buffer_id[0] as u32,
        0,
        alpha,
        color_space.into(),
    )?;

    let (surface, window_surface) = if draws_to_window(&gl_context) {
        with_offscreen(&mut ctx, surface, alpha, color_space.into())
    } else {
        (surface, None)
    };
    // Linux: a new pbuffer holds whatever was in its memory; a canvas starts transparent.
    #[cfg(target_os = "linux")]
    let surface = {
        let mut surface = surface;
        surface.canvas().clear(Color::TRANSPARENT);
        surface
    };

    Some((GlContext::Owned(gl_context), ctx, surface, window_surface))
}

#[cfg(feature = "gl")]
impl Context {
    pub fn new_gl(
        view: *mut c_void,
        width: f32,
        height: f32,
        density: f32,
        alpha: bool,
        font_color: i32,
        ppi: f32,
        direction: TextDirection,
        color_space: ColorSpace,
    ) -> Option<Self> {
        let bounds = skia_safe::Rect::from_wh(width, height);
        let engine = SurfaceEngine::GL;
        let mut zero_size = false;
        let mut width = width;
        if width <= 0. {
            zero_size = true;
            width = 1.
        }
        let mut height = height;
        if height <= 0. {
            zero_size = true;
            height = 1.
        }

        #[cfg(target_os = "android")]
        let (gl_context, ctx, surface, window_surface) = if zero_size || view.is_null() {
            let (gl_context, mut ctx) = shared_offscreen::get()?;
            let surface = offscreen_render_target(
                &mut ctx,
                width as i32,
                height as i32,
                alpha,
                color_space.into(),
            )?;
            (GlContext::Shared(gl_context), ctx, surface, None)
        } else {
            new_gl_owned(view, width, height, alpha, color_space, zero_size)?
        };
        #[cfg(not(target_os = "android"))]
        let (gl_context, ctx, surface, window_surface) =
            new_gl_owned(view, width, height, alpha, color_space, zero_size)?;

        let mut state = State::default();
        state.direction = direction;

        Some(Context {
            window_surface,
            last_gpu_trim: None,
            direct_context: Some(ctx),
            #[cfg(feature = "metal")]
            metal_context: None,
            #[cfg(feature = "metal")]
            metal_texture_info: None,
            gl_context: Some(gl_context),
            #[cfg(feature = "vulkan")]
            vulkan_context: None,
            #[cfg(feature = "vulkan")]
            vulkan_texture: None,
            cpu_context: None,
            #[cfg(all(feature = "d3d", target_os = "windows"))]
            d3d: None,
            surface_data: SurfaceData {
                bounds,
                scale: density,
                ppi,
                engine,
                state: Default::default(),
                is_opaque: !alpha,
                color_space
            },
            surface,
            path: Path::default(),
            state,
            state_stack: vec![],
            font_color: Color::new(font_color as u32),
            recording: None,
            snapshot: None,
            #[cfg(all(feature = "gl", any(target_os = "linux", target_os = "android")))]
            vulkan_interop: Default::default(),
            #[cfg(all(feature = "gl", any(target_os = "linux", target_os = "android")))]
            gl_shares: Default::default(),
            surface_state: SurfaceState::None,
        })
    }

    /// Promotes an Android shared-offscreen canvas onto an owned windowed `GLContext` and capped
    /// `DirectContext`, tearing down its old shared surface while the shared context is current.
    #[cfg(target_os = "android")]
    pub fn promote_gl_to_window(
        &mut self,
        window: NonNull<c_void>,
        width: i32,
        height: i32,
        pixels: Option<&crate::context::Image>,
    ) -> bool {
        if !self.gl_context.as_ref().is_some_and(GlContext::is_shared) {
            return false;
        }
        let (w, h) = (width.max(1), height.max(1));
        let alpha = !self.surface_data.is_opaque;
        let color_space = self.surface_data.color_space;
        let Some((new_gl, new_ctx, new_surface, new_window_surface)) =
            new_gl_owned(window.as_ptr(), w as f32, h as f32, alpha, color_space, false)
        else {
            self.bind_surface();
            return false;
        };

        let matrix = if self.recording.is_none() {
            Some(self.surface.canvas().local_to_device())
        } else {
            None
        };

        if let Some(ref old_gl) = self.gl_context {
            if old_gl.make_current() {
                let mut released = self.vulkan_interop.release();
                released |= self.gl_shares.release();
                if released {
                    if let Some(old_ctx) = self.direct_context.as_mut() {
                        old_ctx.reset(None);
                    }
                }
            }
        }
        // Drop the shared `surface` while the shared GL context is still current and alive.
        self.surface = new_surface;
        self.window_surface = new_window_surface;
        self.direct_context = Some(new_ctx);
        self.gl_context = Some(new_gl);
        self.surface_data.engine = SurfaceEngine::GL;
        self.surface_state = SurfaceState::None;
        self.snapshot = None;
        self.last_gpu_trim = None;

        self.bind_surface();
        if let Some(pixels) = pixels {
            self.draw_pixels(pixels);
            self.surface_state = SurfaceState::Pending;
        } else {
            self.surface.canvas().clear(Color::TRANSPARENT);
        }
        if let Some(matrix) = matrix {
            crate::context::recording::apply_state(
                self.surface.canvas(),
                &self.state_stack,
                &self.state,
                &matrix,
            );
        }
        true
    }

    /// The canvas into `texture`, an RGBA8 `TEXTURE_2D` of this context, replacing its contents:
    /// top row first (bottom row first with `flip_y`), through `color_filter` when given.
    /// Submitted, not flushed.
    #[cfg(any(target_os = "linux", target_os = "android"))]
    pub(crate) fn draw_into_gl_texture(
        &mut self,
        texture: u32,
        width: i32,
        height: i32,
        flip_y: bool,
        color_filter: Option<skia_safe::ColorFilter>,
    ) -> bool {
        let Some(ctx) = self.direct_context.as_mut() else {
            return false;
        };
        ctx.reset(None);
        let info = gpu::gl::TextureInfo {
            target: gl_bindings::TEXTURE_2D,
            id: texture,
            format: gl_bindings::RGBA8,
            protected: gpu::Protected::No,
        };
        let backend = unsafe { gpu::backend_textures::make_gl((width, height), gpu::Mipmapped::No, info, "") };
        let Some(mut copy) = gpu::surfaces::wrap_backend_texture(
            ctx,
            &backend,
            gpu::SurfaceOrigin::TopLeft,
            None,
            ColorType::RGBA8888,
            None,
            None,
        ) else {
            return false;
        };
        let canvas = copy.canvas();
        if flip_y {
            canvas.translate((0., height as f32));
            canvas.scale((1., -1.));
        }
        let mut paint = skia_safe::Paint::default();
        paint.set_blend_mode(skia_safe::BlendMode::Src);
        paint.set_color_filter(color_filter);
        self.surface.draw(canvas, (0., 0.), skia_safe::SamplingOptions::default(), Some(&paint));
        ctx.flush_and_submit_surface(&mut copy, None);
        drop(copy);
        ctx.reset(None);
        true
    }

    /// Call after raw GL made behind Skia's back.
    pub fn reset_gpu_state(&mut self) {
        if let Some(ctx) = self.direct_context.as_mut() {
            ctx.reset(None);
        }
    }

    pub fn presents_through_window(&self) -> bool {
        self.window_surface.is_some()
    }

    /// The window's framebuffer, when 2D presents through one. The GL binding is no guide to it:
    /// Skia leaves its offscreen framebuffer bound.
    pub fn window_framebuffer(&mut self) -> Option<i32> {
        let window = self.window_surface.as_mut()?;
        gpu::surfaces::get_backend_render_target(
            window,
            skia_safe::surface::BackendHandleAccess::FlushRead,
        )?
        .gl_framebuffer_info()
        .map(|info| info.fboid as i32)
    }

    /// The finished frame and its GL texture, top row first, for hosts that show the texture
    /// themselves. Keep the image while the frame is on screen: Skia then draws the next frame into
    /// another texture. None if the frame is in the default framebuffer.
    pub fn frame_texture(&mut self) -> Option<(skia_safe::Image, u32)> {
        if !cfg!(feature = "multisample") || self.window_surface.is_none() {
            return None;
        }
        let image = self.surface.image_snapshot();
        let (texture, _) = gpu::images::get_backend_texture_from_image(&image, true)?;
        let id = texture.gl_texture_info()?.id;
        self.direct_context.as_mut()?.submit(None);
        Some((image, id))
    }

    /// For a canvas made before its view had a surface. Starts blank; the caller restores it.
    pub fn use_offscreen_for_window(&mut self) {
        if self.window_surface.is_some() {
            return;
        }
        if !self.gl_context.as_ref().is_some_and(|gl| !gl.is_shared() && draws_to_window(gl)) {
            return;
        }
        let Some(ctx) = self.direct_context.as_mut() else {
            return;
        };
        let Some(placeholder) = surfaces::raster_n32_premul((1, 1)) else {
            return;
        };
        let window = std::mem::replace(&mut self.surface, placeholder);
        let (surface, window_surface) = with_offscreen(
            ctx,
            window,
            !self.surface_data.is_opaque,
            self.surface_data.color_space.into(),
        );
        self.surface = surface;
        self.window_surface = window_surface;
    }

    pub fn present_to_window(&mut self) {
        if self.window_surface.is_none() {
            return;
        }
        if cfg!(feature = "multisample") {
            self.trim_gpu_cache();
            return;
        }
        self.bind_surface();
        let Some(window) = self.window_surface.as_mut() else {
            return;
        };
        {
            // Dropped before the next draw, so the surface is not copied on write.
            let image = self.surface.image_snapshot();
            let mut paint = skia_safe::Paint::default();
            paint.set_blend_mode(skia_safe::BlendMode::Src);
            window.canvas().draw_image(&image, (0., 0.), Some(&paint));
        }
        if let Some(ctx) = self.direct_context.as_mut() {
            ctx.flush_and_submit_surface(window, None);
        }
        self.trim_gpu_cache();
    }

    pub fn resize_gl(
        context: &mut Context,
        width: f32,
        height: f32,
        density: f32,
        buffer_id: i32,
        samples: i32,
        alpha: bool,
        ppi: f32,
    ) {
        if let Some(ref gl) = context.gl_context {
            gl.make_current();
        }
        #[cfg(any(target_os = "linux", target_os = "android"))]
        context.release_gl_shares();
        let color_space: Option<skia_safe::ColorSpace> = context.surface_data.color_space.into();
        let bounds = skia_safe::Rect::from_wh(width, height);
        let mut direct_context = None;
        let mut window_surface = None;
        let mut engine = SurfaceEngine::GL;
        let surface = if bounds.is_empty() {
            let color_type = color_type_for(alpha);

            let alpha_type = if alpha {
                AlphaType::Unpremul
            } else {
                AlphaType::Opaque
            };

            let mut width = width;
            if width <= 0. {
                width = 1.
            }
            let mut height = height;

            if height <= 0. {
                height = 1.
            }

            engine = SurfaceEngine::CPU;

            let info = ImageInfo::new(ISize::new(width as i32, height as i32), color_type, alpha_type, color_space);

            surfaces::raster(&info, None, None)
        } else if context.gl_context.as_ref().is_some_and(GlContext::is_shared) {
            #[cfg(target_os = "android")]
            {
                let existing = context.direct_context.take().and_then(|mut ctx| {
                    if ctx.abandoned() {
                        None
                    } else {
                        ctx.reset(None);
                        Some(ctx)
                    }
                });
                let mut ctx = match existing {
                    Some(ctx) => ctx,
                    None => match shared_offscreen::get() {
                        Some((gl, mut ctx)) => {
                            context.gl_context = Some(GlContext::Shared(gl));
                            ctx.reset(None);
                            ctx
                        }
                        None => return,
                    },
                };
                let surface = offscreen_render_target(
                    &mut ctx,
                    (width as i32).max(1),
                    (height as i32).max(1),
                    alpha,
                    color_space,
                );
                direct_context = Some(ctx);
                surface
            }
            #[cfg(not(target_os = "android"))]
            {
                None
            }
        } else {
            // Reuse the Skia context: the EGL context is unchanged, and a second Skia context on it
            // would free GL names the first may still hold images for.
            let mut ctx = match context.direct_context.take() {
                Some(mut ctx) => {
                    ctx.reset(None);
                    ctx
                }
                None => match make_direct_context() {
                    Some(ctx) => ctx,
                    None => return,
                },
            };

            let surface = wrap_gl_render_target(
                &mut ctx,
                width as i32,
                height as i32,
                buffer_id as u32,
                samples as usize,
                alpha,
                color_space.clone(),
            );

            let on_window = context.gl_context.as_ref().is_some_and(|gl| draws_to_window(gl));
            let surface = match surface {
                Some(surface) if on_window => {
                    let (surface, window) = with_offscreen(&mut ctx, surface, alpha, color_space);
                    window_surface = window;
                    Some(surface)
                }
                surface => surface,
            };

            direct_context = Some(ctx);
            surface
        };

        if let Some(surface) = surface {
            #[cfg(target_os = "linux")]
            let surface = {
                let mut surface = surface;
                surface.canvas().clear(Color::TRANSPARENT);
                surface
            };
            // Drop the old GPU surface while `direct_context` and `gl_context` are still alive and current.
            context.surface = surface;
            context.window_surface = window_surface;
            context.direct_context = direct_context;
            context.surface_state = SurfaceState::None;
            context.snapshot = None;
            context.surface_data.engine = engine;
            context.surface_data.bounds = bounds;
            context.surface_data.scale = density;
            context.surface_data.ppi = ppi;
            context.surface_data.is_opaque = !alpha;
            context.path = Path::default();
            context.reset_state();
        } else if context.direct_context.is_none() {
            context.direct_context = direct_context;
        }
    }
}
