#![allow(dead_code)]
#![allow(non_snake_case)]
#![allow(non_camel_case_types)]
#![allow(clippy::too_many_arguments)]

pub use crate::names::ObjectKind;
use std::cell::{Ref, RefCell, RefMut};
use std::collections::HashMap;
use std::ffi::CString;
use std::os::raw::c_void;
#[cfg(not(any(target_os = "linux", target_os = "windows")))]
use std::ptr::NonNull;
use std::rc::Rc;

use canvas_core::context_attributes::PowerPreference;
use canvas_core::context_attributes::{ColorSpace, ContextAttributes};

pub fn get_sdk_version() -> i32 {
    18
}

/* Pixel storage modes */

pub const WEBGL_UNPACK_COLORSPACE_CONVERSION_WEBGL: u32 = 0x9243;

pub const WEBGL_UNPACK_FLIP_Y_WEBGL: u32 = 0x9240;

pub const WEBGL_UNPACK_PREMULTIPLY_ALPHA_WEBGL: u32 = 0x9241;

/* Pixel storage modes */

pub const WEBGL_BROWSER_DEFAULT_WEBGL: u32 = 0x9244;

#[allow(non_camel_case_types)]
#[derive(Copy, Clone, Debug, PartialOrd, PartialEq)]
pub enum WebGLExtensionType {
    EXT_blend_minmax,
    EXT_color_buffer_half_float,
    EXT_disjoint_timer_query,
    EXT_sRGB,
    EXT_shader_texture_lod,
    EXT_texture_filter_anisotropic,
    OES_element_index_uint,
    OES_standard_derivatives,
    OES_texture_float,
    OES_texture_float_linear,
    OES_texture_half_float,
    OES_texture_half_float_linear,
    OES_vertex_array_object,
    WEBGL_color_buffer_float,
    WEBGL_compressed_texture_atc,
    WEBGL_compressed_texture_etc1,
    WEBGL_compressed_texture_s3tc,
    WEBGL_compressed_texture_s3tc_srgb,
    WEBGL_compressed_texture_etc,
    WEBGL_compressed_texture_pvrtc,
    WEBGL_lose_context,
    ANGLE_instanced_arrays,
    WEBGL_depth_texture,
    WEBGL_draw_buffers,
    OES_fbo_render_mipmap,
    None,
    KHR_parallel_shader_compile,
    EXT_texture_compression_bptc,
    WEBGL_multi_draw,
    EXT_disjoint_timer_query_webgl2,
    WEBGL_compressed_texture_astc,
    WEBGL_debug_renderer_info,
    WEBGL_clip_cull_distance,
}

#[derive(Copy, Clone, Debug, PartialOrd, PartialEq)]
pub enum HowToClear {
    // Skip clearing the backbuffer.
    Skipped,
    // Clear the backbuffer.
    JustClear, // Combine webgl.clear() API with the backbuffer clear, so webgl.clear()

    // doesn't have to call glClear() again.
    CombinedClear,
}

pub enum WebGLResult {
    Boolean(bool),
    I32Array(Vec<i32>),
    U32Array(Vec<u32>),
    F32Array(Vec<f32>),
    BooleanArray(Vec<bool>),
    U32(u32),
    I32(i32),
    F32(f32),
    String(CString),
    None,
    /// 64-bit integers (timer query nanoseconds), exact up to 2^53.
    F64(f64),
}

#[derive(Copy, Clone, PartialOrd, PartialEq, Debug)]
pub enum WebGLVersion {
    V1,
    V2,
    NONE,
}

impl TryFrom<i32> for WebGLVersion {
    type Error = &'static str;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(Self::NONE),
            1 => Ok(Self::V1),
            2 => Ok(Self::V2),
            _ => Err("Invalid value!"),
        }
    }
}

#[derive(Clone)]
pub struct XrOpaqueFbo {
    pub active: bool,
    pub gl_fbo: u32,
    pub color_tex: u32,
    pub depth_stencil_rb: u32,
    pub width: u32,
    pub height: u32,
    pub(crate) owns_color_tex: bool,
    pub(crate) has_gl_resources: bool,
    #[cfg(target_os = "windows")]
    pub(crate) d3d11_images: HashMap<usize, (Rc<canvas_core::gpu::gl::D3D11TextureImage>, u32)>,
}

impl std::fmt::Debug for XrOpaqueFbo {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut s = f.debug_struct("XrOpaqueFbo");
        s.field("active", &self.active)
            .field("gl_fbo", &self.gl_fbo)
            .field("color_tex", &self.color_tex)
            .field("depth_stencil_rb", &self.depth_stencil_rb)
            .field("width", &self.width)
            .field("height", &self.height)
            .field("owns_color_tex", &self.owns_color_tex)
            .field("has_gl_resources", &self.has_gl_resources);
        #[cfg(target_os = "windows")]
        s.field("d3d11_images_len", &self.d3d11_images.len());
        s.finish()
    }
}

unsafe fn save_fbo_bindings(is_v2: bool) -> (i32, i32) {
    let mut prev_draw = 0i32;
    let mut prev_read = 0i32;
    if is_v2 {
        gl_bindings::GetIntegerv(gl_bindings::DRAW_FRAMEBUFFER_BINDING, &mut prev_draw);
        gl_bindings::GetIntegerv(gl_bindings::READ_FRAMEBUFFER_BINDING, &mut prev_read);
    } else {
        gl_bindings::GetIntegerv(gl_bindings::FRAMEBUFFER_BINDING, &mut prev_draw);
        prev_read = prev_draw;
    }
    (prev_draw, prev_read)
}

unsafe fn restore_fbo_bindings(is_v2: bool, prev_draw: i32, prev_read: i32) {
    if is_v2 {
        gl_bindings::BindFramebuffer(gl_bindings::DRAW_FRAMEBUFFER, prev_draw as u32);
        gl_bindings::BindFramebuffer(gl_bindings::READ_FRAMEBUFFER, prev_read as u32);
    } else {
        gl_bindings::BindFramebuffer(gl_bindings::FRAMEBUFFER, prev_draw as u32);
    }
}

#[cfg(target_os = "windows")]
fn create_d3d11_texture_image(
    d3d11_tex_ptr: usize,
) -> Option<canvas_core::gpu::gl::D3D11TextureImage> {
    if d3d11_tex_ptr == 0 {
        return None;
    }
    let raw: *mut c_void = d3d11_tex_ptr as *mut c_void;
    // SAFETY: `ID3D11Texture2D` is `#[repr(transparent)]` over `IUnknown(NonNull<c_void>)`,
    // matching `*mut c_void` in size and alignment. `D3D11TextureImage::new` borrows the
    // reference only to extract the raw COM pointer via `Interface::as_raw` without AddRef/Release.
    unsafe {
        let tex_ref = &*(&raw as *const *mut c_void).cast();
        debug_assert_eq!(
            std::mem::size_of_val(tex_ref),
            std::mem::size_of::<*mut c_void>()
        );
        canvas_core::gpu::gl::D3D11TextureImage::new(tex_ref)
    }
}

const XR_OPAQUE_FBO_ID_START: u32 = 0x4000_0001;

#[derive(Debug, Clone)]
pub(crate) struct WebGLStateInner {
    version: WebGLVersion,
    flip_y: bool,
    /// `UNPACK_PREMULTIPLY_ALPHA_WEBGL`.
    unpack_premultiply_alpha: bool,
    /// An error WebGL raised itself, reported by getError before the driver's.
    webgl_error: u32,
    clear_stencil: i32,
    clear_color: [f32; 4],
    scissor_enabled: bool,
    clear_depth: f32,
    color_mask: [bool; 4],
    stencil_mask: u32,
    stencil_mask_back: u32,
    stencil_func_ref: i32,
    stencil_func_ref_back: i32,
    stencil_func_mask: u32,
    stencil_func_mask_back: u32,
    depth_mask: bool,
    unpack_colorspace_conversion_webgl: i32,
    // Cached GL limits and runtime safety probe
    max_combined_texture_image_units: i32,
    max_uniform_buffer_bindings: i32,
    max_vertex_uniform_blocks: i32,
    max_fragment_uniform_blocks: i32,
    gpu_safe: bool,
    // Per-program cached active uniform block counts
    program_active_uniform_blocks: HashMap<u32, i32>,
    names: crate::names::ObjectNames,
    opaque_framebuffers: HashMap<u32, XrOpaqueFbo>,
    next_opaque_fbo_id: u32,
    bound_draw_framebuffer: u32,
    bound_read_framebuffer: u32,
    multi_draw: bool,
    clip_cull: bool,
    /// Original source of rewritten shaders, for getShaderSource.
    shader_sources: HashMap<u32, String>,
    draw_ids: HashMap<u32, i32>,
    /// Ids up to this one were made before the context was restored.
    stale_ids: u32,
}

impl WebGLStateInner {
    /// A new context's state.
    fn new(version: WebGLVersion) -> Self {
        Self {
            version,
            clear_stencil: 0,
            clear_color: [0., 0., 0., 0.],
            scissor_enabled: false,
            clear_depth: 1.,
            color_mask: [true, true, true, true],
            stencil_mask: 0xFFFFFFFF,
            stencil_mask_back: 0xFFFFFFFF,
            stencil_func_ref: 0,
            stencil_func_ref_back: 0,
            stencil_func_mask: 0xFFFFFFFF,
            stencil_func_mask_back: 0xFFFFFFFF,
            depth_mask: true,
            flip_y: false,
            unpack_premultiply_alpha: false,
            webgl_error: 0,
            unpack_colorspace_conversion_webgl: WEBGL_BROWSER_DEFAULT_WEBGL as i32,
            max_combined_texture_image_units: 0,
            max_uniform_buffer_bindings: 0,
            max_vertex_uniform_blocks: 0,
            max_fragment_uniform_blocks: 0,
            gpu_safe: false,
            program_active_uniform_blocks: HashMap::new(),
            multi_draw: false,
            clip_cull: false,
            shader_sources: HashMap::new(),
            draw_ids: HashMap::new(),
            names: Default::default(),
            opaque_framebuffers: HashMap::new(),
            next_opaque_fbo_id: XR_OPAQUE_FBO_ID_START,
            bound_draw_framebuffer: 0,
            bound_read_framebuffer: 0,
            stale_ids: 0,
        }
    }
}

/// Clears the errors GL has recorded.
fn drain_gl_errors() {
    for _ in 0..32 {
        if unsafe { gl_bindings::GetError() } == gl_bindings::NO_ERROR {
            break;
        }
    }
}

#[cfg(target_os = "android")]
pub(crate) struct HeldFrame {
    framebuffer: u32,
    renderbuffer: u32,
    width: i32,
    height: i32,
}

#[cfg(target_os = "android")]
impl HeldFrame {
    // glBlitFramebuffer is ES 3.0. WebGL 1 asks for a 2.0 context, which drivers make 3.x anyway.
    unsafe fn is_gles3() -> bool {
        let version = gl_bindings::GetString(gl_bindings::VERSION);
        !version.is_null()
            && std::ffi::CStr::from_ptr(version as _)
                .to_bytes()
                .starts_with(b"OpenGL ES 3")
    }

    unsafe fn take(width: i32, height: i32) -> Option<Self> {
        if width <= 0 || height <= 0 || !Self::is_gles3() {
            return None;
        }
        let mut previous = 0;
        gl_bindings::GetIntegerv(gl_bindings::RENDERBUFFER_BINDING, &mut previous);
        let mut renderbuffer = 0;
        gl_bindings::GenRenderbuffers(1, &mut renderbuffer);
        gl_bindings::BindRenderbuffer(gl_bindings::RENDERBUFFER, renderbuffer);
        gl_bindings::RenderbufferStorage(gl_bindings::RENDERBUFFER, gl_bindings::RGBA8, width, height);
        gl_bindings::BindRenderbuffer(gl_bindings::RENDERBUFFER, previous as u32);

        let mut framebuffer = 0;
        gl_bindings::GenFramebuffers(1, &mut framebuffer);
        let frame = Self {
            framebuffer,
            renderbuffer,
            width,
            height,
        };
        frame.blit(0, framebuffer, true);
        Some(frame)
    }

    unsafe fn blit_from(&self) {
        self.blit(self.framebuffer, 0, false);
    }

    unsafe fn blit(&self, read: u32, draw: u32, attach: bool) {
        let (mut read_binding, mut draw_binding) = (0, 0);
        gl_bindings::GetIntegerv(gl_bindings::READ_FRAMEBUFFER_BINDING, &mut read_binding);
        gl_bindings::GetIntegerv(gl_bindings::DRAW_FRAMEBUFFER_BINDING, &mut draw_binding);
        let scissor = gl_bindings::IsEnabled(gl_bindings::SCISSOR_TEST) != 0;

        gl_bindings::BindFramebuffer(gl_bindings::READ_FRAMEBUFFER, read);
        gl_bindings::BindFramebuffer(gl_bindings::DRAW_FRAMEBUFFER, draw);
        if attach {
            gl_bindings::FramebufferRenderbuffer(
                gl_bindings::DRAW_FRAMEBUFFER,
                gl_bindings::COLOR_ATTACHMENT0,
                gl_bindings::RENDERBUFFER,
                self.renderbuffer,
            );
        }
        gl_bindings::Disable(gl_bindings::SCISSOR_TEST);
        gl_bindings::BlitFramebuffer(
            0,
            0,
            self.width,
            self.height,
            0,
            0,
            self.width,
            self.height,
            gl_bindings::COLOR_BUFFER_BIT,
            gl_bindings::NEAREST,
        );

        if scissor {
            gl_bindings::Enable(gl_bindings::SCISSOR_TEST);
        }
        gl_bindings::BindFramebuffer(gl_bindings::READ_FRAMEBUFFER, read_binding as u32);
        gl_bindings::BindFramebuffer(gl_bindings::DRAW_FRAMEBUFFER, draw_binding as u32);
    }
}

#[cfg(target_os = "android")]
impl Drop for HeldFrame {
    fn drop(&mut self) {
        unsafe {
            gl_bindings::DeleteFramebuffers(1, &self.framebuffer);
            gl_bindings::DeleteRenderbuffers(1, &self.renderbuffer);
        }
    }
}

/// Android draws into the EGL surface, and drivers need not resolve a multisampled one for
/// copyTex*: copies from it read a resolved single-sample framebuffer instead. It is blitted on
/// ES 3, and read back into a texture on an ES 2 context.
#[cfg(target_os = "android")]
pub(crate) enum ResolvedRead {
    Blit(HeldFrame),
    Readback { framebuffer: u32, texture: u32 },
}

