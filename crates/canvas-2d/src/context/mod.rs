use std::cmp::PartialEq;
use std::ffi::c_uint;
use std::sync::Arc;

use base64::Engine;
use skia_safe::image::CachingHint;
use skia_safe::BlendMode;
pub use skia_safe::ColorType;
pub use skia_safe::Image;
use skia_safe::{AlphaType, Color, EncodedImageFormat, IPoint, ISize, ImageInfo, Point, Surface};

use compositing::composite_operation_type::CompositeOperationType;
use fill_and_stroke_styles::paint::Paint;
use filter_quality::FilterQuality;
use image_smoothing::ImageSmoothingQuality;
use line_styles::line_cap::LineCap;
use line_styles::line_join::LineJoin;
use paths::path::Path;
use text_styles::{
    text_align::TextAlign, text_baseline::TextBaseLine, text_direction::TextDirection,
};

use crate::context::drawing_text::typography::Font;

use bitflags::bitflags;
use canvas_core::context_attributes::ColorSpace;
use skia_safe::gpu::RecordingContext;

pub mod drawing_images;
pub mod drawing_text;
pub mod fill_and_stroke_styles;
pub mod paths;
pub mod recording;
pub mod pixel_manipulation;
pub mod text_styles;

pub mod compositing;
pub mod drawing_paths;
pub mod drawing_rectangles;
pub mod filters;
pub mod gradients_and_patterns;

pub mod image_smoothing;
pub mod line_styles;
pub mod shadows;
pub mod state;

pub mod filter_quality;
pub mod matrix;
pub mod non_standard;
pub mod surface;
pub mod surface_gl;
#[cfg(all(feature = "gl", any(target_os = "linux", target_os = "android")))]
pub mod gl_share;
#[cfg(all(feature = "gl", target_os = "linux"))]
pub mod vulkan_interop;
#[cfg(all(feature = "gl", target_os = "android"))]
#[path = "vulkan_interop_android.rs"]
pub mod vulkan_interop;
pub mod text_decoder;
pub mod text_encoder;
pub mod transformations;

// #[cfg(feature = "vulkan")]
pub mod surface_vulkan;

#[cfg(feature = "metal")]
pub mod surface_metal;
#[cfg(all(feature = "d3d", target_os = "windows"))]
pub mod surface_d3d;
#[cfg(all(feature = "d3d", target_os = "windows"))]
pub mod d3d_share;

#[derive(Clone)]
pub struct State {
    pub(crate) direction: TextDirection,
    pub(crate) paint: Paint,
    pub(crate) font: Arc<str>,
    pub(crate) font_style: Font,
    pub(crate) text_align: TextAlign,
    pub(crate) text_baseline: TextBaseLine,
    pub(crate) shadow_color: Color,
    pub(crate) shadow_offset: Point,
    pub(crate) shadow_blur: f32,
    pub(crate) image_smoothing_enabled: bool,
    pub(crate) image_smoothing_quality: ImageSmoothingQuality,
    pub(crate) line_width: f32,
    pub(crate) line_cap: LineCap,
    pub(crate) line_join: LineJoin,
    pub(crate) miter_limit: f32,
    pub(crate) line_dash_list: Vec<f32>,
    pub(crate) line_dash_offset: f32,
    pub(crate) filter: Arc<str>,
    pub(crate) global_alpha: f32,
    pub(crate) global_composite_operation: CompositeOperationType,
    pub(crate) word_spacing_value: Arc<str>,
    pub(crate) word_spacing: f32,
    pub(crate) letter_spacing_value: Arc<str>,
    pub(crate) letter_spacing: f32,
    pub(crate) matrix: skia_safe::Matrix,
    #[allow(dead_code)]
    pub(crate) clip: Option<Path>,
    /// Device space; re-applied at picture boundaries.
    pub(crate) clips: Vec<recording::DeviceClip>,
    pub(crate) saved_matrix: skia_safe::M44,
}

impl Default for State {
    fn default() -> Self {
        let mut paint = Paint::default();
        paint
            .stroke_paint_mut()
            .set_stroke_width(1.0)
            .set_stroke_miter(10.0);
        Self {
            direction: TextDirection::LTR,
            paint,
            font: Arc::from("10px sans-serif"),
            font_style: Font::default(),
            text_align: TextAlign::default(),
            text_baseline: TextBaseLine::default(),
            shadow_color: Color::TRANSPARENT,
            shadow_offset: (0.0, 0.0).into(),
            shadow_blur: 0.0,
            image_smoothing_enabled: true,
            image_smoothing_quality: ImageSmoothingQuality::default(),
            line_width: 1.,
            line_cap: LineCap::default(),
            line_join: LineJoin::default(),
            miter_limit: 10.0,
            line_dash_list: Default::default(),
            line_dash_offset: 0.0,
            filter: Arc::from("none"),
            global_alpha: 1.0,
            global_composite_operation: CompositeOperationType::default(),
            word_spacing_value: Arc::from("0px"),
            word_spacing: 0.,
            letter_spacing_value: Arc::from("0px"),
            letter_spacing: 0.,
            matrix: skia_safe::Matrix::new_identity(),
            clip: None,
            clips: Vec::new(),
            saved_matrix: skia_safe::M44::new_identity(),
        }
    }
}

impl State {
    pub(crate) fn image_filter_quality(&self) -> FilterQuality {
        if self.image_smoothing_enabled {
            self.image_smoothing_quality.into()
        } else {
            FilterQuality::None
        }
    }
}

#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub enum SurfaceEngine {
    CPU,
    GL,
    Vulkan,
    Metal,
    D3D,
}

bitflags! {
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct SurfaceState: u8 {
        const None = 0x00;
        const Pending = 0x01;
        const Invalidating = 0x02;
    }
}
impl Default for SurfaceState {
    fn default() -> Self {
        Self::None
    }
}

#[derive(Debug, Copy, Clone)]
pub struct SurfaceData {
    pub(crate) bounds: skia_safe::Rect,
    pub(crate) scale: f32,
    pub(crate) ppi: f32,
    pub(crate) engine: SurfaceEngine,
    pub(crate) state: SurfaceState,
    pub(crate) is_opaque: bool,
    pub(crate) color_space: ColorSpace,
}

impl SurfaceData {
    pub fn color_space(&self) -> ColorSpace {
        self.color_space
    }
    pub fn width(&self) -> f32 {
        self.bounds.width()
    }

    pub fn height(&self) -> f32 {
        self.bounds.height()
    }

    pub fn ppi(&self) -> f32 {
        self.ppi
    }

    pub fn scale(&self) -> f32 {
        self.scale
    }

    pub fn is_opaque(&self) -> bool {
        self.is_opaque
    }
}