#[cfg(target_os = "android")]
impl ResolvedRead {
    /// `None` unless a copy of `x, y, width, height` reads the multisampled drawing buffer.
    pub(crate) fn take(
        state: &WebGLState,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
    ) -> Option<Self> {
        if !state.get_context_attributes().get_antialias() {
            return None;
        }
        let v2 = state.get_webgl_version() == WebGLVersion::V2;
        let mut binding = 0;
        unsafe {
            gl_bindings::GetIntegerv(
                if v2 {
                    gl_bindings::READ_FRAMEBUFFER_BINDING
                } else {
                    gl_bindings::FRAMEBUFFER_BINDING
                },
                &mut binding,
            );
        }
        if binding != 0 {
            return None;
        }
        let (surface_width, surface_height) = (
            state.get_drawing_buffer_width(),
            state.get_drawing_buffer_height(),
        );
        if let Some(frame) = unsafe { HeldFrame::take(surface_width, surface_height) } {
            unsafe {
                gl_bindings::BindFramebuffer(gl_bindings::READ_FRAMEBUFFER, frame.framebuffer)
            };
            return Some(Self::Blit(frame));
        }

        // Only the part of the copy inside the surface is read; GL handles the rest as before.
        let (left, bottom) = (x.max(0), y.max(0));
        let right = x.saturating_add(width).min(surface_width);
        let top = y.saturating_add(height).min(surface_height);
        if right <= left || top <= bottom {
            return None;
        }
        let (read_width, read_height) = (right - left, top - bottom);
        let mut pixels = vec![0u8; read_width as usize * read_height as usize * 4];
        unsafe {
            gl_bindings::ReadPixels(
                left,
                bottom,
                read_width,
                read_height,
                gl_bindings::RGBA,
                gl_bindings::UNSIGNED_BYTE,
                pixels.as_mut_ptr() as *mut c_void,
            );

            let mut previous = 0;
            gl_bindings::GetIntegerv(gl_bindings::TEXTURE_BINDING_2D, &mut previous);
            let mut texture = 0;
            gl_bindings::GenTextures(1, &mut texture);
            gl_bindings::BindTexture(gl_bindings::TEXTURE_2D, texture);
            gl_bindings::TexImage2D(
                gl_bindings::TEXTURE_2D,
                0,
                gl_bindings::RGBA as i32,
                surface_width,
                surface_height,
                0,
                gl_bindings::RGBA,
                gl_bindings::UNSIGNED_BYTE,
                std::ptr::null(),
            );
            gl_bindings::TexSubImage2D(
                gl_bindings::TEXTURE_2D,
                0,
                left,
                bottom,
                read_width,
                read_height,
                gl_bindings::RGBA,
                gl_bindings::UNSIGNED_BYTE,
                pixels.as_ptr() as *const c_void,
            );
            gl_bindings::BindTexture(gl_bindings::TEXTURE_2D, previous as u32);

            let mut framebuffer = 0;
            gl_bindings::GenFramebuffers(1, &mut framebuffer);
            gl_bindings::BindFramebuffer(gl_bindings::FRAMEBUFFER, framebuffer);
            gl_bindings::FramebufferTexture2D(
                gl_bindings::FRAMEBUFFER,
                gl_bindings::COLOR_ATTACHMENT0,
                gl_bindings::TEXTURE_2D,
                texture,
                0,
            );
            Some(Self::Readback {
                framebuffer,
                texture,
            })
        }
    }
}

#[cfg(target_os = "android")]
impl Drop for ResolvedRead {
    fn drop(&mut self) {
        unsafe {
            match self {
                Self::Blit(_) => gl_bindings::BindFramebuffer(gl_bindings::READ_FRAMEBUFFER, 0),
                Self::Readback {
                    framebuffer,
                    texture,
                } => {
                    gl_bindings::BindFramebuffer(gl_bindings::FRAMEBUFFER, 0);
                    gl_bindings::DeleteFramebuffers(1, framebuffer);
                    gl_bindings::DeleteTextures(1, texture);
                }
            }
        }
    }
}

#[derive(Debug)]
pub struct WebGLState {
    pub(crate) context: canvas_core::gpu::gl::GLContext,
    pub(crate) state: Rc<RefCell<WebGLStateInner>>,
    pub(crate) attributes: Rc<RefCell<ContextAttributes>>,
}

impl WebGLState {
    pub(crate) fn resized(&mut self) {
        //let mut state = self.0.write();
        //state.gl_context = GLContext::get_current();
    }