pub struct Context {
    pub(crate) surface_data: SurfaceData,
    // `surface` (its internal Skia GPU device holds its own strong ref on
    // `direct_context`'s underlying GrDirectContext) and `direct_context`
    // itself must both be declared — and therefore dropped, since Rust drops
    // struct fields in declaration order — before the native
    // vulkan_context/gl_context/metal_context fields below. Those own the
    // real VkDevice/EGLContext/MTLDevice; GrDirectContext's destructor needs
    // that native context to still be alive to release its own GPU-side
    // resource cache (pipelines, allocations, command buffers). Dropping the
    // native context first leaves GrDirectContext tearing itself down against
    // an already-destroyed device.
    pub(crate) surface: Surface,
    /// Android: `surface` is then offscreen, as a swap leaves the window's next buffer undefined.
    /// Must drop before `direct_context`.
    #[cfg(feature = "gl")]
    pub(crate) window_surface: Option<Surface>,
    #[cfg(any(feature = "gl", feature = "vulkan", feature = "metal"))]
    pub(crate) last_gpu_trim: Option<std::time::Instant>,
    pub(crate) surface_state: SurfaceState,
    #[cfg(any(feature = "gl", feature = "vulkan", feature = "metal", feature = "d3d"))]
    pub(crate) direct_context: Option<skia_safe::gpu::DirectContext>,
    /// Windows: the D3D12 device and swapchain. After `direct_context`, which must drop first.
    #[cfg(all(feature = "d3d", target_os = "windows"))]
    pub d3d: Option<surface_d3d::D3DTarget>,
    #[cfg(feature = "vulkan")]
    pub vulkan_context: Option<canvas_core::gpu::vulkan::VulkanContext>,
    #[cfg(feature = "vulkan")]
    pub vulkan_texture: Option<skia_safe::gpu::BackendTexture>,
    #[cfg(feature = "metal")]
    pub metal_context: Option<canvas_core::gpu::metal::MetalContext>,
    #[cfg(feature = "metal")]
    pub metal_texture_info: Option<skia_safe::gpu::mtl::TextureInfo>,
    #[cfg(feature = "gl")]
    pub gl_context: Option<surface_gl::GlContext>,
    pub cpu_context: Option<canvas_core::cpu::CPUContext>,
    pub(crate) path: Path,
    pub(crate) state: State,
    pub(crate) state_stack: Vec<State>,
    pub(crate) font_color: Color,
    pub(crate) recording: Option<recording::Recording>,
    /// GPU readback of the surface, with the generation it was read at
    pub(crate) snapshot: Option<(u32, Image)>,
    #[cfg(all(feature = "gl", any(target_os = "linux", target_os = "android")))]
    pub(crate) vulkan_interop: vulkan_interop::VulkanInterop,
    #[cfg(all(feature = "gl", any(target_os = "linux", target_os = "android")))]
    pub(crate) gl_shares: gl_share::GlShares,
}

impl Drop for Context {
    fn drop(&mut self) {
        // GrDirectContext frees its GL objects on whichever context is current, which
        // may be another canvas's; its names would then delete that canvas's objects.
        #[cfg(feature = "gl")]
        if let Some(ref context) = self.gl_context {
            let _current = context.make_current();
            #[cfg(any(target_os = "linux", target_os = "android"))]
            let mut released = false;
            // The buffer's image and texture keep its memory alive.
            #[cfg(target_os = "android")]
            if _current {
                released |= self.vulkan_interop.release();
            }
            #[cfg(any(target_os = "linux", target_os = "android"))]
            if _current {
                released |= self.gl_shares.release();
                if released {
                    if let Some(ctx) = self.direct_context.as_mut() {
                        ctx.reset(None);
                    }
                }
            }
        }
    }
}

impl Context {
    pub fn get_recording_context(&mut self) -> Option<RecordingContext> {
        self.surface.recording_context()
    }
    pub fn get_pixels(
        &mut self,
        buffer: &mut [u8],
        origin: impl Into<IPoint>,
        size: impl Into<ISize>,
    ) {
        let origin = origin.into();
        let size = size.into();
        let info = ImageInfo::new(size, ColorType::RGBA8888, AlphaType::Unpremul, None);
        if let Some(img) = self.get_image() {
            let row_bytes = (info.width() * 4) as usize;
            if let Some(pixels) = img.peek_pixels() {
                pixels.read_pixels(&info, buffer, row_bytes, origin);
            } else {
                img.read_pixels(&info, buffer, row_bytes, origin, CachingHint::Allow);
            }
        }
    }

    pub fn get_pixels_format(
        &mut self,
        buffer: &mut [u8],
        origin: impl Into<IPoint>,
        size: impl Into<ISize>,
        color_type: ColorType,
    ) {
        let origin = origin.into();
        let size = size.into();
        let info = ImageInfo::new(size, color_type, AlphaType::Unpremul, None);

        if let Some(img) = self.get_image() {
            let row_bytes = (info.width() * 4) as usize;
            img.read_pixels(&info, buffer, row_bytes, origin, CachingHint::Allow);
        }
    }

    pub fn submit(&mut self) {
        #[cfg(any(feature = "gl", feature = "vulkan", feature = "metal", feature = "d3d"))]
        match self.direct_context.as_mut() {
            Some(ctx) => {
                ctx.submit(None);
            }
            _ => {}
        }
    }

    pub fn flush_and_render_to_surface(&mut self) {
        self.flush();
    }

    /// Call after a flush (GL: while current). D3D canvases trim in `present_d3d`.
    #[cfg(any(feature = "gl", feature = "vulkan", feature = "metal"))]
    pub(crate) fn trim_gpu_cache(&mut self) {
        #[cfg(all(feature = "d3d", target_os = "windows"))]
        if self.d3d.is_some() {
            return;
        }
        #[cfg(all(feature = "gl", target_os = "android"))]
        if self.gl_context.as_ref().is_some_and(surface_gl::GlContext::is_shared) {
            if let Some(ctx) = self.direct_context.as_mut() {
                surface_gl::purge_shared_idle_resources(ctx);
            }
            return;
        }
        let now = std::time::Instant::now();
        if self.last_gpu_trim.is_some_and(|at| now - at < std::time::Duration::from_secs(1)) {
            return;
        }
        let Some(ctx) = self.direct_context.as_mut() else {
            return;
        };
        self.last_gpu_trim = Some(now);
        ctx.perform_deferred_cleanup(std::time::Duration::from_secs(5), None);
    }

    pub fn flush_surface(&mut self) {
        #[cfg(any(feature = "gl", feature = "vulkan", feature = "metal", feature = "d3d"))]
        match self.direct_context.as_mut() {
            Some(ctx) => {
                ctx.flush_and_submit();
            }
            _ => {}
        }
        #[cfg(any(feature = "gl", feature = "vulkan", feature = "metal"))]
        self.trim_gpu_cache();

        if let Some(ctx) = self.cpu_context.as_ref() {
            ctx.render();
        }
    }

    pub fn flush_submit_and_sync_cpu(&mut self) {
        #[cfg(any(feature = "gl", feature = "vulkan", feature = "metal", feature = "d3d"))]
        match self.direct_context.as_mut() {
            Some(ctx) => {
                ctx.flush_submit_and_sync_cpu();
            }
            _ => {}
        }
        #[cfg(any(feature = "gl", feature = "vulkan", feature = "metal"))]
        self.trim_gpu_cache();

        if let Some(ctx) = self.cpu_context.as_ref() {
            ctx.render();
        }
    }

    pub fn surface_engine(&self) -> SurfaceEngine {
        self.surface_data.engine
    }

    pub fn surface_data(&self) -> &SurfaceData {
        &self.surface_data
    }

    pub fn surface_state(&self) -> SurfaceState {
        self.surface_state
    }

    pub fn color_space(&self) -> ColorSpace {
        self.surface_data.color_space
    }

    pub fn with_matrix<F>(&mut self, f: F)
    where
        F: FnOnce(&mut skia_safe::Matrix) -> &skia_safe::Matrix,
    {
        f(&mut self.state.matrix);
    }

    pub fn dimensions(&self) -> (f32, f32) {
        (
            self.surface_data.bounds.width(),
            self.surface_data.bounds.height(),
        )
    }

    pub fn width(&self) -> f32 {
        self.surface_data.bounds.width()
    }
    pub fn height(&self) -> f32 {
        self.surface_data.bounds.height()
    }
    pub fn density(&self) -> f32 {
        self.surface_data.scale
    }

    #[inline]
    /// Runs before every draw. Skia uploads a raster image the moment a draw records it (a pattern
    /// fill, say), so another canvas's GL context being current puts the texture in the wrong one.
    pub(crate) fn ensure_current(&mut self) {
        if self.recording.is_none() {
            self.bind_surface();
        }
    }