    fn get_state(&'_ self) -> Ref<'_, WebGLStateInner> {
        Ref::map(self.state.borrow(), |v| v)
    }

    fn get_state_mut(&'_ self) -> RefMut<'_, WebGLStateInner> {
        RefMut::map(self.state.borrow_mut(), |v| v)
    }

    fn get_attributes(&'_ self) -> Ref<'_, ContextAttributes> {
        Ref::map(self.attributes.borrow(), |v| v)
    }

    fn get_attributes_mut(&'_ self) -> RefMut<'_, ContextAttributes> {
        RefMut::map(self.attributes.borrow_mut(), |v| v)
    }

    pub fn get_version(&self) -> WebGLVersion {
        self.state.borrow().version
    }

    #[cfg(any(target_os = "ios", target_os = "macos", target_os = "visionos", target_os = "tvos"))]
    pub fn set_surface(&mut self, view: NonNull<std::ffi::c_void>) -> bool {
        self.context.set_surface(view)
    }

    /// After the view's layer changed size (`width` and `height` size an offscreen drawing buffer).
    #[cfg(any(target_os = "ios", target_os = "visionos", target_os = "tvos"))]
    pub fn resize_drawable(&mut self, width: i32, height: i32) {
        self.context.resize_drawable(width, height)
    }

    #[cfg(target_os = "android")]
    pub fn set_surface(
        &mut self,
        width: i32,
        height: i32,
        window: NonNull<std::ffi::c_void>,
    ) -> bool {
        let attr = &mut *self.attributes.borrow_mut();
        let handle = raw_window_handle::AndroidNdkWindowHandle::new(window);
        let handle = raw_window_handle::RawWindowHandle::AndroidNdk(handle);
        self.context.set_surface(attr, width, height, handle)
    }

    #[cfg(target_os = "android")]
    pub fn set_window_surface(
        &mut self,
        width: i32,
        height: i32,
        window: NonNull<std::ffi::c_void>,
    ) {
        let frame = if self.context.is_pbuffer()
            && self.context.get_surface_dimensions() == (width, height)
            && self.context.make_current()
        {
            unsafe { HeldFrame::take(width, height) }
        } else {
            None
        };
        let attr = &mut *self.attributes.borrow_mut();
        let handle = raw_window_handle::AndroidNdkWindowHandle::new(window);
        let handle = raw_window_handle::RawWindowHandle::AndroidNdk(handle);
        self.context.set_window_surface(attr, width, height, handle);
        if let Some(frame) = frame {
            if self.context.make_current() {
                unsafe { frame.blit_from() };
                self.context.swap_buffers();
            }
        }
    }

    #[cfg(any(target_os = "android", target_os = "linux", target_os = "windows"))]
    pub fn resize_pbuffer(&mut self, width: i32, height: i32) {
        // A new pbuffer starts blank; layout calls this without a size change.
        if self.context.is_pbuffer() && self.context.get_surface_dimensions() == (width, height) {
            return;
        }
        let attr = &mut *self.attributes.borrow_mut();
        self.context.resize_pbuffer(attr, width, height);
    }

    pub fn new_with_context(
        context: canvas_core::gpu::gl::GLContext,
        version: WebGLVersion,
    ) -> Self {
        context.make_current();
        let mut instance = Self {
            context,
            attributes: Rc::new(RefCell::new(ContextAttributes::new(
                true,
                true,
                true,
                false,
                PowerPreference::Default,
                true,
                false,
                false,
                false,
                false,
                false,
                version == WebGLVersion::V1,
                ColorSpace::Srgb,
            ))),
            state: Rc::new(RefCell::new(WebGLStateInner::new(version))),
        };

        // Probe and cache device limits / runtime safety
        instance.probe_and_cache_limits();

        instance
    }

    pub fn new_with_context_attributes(
        context: canvas_core::gpu::gl::GLContext,
        version: WebGLVersion,
        alpha: bool,
        antialias: bool,
        depth: bool,
        fail_if_major_performance_caveat: bool,
        power_preference: PowerPreference,
        premultiplied_alpha: bool,
        preserve_drawing_buffer: bool,
        stencil: bool,
        desynchronized: bool,
        xr_compatible: bool,
        is_canvas: bool,
        gl_legacy: bool,
    ) -> Self {
        context.make_current();
        let mut instance = Self {
            context,
            attributes: Rc::new(RefCell::new(ContextAttributes::new(
                alpha,
                antialias,
                depth,
                fail_if_major_performance_caveat,
                power_preference,
                premultiplied_alpha,
                preserve_drawing_buffer,
                stencil,
                desynchronized,
                xr_compatible,
                is_canvas,
                gl_legacy,
                ColorSpace::Srgb,
            ))),
            state: Rc::new(RefCell::new(WebGLStateInner::new(version))),
        };

        instance.probe_and_cache_limits();

        instance
    }

    #[cfg(any(target_os = "ios", target_os = "visionos", target_os = "tvos"))]
    pub fn snapshot(&self) -> Option<Vec<u8>> {
        self.context.snapshot()
    }

    // pub(crate) fn get_context(&self) -> &GLContext {
    //     &self.get().gl_context
    // }

    pub fn get_drawing_buffer_width(&self) -> i32 {
        self.context.get_surface_width()
    }

    pub fn get_drawing_buffer_height(&self) -> i32 {
        self.context.get_surface_height()
    }

    pub fn get_dimensions(&self) -> (i32, i32) {
        self.context.get_surface_dimensions()
    }

    pub(crate) fn set_antialias(&self, value: bool) {
        self.get_attributes_mut().set_antialias(value);
    }

    pub(crate) fn set_alpha(&self, value: bool) {
        self.get_attributes_mut().set_alpha(value);
    }
    pub(crate) fn set_webgl_version(&self, version: WebGLVersion) {
        self.get_state_mut().version = version;
    }

    pub(crate) fn set_gl_context(&mut self, context: canvas_core::gpu::gl::GLContext) {
        self.context = context;
    }
    pub fn get_webgl_version(&self) -> WebGLVersion {
        self.get_state().version
    }
    pub fn get_context_attributes(&self) -> ContextAttributes {
        let attributes = self.get_attributes_mut();
        *attributes
    }
    pub fn set_clear_color(&mut self, colors: [f32; 4]) {
        self.get_state_mut().clear_color = colors;
    }
    pub fn set_stencil_mask(&mut self, mask: u32) {
        self.get_state_mut().stencil_mask = mask;
    }
    pub fn set_stencil_mask_back(&mut self, mask: u32) {
        self.get_state_mut().stencil_mask_back = mask;
    }
    pub fn set_clear_depth(&mut self, depth: f32) {
        self.get_state_mut().clear_depth = depth;
    }
    pub fn set_clear_stencil(&mut self, stencil: i32) {
        self.get_state_mut().clear_stencil = stencil;
    }
    pub fn set_color_mask(&mut self, mask: [bool; 4]) {
        self.get_state_mut().color_mask = mask;
    }
    pub fn set_stencil_func_ref(&mut self, reference: i32) {
        self.get_state_mut().stencil_func_ref = reference;
    }
    pub fn set_stencil_func_ref_back(&mut self, reference: i32) {
        self.get_state_mut().stencil_func_ref_back = reference;
    }

    pub fn set_stencil_func_mask(&mut self, mask: u32) {
        self.get_state_mut().stencil_func_mask = mask;
    }

    pub fn set_stencil_func_mask_back(&mut self, mask: u32) {
        self.get_state_mut().stencil_func_mask_back = mask;
    }

    pub fn set_premultiplied_alpha(&mut self, premultiply: bool) {
        self.get_attributes_mut()
            .set_premultiplied_alpha(premultiply);
    }

    pub fn set_unpack_colorspace_conversion_webgl(&mut self, color_space: i32) {
        self.get_state_mut().unpack_colorspace_conversion_webgl = color_space;
    }

    pub fn set_unpack_premultiply_alpha(&mut self, premultiply: bool) {
        self.get_state_mut().unpack_premultiply_alpha = premultiply;
    }

    pub fn get_unpack_premultiply_alpha(&self) -> bool {
        self.get_state().unpack_premultiply_alpha
    }

    /// Records that object `id` is GL object `name` (0: making it failed).
    pub fn add_object(&self, kind: ObjectKind, id: u32, name: u32) {
        self.get_state_mut().names.insert(kind, id, name);
    }

    /// The GL name of object `id` (0 for none), or `None` when `id` has no live object (it was
    /// deleted, never made, or made before a restore), with the error WebGL raises for it.
    pub fn object(&self, kind: ObjectKind, id: u32) -> Option<u32> {
        let state = self.get_state();
        let name = state.names.name(kind, id);
        if name.is_none() {
            let foreign = id <= state.stale_ids;
            drop(state);
            self.set_webgl_error(match kind {
                ObjectKind::Program | ObjectKind::Shader if !foreign => gl_bindings::INVALID_VALUE,
                _ => gl_bindings::INVALID_OPERATION,
            });
        }
        name
    }

    /// `object` without raising an error.
    pub fn object_name(&self, kind: ObjectKind, id: u32) -> Option<u32> {
        self.get_state().names.name(kind, id)
    }

    /// The id of GL object `name`, 0 when it is none of this context's objects.
    pub fn object_id(&self, kind: ObjectKind, name: u32) -> u32 {
        self.get_state().names.id(kind, name)
    }

    /// Forgets object `id`, returning its GL name.
    pub fn remove_object(&self, kind: ObjectKind, id: u32) -> Option<u32> {
        self.get_state_mut().names.remove(kind, id)
    }

    /// Frees every object and clears the drawing buffer.
    pub fn lose_context(&mut self) {
        let webgl2 = matches!(self.get_webgl_version(), WebGLVersion::V2);
        self.make_current();
        unsafe {
            // GL keeps an active query or transform feedback, and the current program, alive.
            if webgl2 {
                let mut active = 0;
                gl_bindings::GetIntegerv(gl_bindings::TRANSFORM_FEEDBACK_ACTIVE, &mut active);
                if active != 0 {
                    gl_bindings::EndTransformFeedback();
                }
                for target in [
                    gl_bindings::ANY_SAMPLES_PASSED,
                    gl_bindings::ANY_SAMPLES_PASSED_CONSERVATIVE,
                    gl_bindings::TRANSFORM_FEEDBACK_PRIMITIVES_WRITTEN,
                ] {
                    let mut query = 0;
                    gl_bindings::GetQueryiv(target, gl_bindings::CURRENT_QUERY, &mut query);
                    if query != 0 {
                        gl_bindings::EndQuery(target);
                    }
                }
            }
            if gl_bindings::GetQueryivEXT::is_loaded() {
                let mut query = 0;
                gl_bindings::GetQueryivEXT(
                    timer::TIME_ELAPSED_EXT,
                    gl_bindings::CURRENT_QUERY_EXT,
                    &mut query,
                );
                if query != 0 {
                    gl_bindings::EndQueryEXT(timer::TIME_ELAPSED_EXT);
                }
            }
            gl_bindings::UseProgram(0);
        }
        let opaque_ids: Vec<u32> = self
            .get_state()
            .opaque_framebuffers
            .keys()
            .copied()
            .collect();
        for id in opaque_ids {
            self.destroy_xr_opaque_framebuffer(id);
        }
        let objects = self.get_state().names.live();
        for (kind, id) in objects {
            match kind {
                ObjectKind::Buffer => crate::webgl::canvas_native_webgl_delete_buffer(id, self),
                ObjectKind::Framebuffer => {
                    crate::webgl::canvas_native_webgl_delete_framebuffer(id, self)
                }
                ObjectKind::Renderbuffer => {
                    crate::webgl::canvas_native_webgl_delete_renderbuffer(id, self)
                }
                ObjectKind::Texture => crate::webgl::canvas_native_webgl_delete_texture(id, self),
                ObjectKind::Program => crate::webgl::canvas_native_webgl_delete_program(id, self),
                ObjectKind::Shader => crate::webgl::canvas_native_webgl_delete_shader(id, self),
                ObjectKind::Query if webgl2 => {
                    crate::webgl2::canvas_native_webgl2_delete_query_with_query(id, self)
                }
                ObjectKind::Query => EXT_disjoint_timer_query::delete_query_ext(id, self),
                ObjectKind::Sampler => {
                    crate::webgl2::canvas_native_webgl2_delete_sampler_with_sampler(id, self)
                }
                ObjectKind::TransformFeedback => {
                    crate::webgl2::canvas_native_webgl2_delete_transform_feedback(id, self)
                }
                ObjectKind::VertexArray if webgl2 => {
                    crate::webgl2::canvas_native_webgl2_delete_vertex_array_with_vertex_array(
                        id, self,
                    )
                }
                ObjectKind::VertexArray => {
                    OES_vertex_array_object::delete_vertex_array_oes(id, self)
                }
            }
        }
        crate::webgl::clear_drawing_buffer(self);
        drain_gl_errors();
    }

    /// Back to a new context's state. Ids up to `stale_ids` belong to the old context.
    pub fn restore_context(&mut self, stale_ids: u32) {
        let version = self.get_webgl_version();
        let webgl2 = matches!(version, WebGLVersion::V2);
        self.make_current();
        {
            let mut state = self.get_state_mut();
            let mut fresh = WebGLStateInner::new(version);
            fresh.max_combined_texture_image_units = state.max_combined_texture_image_units;
            fresh.max_uniform_buffer_bindings = state.max_uniform_buffer_bindings;
            fresh.max_vertex_uniform_blocks = state.max_vertex_uniform_blocks;
            fresh.max_fragment_uniform_blocks = state.max_fragment_uniform_blocks;
            fresh.gpu_safe = state.gpu_safe;
            fresh.stale_ids = stale_ids;
            *state = fresh;
        }
        let (width, height) = self.get_dimensions();
        unsafe {
            for cap in [
                gl_bindings::BLEND,
                gl_bindings::CULL_FACE,
                gl_bindings::DEPTH_TEST,
                gl_bindings::POLYGON_OFFSET_FILL,
                gl_bindings::SAMPLE_ALPHA_TO_COVERAGE,
                gl_bindings::SAMPLE_COVERAGE,
                gl_bindings::SCISSOR_TEST,
                gl_bindings::STENCIL_TEST,
            ] {
                gl_bindings::Disable(cap);
            }
            gl_bindings::Enable(gl_bindings::DITHER);
            gl_bindings::BlendColor(0., 0., 0., 0.);
            gl_bindings::BlendEquation(gl_bindings::FUNC_ADD);
            gl_bindings::BlendFunc(gl_bindings::ONE, gl_bindings::ZERO);
            gl_bindings::ClearColor(0., 0., 0., 0.);
            gl_bindings::ClearDepthf(1.);
            gl_bindings::ClearStencil(0);
            gl_bindings::ColorMask(1, 1, 1, 1);
            gl_bindings::DepthMask(1);
            gl_bindings::StencilMask(0xFFFFFFFF);
            gl_bindings::CullFace(gl_bindings::BACK);
            gl_bindings::FrontFace(gl_bindings::CCW);
            gl_bindings::DepthFunc(gl_bindings::LESS);
            gl_bindings::DepthRangef(0., 1.);
            gl_bindings::StencilFunc(gl_bindings::ALWAYS, 0, 0xFFFFFFFF);
            gl_bindings::StencilOp(gl_bindings::KEEP, gl_bindings::KEEP, gl_bindings::KEEP);
            gl_bindings::LineWidth(1.);
            gl_bindings::PolygonOffset(0., 0.);
            gl_bindings::SampleCoverage(1., 0);
            gl_bindings::Hint(gl_bindings::GENERATE_MIPMAP_HINT, gl_bindings::DONT_CARE);
            // OES_standard_derivatives' hint in WebGL 1; an error without it, drained below.
            gl_bindings::Hint(
                gl_bindings::FRAGMENT_SHADER_DERIVATIVE_HINT,
                gl_bindings::DONT_CARE,
            );
            gl_bindings::PixelStorei(gl_bindings::PACK_ALIGNMENT, 4);
            gl_bindings::PixelStorei(gl_bindings::UNPACK_ALIGNMENT, 4);
            gl_bindings::ActiveTexture(gl_bindings::TEXTURE0);
            gl_bindings::Viewport(0, 0, width, height);
            gl_bindings::Scissor(0, 0, width, height);
            if webgl2 {
                gl_bindings::Disable(gl_bindings::RASTERIZER_DISCARD);
                for pname in [
                    gl_bindings::PACK_ROW_LENGTH,
                    gl_bindings::PACK_SKIP_ROWS,
                    gl_bindings::PACK_SKIP_PIXELS,
                    gl_bindings::UNPACK_ROW_LENGTH,
                    gl_bindings::UNPACK_IMAGE_HEIGHT,
                    gl_bindings::UNPACK_SKIP_ROWS,
                    gl_bindings::UNPACK_SKIP_PIXELS,
                    gl_bindings::UNPACK_SKIP_IMAGES,
                ] {
                    gl_bindings::PixelStorei(pname, 0);
                }
            }
            // The default vertex array's attributes; the others were deleted.
            let mut attribs = 0;
            gl_bindings::GetIntegerv(gl_bindings::MAX_VERTEX_ATTRIBS, &mut attribs);
            for index in 0..attribs.max(0) as u32 {
                gl_bindings::DisableVertexAttribArray(index);
                gl_bindings::VertexAttribPointer(
                    index,
                    4,
                    gl_bindings::FLOAT,
                    0,
                    0,
                    std::ptr::null(),
                );
                gl_bindings::VertexAttrib4f(index, 0., 0., 0., 1.);
                if webgl2 {
                    gl_bindings::VertexAttribDivisor(index, 0);
                } else {
                    // Set only through ANGLE_instanced_arrays, whose GL entry point is loaded then.
                    let mut divisor = 0;
                    gl_bindings::GetVertexAttribiv(
                        index,
                        gl_bindings::VERTEX_ATTRIB_ARRAY_DIVISOR,
                        &mut divisor,
                    );
                    if divisor != 0 {
                        ext_gl::VertexAttribDivisor(index, 0);
                    }
                }
            }
        }
        // A view's default framebuffer may be a framebuffer object (iOS).
        crate::webgl::canvas_native_webgl_bind_frame_buffer(gl_bindings::FRAMEBUFFER, 0, self);
        if webgl2 {
            unsafe {
                let mut framebuffer = 0;
                gl_bindings::GetIntegerv(gl_bindings::FRAMEBUFFER_BINDING, &mut framebuffer);
                let buffer = if framebuffer == 0 {
                    gl_bindings::BACK
                } else {
                    gl_bindings::COLOR_ATTACHMENT0
                };
                gl_bindings::DrawBuffers(1, &buffer);
                gl_bindings::ReadBuffer(buffer);
            }
        }
        crate::webgl::clear_drawing_buffer(self);
        drain_gl_errors();
    }

    /// Records `error` for getError unless one is already pending, as GL keeps the first.
    pub fn set_webgl_error(&self, error: u32) {
        let mut state = self.get_state_mut();
        if state.webgl_error == 0 {
            state.webgl_error = error;
        }
    }

    pub fn take_webgl_error(&self) -> u32 {
        std::mem::take(&mut self.get_state_mut().webgl_error)
    }

    pub fn set_flip_y(&mut self, flip: bool) {
        self.get_state_mut().flip_y = flip;
    }

    pub fn get_alpha(&self) -> bool {
        self.get_attributes().get_alpha()
    }

    pub fn get_antialias(&self) -> bool {
        self.get_attributes().get_antialias()
    }

    pub fn get_depth(&self) -> bool {
        self.get_attributes().get_depth()
    }

    pub fn get_fail_if_major_performance_caveat(&self) -> bool {
        self.get_attributes().get_fail_if_major_performance_caveat()
    }

    pub fn get_power_preference(&self) -> PowerPreference {
        self.get_attributes().get_power_preference()
    }

    pub fn get_premultiplied_alpha(&self) -> bool {
        self.get_attributes().get_premultiplied_alpha()
    }

    pub fn get_preserve_drawing_buffer(&self) -> bool {
        self.get_attributes().get_preserve_drawing_buffer()
    }

    pub fn get_stencil(&self) -> bool {
        self.get_attributes().get_stencil()
    }

    pub fn get_desynchronized(&self) -> bool {
        self.get_attributes().get_desynchronized()
    }

    pub fn get_xr_compatible(&self) -> bool {
        self.get_attributes().get_xr_compatible()
    }

    pub fn set_xr_compatible(&mut self, compatible: bool) {
        self.get_attributes_mut().set_xr_compatible(compatible);
    }

    pub fn is_xr_opaque_framebuffer(&self, id: u32) -> bool {
        id != 0 && self.get_state().opaque_framebuffers.contains_key(&id)
    }

    pub fn xr_opaque_framebuffer_active(&self, id: u32) -> Option<bool> {
        if id == 0 {
            return None;
        }
        self.get_state()
            .opaque_framebuffers
            .get(&id)
            .map(|fbo| fbo.active)
    }

    pub fn xr_opaque_framebuffer(&self, id: u32) -> Option<XrOpaqueFbo> {
        self.get_state().opaque_framebuffers.get(&id).cloned()
    }

    pub(crate) fn set_bound_framebuffer(&self, target: u32, id: u32) {
        let mut state = self.get_state_mut();
        match target {
            gl_bindings::FRAMEBUFFER => {
                state.bound_draw_framebuffer = id;
                state.bound_read_framebuffer = id;
            }
            gl_bindings::DRAW_FRAMEBUFFER => {
                state.bound_draw_framebuffer = id;
            }
            gl_bindings::READ_FRAMEBUFFER => {
                state.bound_read_framebuffer = id;
            }
            _ => {}
        }
    }

    pub(crate) fn clear_bound_framebuffer(&self, id: u32) {
        if id == 0 {
            return;
        }
        let mut state = self.get_state_mut();
        if state.bound_draw_framebuffer == id {
            state.bound_draw_framebuffer = 0;
        }
        if state.bound_read_framebuffer == id {
            state.bound_read_framebuffer = 0;
        }
    }

    pub fn is_bound_framebuffer_opaque(&self, target: u32) -> bool {
        let state = self.get_state();
        let bound_id = match target {
            gl_bindings::READ_FRAMEBUFFER => state.bound_read_framebuffer,
            gl_bindings::FRAMEBUFFER | gl_bindings::DRAW_FRAMEBUFFER => {
                state.bound_draw_framebuffer
            }
            _ => 0,
        };
        bound_id != 0 && state.opaque_framebuffers.contains_key(&bound_id)
    }

    pub fn create_xr_opaque_framebuffer(
        &mut self,
        width: u32,
        height: u32,
        depth: bool,
        stencil: bool,
        antialias: bool,
    ) -> u32 {
        self.create_xr_opaque_framebuffer_with_textures(
            0, 0, width, height, depth, stencil, antialias,
        )
    }

    pub fn create_xr_opaque_framebuffer_with_textures(
        &mut self,
        external_color_tex: u32,
        external_depth_tex: u32,
        width: u32,
        height: u32,
        depth: bool,
        stencil: bool,
        _antialias: bool,
    ) -> u32 {
        let width = width.max(1);
        let height = height.max(1);
        let id = {
            let mut state = self.get_state_mut();
            let id = state.next_opaque_fbo_id;
            state.next_opaque_fbo_id = state
                .next_opaque_fbo_id
                .wrapping_add(1)
                .max(XR_OPAQUE_FBO_ID_START);
            id
        };

        let is_v2 = self.get_webgl_version() == WebGLVersion::V2;
        let has_gl = self.make_current() && gl_bindings::GenFramebuffers::is_loaded();

        let (gl_fbo, color_tex, depth_stencil_rb, owns_color_tex, has_gl_resources) = if has_gl {
            unsafe {
                let (prev_draw_fbo, prev_read_fbo) = save_fbo_bindings(is_v2);
                let mut prev_tex = 0i32;
                let mut prev_rb = 0i32;
                gl_bindings::GetIntegerv(gl_bindings::TEXTURE_BINDING_2D, &mut prev_tex);
                gl_bindings::GetIntegerv(gl_bindings::RENDERBUFFER_BINDING, &mut prev_rb);

                let mut fbo = 0u32;
                gl_bindings::GenFramebuffers(1, &mut fbo);
                if fbo == 0 {
                    return 0;
                }
                gl_bindings::BindFramebuffer(gl_bindings::FRAMEBUFFER, fbo);

                let (color_tex, owns_color_tex) = if external_color_tex != 0 {
                    (external_color_tex, false)
                } else {
                    let mut tex = 0u32;
                    gl_bindings::GenTextures(1, &mut tex);
                    gl_bindings::BindTexture(gl_bindings::TEXTURE_2D, tex);
                    gl_bindings::TexParameteri(
                        gl_bindings::TEXTURE_2D,
                        gl_bindings::TEXTURE_MIN_FILTER,
                        gl_bindings::LINEAR as i32,
                    );
                    gl_bindings::TexParameteri(
                        gl_bindings::TEXTURE_2D,
                        gl_bindings::TEXTURE_MAG_FILTER,
                        gl_bindings::LINEAR as i32,
                    );
                    gl_bindings::TexParameteri(
                        gl_bindings::TEXTURE_2D,
                        gl_bindings::TEXTURE_WRAP_S,
                        gl_bindings::CLAMP_TO_EDGE as i32,
                    );
                    gl_bindings::TexParameteri(
                        gl_bindings::TEXTURE_2D,
                        gl_bindings::TEXTURE_WRAP_T,
                        gl_bindings::CLAMP_TO_EDGE as i32,
                    );
                    let internal_format = if is_v2 {
                        gl_bindings::RGBA8 as i32
                    } else {
                        gl_bindings::RGBA as i32
                    };
                    gl_bindings::TexImage2D(
                        gl_bindings::TEXTURE_2D,
                        0,
                        internal_format,
                        width as i32,
                        height as i32,
                        0,
                        gl_bindings::RGBA,
                        gl_bindings::UNSIGNED_BYTE,
                        std::ptr::null(),
                    );
                    (tex, true)
                };

                if color_tex != 0 {
                    gl_bindings::FramebufferTexture2D(
                        gl_bindings::FRAMEBUFFER,
                        gl_bindings::COLOR_ATTACHMENT0,
                        gl_bindings::TEXTURE_2D,
                        color_tex,
                        0,
                    );
                }

                let mut depth_stencil_rb = 0u32;
                if external_depth_tex != 0 {
                    let attachment = if stencil {
                        gl_bindings::DEPTH_STENCIL_ATTACHMENT
                    } else {
                        gl_bindings::DEPTH_ATTACHMENT
                    };
                    gl_bindings::FramebufferTexture2D(
                        gl_bindings::FRAMEBUFFER,
                        attachment,
                        gl_bindings::TEXTURE_2D,
                        external_depth_tex,
                        0,
                    );
                } else if depth || stencil {
                    gl_bindings::GenRenderbuffers(1, &mut depth_stencil_rb);
                    if depth_stencil_rb != 0 {
                        gl_bindings::BindRenderbuffer(
                            gl_bindings::RENDERBUFFER,
                            depth_stencil_rb,
                        );
                        if depth && stencil {
                            gl_bindings::RenderbufferStorage(
                                gl_bindings::RENDERBUFFER,
                                gl_bindings::DEPTH24_STENCIL8,
                                width as i32,
                                height as i32,
                            );
                            if is_v2 {
                                gl_bindings::FramebufferRenderbuffer(
                                    gl_bindings::FRAMEBUFFER,
                                    gl_bindings::DEPTH_STENCIL_ATTACHMENT,
                                    gl_bindings::RENDERBUFFER,
                                    depth_stencil_rb,
                                );
                            } else {
                                gl_bindings::FramebufferRenderbuffer(
                                    gl_bindings::FRAMEBUFFER,
                                    gl_bindings::DEPTH_ATTACHMENT,
                                    gl_bindings::RENDERBUFFER,
                                    depth_stencil_rb,
                                );
                                gl_bindings::FramebufferRenderbuffer(
                                    gl_bindings::FRAMEBUFFER,
                                    gl_bindings::STENCIL_ATTACHMENT,
                                    gl_bindings::RENDERBUFFER,
                                    depth_stencil_rb,
                                );
                            }
                        } else if depth {
                            let fmt = if is_v2 {
                                gl_bindings::DEPTH_COMPONENT24
                            } else {
                                gl_bindings::DEPTH_COMPONENT16
                            };
                            gl_bindings::RenderbufferStorage(
                                gl_bindings::RENDERBUFFER,
                                fmt,
                                width as i32,
                                height as i32,
                            );
                            gl_bindings::FramebufferRenderbuffer(
                                gl_bindings::FRAMEBUFFER,
                                gl_bindings::DEPTH_ATTACHMENT,
                                gl_bindings::RENDERBUFFER,
                                depth_stencil_rb,
                            );
                        } else {
                            gl_bindings::RenderbufferStorage(
                                gl_bindings::RENDERBUFFER,
                                gl_bindings::STENCIL_INDEX8,
                                width as i32,
                                height as i32,
                            );
                            gl_bindings::FramebufferRenderbuffer(
                                gl_bindings::FRAMEBUFFER,
                                gl_bindings::STENCIL_ATTACHMENT,
                                gl_bindings::RENDERBUFFER,
                                depth_stencil_rb,
                            );
                        }
                    }
                }

                gl_bindings::BindRenderbuffer(gl_bindings::RENDERBUFFER, prev_rb as u32);
                gl_bindings::BindTexture(gl_bindings::TEXTURE_2D, prev_tex as u32);
                restore_fbo_bindings(is_v2, prev_draw_fbo, prev_read_fbo);
                (fbo, color_tex, depth_stencil_rb, owns_color_tex, true)
            }
        } else {
            #[cfg(test)]
            {
                (id, external_color_tex, 0, false, false)
            }
            #[cfg(not(test))]
            {
                return 0;
            }
        };

        self.add_object(ObjectKind::Framebuffer, id, gl_fbo);
        self.get_state_mut().opaque_framebuffers.insert(
            id,
            XrOpaqueFbo {
                active: false,
                gl_fbo,
                color_tex,
                depth_stencil_rb,
                width,
                height,
                owns_color_tex,
                has_gl_resources,
                #[cfg(target_os = "windows")]
                d3d11_images: HashMap::new(),
            },
        );
        id
    }

    pub fn set_xr_opaque_framebuffer_active(&mut self, id: u32, active: bool) {
        let mut unbind_draw = false;
        let mut unbind_read = false;
        let mut has_gl_resources = false;
        {
            let mut state = self.get_state_mut();
            let Some(fbo) = state.opaque_framebuffers.get_mut(&id) else {
                return;
            };
            fbo.active = active;
            has_gl_resources = fbo.has_gl_resources;
            if !active {
                if state.bound_draw_framebuffer == id {
                    state.bound_draw_framebuffer = 0;
                    unbind_draw = true;
                }
                if state.bound_read_framebuffer == id {
                    state.bound_read_framebuffer = 0;
                    unbind_read = true;
                }
            }
        }
        if (unbind_draw || unbind_read) && has_gl_resources && self.make_current() {
            #[cfg(any(target_os = "ios", target_os = "visionos", target_os = "tvos"))]
            {
                if unbind_draw && unbind_read {
                    self.context.bind_drawable();
                } else {
                    let is_v2 = self.get_webgl_version() == WebGLVersion::V2;
                    let (prev_draw, prev_read) = unsafe { save_fbo_bindings(is_v2) };
                    self.context.bind_drawable();
                    if is_v2 {
                        unsafe {
                            if !unbind_draw {
                                gl_bindings::BindFramebuffer(
                                    gl_bindings::DRAW_FRAMEBUFFER,
                                    prev_draw as u32,
                                );
                            }
                            if !unbind_read {
                                gl_bindings::BindFramebuffer(
                                    gl_bindings::READ_FRAMEBUFFER,
                                    prev_read as u32,
                                );
                            }
                        }
                    }
                }
            }
            #[cfg(not(any(target_os = "ios", target_os = "visionos", target_os = "tvos")))]
            unsafe {
                if unbind_draw && unbind_read {
                    gl_bindings::BindFramebuffer(gl_bindings::FRAMEBUFFER, 0);
                } else if unbind_draw {
                    gl_bindings::BindFramebuffer(gl_bindings::DRAW_FRAMEBUFFER, 0);
                } else {
                    gl_bindings::BindFramebuffer(gl_bindings::READ_FRAMEBUFFER, 0);
                }
            }
        }
    }

    pub fn attach_xr_opaque_framebuffer_color_texture(&mut self, id: u32, gl_tex: u32) {
        let is_v2 = self.get_webgl_version() == WebGLVersion::V2;
        let info = {
            let mut state = self.get_state_mut();
            let Some(fbo) = state.opaque_framebuffers.get_mut(&id) else {
                return;
            };
            let prev_tex = fbo.color_tex;
            let prev_owns = fbo.owns_color_tex;
            fbo.color_tex = gl_tex;
            fbo.owns_color_tex = false;
            (fbo.gl_fbo, prev_tex, prev_owns, fbo.has_gl_resources)
        };
        let (gl_fbo, prev_tex, prev_owns, has_gl_resources) = info;
        if has_gl_resources && gl_fbo != 0 && self.make_current() {
            unsafe {
                let (prev_draw_fbo, prev_read_fbo) = save_fbo_bindings(is_v2);
                gl_bindings::BindFramebuffer(gl_bindings::FRAMEBUFFER, gl_fbo);
                gl_bindings::FramebufferTexture2D(
                    gl_bindings::FRAMEBUFFER,
                    gl_bindings::COLOR_ATTACHMENT0,
                    gl_bindings::TEXTURE_2D,
                    gl_tex,
                    0,
                );
                restore_fbo_bindings(is_v2, prev_draw_fbo, prev_read_fbo);
                if prev_owns && prev_tex != 0 && prev_tex != gl_tex {
                    gl_bindings::DeleteTextures(1, &prev_tex);
                }
            }
        }
    }

    /// Binds a borrowed Windows OpenXR `ID3D11Texture2D*` into ANGLE via
    /// `EGL_ANGLE_image_d3d11_texture` and attaches the aliased GL texture to
    /// `COLOR_ATTACHMENT0` of the opaque framebuffer, caching the `D3D11TextureImage`
    /// per texture pointer so swapchain images do not recreate EGLImages every frame.
    pub fn attach_xr_opaque_framebuffer_d3d11_texture(&mut self, id: u32, d3d11_tex_ptr: usize) {
        #[cfg(not(target_os = "windows"))]
        {
            let _ = (id, d3d11_tex_ptr);
        }
        #[cfg(target_os = "windows")]
        {
            if id == 0 || d3d11_tex_ptr == 0 {
                return;
            }
            let is_v2 = self.get_webgl_version() == WebGLVersion::V2;
            let lookup = {
                let state = self.get_state();
                let Some(fbo) = state.opaque_framebuffers.get(&id) else {
                    return;
                };
                (
                    fbo.gl_fbo,
                    fbo.has_gl_resources,
                    fbo.d3d11_images.get(&d3d11_tex_ptr).map(|(_, tex)| *tex),
                )
            };
            let (gl_fbo, has_gl_resources, cached_tex) = lookup;
            if !has_gl_resources || gl_fbo == 0 || !self.make_current() {
                return;
            }

            let gl_tex = if let Some(tex) = cached_tex {
                tex
            } else {
                let Some(image) = create_d3d11_texture_image(d3d11_tex_ptr) else {
                    return;
                };
                let mut tex = 0u32;
                unsafe {
                    let mut prev_tex = 0i32;
                    gl_bindings::GetIntegerv(gl_bindings::TEXTURE_BINDING_2D, &mut prev_tex);
                    gl_bindings::GenTextures(1, &mut tex);
                    if tex == 0 {
                        return;
                    }
                    gl_bindings::BindTexture(gl_bindings::TEXTURE_2D, tex);
                    gl_bindings::TexParameteri(
                        gl_bindings::TEXTURE_2D,
                        gl_bindings::TEXTURE_MIN_FILTER,
                        gl_bindings::LINEAR as i32,
                    );
                    gl_bindings::TexParameteri(
                        gl_bindings::TEXTURE_2D,
                        gl_bindings::TEXTURE_MAG_FILTER,
                        gl_bindings::LINEAR as i32,
                    );
                    gl_bindings::TexParameteri(
                        gl_bindings::TEXTURE_2D,
                        gl_bindings::TEXTURE_WRAP_S,
                        gl_bindings::CLAMP_TO_EDGE as i32,
                    );
                    gl_bindings::TexParameteri(
                        gl_bindings::TEXTURE_2D,
                        gl_bindings::TEXTURE_WRAP_T,
                        gl_bindings::CLAMP_TO_EDGE as i32,
                    );
                    gl_bindings::BindTexture(gl_bindings::TEXTURE_2D, prev_tex as u32);
                }
                if !image.attach(tex) {
                    unsafe {
                        gl_bindings::DeleteTextures(1, &tex);
                    }
                    return;
                }
                let mut state = self.get_state_mut();
                let Some(fbo) = state.opaque_framebuffers.get_mut(&id) else {
                    unsafe {
                        gl_bindings::DeleteTextures(1, &tex);
                    }
                    return;
                };
                fbo.d3d11_images.insert(d3d11_tex_ptr, (Rc::new(image), tex));
                tex
            };

            let (prev_tex, prev_owns) = {
                let mut state = self.get_state_mut();
                let Some(fbo) = state.opaque_framebuffers.get_mut(&id) else {
                    return;
                };
                let prev_tex = fbo.color_tex;
                let prev_owns = fbo.owns_color_tex;
                fbo.color_tex = gl_tex;
                // Ownership of `gl_tex` lives in `fbo.d3d11_images`.
                fbo.owns_color_tex = false;
                (prev_tex, prev_owns)
            };

            unsafe {
                let (prev_draw_fbo, prev_read_fbo) = save_fbo_bindings(is_v2);
                gl_bindings::BindFramebuffer(gl_bindings::FRAMEBUFFER, gl_fbo);
                gl_bindings::FramebufferTexture2D(
                    gl_bindings::FRAMEBUFFER,
                    gl_bindings::COLOR_ATTACHMENT0,
                    gl_bindings::TEXTURE_2D,
                    gl_tex,
                    0,
                );
                restore_fbo_bindings(is_v2, prev_draw_fbo, prev_read_fbo);
                if prev_owns && prev_tex != 0 && prev_tex != gl_tex {
                    gl_bindings::DeleteTextures(1, &prev_tex);
                }
            }
        }
    }

    pub fn destroy_xr_opaque_framebuffer(&mut self, id: u32) {
        let fbo = {
            let mut state = self.get_state_mut();
            let fbo = state.opaque_framebuffers.remove(&id);
            state.names.remove(ObjectKind::Framebuffer, id);
            if state.bound_draw_framebuffer == id {
                state.bound_draw_framebuffer = 0;
            }
            if state.bound_read_framebuffer == id {
                state.bound_read_framebuffer = 0;
            }
            fbo
        };
        if let Some(mut fbo) = fbo {
            if fbo.has_gl_resources && self.make_current() {
                unsafe {
                    if fbo.gl_fbo != 0 {
                        gl_bindings::DeleteFramebuffers(1, &fbo.gl_fbo);
                    }
                    if fbo.depth_stencil_rb != 0 {
                        gl_bindings::DeleteRenderbuffers(1, &fbo.depth_stencil_rb);
                    }
                    if fbo.owns_color_tex && fbo.color_tex != 0 {
                        gl_bindings::DeleteTextures(1, &fbo.color_tex);
                    }
                    #[cfg(target_os = "windows")]
                    {
                        for (_img, tex) in fbo.d3d11_images.values() {
                            if *tex != 0 {
                                gl_bindings::DeleteTextures(1, tex);
                            }
                        }
                        fbo.d3d11_images.clear();
                    }
                }
            }
        }
    }

    pub fn get_scissor_enabled(&self) -> bool {
        self.get_state().scissor_enabled
    }

    pub fn set_scissor_enabled(&self, enabled: bool) {
        self.get_state_mut().scissor_enabled = enabled;
    }

    pub fn get_depth_mask(&self) -> bool {
        self.get_state().depth_mask
    }

    pub fn get_clear_stencil(&self) -> i32 {
        self.get_state().clear_stencil
    }
    pub fn get_stencil_mask(&self) -> u32 {
        self.get_state().stencil_mask
    }

    pub fn get_clear_color(&self) -> [f32; 4] {
        self.get_state().clear_color
    }

    pub fn get_color_mask(&self) -> [bool; 4] {
        self.get_state().color_mask
    }

    pub fn get_clear_depth(&self) -> f32 {
        self.get_state().clear_depth
    }

    pub fn get_flip_y(&self) -> bool {
        self.get_state().flip_y
    }

    pub fn get_unpack_colorspace_conversion_webgl(&self) -> i32 {
        self.get_state().unpack_colorspace_conversion_webgl
    }

    pub fn drawing_buffer_width(&self) -> i32 {
        self.get_drawing_buffer_width()
    }

    pub fn drawing_buffer_height(&self) -> i32 {
        self.get_drawing_buffer_height()
    }

    pub fn make_current(&self) -> bool {
        self.context.make_current()
    }

    pub fn swap_buffers(&self) -> bool {
        self.context.swap_buffers()
    }

    /// Windows: shows a texture-backed context (`GLContext::create_texture_context`) in a WinUI
    /// `SwapChainPanel`. UI thread.
    #[cfg(target_os = "windows")]
    pub unsafe fn attach_swap_chain_panel(&mut self, panel: *mut std::ffi::c_void) -> bool {
        let alpha = self.get_attributes().get_alpha();
        unsafe { self.context.attach_swap_chain_panel(panel, alpha) }
    }

    /// `attach_swap_chain_panel` for a context on another thread than the UI's: the swapchain to
    /// show in the panel there.
    #[cfg(target_os = "windows")]
    pub fn create_panel_swap_chain(&mut self) -> Option<canvas_core::gpu::dxgi::SwapChainRef> {
        let alpha = self.get_attributes().get_alpha();
        self.context.create_panel_swap_chain(alpha)
    }

    /// Presents into a XAML `SurfaceImageSource` instead (a canvas that blends with the page).
    #[cfg(target_os = "windows")]
    pub unsafe fn attach_xaml_surface(&mut self, source: *mut std::ffi::c_void) -> bool {
        unsafe { self.context.attach_xaml_surface(source) }
    }

    /// `attach_xaml_surface` for a context on another thread than the UI's.
    #[cfg(target_os = "windows")]
    pub fn attach_xaml_handoff(&mut self, handoff: std::sync::Arc<canvas_core::gpu::dxgi::XamlHandoff>) -> bool {
        self.context.attach_xaml_handoff(handoff)
    }

    #[cfg(target_os = "windows")]
    pub fn detach_view(&mut self) {
        self.context.detach_view()
    }

    /// `present` for a context on a thread of its own (`GLContext::present_or_hold`).
    #[cfg(target_os = "windows")]
    pub fn present_or_hold(&self) -> bool {
        self.context.present_or_hold()
    }

    /// `true` while a frame `present_or_hold` held is still waiting for the display.
    #[cfg(target_os = "windows")]
    pub fn present_held(&self) -> bool {
        self.context.present_held()
    }

    #[cfg(target_os = "windows")]
    pub fn set_swap_chain_transform(&self, scale_x: f32, scale_y: f32, offset_x: f32, offset_y: f32) -> bool {
        self.context.set_swap_chain_transform(scale_x, scale_y, offset_x, offset_y)
    }

    /// Windows: finishes the frame and presents it when on screen.
    #[cfg(target_os = "windows")]
    pub fn present(&self) -> bool {
        self.context.present()
    }

    /// Windows: resizes a texture-backed drawing buffer (and its swapchain); clears it.
    #[cfg(target_os = "windows")]
    pub fn resize_texture_surface(&mut self, width: i32, height: i32) -> bool {
        self.context.resize_texture_surface(width, height)
    }

    pub fn gl_context(&self) -> &canvas_core::gpu::gl::GLContext {
        &self.context
    }

    pub fn make_current_and_swap_buffers(&self) -> bool {
        let made = self.context.make_current();
        let swapped = self.context.swap_buffers();
        made && swapped
    }

    /// Probe GL for conservative capability values and a small runtime UBO test
    /// to detect broken/partial WebGL2/GLES3 drivers and cache results.
    pub fn probe_and_cache_limits(&mut self) {
        self.context.make_current();

        // MAX_COMBINED_TEXTURE_IMAGE_UNITS is available in GLES2 and GLES3
        let mut max_units: i32 = 0;
        unsafe {
            gl_bindings::GetIntegerv(
                gl_bindings::MAX_COMBINED_TEXTURE_IMAGE_UNITS,
                &mut max_units,
            )
        }
        self.state.borrow_mut().max_combined_texture_image_units = max_units;

        if self.get_version() == WebGLVersion::V2 {
            let mut max_ub: i32 = 0;
            unsafe {
                gl_bindings::GetIntegerv(gl_bindings::MAX_UNIFORM_BUFFER_BINDINGS, &mut max_ub)
            }
            self.state.borrow_mut().max_uniform_buffer_bindings = max_ub;

            let mut max_vub: i32 = 0;
            unsafe {
                gl_bindings::GetIntegerv(gl_bindings::MAX_VERTEX_UNIFORM_BLOCKS, &mut max_vub)
            }
            self.state.borrow_mut().max_vertex_uniform_blocks = max_vub;

            let mut max_fub: i32 = 0;
            unsafe {
                gl_bindings::GetIntegerv(gl_bindings::MAX_FRAGMENT_UNIFORM_BLOCKS, &mut max_fub)
            }
            self.state.borrow_mut().max_fragment_uniform_blocks = max_fub;

            // Quick runtime UBO smoke-test: create a small UBO, bind base, check for GL errors
            let mut buf: u32 = 0;
            unsafe {
                gl_bindings::GenBuffers(1, &mut buf);
                gl_bindings::BindBuffer(gl_bindings::UNIFORM_BUFFER, buf);
                gl_bindings::BufferData(
                    gl_bindings::UNIFORM_BUFFER,
                    16,
                    std::ptr::null(),
                    gl_bindings::DYNAMIC_DRAW,
                );
                gl_bindings::BindBufferBase(gl_bindings::UNIFORM_BUFFER, 0, buf);
            }
            let err = unsafe { gl_bindings::GetError() };
            unsafe {
                gl_bindings::BindBuffer(gl_bindings::UNIFORM_BUFFER, 0);
                if buf != 0 {
                    gl_bindings::DeleteBuffers(1, &buf);
                }
            }
            self.state.borrow_mut().gpu_safe = err == gl_bindings::NO_ERROR;
            if !self.state.borrow().gpu_safe {
                log::warn!(
                    "GPU safety probe failed (GetError = {}). Disabling GPU-only paths.",
                    err
                );
            }
        }
    }

    /// Return the cached max combined texture units (0 if unknown)
    pub fn get_max_combined_texture_image_units(&self) -> i32 {
        self.state.borrow().max_combined_texture_image_units
    }

    /// Return the cached max uniform buffer bindings (0 if unknown)
    pub fn get_max_uniform_buffer_bindings(&self) -> i32 {
        self.state.borrow().max_uniform_buffer_bindings
    }

    /// Whether a conservative GPU path appears safe on this device
    pub fn is_gpu_safe(&self) -> bool {
        self.state.borrow().gpu_safe
    }

    /// Get cached active uniform-block count for a program. If not cached and
    /// the context is WebGL2, the value is queried from GL and cached.
    pub fn get_program_active_uniform_blocks(&self, program: u32) -> Option<i32> {
        if let Some(v) = self
            .state
            .borrow()
            .program_active_uniform_blocks
            .get(&program)
        {
            return Some(*v);
        }
        if self.get_version() != WebGLVersion::V2 {
            return None;
        }
        self.context.make_current();
        let mut active_blocks: i32 = 0;
        unsafe {
            gl_bindings::GetProgramiv(
                program,
                gl_bindings::ACTIVE_UNIFORM_BLOCKS,
                &mut active_blocks,
            )
        }
        self.state
            .borrow_mut()
            .program_active_uniform_blocks
            .insert(program, active_blocks);
        Some(active_blocks)
    }

    /// Drops the cached active uniform-block count for a program (after linking it again)
    pub fn forget_program_active_uniform_blocks(&mut self, program: u32) {
        self.state
            .borrow_mut()
            .program_active_uniform_blocks
            .remove(&program);
    }

    pub fn enable_multi_draw_shaders(&self) {
        // ANGLE has GL_ANGLE_multi_draw.
        self.state.borrow_mut().multi_draw = !cfg!(target_os = "windows");
    }

    pub(crate) fn multi_draw_shaders(&self) -> bool {
        self.state.borrow().multi_draw
    }

    /// Shaders name GL_ANGLE_clip_cull_distance; a driver with only the EXT one gets that name.
    pub(crate) fn enable_clip_cull_shaders(&self) {
        self.state.borrow_mut().clip_cull = true;
    }

    pub(crate) fn clip_cull_shaders(&self) -> bool {
        self.state.borrow().clip_cull
    }

    pub(crate) fn set_shader_source(&self, shader: u32, original: Option<String>) {
        let mut state = self.state.borrow_mut();
        match original {
            Some(source) => state.shader_sources.insert(shader, source),
            None => state.shader_sources.remove(&shader),
        };
    }

    pub(crate) fn shader_source(&self, shader: u32) -> Option<String> {
        self.state.borrow().shader_sources.get(&shader).cloned()
    }

    pub(crate) fn forget_program_draw_id(&self, program: u32) {
        self.state.borrow_mut().draw_ids.remove(&program);
    }

    pub(crate) fn draw_id_location(&self) -> i32 {
        if !self.multi_draw_shaders() {
            return -1;
        }
        let mut program = 0;
        unsafe { gl_bindings::GetIntegerv(gl_bindings::CURRENT_PROGRAM, &mut program) };
        let program = program as u32;
        if program == 0 {
            return -1;
        }
        if let Some(location) = self.state.borrow().draw_ids.get(&program) {
            return *location;
        }
        let location = unsafe {
            gl_bindings::GetUniformLocation(program, crate::multi_draw::DRAW_ID_C.as_ptr())
        };
        self.state.borrow_mut().draw_ids.insert(program, location);
        location
    }

    /// Remove the current context if it's the stored context. Returns true if it was removed.
    pub fn remove_if_current(&mut self) -> bool {
        // Delegate to the GLContext's portable helper which returns a bool consistently
        self.context.remove_if_current()
    }
}

#[derive(Clone, Debug)]
pub struct WebGLActiveInfo {
    name: String,
    size: i32,
    info_type: u32,
    is_empty: bool,
}

impl WebGLActiveInfo {
    pub fn new(name: String, size: i32, info_type: u32) -> Self {
        Self {
            name,
            size,
            info_type,
            is_empty: false,
        }
    }

    pub fn empty() -> Self {
        Self {
            name: String::new(),
            size: 0,
            info_type: 0,
            is_empty: true,
        }
    }

    pub fn get_name(&self) -> &str {
        self.name.as_str()
    }

    pub fn get_size(&self) -> i32 {
        self.size
    }

    pub fn get_type(&self) -> u32 {
        self.info_type
    }

    pub fn get_is_empty(&self) -> bool {
        self.is_empty
    }
}

#[derive(Copy, Clone)]
pub struct WebGLShaderPrecisionFormat {
    precision: i32,
    range_min: i32,
    range_max: i32,
}

impl WebGLShaderPrecisionFormat {
    pub fn new(precision: i32, range_min: i32, range_max: i32) -> Self {
        Self {
            precision,
            range_min,
            range_max,
        }
    }

    pub fn get_precision(&self) -> i32 {
        self.precision
    }

    pub fn get_range_min(&self) -> i32 {
        self.range_min
    }

    pub fn get_range_max(&self) -> i32 {
        self.range_max
    }
}

#[derive(Copy, Clone)]
pub struct WebGLFramebufferAttachmentParameter {
    pub(crate) is_texture: bool,
    pub(crate) is_renderbuffer: bool,
    pub(crate) value: i32,
}

impl WebGLFramebufferAttachmentParameter {
    pub fn new(is_texture: bool, is_renderbuffer: bool, value: i32) -> Self {
        Self {
            is_texture,
            is_renderbuffer,
            value,
        }
    }

    pub fn get_is_texture(&self) -> bool {
        self.is_texture
    }

    pub fn get_is_renderbuffer(&self) -> bool {
        self.is_renderbuffer
    }

    pub fn get_value(&self) -> i32 {
        self.value
    }
}

impl Default for WebGLFramebufferAttachmentParameter {
    fn default() -> Self {
        Self {
            is_texture: false,
            is_renderbuffer: false,
            value: 0,
        }
    }
}

pub trait WebGLExtension {
    fn extension_type(&self) -> WebGLExtensionType;
}

pub struct EXT_blend_minmax {
    min_ext: u32,
    max_ext: u32,
}

impl EXT_blend_minmax {
    pub fn new() -> Self {
        let min_ext = gl_bindings::MIN;
        let max_ext = gl_bindings::MAX;
        Self { min_ext, max_ext }
    }
    pub fn get_min_ext(&self) -> u32 {
        self.min_ext
    }

    pub fn get_max_ext(&self) -> u32 {
        self.max_ext
    }
}

impl WebGLExtension for EXT_blend_minmax {
    fn extension_type(&self) -> WebGLExtensionType {
        WebGLExtensionType::EXT_blend_minmax
    }
}

pub struct EXT_color_buffer_half_float {
    rgba16f_ext: u32,
    rgb16f_ext: u32,
    framebuffer_attachment_component_type_ext: u32,
    unsigned_normalized_ext: u32,
}

impl EXT_color_buffer_half_float {
    pub fn new() -> Self {
        let rgba16f_ext = gl_bindings::RGBA16F;
        let rgb16f_ext = gl_bindings::RGB16F;
        let framebuffer_attachment_component_type_ext =
            gl_bindings::FRAMEBUFFER_ATTACHMENT_COMPONENT_TYPE;
        let unsigned_normalized_ext = gl_bindings::UNSIGNED_NORMALIZED;
        Self {
            rgba16f_ext,
            rgb16f_ext,
            framebuffer_attachment_component_type_ext,
            unsigned_normalized_ext,
        }
    }

    pub fn get_rgba16f_ext(&self) -> u32 {
        self.rgba16f_ext
    }

    pub fn get_rgb16f_ext(&self) -> u32 {
        self.rgb16f_ext
    }

    pub fn get_framebuffer_attachment_component_type_ext(&self) -> u32 {
        self.framebuffer_attachment_component_type_ext
    }

    pub fn get_unsigned_normalized_ext(&self) -> u32 {
        self.unsigned_normalized_ext
    }
}

impl WebGLExtension for EXT_color_buffer_half_float {
    fn extension_type(&self) -> WebGLExtensionType {
        WebGLExtensionType::EXT_color_buffer_half_float
    }
}

/// Timer queries. WebGL 1 calls the EXT entry points: on Windows its context is ES 2, where the
/// core ones do not exist, and GL_EXT_disjoint_timer_query provides them on every driver.
pub mod timer {
    use super::*;

    pub const QUERY_COUNTER_BITS_EXT: u32 = 0x8864;
    pub const TIME_ELAPSED_EXT: u32 = 0x88BF;
    pub const TIMESTAMP_EXT: u32 = 0x8E28;
    pub const GPU_DISJOINT_EXT: u32 = 0x8FBB;

    /// `QUERY_RESULT` as a JS number: timestamps, and elapsed times past ~4.3 s, need over 32 bits.
    pub fn query_result(query: u32) -> WebGLResult {
        // ANGLE rejects the 64-bit read until the extension is requested; only timer queries need it.
        #[cfg(target_os = "windows")]
        let wide = crate::angle::gl_extension_enabled("GL_EXT_disjoint_timer_query");
        #[cfg(not(target_os = "windows"))]
        let wide = true;
        let value = if wide && gl_bindings::GetQueryObjectui64vEXT::is_loaded() {
            let mut value = 0u64;
            unsafe { gl_bindings::GetQueryObjectui64vEXT(query, gl_bindings::QUERY_RESULT, &mut value) }
            value as f64
        } else {
            let mut value = 0u32;
            unsafe { gl_bindings::GetQueryObjectuiv(query, gl_bindings::QUERY_RESULT, &mut value) }
            value as f64
        };
        WebGLResult::F64(value)
    }

    /// `getParameter(TIMESTAMP_EXT)`.
    pub fn timestamp(state: &WebGLState) -> WebGLResult {
        let mut value = 0i64;
        #[cfg(target_os = "windows")]
        if state.get_webgl_version() == WebGLVersion::V1 {
            type GetInteger64 = unsafe extern "system" fn(u32, *mut i64);
            static GET: std::sync::OnceLock<Option<GetInteger64>> = std::sync::OnceLock::new();
            let get = GET.get_or_init(|| {
                let proc = canvas_core::gpu::gl::get_proc_address("glGetInteger64vEXT");
                (!proc.is_null()).then(|| unsafe { std::mem::transmute::<_, GetInteger64>(proc) })
            });
            if let Some(get) = get {
                unsafe { get(TIMESTAMP_EXT, &mut value) };
            }
            return WebGLResult::F64(value as f64);
        }
        let _ = state;
        unsafe { gl_bindings::GetInteger64v(TIMESTAMP_EXT, &mut value) };
        WebGLResult::F64(value as f64)
    }

    /// `getParameter(GPU_DISJOINT_EXT)`; reading it clears the flag.
    pub fn gpu_disjoint() -> WebGLResult {
        let mut value = 0i32;
        unsafe { gl_bindings::GetIntegerv(GPU_DISJOINT_EXT, &mut value) };
        WebGLResult::Boolean(value != 0)
    }

    pub fn query_counter(query: u32, target: u32, state: &WebGLState) {
        let Some(query) = state.object(ObjectKind::Query, query) else {
            return;
        };
        state.make_current();
        unsafe { gl_bindings::QueryCounterEXT(query, target) }
    }
}

#[derive(Clone)]
pub struct EXT_disjoint_timer_query;

impl EXT_disjoint_timer_query {
    pub fn new() -> Self {
        Self
    }

    pub fn create_query_ext(id: u32, state: &WebGLState) {
        state.make_current();
        let mut query = 0;
        unsafe { gl_bindings::GenQueriesEXT(1, &mut query) }
        state.add_object(ObjectKind::Query, id, query);
    }

    pub fn delete_query_ext(query: u32, state: &WebGLState) {
        let Some(query) = state.remove_object(ObjectKind::Query, query) else {
            return;
        };
        state.make_current();
        unsafe { gl_bindings::DeleteQueriesEXT(1, &query) }
    }

    pub fn is_query_ext(query: u32, state: &WebGLState) -> bool {
        let Some(query) = state.object_name(ObjectKind::Query, query) else {
            return false;
        };
        state.make_current();
        unsafe { gl_bindings::IsQueryEXT(query) == 1 }
    }

    pub fn begin_query_ext(target: u32, query: u32, state: &WebGLState) {
        let Some(query) = state.object(ObjectKind::Query, query) else {
            return;
        };
        state.make_current();
        unsafe { gl_bindings::BeginQueryEXT(target, query) }
    }

    pub fn end_query_ext(target: u32, state: &WebGLState) {
        state.make_current();
        unsafe { gl_bindings::EndQueryEXT(target) }
    }

    pub fn query_counter_ext(query: u32, target: u32, state: &WebGLState) {
        timer::query_counter(query, target, state)
    }

    pub fn get_query_ext(target: u32, pname: u32, state: &WebGLState) -> i32 {
        state.make_current();
        let mut value = 0i32;
        unsafe { gl_bindings::GetQueryivEXT(target, pname, &mut value) }
        if pname == gl_bindings::CURRENT_QUERY {
            return state.object_id(ObjectKind::Query, value as u32) as i32;
        }
        value
    }

    pub fn get_query_object_ext(query: u32, pname: u32, state: &WebGLState) -> WebGLResult {
        let Some(query) = state.object(ObjectKind::Query, query) else {
            return WebGLResult::None;
        };
        state.make_current();
        match pname {
            gl_bindings::QUERY_RESULT => timer::query_result(query),
            gl_bindings::QUERY_RESULT_AVAILABLE => {
                let mut value = 0u32;
                unsafe { gl_bindings::GetQueryObjectuivEXT(query, pname, &mut value) }
                WebGLResult::Boolean(value == 1)
            }
            _ => WebGLResult::None,
        }
    }
}

impl WebGLExtension for EXT_disjoint_timer_query {
    fn extension_type(&self) -> WebGLExtensionType {
        WebGLExtensionType::EXT_disjoint_timer_query
    }
}

/// WebGL 2's timer queries go through the context's own query calls; this adds `queryCounterEXT`.
#[derive(Clone)]
pub struct EXT_disjoint_timer_query_webgl2;

impl EXT_disjoint_timer_query_webgl2 {
    pub fn query_counter_ext(query: u32, target: u32, state: &WebGLState) {
        timer::query_counter(query, target, state)
    }
}

impl WebGLExtension for EXT_disjoint_timer_query_webgl2 {
    fn extension_type(&self) -> WebGLExtensionType {
        WebGLExtensionType::EXT_disjoint_timer_query_webgl2
    }
}

pub struct EXT_texture_compression_bptc;

impl EXT_texture_compression_bptc {
    pub const COMPRESSED_RGBA_BPTC_UNORM_EXT: u32 = 0x8E8C;
    pub const COMPRESSED_SRGB_ALPHA_BPTC_UNORM_EXT: u32 = 0x8E8D;
    pub const COMPRESSED_RGB_BPTC_SIGNED_FLOAT_EXT: u32 = 0x8E8E;
    pub const COMPRESSED_RGB_BPTC_UNSIGNED_FLOAT_EXT: u32 = 0x8E8F;
}

impl WebGLExtension for EXT_texture_compression_bptc {
    fn extension_type(&self) -> WebGLExtensionType {
        WebGLExtensionType::EXT_texture_compression_bptc
    }
}

pub struct WEBGL_compressed_texture_astc {
    pub hdr: bool,
}

#[allow(non_upper_case_globals)]
impl WEBGL_compressed_texture_astc {
    pub const COMPRESSED_RGBA_ASTC_4x4_KHR: u32 = 0x93B0;
    pub const COMPRESSED_RGBA_ASTC_5x4_KHR: u32 = 0x93B1;
    pub const COMPRESSED_RGBA_ASTC_5x5_KHR: u32 = 0x93B2;
    pub const COMPRESSED_RGBA_ASTC_6x5_KHR: u32 = 0x93B3;
    pub const COMPRESSED_RGBA_ASTC_6x6_KHR: u32 = 0x93B4;
    pub const COMPRESSED_RGBA_ASTC_8x5_KHR: u32 = 0x93B5;
    pub const COMPRESSED_RGBA_ASTC_8x6_KHR: u32 = 0x93B6;
    pub const COMPRESSED_RGBA_ASTC_8x8_KHR: u32 = 0x93B7;
    pub const COMPRESSED_RGBA_ASTC_10x5_KHR: u32 = 0x93B8;
    pub const COMPRESSED_RGBA_ASTC_10x6_KHR: u32 = 0x93B9;
    pub const COMPRESSED_RGBA_ASTC_10x8_KHR: u32 = 0x93BA;
    pub const COMPRESSED_RGBA_ASTC_10x10_KHR: u32 = 0x93BB;
    pub const COMPRESSED_RGBA_ASTC_12x10_KHR: u32 = 0x93BC;
    pub const COMPRESSED_RGBA_ASTC_12x12_KHR: u32 = 0x93BD;
    pub const COMPRESSED_SRGB8_ALPHA8_ASTC_4x4_KHR: u32 = 0x93D0;
    pub const COMPRESSED_SRGB8_ALPHA8_ASTC_5x4_KHR: u32 = 0x93D1;
    pub const COMPRESSED_SRGB8_ALPHA8_ASTC_5x5_KHR: u32 = 0x93D2;
    pub const COMPRESSED_SRGB8_ALPHA8_ASTC_6x5_KHR: u32 = 0x93D3;
    pub const COMPRESSED_SRGB8_ALPHA8_ASTC_6x6_KHR: u32 = 0x93D4;
    pub const COMPRESSED_SRGB8_ALPHA8_ASTC_8x5_KHR: u32 = 0x93D5;
    pub const COMPRESSED_SRGB8_ALPHA8_ASTC_8x6_KHR: u32 = 0x93D6;
    pub const COMPRESSED_SRGB8_ALPHA8_ASTC_8x8_KHR: u32 = 0x93D7;
    pub const COMPRESSED_SRGB8_ALPHA8_ASTC_10x5_KHR: u32 = 0x93D8;
    pub const COMPRESSED_SRGB8_ALPHA8_ASTC_10x6_KHR: u32 = 0x93D9;
    pub const COMPRESSED_SRGB8_ALPHA8_ASTC_10x8_KHR: u32 = 0x93DA;
    pub const COMPRESSED_SRGB8_ALPHA8_ASTC_10x10_KHR: u32 = 0x93DB;
    pub const COMPRESSED_SRGB8_ALPHA8_ASTC_12x10_KHR: u32 = 0x93DC;
    pub const COMPRESSED_SRGB8_ALPHA8_ASTC_12x12_KHR: u32 = 0x93DD;
}

impl WebGLExtension for WEBGL_compressed_texture_astc {
    fn extension_type(&self) -> WebGLExtensionType {
        WebGLExtensionType::WEBGL_compressed_texture_astc
    }
}

pub struct WEBGL_debug_renderer_info;

impl WEBGL_debug_renderer_info {
    pub const UNMASKED_VENDOR_WEBGL: u32 = 0x9245;
    pub const UNMASKED_RENDERER_WEBGL: u32 = 0x9246;
}

impl WebGLExtension for WEBGL_debug_renderer_info {
    fn extension_type(&self) -> WebGLExtensionType {
        WebGLExtensionType::WEBGL_debug_renderer_info
    }
}

pub struct WEBGL_clip_cull_distance;

impl WEBGL_clip_cull_distance {
    pub const MAX_CLIP_DISTANCES_WEBGL: u32 = 0x0D32;
    pub const MAX_CULL_DISTANCES_WEBGL: u32 = 0x82F9;
    pub const MAX_COMBINED_CLIP_AND_CULL_DISTANCES_WEBGL: u32 = 0x82FA;
    pub const CLIP_DISTANCE0_WEBGL: u32 = 0x3000;
    pub const CLIP_DISTANCE1_WEBGL: u32 = 0x3001;
    pub const CLIP_DISTANCE2_WEBGL: u32 = 0x3002;
    pub const CLIP_DISTANCE3_WEBGL: u32 = 0x3003;
    pub const CLIP_DISTANCE4_WEBGL: u32 = 0x3004;
    pub const CLIP_DISTANCE5_WEBGL: u32 = 0x3005;
    pub const CLIP_DISTANCE6_WEBGL: u32 = 0x3006;
    pub const CLIP_DISTANCE7_WEBGL: u32 = 0x3007;
}

impl WebGLExtension for WEBGL_clip_cull_distance {
    fn extension_type(&self) -> WebGLExtensionType {
        WebGLExtensionType::WEBGL_clip_cull_distance
    }
}

/// Without ANGLE, each draw sets the uniform that replaces `gl_DrawID` (see `multi_draw`).
pub struct WEBGL_multi_draw;

struct DrawId(i32);

impl DrawId {
    fn new(state: &WebGLState) -> Self {
        Self(state.draw_id_location())
    }

    fn set(&self, index: usize) {
        if self.0 >= 0 {
            unsafe { gl_bindings::Uniform1i(self.0, index as i32) }
        }
    }
}

impl Drop for DrawId {
    fn drop(&mut self) {
        self.set(0);
    }
}

fn offsets_as_pointers(offsets: &[i32]) -> Vec<*const c_void> {
    offsets
        .iter()
        .map(|&offset| offset as isize as *const c_void)
        .collect()
}

impl WEBGL_multi_draw {
    pub fn multi_draw_arrays(mode: u32, firsts: &[i32], counts: &[i32], state: &WebGLState) {
        state.make_current();
        #[cfg(target_os = "windows")]
        if let Some(angle) = crate::angle::multi_draw() {
            unsafe { (angle.arrays)(mode, firsts.as_ptr(), counts.as_ptr(), firsts.len() as i32) };
            return;
        }
        let draw_id = DrawId::new(state);
        for (index, (&first, &count)) in firsts.iter().zip(counts).enumerate() {
            draw_id.set(index);
            unsafe { gl_bindings::DrawArrays(mode, first, count) }
        }
    }

    pub fn multi_draw_elements(
        mode: u32,
        counts: &[i32],
        type_: u32,
        offsets: &[i32],
        state: &WebGLState,
    ) {
        state.make_current();
        #[cfg(target_os = "windows")]
        if let Some(angle) = crate::angle::multi_draw() {
            let offsets = offsets_as_pointers(offsets);
            unsafe {
                (angle.elements)(
                    mode,
                    counts.as_ptr(),
                    type_,
                    offsets.as_ptr(),
                    counts.len() as i32,
                )
            };
            return;
        }
        let draw_id = DrawId::new(state);
        for (index, (&count, offset)) in counts.iter().zip(offsets_as_pointers(offsets)).enumerate()
        {
            draw_id.set(index);
            unsafe { gl_bindings::DrawElements(mode, count, type_, offset) }
        }
    }

    pub fn multi_draw_arrays_instanced(
        mode: u32,
        firsts: &[i32],
        counts: &[i32],
        instance_counts: &[i32],
        state: &WebGLState,
    ) {
        state.make_current();
        #[cfg(target_os = "windows")]
        if let Some(angle) = crate::angle::multi_draw() {
            unsafe {
                (angle.arrays_instanced)(
                    mode,
                    firsts.as_ptr(),
                    counts.as_ptr(),
                    instance_counts.as_ptr(),
                    firsts.len() as i32,
                )
            };
            return;
        }
        let draw = if state.get_webgl_version() == WebGLVersion::V2 {
            gl_bindings::DrawArraysInstanced
        } else {
            ext_gl::DrawArraysInstanced
        };
        let draw_id = DrawId::new(state);
        let draws = firsts.iter().zip(counts).zip(instance_counts).enumerate();
        for (index, ((&first, &count), &instances)) in draws {
            draw_id.set(index);
            unsafe { draw(mode, first, count, instances) }
        }
    }

    pub fn multi_draw_elements_instanced(
        mode: u32,
        counts: &[i32],
        type_: u32,
        offsets: &[i32],
        instance_counts: &[i32],
        state: &WebGLState,
    ) {
        state.make_current();
        let offsets = offsets_as_pointers(offsets);
        #[cfg(target_os = "windows")]
        if let Some(angle) = crate::angle::multi_draw() {
            unsafe {
                (angle.elements_instanced)(
                    mode,
                    counts.as_ptr(),
                    type_,
                    offsets.as_ptr(),
                    instance_counts.as_ptr(),
                    counts.len() as i32,
                )
            };
            return;
        }
        let draw = if state.get_webgl_version() == WebGLVersion::V2 {
            gl_bindings::DrawElementsInstanced
        } else {
            ext_gl::DrawElementsInstanced
        };
        let draw_id = DrawId::new(state);
        let draws = counts.iter().zip(offsets).zip(instance_counts).enumerate();
        for (index, ((&count, offset), &instances)) in draws {
            draw_id.set(index);
            unsafe { draw(mode, count, type_, offset, instances) }
        }
    }
}

impl WebGLExtension for WEBGL_multi_draw {
    fn extension_type(&self) -> WebGLExtensionType {
        WebGLExtensionType::WEBGL_multi_draw
    }
}

pub struct EXT_sRGB {
    srgb_ext: u32,
    srgb_alpha_ext: u32,
    srgb8_alpha8_ext: u32,
    framebuffer_attachment_color_encoding_ext: u32,
}

impl EXT_sRGB {
    pub fn new() -> Self {
        let srgb_ext = gl_bindings::SRGB_EXT;
        let srgb_alpha_ext = gl_bindings::SRGB_ALPHA_EXT;
        let srgb8_alpha8_ext = gl_bindings::SRGB8_ALPHA8;
        let framebuffer_attachment_color_encoding_ext =
            gl_bindings::FRAMEBUFFER_ATTACHMENT_COLOR_ENCODING_EXT;
        Self {
            srgb_ext,
            srgb_alpha_ext,
            srgb8_alpha8_ext,
            framebuffer_attachment_color_encoding_ext,
        }
    }
}

impl WebGLExtension for EXT_sRGB {
    fn extension_type(&self) -> WebGLExtensionType {
        WebGLExtensionType::EXT_sRGB
    }
}

pub struct KHR_parallel_shader_compile {}

impl KHR_parallel_shader_compile {
    pub fn new() -> Self {
        Self {}
    }
}

impl WebGLExtension for KHR_parallel_shader_compile {
    fn extension_type(&self) -> WebGLExtensionType {
        WebGLExtensionType::KHR_parallel_shader_compile
    }
}

pub struct EXT_shader_texture_lod {}

impl EXT_shader_texture_lod {
    pub fn new() -> Self {
        Self {}
    }
}

impl WebGLExtension for EXT_shader_texture_lod {
    fn extension_type(&self) -> WebGLExtensionType {
        WebGLExtensionType::EXT_shader_texture_lod
    }
}

pub struct EXT_texture_filter_anisotropic {
    max_texture_max_anisotropy_ext: u32,
    texture_max_anisotropy_ext: u32,
}

impl EXT_texture_filter_anisotropic {
    pub fn new() -> Self {
        let max_texture_max_anisotropy_ext = 0x84FF;
        let texture_max_anisotropy_ext = 0x84FE;
        Self {
            max_texture_max_anisotropy_ext,
            texture_max_anisotropy_ext,
        }
    }
}

impl WebGLExtension for EXT_texture_filter_anisotropic {
    fn extension_type(&self) -> WebGLExtensionType {
        WebGLExtensionType::EXT_texture_filter_anisotropic
    }
}

pub struct OES_element_index_uint {
    unsigned_int: u32,
}

impl OES_element_index_uint {
    pub fn new() -> Self {
        Self {
            unsigned_int: gl_bindings::UNSIGNED_INT,
        }
    }
}

impl WebGLExtension for OES_element_index_uint {
    fn extension_type(&self) -> WebGLExtensionType {
        WebGLExtensionType::OES_element_index_uint
    }
}

pub struct OES_standard_derivatives {
    fragment_shader_derivative_hint_oes: u32,
}

impl OES_standard_derivatives {
    pub fn new() -> Self {
        Self {
            fragment_shader_derivative_hint_oes: gl_bindings::FRAGMENT_SHADER_DERIVATIVE_HINT,
        }
    }
}

impl WebGLExtension for OES_standard_derivatives {
    fn extension_type(&self) -> WebGLExtensionType {
        WebGLExtensionType::OES_standard_derivatives
    }
}

pub struct OES_texture_float {}

impl OES_texture_float {
    pub fn new() -> Self {
        Self {}
    }
}

impl WebGLExtension for OES_texture_float {
    fn extension_type(&self) -> WebGLExtensionType {
        WebGLExtensionType::OES_texture_float
    }
}

pub struct OES_fbo_render_mipmap {}

impl OES_fbo_render_mipmap {
    pub fn new() -> Self {
        Self {}
    }
}

impl WebGLExtension for OES_fbo_render_mipmap {
    fn extension_type(&self) -> WebGLExtensionType {
        WebGLExtensionType::OES_fbo_render_mipmap
    }
}

pub struct OES_texture_float_linear {}

impl OES_texture_float_linear {
    pub fn new() -> Self {
        Self {}
    }
}

impl WebGLExtension for OES_texture_float_linear {
    fn extension_type(&self) -> WebGLExtensionType {
        WebGLExtensionType::OES_texture_float_linear
    }
}

pub struct OES_texture_half_float {
    half_float_oes: u32,
}

impl OES_texture_half_float {
    pub fn new() -> Self {
        Self {
            half_float_oes: gl_bindings::HALF_FLOAT,
        }
    }
}

impl WebGLExtension for OES_texture_half_float {
    fn extension_type(&self) -> WebGLExtensionType {
        WebGLExtensionType::OES_texture_half_float
    }
}

pub struct OES_texture_half_float_linear {}

impl OES_texture_half_float_linear {
    pub fn new() -> Self {
        Self {}
    }
}

impl WebGLExtension for OES_texture_half_float_linear {
    fn extension_type(&self) -> WebGLExtensionType {
        WebGLExtensionType::OES_texture_half_float_linear
    }
}

/// The entry points behind OES_vertex_array_object, ANGLE_instanced_arrays and
/// WEBGL_draw_buffers. On Windows those extensions are WebGL 1 only and a WebGL 1 context is
/// OpenGL ES 2 (ANGLE), where only the suffixed extension functions exist.
#[cfg(target_os = "windows")]
mod ext_gl {
    pub use gl_bindings::{
        BindVertexArrayOES as BindVertexArray, DeleteVertexArraysOES as DeleteVertexArrays,
        DrawArraysInstancedANGLE as DrawArraysInstanced, DrawBuffersEXT as DrawBuffers,
        DrawElementsInstancedANGLE as DrawElementsInstanced, GenVertexArraysOES as GenVertexArrays,
        IsVertexArrayOES as IsVertexArray, VertexAttribDivisorANGLE as VertexAttribDivisor,
    };
}

#[cfg(not(target_os = "windows"))]
mod ext_gl {
    pub use gl_bindings::{
        BindVertexArray, DeleteVertexArrays, DrawArraysInstanced, DrawBuffers, DrawElementsInstanced,
        GenVertexArrays, IsVertexArray, VertexAttribDivisor,
    };
}

#[derive(Clone)]
pub struct OES_vertex_array_object {
    context: canvas_core::gpu::gl::GLContextRaw,
    vertex_array_binding_oes: u32,
}

impl OES_vertex_array_object {
    pub fn new(state: &WebGLState) -> Self {
        Self {
            context: state.context.as_raw(),
            vertex_array_binding_oes: gl_bindings::VERTEX_ARRAY_BINDING,
        }
    }

    pub fn create_vertex_array_oes(id: u32, state: &WebGLState) {
        state.make_current();
        let mut array = 0;
        unsafe { ext_gl::GenVertexArrays(1, &mut array) };
        state.add_object(ObjectKind::VertexArray, id, array);
    }

    pub fn delete_vertex_array_oes(array_object: u32, state: &WebGLState) {
        let Some(array) = state.remove_object(ObjectKind::VertexArray, array_object) else {
            return;
        };
        state.make_current();
        unsafe { ext_gl::DeleteVertexArrays(1, &array) };
    }

    pub fn is_vertex_array_oes(array_object: u32, state: &WebGLState) -> bool {
        let Some(array) = state.object_name(ObjectKind::VertexArray, array_object) else {
            return false;
        };
        state.make_current();
        unsafe { ext_gl::IsVertexArray(array) != 0 }
    }

    pub fn bind_vertex_array_oes(array_object: u32, state: &WebGLState) {
        let Some(array) = state.object(ObjectKind::VertexArray, array_object) else {
            return;
        };
        state.make_current();
        unsafe { ext_gl::BindVertexArray(array) }
    }
}

impl WebGLExtension for OES_vertex_array_object {
    fn extension_type(&self) -> WebGLExtensionType {
        WebGLExtensionType::OES_vertex_array_object
    }
}

pub struct WEBGL_color_buffer_float {
    rgba32f_ext: u32,
    rgb32f_ext: u32,
    framebuffer_attachment_component_type_ext: u32,
    unsigned_normalized_ext: u32,
}

impl WEBGL_color_buffer_float {
    pub fn new() -> Self {
        let rgba32f_ext = gl_bindings::RGBA32F;
        let rgb32f_ext = gl_bindings::RGB32F;
        let framebuffer_attachment_component_type_ext =
            gl_bindings::FRAMEBUFFER_ATTACHMENT_COMPONENT_TYPE;
        let unsigned_normalized_ext = gl_bindings::UNSIGNED_NORMALIZED;
        Self {
            rgba32f_ext,
            rgb32f_ext,
            framebuffer_attachment_component_type_ext,
            unsigned_normalized_ext,
        }
    }
}

impl WebGLExtension for WEBGL_color_buffer_float {
    fn extension_type(&self) -> WebGLExtensionType {
        WebGLExtensionType::WEBGL_color_buffer_float
    }
}

pub struct WEBGL_compressed_texture_atc {
    compressed_rgb_atc_webgl: u32,
    compressed_rgba_atc_explicit_alpha_webgl: u32,
    compressed_rgba_atc_interpolated_alpha_webgl: u32,
}

impl WEBGL_compressed_texture_atc {
    pub fn new() -> Self {
        Self {
            compressed_rgb_atc_webgl: gl_bindings::ATC_RGB_AMD,
            compressed_rgba_atc_explicit_alpha_webgl: gl_bindings::ATC_RGBA_EXPLICIT_ALPHA_AMD,
            compressed_rgba_atc_interpolated_alpha_webgl:
                gl_bindings::ATC_RGBA_INTERPOLATED_ALPHA_AMD,
        }
    }
}

impl WebGLExtension for WEBGL_compressed_texture_atc {
    fn extension_type(&self) -> WebGLExtensionType {
        WebGLExtensionType::WEBGL_compressed_texture_atc
    }
}

pub struct WEBGL_compressed_texture_etc1 {
    compressed_rgb_etc1_webgl: u32,
}

impl WEBGL_compressed_texture_etc1 {
    pub fn new() -> Self {
        Self {
            compressed_rgb_etc1_webgl: gl_bindings::ETC1_RGB8_OES,
        }
    }
}

impl WebGLExtension for WEBGL_compressed_texture_etc1 {
    fn extension_type(&self) -> WebGLExtensionType {
        WebGLExtensionType::WEBGL_compressed_texture_etc1
    }
}

pub struct WEBGL_compressed_texture_s3tc {
    compressed_rgb_s3tc_dxt1_ext: u32,
    compressed_rgba_s3tc_dxt1_ext: u32,
    compressed_rgba_s3tc_dxt3_ext: u32,
    compressed_rgba_s3tc_dxt5_ext: u32,
}

impl WEBGL_compressed_texture_s3tc {
    pub fn new() -> Self {
        Self {
            compressed_rgb_s3tc_dxt1_ext: gl_bindings::COMPRESSED_RGB_S3TC_DXT1_EXT,
            compressed_rgba_s3tc_dxt1_ext: gl_bindings::COMPRESSED_RGBA_S3TC_DXT1_EXT,
            compressed_rgba_s3tc_dxt3_ext: gl_bindings::COMPRESSED_RGBA_S3TC_DXT3_EXT,
            compressed_rgba_s3tc_dxt5_ext: gl_bindings::COMPRESSED_RGBA_S3TC_DXT5_EXT,
        }
    }
}

impl WebGLExtension for WEBGL_compressed_texture_s3tc {
    fn extension_type(&self) -> WebGLExtensionType {
        WebGLExtensionType::WEBGL_compressed_texture_s3tc
    }
}

pub struct WEBGL_compressed_texture_s3tc_srgb {
    compressed_srgb_s3tc_dxt1_ext: u32,
    compressed_srgb_alpha_s3tc_dxt1_ext: u32,
    compressed_srgb_alpha_s3tc_dxt3_ext: u32,
    compressed_srgb_alpha_s3tc_dxt5_ext: u32,
}

impl WEBGL_compressed_texture_s3tc_srgb {
    pub fn new() -> Self {
        Self {
            compressed_srgb_s3tc_dxt1_ext: gl_bindings::COMPRESSED_SRGB_S3TC_DXT1_EXT,
            compressed_srgb_alpha_s3tc_dxt1_ext: gl_bindings::COMPRESSED_SRGB_ALPHA_S3TC_DXT1_EXT,
            compressed_srgb_alpha_s3tc_dxt3_ext: gl_bindings::COMPRESSED_SRGB_ALPHA_S3TC_DXT3_EXT,
            compressed_srgb_alpha_s3tc_dxt5_ext: gl_bindings::COMPRESSED_SRGB_ALPHA_S3TC_DXT5_EXT,
        }
    }
}

impl WebGLExtension for WEBGL_compressed_texture_s3tc_srgb {
    fn extension_type(&self) -> WebGLExtensionType {
        WebGLExtensionType::WEBGL_compressed_texture_s3tc_srgb
    }
}

pub struct WEBGL_compressed_texture_etc {
    compressed_r11_eac: u32,
    compressed_signed_r11_eac: u32,
    compressed_rg11_eac: u32,
    compressed_signed_rg11_eac: u32,
    compressed_rgb8_etc2: u32,
    compressed_rgba8_etc2_eac: u32,
    compressed_srgb8_etc2: u32,
    compressed_srgb8_alpha8_etc2_eac: u32,
    compressed_rgb8_punchthrough_alpha1_etc2: u32,
    compressed_srgb8_punchthrough_alpha1_etc2: u32,
}

impl WEBGL_compressed_texture_etc {
    pub fn new() -> Self {
        let compressed_r11_eac = gl_bindings::COMPRESSED_R11_EAC;
        let compressed_signed_r11_eac = gl_bindings::COMPRESSED_SIGNED_R11_EAC;
        let compressed_rg11_eac = gl_bindings::COMPRESSED_RG11_EAC;
        let compressed_signed_rg11_eac = gl_bindings::COMPRESSED_SIGNED_RG11_EAC;
        let compressed_rgb8_etc2 = gl_bindings::COMPRESSED_RGB8_ETC2;
        let compressed_rgba8_etc2_eac = gl_bindings::COMPRESSED_RGBA8_ETC2_EAC;
        let compressed_srgb8_etc2 = gl_bindings::COMPRESSED_SRGB8_ETC2;
        let compressed_srgb8_alpha8_etc2_eac = gl_bindings::COMPRESSED_SRGB8_ALPHA8_ETC2_EAC;
        let compressed_rgb8_punchthrough_alpha1_etc2 =
            gl_bindings::COMPRESSED_RGB8_PUNCHTHROUGH_ALPHA1_ETC2;
        let compressed_srgb8_punchthrough_alpha1_etc2 =
            gl_bindings::COMPRESSED_SRGB8_PUNCHTHROUGH_ALPHA1_ETC2;

        Self {
            compressed_r11_eac,
            compressed_signed_r11_eac,
            compressed_rg11_eac,
            compressed_signed_rg11_eac,
            compressed_rgb8_etc2,
            compressed_rgba8_etc2_eac,
            compressed_srgb8_etc2,
            compressed_srgb8_alpha8_etc2_eac,
            compressed_rgb8_punchthrough_alpha1_etc2,
            compressed_srgb8_punchthrough_alpha1_etc2,
        }
    }
}

impl WebGLExtension for WEBGL_compressed_texture_etc {
    fn extension_type(&self) -> WebGLExtensionType {
        WebGLExtensionType::WEBGL_compressed_texture_etc
    }
}

pub struct WEBGL_compressed_texture_pvrtc {
    compressed_rgb_pvrtc_4bppv1_img: u32,
    compressed_rgba_pvrtc_4bppv1_img: u32,
    compressed_rgb_pvrtc_2bppv1_img: u32,
    compressed_rgba_pvrtc_2bppv1_img: u32,
}

impl WEBGL_compressed_texture_pvrtc {
    pub fn new() -> Self {
        Self {
            compressed_rgb_pvrtc_4bppv1_img: gl_bindings::COMPRESSED_RGB_PVRTC_4BPPV1_IMG,
            compressed_rgba_pvrtc_4bppv1_img: gl_bindings::COMPRESSED_RGBA_PVRTC_4BPPV1_IMG,
            compressed_rgb_pvrtc_2bppv1_img: gl_bindings::COMPRESSED_RGB_PVRTC_2BPPV1_IMG,
            compressed_rgba_pvrtc_2bppv1_img: gl_bindings::COMPRESSED_RGBA_PVRTC_2BPPV1_IMG,
        }
    }
}

impl WebGLExtension for WEBGL_compressed_texture_pvrtc {
    fn extension_type(&self) -> WebGLExtensionType {
        WebGLExtensionType::WEBGL_compressed_texture_pvrtc
    }
}

/// Losing and restoring go through the context: `WebGLState::lose_context`.
#[derive(Clone)]
pub struct WEBGL_lose_context;

impl WEBGL_lose_context {
    pub fn new(_state: &WebGLState) -> Self {
        Self
    }
}

impl WebGLExtension for WEBGL_lose_context {
    fn extension_type(&self) -> WebGLExtensionType {
        WebGLExtensionType::WEBGL_lose_context
    }
}

#[derive(Clone)]
pub struct ANGLE_instanced_arrays {
    context: canvas_core::gpu::gl::GLContextRaw,
    vertex_attrib_array_divisor_angle: u32,
}

impl ANGLE_instanced_arrays {
    pub fn new(state: &WebGLState) -> Self {
        Self {
            context: state.context.as_raw(),
            vertex_attrib_array_divisor_angle: gl_bindings::VERTEX_ATTRIB_ARRAY_DIVISOR,
        }
    }
    pub fn draw_arrays_instanced_angle(&self, mode: u32, first: i32, count: i32, primcount: i32) {
        self.context.make_current();
        unsafe { ext_gl::DrawArraysInstanced(mode, first, count, primcount) }
    }

    pub fn draw_elements_instanced_angle(
        &self,
        mode: u32,
        count: i32,
        type_: u32,
        offset: i32,
        primcount: i32,
    ) {
        self.context.make_current();
        unsafe {
            ext_gl::DrawElementsInstanced(
                mode,
                count,
                type_,
                offset as *const c_void,
                primcount,
            )
        }
    }

    pub fn vertex_attrib_divisor_angle(&self, index: u32, divisor: u32) {
        self.context.make_current();
        unsafe { ext_gl::VertexAttribDivisor(index, divisor) }
    }
}

impl WebGLExtension for ANGLE_instanced_arrays {
    fn extension_type(&self) -> WebGLExtensionType {
        WebGLExtensionType::ANGLE_instanced_arrays
    }
}

pub struct WEBGL_depth_texture {
    unsigned_int_24_8_webgl: u32,
}

impl WEBGL_depth_texture {
    pub fn new() -> Self {
        Self {
            unsigned_int_24_8_webgl: 0x84FA,
        }
    }
}

impl WebGLExtension for WEBGL_depth_texture {
    fn extension_type(&self) -> WebGLExtensionType {
        WebGLExtensionType::WEBGL_depth_texture
    }
}

#[derive(Clone)]
pub struct WEBGL_draw_buffers {
    context: canvas_core::gpu::gl::GLContextRaw,
    color_attachment0_webgl: u32,
    color_attachment1_webgl: u32,
    color_attachment2_webgl: u32,
    color_attachment3_webgl: u32,
    color_attachment4_webgl: u32,
    color_attachment5_webgl: u32,
    color_attachment6_webgl: u32,
    color_attachment7_webgl: u32,
    color_attachment8_webgl: u32,
    color_attachment9_webgl: u32,
    color_attachment10_webgl: u32,
    color_attachment11_webgl: u32,
    color_attachment12_webgl: u32,
    color_attachment13_webgl: u32,
    color_attachment14_webgl: u32,
    color_attachment15_webgl: u32,
    draw_buffer0_webgl: u32,
    draw_buffer1_webgl: u32,
    draw_buffer2_webgl: u32,
    draw_buffer3_webgl: u32,
    draw_buffer4_webgl: u32,
    draw_buffer5_webgl: u32,
    draw_buffer6_webgl: u32,
    draw_buffer7_webgl: u32,
    draw_buffer8_webgl: u32,
    draw_buffer9_webgl: u32,
    draw_buffer10_webgl: u32,
    draw_buffer11_webgl: u32,
    draw_buffer12_webgl: u32,
    draw_buffer13_webgl: u32,
    draw_buffer14_webgl: u32,
    draw_buffer15_webgl: u32,
    max_color_attachments_webgl: u32,
    max_draw_buffers_webgl: u32,
}

impl WEBGL_draw_buffers {
    pub fn new(state: &WebGLState) -> Self {
        Self {
            context: state.context.as_raw(),
            color_attachment0_webgl: gl_bindings::COLOR_ATTACHMENT0,
            color_attachment1_webgl: gl_bindings::COLOR_ATTACHMENT1,
            color_attachment2_webgl: gl_bindings::COLOR_ATTACHMENT2,
            color_attachment3_webgl: gl_bindings::COLOR_ATTACHMENT3,
            color_attachment4_webgl: gl_bindings::COLOR_ATTACHMENT4,
            color_attachment5_webgl: gl_bindings::COLOR_ATTACHMENT5,
            color_attachment6_webgl: gl_bindings::COLOR_ATTACHMENT6,
            color_attachment7_webgl: gl_bindings::COLOR_ATTACHMENT7,
            color_attachment8_webgl: gl_bindings::COLOR_ATTACHMENT8,
            color_attachment9_webgl: gl_bindings::COLOR_ATTACHMENT9,
            color_attachment10_webgl: gl_bindings::COLOR_ATTACHMENT10,
            color_attachment11_webgl: gl_bindings::COLOR_ATTACHMENT11,
            color_attachment12_webgl: gl_bindings::COLOR_ATTACHMENT12,
            color_attachment13_webgl: gl_bindings::COLOR_ATTACHMENT13,
            color_attachment14_webgl: gl_bindings::COLOR_ATTACHMENT14,
            color_attachment15_webgl: gl_bindings::COLOR_ATTACHMENT15,
            draw_buffer0_webgl: gl_bindings::DRAW_BUFFER0,
            draw_buffer1_webgl: gl_bindings::DRAW_BUFFER1,
            draw_buffer2_webgl: gl_bindings::DRAW_BUFFER2,
            draw_buffer3_webgl: gl_bindings::DRAW_BUFFER3,
            draw_buffer4_webgl: gl_bindings::DRAW_BUFFER4,
            draw_buffer5_webgl: gl_bindings::DRAW_BUFFER5,
            draw_buffer6_webgl: gl_bindings::DRAW_BUFFER6,
            draw_buffer7_webgl: gl_bindings::DRAW_BUFFER7,
            draw_buffer8_webgl: gl_bindings::DRAW_BUFFER8,
            draw_buffer9_webgl: gl_bindings::DRAW_BUFFER9,
            draw_buffer10_webgl: gl_bindings::DRAW_BUFFER10,
            draw_buffer11_webgl: gl_bindings::DRAW_BUFFER11,
            draw_buffer12_webgl: gl_bindings::DRAW_BUFFER12,
            draw_buffer13_webgl: gl_bindings::DRAW_BUFFER13,
            draw_buffer14_webgl: gl_bindings::DRAW_BUFFER14,
            draw_buffer15_webgl: gl_bindings::DRAW_BUFFER15,
            max_color_attachments_webgl: gl_bindings::MAX_COLOR_ATTACHMENTS,
            max_draw_buffers_webgl: gl_bindings::MAX_DRAW_BUFFERS,
        }
    }

    pub fn draw_buffers_webgl(&self, buffers: &[u32]) {
        self.context.make_current();
        unsafe { ext_gl::DrawBuffers(buffers.len().try_into().unwrap(), buffers.as_ptr()) }
    }
}

impl WebGLExtension for WEBGL_draw_buffers {
    fn extension_type(&self) -> WebGLExtensionType {
        WebGLExtensionType::WEBGL_draw_buffers
    }
}

#[derive(Copy, Clone)]
pub struct WebGLIndexedParameter {
    pub(crate) is_buffer: bool,
    pub(crate) buffer_value: isize,
    pub(crate) value: isize,
}

impl WebGLIndexedParameter {
    pub fn new(is_buffer: bool, buffer_value: isize, value: isize) -> Self {
        Self {
            is_buffer,
            buffer_value,
            value,
        }
    }

    pub fn get_is_buffer(&self) -> bool {
        self.is_buffer
    }

    pub fn get_buffer_value(&self) -> isize {
        self.buffer_value
    }

    pub fn get_value(&self) -> isize {
        self.value
    }
}

impl Default for WebGLIndexedParameter {
    fn default() -> Self {
        Self {
            is_buffer: false,
            buffer_value: 0,
            value: -1,
        }
    }
}

#[cfg(test)]
mod xr_tests {
    use super::*;
    use crate::webgl::{
        canvas_native_webgl_bind_frame_buffer, canvas_native_webgl_delete_framebuffer,
        canvas_native_webgl_framebuffer_renderbuffer, canvas_native_webgl_framebuffer_texture2d,
        canvas_native_webgl_get_error,
    };
    use crate::webgl2::canvas_native_webgl2_framebuffer_texture_layer;

    fn make_test_state(version: WebGLVersion) -> WebGLState {
        WebGLState {
            context: canvas_core::gpu::gl::GLContext::default(),
            attributes: Rc::new(RefCell::new(ContextAttributes::new(
                true,
                true,
                true,
                false,
                PowerPreference::Default,
                true,
                false,
                false,
                false,
                false,
                false,
                version == WebGLVersion::V1,
                ColorSpace::Srgb,
            ))),
            state: Rc::new(RefCell::new(WebGLStateInner::new(version))),
        }
    }

    #[test]
    fn set_xr_compatible_updates_context_attributes() {
        let mut state = make_test_state(WebGLVersion::V2);
        assert!(!state.get_xr_compatible());
        assert!(!state.get_context_attributes().get_xr_compatible());

        state.set_xr_compatible(true);
        assert!(state.get_xr_compatible());
        assert!(state.get_context_attributes().get_xr_compatible());

        state.set_xr_compatible(false);
        assert!(!state.get_xr_compatible());
        assert!(!state.get_context_attributes().get_xr_compatible());
    }

    #[test]
    fn opaque_framebuffer_delete_records_invalid_operation_and_keeps_fbo() {
        let mut state = make_test_state(WebGLVersion::V2);
        let id = state.create_xr_opaque_framebuffer(1024, 512, true, false, false);
        assert_ne!(id, 0);
        assert!(state.is_xr_opaque_framebuffer(id));
        assert!(state.object_name(ObjectKind::Framebuffer, id).is_some());

        canvas_native_webgl_delete_framebuffer(id, &mut state);
        assert_eq!(
            canvas_native_webgl_get_error(&mut state),
            gl_bindings::INVALID_OPERATION
        );
        // Must still be registered and tracked as opaque.
        assert!(state.is_xr_opaque_framebuffer(id));
        assert!(state.object_name(ObjectKind::Framebuffer, id).is_some());

        // Explicit XR destruction cleans it up cleanly.
        state.destroy_xr_opaque_framebuffer(id);
        assert!(!state.is_xr_opaque_framebuffer(id));
        assert!(state.object_name(ObjectKind::Framebuffer, id).is_none());
    }

    #[test]
    fn opaque_framebuffer_bind_requires_active_state() {
        let mut state = make_test_state(WebGLVersion::V2);
        let id = state.create_xr_opaque_framebuffer(1280, 720, true, true, false);
        assert_eq!(state.xr_opaque_framebuffer_active(id), Some(false));

        // Out-of-frame bind must fail with INVALID_OPERATION and not bind.
        canvas_native_webgl_bind_frame_buffer(gl_bindings::FRAMEBUFFER, id, &mut state);
        assert_eq!(
            canvas_native_webgl_get_error(&mut state),
            gl_bindings::INVALID_OPERATION
        );
        assert!(!state.is_bound_framebuffer_opaque(gl_bindings::FRAMEBUFFER));

        // In-frame bind succeeds once activated.
        state.set_xr_opaque_framebuffer_active(id, true);
        assert_eq!(state.xr_opaque_framebuffer_active(id), Some(true));
        canvas_native_webgl_bind_frame_buffer(gl_bindings::FRAMEBUFFER, id, &mut state);
        assert_eq!(state.take_webgl_error(), gl_bindings::NO_ERROR);
        assert!(state.is_bound_framebuffer_opaque(gl_bindings::FRAMEBUFFER));
        assert!(state.is_bound_framebuffer_opaque(gl_bindings::DRAW_FRAMEBUFFER));
        assert!(state.is_bound_framebuffer_opaque(gl_bindings::READ_FRAMEBUFFER));

        // Deactivating unbinds and blocks subsequent binds.
        state.set_xr_opaque_framebuffer_active(id, false);
        assert!(!state.is_bound_framebuffer_opaque(gl_bindings::FRAMEBUFFER));
        canvas_native_webgl_bind_frame_buffer(gl_bindings::DRAW_FRAMEBUFFER, id, &mut state);
        assert_eq!(
            canvas_native_webgl_get_error(&mut state),
            gl_bindings::INVALID_OPERATION
        );
    }

    #[test]
    fn opaque_framebuffer_blocks_attachment_mutations() {
        let mut state = make_test_state(WebGLVersion::V2);
        let id = state.create_xr_opaque_framebuffer(1920, 1080, true, false, false);
        state.add_object(ObjectKind::Texture, 7, 70);
        state.add_object(ObjectKind::Renderbuffer, 8, 80);

        state.set_xr_opaque_framebuffer_active(id, true);
        canvas_native_webgl_bind_frame_buffer(gl_bindings::FRAMEBUFFER, id, &mut state);
        assert_eq!(state.take_webgl_error(), gl_bindings::NO_ERROR);

        // framebufferTexture2D must raise INVALID_OPERATION.
        canvas_native_webgl_framebuffer_texture2d(
            gl_bindings::FRAMEBUFFER,
            gl_bindings::COLOR_ATTACHMENT0,
            gl_bindings::TEXTURE_2D,
            7,
            0,
            &mut state,
        );
        assert_eq!(
            canvas_native_webgl_get_error(&mut state),
            gl_bindings::INVALID_OPERATION
        );

        // framebufferRenderbuffer must raise INVALID_OPERATION.
        canvas_native_webgl_framebuffer_renderbuffer(
            gl_bindings::DRAW_FRAMEBUFFER,
            gl_bindings::DEPTH_ATTACHMENT,
            gl_bindings::RENDERBUFFER,
            8,
            &mut state,
        );
        assert_eq!(
            canvas_native_webgl_get_error(&mut state),
            gl_bindings::INVALID_OPERATION
        );

        // framebufferTextureLayer must raise INVALID_OPERATION.
        canvas_native_webgl2_framebuffer_texture_layer(
            gl_bindings::READ_FRAMEBUFFER,
            gl_bindings::COLOR_ATTACHMENT0,
            7,
            0,
            0,
            &mut state,
        );
        assert_eq!(
            canvas_native_webgl_get_error(&mut state),
            gl_bindings::INVALID_OPERATION
        );

        // Attaching external swapchain color texture via XR API succeeds.
        state.attach_xr_opaque_framebuffer_color_texture(id, 99);
        assert_eq!(state.xr_opaque_framebuffer(id).unwrap().color_tex, 99);
    }
}