    #[inline]
    pub(crate) fn bind_surface(&mut self) {
        #[cfg(feature = "gl")]
        if let Some(ref context) = self.gl_context {
            context.make_current();
        }
        // A drawable is taken only when the frame first draws; see `Context::present`.
        #[cfg(feature = "metal")]
        if self
            .metal_context
            .as_ref()
            .is_some_and(|c| !c.is_offscreen() && !c.has_current_drawable())
        {
            Self::acquire_drawable(self);
        }
    }

    #[inline]
    pub(crate) fn canvas(&mut self) -> &skia_safe::Canvas {
        match self.recording.as_mut() {
            Some(recording) => recording.canvas(),
            None => self.surface.canvas(),
        }
    }

    #[inline]
    pub fn with_canvas<F>(&mut self, f: F)
    where
        F: FnOnce(&skia_safe::Canvas),
    {
        self.ensure_current();
        f(self.canvas());
    }

    #[inline]
    pub fn with_canvas_dirty_path<F>(&mut self, f: F)
    where
        F: FnOnce(&skia_safe::Canvas, &mut Path),
    {
        self.ensure_current();
        let canvas = match self.recording.as_mut() {
            Some(recording) => recording.canvas(),
            None => self.surface.canvas(),
        };
        f(canvas, &mut self.path);
        self.surface_state = self.surface_state | SurfaceState::Pending;
    }

    #[inline]
    pub fn with_canvas_dirty<F>(&mut self, f: F)
    where
        F: FnOnce(&skia_safe::Canvas),
    {
        self.ensure_current();
        f(self.canvas());
        self.surface_state = self.surface_state | SurfaceState::Pending;
    }

    #[inline]
    pub fn with_canvas_dirty_paint<F>(&mut self, f: F)
    where
        F: FnOnce(&skia_safe::Canvas, &Paint),
    {
        self.ensure_current();
        let canvas = match self.recording.as_mut() {
            Some(recording) => recording.canvas(),
            None => self.surface.canvas(),
        };
        f(canvas, &self.state.paint);
        self.surface_state = self.surface_state | SurfaceState::Pending;
    }

    pub fn set_bounds(&mut self, _bounds: skia_safe::Rect) {}

    #[inline]
    pub fn update_bounds(&mut self, bounds: skia_safe::Rect) {
        self.surface_data.bounds = bounds;
    }

    #[inline]
    pub fn append<F>(&mut self, f: F)
    where
        F: FnOnce(&skia_safe::Canvas),
    {
        self.ensure_current();
        f(self.canvas());
        self.surface_state = self.surface_state | SurfaceState::Pending;
    }

    #[inline]
    pub fn flush(&mut self) {
        if self.surface_state.contains(SurfaceState::Pending) {
            self.surface_state = SurfaceState::Invalidating;
            self.flush_surface();
            self.surface_state = SurfaceState::None;
        }
    }

    #[inline]
    pub fn flush_and_sync_cpu(&mut self) {
        if self.surface_state.contains(SurfaceState::Pending) {
            self.surface_state = SurfaceState::Invalidating;
            self.flush_submit_and_sync_cpu();
            self.surface_state = SurfaceState::None;
        }
    }

    pub fn get_image(&mut self) -> Option<Image> {
        if let Some(image) = self.cached_snapshot() {
            return Some(image);
        }

        #[cfg(feature = "gl")]
        {
            if let Some(ref context) = self.gl_context {
                context.make_current();
            }
        }

        self.flush();

        if self.surface_data.engine == SurfaceEngine::CPU {
            return Some(self.surface.image_snapshot());
        }

        // read back once per change
        let generation = self.surface.generation_id();
        let snapshot = self.surface.image_snapshot();
        let image = snapshot.make_raster_image(self.direct_context.as_mut(), CachingHint::Allow)?;
        self.snapshot = Some((generation, image.clone()));
        Some(image)
    }

    /// The last readback, if nothing was drawn since.
    fn cached_snapshot(&mut self) -> Option<Image> {
        if self.recording.is_some() {
            return None;
        }
        let generation = self.surface.generation_id();
        match &self.snapshot {
            Some((cached, image)) if *cached == generation => Some(image.clone()),
            _ => None,
        }
    }

    pub fn draw_pixels(&mut self, image: &Image) {
        let canvas = self.canvas();
        canvas.save();
        canvas.reset_matrix();
        let mut paint = skia_safe::Paint::default();
        paint.set_blend_mode(BlendMode::Src);
        canvas.draw_image(image, (0., 0.), Some(&paint));
        canvas.restore();
    }

    pub fn get_image_no_flush(&mut self) -> Option<Image> {
        #[cfg(feature = "gl")]
        {
            if let Some(ref context) = self.gl_context {
                context.make_current();
            }
        }

        let snapshot = self.surface.image_snapshot();
        // A GPU snapshot is only readable through its context: copy it to the CPU.
        if self.surface_data.engine != SurfaceEngine::CPU {
            snapshot.make_raster_image(self.direct_context.as_mut(), Some(CachingHint::Allow))
        } else {
            Some(snapshot)
        }
    }

    pub fn as_data(&mut self) -> Vec<u8> {
        let bounds = self.surface_data.bounds;
        if bounds.is_empty() {
            return vec![];
        }
        let read_data = |image: &Image, bounds: skia_safe::Rect| {
            let width = bounds.width();
            let height = bounds.height();
            let mut info = ImageInfo::new(
                ISize::new(width as i32, height as i32),
                ColorType::RGBA8888,
                AlphaType::Unpremul,
                None,
            );
            let row_bytes = info.width() * 4;
            let mut pixels = vec![255u8; (row_bytes * info.height()) as usize];
            let _ = image.read_pixels(
                &mut info,
                pixels.as_mut_slice(),
                row_bytes as usize,
                IPoint::new(0, 0),
                CachingHint::Allow,
            );

            if image.image_info().color_type() == ColorType::BGRA8888 {
                canvas_core::image_asset::ImageAsset::bgra_to_rgba_in_place(pixels.as_mut_slice());
            }

            pixels
        };

        if let Some(ref cache) = self.get_image() {
            read_data(cache, bounds)
        } else {
            vec![]
        }
    }

    pub fn as_data_url(&mut self, format: &str, quality: c_uint) -> String {
        if self.surface_data.bounds.is_empty() {
            return "data:,".to_string();
        }

        // The render thread holds many contexts; read through this one.
        #[cfg(feature = "gl")]
        if let Some(ref context) = self.gl_context {
            context.make_current();
        }

        let image = self.surface.image_snapshot();

        let mut quality = quality;
        if quality > 100 {
            quality = 92;
        }
        let data_txt = "data:";
        let base_64_txt = ";base64,";
        let mut encoded_prefix =
            String::with_capacity(data_txt.len() + format.len() + base_64_txt.len());
        encoded_prefix.push_str("data:");
        encoded_prefix.push_str(format);
        encoded_prefix.push_str(";base64,");
        let data = image.encode(
            self.direct_context.as_mut(),
            match format {
                "image/jpg" | "image/jpeg" => EncodedImageFormat::JPEG,
                "image/webp" => EncodedImageFormat::WEBP,
                "image/gif" => EncodedImageFormat::GIF,
                "image/heif" | "image/heic" | "image/heif-sequence" | "image/heic-sequence" => {
                    EncodedImageFormat::HEIF
                }
                _ => EncodedImageFormat::PNG,
            },
            quality,
        );
        match data {
            Some(data) => {
                let encoded_data =
                    base64::engine::general_purpose::STANDARD.encode(data.as_bytes());
                if encoded_data.is_empty() {
                    return "data:,".to_string();
                }
                let mut encoded = String::with_capacity(encoded_prefix.len() + encoded_data.len());
                encoded.push_str(&encoded_prefix);
                encoded.push_str(&encoded_data);
                encoded
            }
            _ => "data:,".to_string(),
        }
    }

    #[inline]
    pub fn render_to_canvas_with_path<F>(&mut self, paint: &skia_safe::Paint, f: F)
    where
        F: Fn(&skia_safe::Canvas, &skia_safe::Paint, &mut Path),
    {
        self.ensure_current();
        let blend = self.state.global_composite_operation.get_blend_mode();
        // Fast path: most draw calls use SrcOver (the default)
        if !matches!(
            blend,
            BlendMode::SrcIn
                | BlendMode::SrcOut
                | BlendMode::DstIn
                | BlendMode::DstOut
                | BlendMode::DstATop
                | BlendMode::Src
        ) {
            self.with_canvas_dirty_path(|canvas, path| f(canvas, paint, path));
            return;
        }
        // Slow path: complex blend modes require PictureRecorder
        self.render_to_canvas_with_path_slow(paint, blend, f);
    }

    #[cold]
    fn render_to_canvas_with_path_slow<F>(
        &mut self,
        paint: &skia_safe::Paint,
        blend: BlendMode,
        f: F,
    ) where
        F: Fn(&skia_safe::Canvas, &skia_safe::Paint, &mut Path),
    {
        let mut layer_paint = paint.clone();
        layer_paint.set_anti_alias(true);
        layer_paint.set_blend_mode(BlendMode::SrcOver);
        let mut layer_recorder = skia_safe::PictureRecorder::new();
        layer_recorder.begin_recording(self.surface_data.bounds, false);
        let current_matrix = self.canvas().local_to_device();
        if let Some(layer) = layer_recorder.recording_canvas() {
            layer.set_matrix(&current_matrix);
            f(layer, &layer_paint, &mut self.path);
        }

        if let Some(pict) =
            layer_recorder.finish_recording_as_picture(Some(&self.surface_data.bounds))
        {
            let canvas = self.canvas();
            canvas.save();
            let mut blend_paint = skia_safe::Paint::default();
            blend_paint.set_anti_alias(true);
            blend_paint.set_blend_mode(blend);
            canvas.draw_picture(
                &pict,
                Some(&skia_safe::Matrix::new_identity()),
                Some(&blend_paint),
            );
            canvas.restore();
            self.surface_state = self.surface_state | SurfaceState::Pending;
        }
    }

    #[inline]
    pub fn render_to_canvas<F>(&mut self, paint: &skia_safe::Paint, f: F)
    where
        F: Fn(&skia_safe::Canvas, &skia_safe::Paint),
    {
        self.ensure_current();
        let blend = self.state.global_composite_operation.get_blend_mode();
        // Fast path: most draw calls use SrcOver (the default)
        if !matches!(
            blend,
            BlendMode::SrcIn
                | BlendMode::SrcOut
                | BlendMode::DstIn
                | BlendMode::DstOut
                | BlendMode::DstATop
                | BlendMode::Src
        ) {
            self.with_canvas_dirty(|canvas| f(canvas, paint));
            return;
        }
        // Slow path: complex blend modes
        self.render_to_canvas_slow(paint, blend, f);
    }

    #[cold]
    fn render_to_canvas_slow<F>(&mut self, paint: &skia_safe::Paint, blend: BlendMode, f: F)
    where
        F: Fn(&skia_safe::Canvas, &skia_safe::Paint),
    {
        let mut layer_paint = paint.clone();
        layer_paint.set_anti_alias(true);
        layer_paint.set_blend_mode(BlendMode::SrcOver);
        let mut layer_recorder = skia_safe::PictureRecorder::new();
        layer_recorder.begin_recording(self.surface_data.bounds, false);
        let current_matrix = self.canvas().local_to_device();
        if let Some(layer) = layer_recorder.recording_canvas() {
            layer.set_matrix(&current_matrix);
            f(layer, &layer_paint);
        }

        if let Some(pict) =
            layer_recorder.finish_recording_as_picture(Some(&self.surface_data.bounds))
        {
            let canvas = self.canvas();
            canvas.save();
            let mut blend_paint = skia_safe::Paint::default();
            blend_paint.set_anti_alias(true);
            blend_paint.set_blend_mode(blend);
            canvas.draw_picture(
                &pict,
                Some(&skia_safe::Matrix::new_identity()),
                Some(&blend_paint),
            );
            canvas.restore();
            self.surface_state = self.surface_state | SurfaceState::Pending;
        }
    }

    #[inline]
    pub fn render_text_to_canvas<F>(&mut self, paint: &skia_safe::Paint, f: F)
    where
        F: Fn(&skia_safe::Canvas, &skia_safe::Paint),
    {
        self.ensure_current();
        let blend = self.state.global_composite_operation.get_blend_mode();
        if !matches!(
            blend,
            BlendMode::SrcIn
                | BlendMode::SrcOut
                | BlendMode::DstIn
                | BlendMode::DstOut
                | BlendMode::DstATop
                | BlendMode::Src
        ) {
            f(self.canvas(), paint);
            self.surface_state = self.surface_state | SurfaceState::Pending;
            return;
        }
        self.render_text_to_canvas_slow(paint, blend, f);
    }

    #[cold]
    fn render_text_to_canvas_slow<F>(&mut self, paint: &skia_safe::Paint, blend: BlendMode, f: F)
    where
        F: Fn(&skia_safe::Canvas, &skia_safe::Paint),
    {
        let mut layer_paint = paint.clone();
        layer_paint.set_anti_alias(true);
        layer_paint.set_blend_mode(BlendMode::SrcOver);
        let mut layer_recorder = skia_safe::PictureRecorder::new();
        layer_recorder.begin_recording(self.surface_data.bounds, false);
        let current_matrix = skia_safe::M44::from(&self.state.matrix);
        if let Some(layer) = layer_recorder.recording_canvas() {
            layer.set_matrix(&current_matrix);
            f(layer, &layer_paint);
        }

        if let Some(pict) =
            layer_recorder.finish_recording_as_picture(Some(&self.surface_data.bounds))
        {
            let canvas = self.canvas();
            canvas.save();
            let mut blend_paint = skia_safe::Paint::default();
            blend_paint.set_anti_alias(true);
            blend_paint.set_blend_mode(blend);
            canvas.draw_picture(
                &pict,
                Some(&skia_safe::Matrix::new_identity()),
                Some(&blend_paint),
            );
            canvas.restore();
            self.surface_state = self.surface_state | SurfaceState::Pending;
        }
    }

    pub fn reset(&mut self) {
        self.reset_state();
        self.reset_transform();
        self.with_canvas_dirty(|canvas| {
            canvas.clear(Color::TRANSPARENT);
        });
    }

    pub fn reset_state(&mut self) {
        let direction = self.state.direction;
        self.state = State::default();
        self.state_stack.clear();
        self.state.direction = direction;
        let base = if self.recording.is_some() {
            recording::RECORDING_BASE
        } else {
            1
        };
        self.canvas().restore_to_count(base);
    }

    pub fn clear_canvas(&mut self) {
        self.with_canvas_dirty(|canvas| {
            canvas.clear(Color::TRANSPARENT);
        });
    }

    pub fn draw_on_surface(&mut self, surface: &mut Surface) {
        #[cfg(feature = "gl")]
        if let Some(ref context) = self.gl_context {
            context.make_current();
        }
        let src_surface = &mut self.surface;
        src_surface.draw(
            surface.canvas(),
            Point::new(0., 0.),
            FilterQuality::High,
            None,
        )
    }
}
