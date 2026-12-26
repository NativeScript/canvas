/* GL */
use crate::buffers::{F32Buffer, I32Buffer, StringBuffer, U32Buffer, U8Buffer};
use crate::c2d::CanvasRenderingContext2D;
use crate::c2d::PaintStyle;
use crate::enums::CanvasRepetition;
use crate::image_asset::ImageAsset;
use crate::webgl::result::WebGLResultType;
use crate::BoolBuffer;
use canvas_core::context_attributes::{ColorSpace, PowerPreference};
use canvas_core::gpu::gl::GLContext;
use canvas_webgl::prelude::WebGLVersion;
use std::ffi::{CStr, CString};
use std::os::raw::{c_char, c_void};
#[cfg(not(any(target_os = "linux", target_os = "windows")))]
use std::ptr::NonNull;
use smallvec::SmallVec;
use std::cell::UnsafeCell;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};

/// Copies a uniform/attrib array so it can move into a posted GL job; up to 16 values stay inline.
#[inline]
pub(crate) fn copy_small<T: Copy>(ptr: *const T, len: usize) -> SmallVec<[T; 16]> {
    if ptr.is_null() || len == 0 {
        return SmallVec::new();
    }
    SmallVec::from_slice(unsafe { std::slice::from_raw_parts(ptr, len) })
}

/* GL */

#[allow(non_camel_case_types)]
#[derive(Copy, Clone, Debug, PartialOrd, PartialEq)]
#[repr(C)]
pub enum WebGLExtensionType {
    WebGLExtensionTypeEXT_blend_minmax,
    WebGLExtensionTypeEXT_color_buffer_half_float,
    WebGLExtensionTypeEXT_disjoint_timer_query,
    WebGLExtensionTypeEXT_sRGB,
    WebGLExtensionTypeEXT_shader_texture_lod,
    WebGLExtensionTypeEXT_texture_filter_anisotropic,
    WebGLExtensionTypeOES_element_index_uint,
    WebGLExtensionTypeOES_standard_derivatives,
    WebGLExtensionTypeOES_texture_float,
    WebGLExtensionTypeOES_texture_float_linear,
    WebGLExtensionTypeOES_texture_half_float,
    WebGLExtensionTypeOES_texture_half_float_linear,
    WebGLExtensionTypeOES_vertex_array_object,
    WebGLExtensionTypeWEBGL_color_buffer_float,
    WebGLExtensionTypeWEBGL_compressed_texture_atc,
    WebGLExtensionTypeWEBGL_compressed_texture_etc1,
    WebGLExtensionTypeWEBGL_compressed_texture_s3tc,
    WebGLExtensionTypeWEBGL_compressed_texture_s3tc_srgb,
    WebGLExtensionTypeWEBGL_compressed_texture_etc,
    WebGLExtensionTypeWEBGL_compressed_texture_pvrtc,
    WebGLExtensionTypeWEBGL_lose_context,
    WebGLExtensionTypeANGLE_instanced_arrays,
    WebGLExtensionTypeWEBGL_depth_texture,
    WebGLExtensionTypeWEBGL_draw_buffers,
    WebGLExtensionTypeOES_fbo_render_mipmap,
    WebGLExtensionTypeNone,
    WebGLExtensionTypeKHR_parallel_shader_compile,
    WebGLExtensionTypeEXT_texture_compression_bptc,
    WebGLExtensionTypeWEBGL_multi_draw,
    WebGLExtensionTypeEXT_disjoint_timer_query_webgl2,
    WebGLExtensionTypeWEBGL_compressed_texture_astc,
    WebGLExtensionTypeWEBGL_debug_renderer_info,
    WebGLExtensionTypeWEBGL_clip_cull_distance,
}

impl Into<WebGLExtensionType> for canvas_webgl::prelude::WebGLExtensionType {
    fn into(self) -> WebGLExtensionType {
        match self {
            canvas_webgl::prelude::WebGLExtensionType::EXT_blend_minmax => {
                WebGLExtensionType::WebGLExtensionTypeEXT_blend_minmax
            }
            canvas_webgl::prelude::WebGLExtensionType::EXT_color_buffer_half_float => {
                WebGLExtensionType::WebGLExtensionTypeEXT_color_buffer_half_float
            }
            canvas_webgl::prelude::WebGLExtensionType::EXT_disjoint_timer_query => {
                WebGLExtensionType::WebGLExtensionTypeEXT_disjoint_timer_query
            }
            canvas_webgl::prelude::WebGLExtensionType::EXT_sRGB => {
                WebGLExtensionType::WebGLExtensionTypeEXT_sRGB
            }
            canvas_webgl::prelude::WebGLExtensionType::EXT_shader_texture_lod => {
                WebGLExtensionType::WebGLExtensionTypeEXT_shader_texture_lod
            }
            canvas_webgl::prelude::WebGLExtensionType::KHR_parallel_shader_compile => {
                WebGLExtensionType::WebGLExtensionTypeKHR_parallel_shader_compile
            }
            canvas_webgl::prelude::WebGLExtensionType::EXT_texture_filter_anisotropic => {
                WebGLExtensionType::WebGLExtensionTypeEXT_texture_filter_anisotropic
            }
            canvas_webgl::prelude::WebGLExtensionType::OES_element_index_uint => {
                WebGLExtensionType::WebGLExtensionTypeOES_element_index_uint
            }
            canvas_webgl::prelude::WebGLExtensionType::OES_standard_derivatives => {
                WebGLExtensionType::WebGLExtensionTypeOES_standard_derivatives
            }
            canvas_webgl::prelude::WebGLExtensionType::OES_texture_float => {
                WebGLExtensionType::WebGLExtensionTypeOES_texture_float
            }
            canvas_webgl::prelude::WebGLExtensionType::OES_texture_float_linear => {
                WebGLExtensionType::WebGLExtensionTypeOES_texture_float_linear
            }
            canvas_webgl::prelude::WebGLExtensionType::OES_texture_half_float => {
                WebGLExtensionType::WebGLExtensionTypeOES_texture_half_float
            }
            canvas_webgl::prelude::WebGLExtensionType::OES_texture_half_float_linear => {
                WebGLExtensionType::WebGLExtensionTypeOES_texture_half_float_linear
            }
            canvas_webgl::prelude::WebGLExtensionType::OES_vertex_array_object => {
                WebGLExtensionType::WebGLExtensionTypeOES_vertex_array_object
            }
            canvas_webgl::prelude::WebGLExtensionType::WEBGL_color_buffer_float => {
                WebGLExtensionType::WebGLExtensionTypeWEBGL_color_buffer_float
            }
            canvas_webgl::prelude::WebGLExtensionType::WEBGL_compressed_texture_atc => {
                WebGLExtensionType::WebGLExtensionTypeWEBGL_compressed_texture_atc
            }
            canvas_webgl::prelude::WebGLExtensionType::WEBGL_compressed_texture_etc1 => {
                WebGLExtensionType::WebGLExtensionTypeWEBGL_compressed_texture_etc1
            }
            canvas_webgl::prelude::WebGLExtensionType::WEBGL_compressed_texture_s3tc => {
                WebGLExtensionType::WebGLExtensionTypeWEBGL_compressed_texture_s3tc
            }
            canvas_webgl::prelude::WebGLExtensionType::WEBGL_compressed_texture_s3tc_srgb => {
                WebGLExtensionType::WebGLExtensionTypeWEBGL_compressed_texture_s3tc_srgb
            }
            canvas_webgl::prelude::WebGLExtensionType::WEBGL_compressed_texture_etc => {
                WebGLExtensionType::WebGLExtensionTypeWEBGL_compressed_texture_etc
            }
            canvas_webgl::prelude::WebGLExtensionType::WEBGL_compressed_texture_pvrtc => {
                WebGLExtensionType::WebGLExtensionTypeWEBGL_compressed_texture_pvrtc
            }
            canvas_webgl::prelude::WebGLExtensionType::WEBGL_lose_context => {
                WebGLExtensionType::WebGLExtensionTypeWEBGL_lose_context
            }
            canvas_webgl::prelude::WebGLExtensionType::ANGLE_instanced_arrays => {
                WebGLExtensionType::WebGLExtensionTypeANGLE_instanced_arrays
            }
            canvas_webgl::prelude::WebGLExtensionType::WEBGL_depth_texture => {
                WebGLExtensionType::WebGLExtensionTypeWEBGL_depth_texture
            }
            canvas_webgl::prelude::WebGLExtensionType::WEBGL_draw_buffers => {
                WebGLExtensionType::WebGLExtensionTypeWEBGL_draw_buffers
            }
            canvas_webgl::prelude::WebGLExtensionType::None => {
                WebGLExtensionType::WebGLExtensionTypeNone
            }
            canvas_webgl::prelude::WebGLExtensionType::OES_fbo_render_mipmap => {
                WebGLExtensionType::WebGLExtensionTypeOES_fbo_render_mipmap
            }
            canvas_webgl::prelude::WebGLExtensionType::EXT_texture_compression_bptc => {
                WebGLExtensionType::WebGLExtensionTypeEXT_texture_compression_bptc
            }
            canvas_webgl::prelude::WebGLExtensionType::WEBGL_multi_draw => {
                WebGLExtensionType::WebGLExtensionTypeWEBGL_multi_draw
            }
            canvas_webgl::prelude::WebGLExtensionType::WEBGL_compressed_texture_astc => {
                WebGLExtensionType::WebGLExtensionTypeWEBGL_compressed_texture_astc
            }
            canvas_webgl::prelude::WebGLExtensionType::WEBGL_debug_renderer_info => {
                WebGLExtensionType::WebGLExtensionTypeWEBGL_debug_renderer_info
            }
            canvas_webgl::prelude::WebGLExtensionType::WEBGL_clip_cull_distance => {
                WebGLExtensionType::WebGLExtensionTypeWEBGL_clip_cull_distance
            }
            canvas_webgl::prelude::WebGLExtensionType::EXT_disjoint_timer_query_webgl2 => {
                WebGLExtensionType::WebGLExtensionTypeEXT_disjoint_timer_query_webgl2
            }
        }
    }
}

#[no_mangle]
pub extern "C" fn canvas_native_context_create_pattern_webgl(
    source: *mut WebGLState,
    context: *mut CanvasRenderingContext2D,
    repetition: CanvasRepetition,
) -> *mut PaintStyle {
    assert!(!context.is_null());
    assert!(!source.is_null());
    let context = unsafe { &mut *context };

    context.remove_if_current();
    let asset = crate::canvas_native_image_asset_create_from_webgl(source);
    #[cfg(feature = "gl")]
    {
        context.make_current();
    }
    if asset.is_null() {
        return std::ptr::null_mut();
    }
    let asset = unsafe { std::sync::Arc::from_raw(asset) };
    let mut ret = None;
    asset.0.with_skia_image(|image| {
        ret = image.map(|image| {
            canvas_2d::context::fill_and_stroke_styles::paint::PaintStyle::Pattern(
                context.context.create_pattern(image.clone(), repetition.into()),
            )
        });
    });

    match ret {
        None => std::ptr::null_mut(),
        Some(ret) => Box::into_raw(Box::new(PaintStyle(ret))),
    }
}

/* GL */

#[no_mangle]
pub extern "C" fn canvas_native_webgl_make_current(state: *mut WebGLState) -> bool {
    assert!(!state.is_null());
    let state = unsafe { &*state };
    state.sync(|state| state.make_current())
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_swap_buffers(state: *mut WebGLState) -> bool {
    assert!(!state.is_null());
    unsafe { &*state }.present()
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_make_current_and_swap_buffers(
    state: *mut WebGLState,
) -> bool {
    assert!(!state.is_null());
    unsafe { &*state }.present()
}

/* GL */

/* WebGL */

/// Resizes the drawing buffer of a context with no view and clears it, as setting a canvas's
/// width or height does. The viewport is left as it is.
#[no_mangle]
pub extern "C" fn canvas_native_webgl_resize_offscreen(
    state: *mut WebGLState,
    width: i32,
    height: i32,
) {
    if state.is_null() {
        return;
    }
    let state = unsafe { &*state };
    let (width, height) = (width.max(1), height.max(1));
    state.post(move |state| {
        #[cfg(any(target_os = "ios", target_os = "tvos", target_os = "visionos"))]
        state.resize_drawable(width, height);
        #[cfg(any(target_os = "android", target_os = "linux"))]
        {
            state.make_current();
            state.resize_pbuffer(width, height);
        }
        // A context made for a view draws into a texture; one made without, into a pbuffer.
        #[cfg(target_os = "windows")]
        if !state.resize_texture_surface(width, height) {
            state.make_current();
            state.resize_pbuffer(width, height);
        }
        canvas_webgl::webgl::clear_drawing_buffer(state);
    });
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_resized(_state: *mut WebGLState) {
    //state.get_inner_mut().resized();
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_to_data_url(
    state: *mut WebGLState,
    format: *const c_char,
    quality: u32,
) -> *const c_char {
    assert!(!state.is_null());
    assert!(!format.is_null());
    let format = unsafe { CStr::from_ptr(format) };
    let format = format.to_string_lossy();
    let state = unsafe { &*state };
    state.sync(|state| {
        let info = state;
        info.make_current();
        let width = info.drawing_buffer_width();
        let height = info.drawing_buffer_height();
        // gl_bindings::PixelStorei(gl_bindings::UNPACK_ALIGNMENT, 1);
        let mut buffer = vec![0u8; (width * height * 4) as usize];
        unsafe {
            gl_bindings::ReadPixels(
                0,
                0,
                width,
                height,
                gl_bindings::RGBA,
                gl_bindings::UNSIGNED_BYTE,
                buffer.as_mut_ptr() as *mut c_void,
            );
        }

        CString::new(canvas_2d::bytes_to_data_url(
            width,
            height,
            buffer.as_slice(),
            format.as_ref(),
            quality,
        ))
        .unwrap()
        .into_raw()
    })
}

/// A WebGL context. A threaded one is built, used and dropped on the WebGL thread (`thread`), and
/// its inner state is only ever touched there: calls reach it through `post` and `sync`.
#[derive(Debug)]
pub struct WebGLState {
    inner: UnsafeCell<canvas_webgl::prelude::WebGLState>,
    refs: AtomicUsize,
    threaded: bool,
    /// Presents queued and not yet made (threaded only).
    in_flight: AtomicU32,
    /// Queued presents are skipped: the context is letting go of its window (threaded only).
    detaching: AtomicBool,
    /// A present found the context lost (threaded only: an unthreaded one is asked directly).
    lost: AtomicBool,
    /// Set by WEBGL_lose_context; shared with extensions that call GL themselves.
    api_lost: std::sync::Arc<AtomicBool>,
    /// getError has yet to report CONTEXT_LOST_WEBGL.
    lost_error: AtomicBool,
    behind: crate::webgl::thread::Behind,
    owner_thread: std::thread::ThreadId,
    /// What the calling thread last set with pixelStorei (`UNPACK_*` bits below) and whether it
    /// is WebGL 2, so uploads can be planned without waiting for a threaded context.
    unpack: std::sync::atomic::AtomicU8,
    /// What each linked program exposes, as the calling thread last fetched it: answers the program
    /// queries without waiting for a threaded context. Dropped when the program is linked or deleted.
    programs: parking_lot::Mutex<rustc_hash::FxHashMap<u32, canvas_webgl::webgl::ProgramInfo>>,
    /// The last object id handed out.
    objects: AtomicU32,
    /// Only touched on the context's thread.
    #[cfg(any(
        target_os = "linux",
        target_os = "android",
        all(target_os = "windows", feature = "d3d"),
        all(feature = "gl", feature = "metal", any(target_os = "ios", target_os = "tvos"), not(target_abi = "macabi"))
    ))]
    pub(crate) canvas_sources: parking_lot::Mutex<crate::webgl::canvas_source::Sources>,
    /// The XAML surface a threaded context presents into, as the UI thread holds it: that thread
    /// ends the last draw once the context moves on from it.
    #[cfg(target_os = "windows")]
    xaml: ShownXaml,
}

#[cfg(target_os = "windows")]
#[derive(Default)]
struct ShownXaml(std::sync::Mutex<Option<std::sync::Arc<canvas_core::gpu::dxgi::XamlHandoff>>>);

#[cfg(target_os = "windows")]
impl std::fmt::Debug for ShownXaml {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ShownXaml")
    }
}

/// Presents a threaded context may have queued before `present` waits for the oldest.
const MAX_QUEUED_FRAMES: u32 = 3;

#[derive(Clone, Copy)]
struct StatePtr(*const WebGLState);

// A threaded state is only dereferenced on the WebGL thread, and dropped there after every job
// that holds one of these.
unsafe impl Send for StatePtr {}

impl WebGLState {
    pub fn get_dimensions(&self) -> (i32, i32) {
        self.sync(|state| state.get_dimensions())
    }

    pub fn get_version(&self) -> i32 {
        match self.sync(|state| state.get_version()) {
            WebGLVersion::V1 => 1,
            WebGLVersion::V2 => 2,
            WebGLVersion::NONE => 0,
        }
    }

    pub fn is_threaded(&self) -> bool {
        self.threaded
    }

    /// Queues `create` with a new id; 0 while lost. Ids keep counting across a loss.
    pub fn create_object(
        &self,
        create: impl FnOnce(u32, &mut canvas_webgl::prelude::WebGLState) + Send + 'static,
    ) -> u32 {
        if self.is_api_lost() {
            return 0;
        }
        let id = self.objects.fetch_add(1, Ordering::Relaxed) + 1;
        self.post(move |state| create(id, state));
        id
    }

    /// Lost through WEBGL_lose_context.
    pub fn is_api_lost(&self) -> bool {
        self.api_lost.load(Ordering::Acquire)
    }

    /// A WebGL call: `post`, dropped while the context is lost.
    pub fn call(&self, f: impl FnOnce(&mut canvas_webgl::prelude::WebGLState) + Send + 'static) {
        if !self.is_api_lost() {
            self.post_impl(false, f);
        }
    }

    fn call_and_flush(
        &self,
        f: impl FnOnce(&mut canvas_webgl::prelude::WebGLState) + Send + 'static,
    ) {
        if !self.is_api_lost() {
            self.post_impl(true, f);
        }
    }

    /// A WebGL call with a result: `sync`, or what WebGL returns while the context is lost.
    pub fn call_sync<R: WhenLost>(
        &self,
        f: impl FnOnce(&mut canvas_webgl::prelude::WebGLState) -> R,
    ) -> R {
        if self.is_api_lost() {
            return R::when_lost();
        }
        self.sync(f)
    }

    /// `call_sync` for a call that returns `lost` while the context is lost.
    pub fn call_sync_or<R>(
        &self,
        lost: R,
        f: impl FnOnce(&mut canvas_webgl::prelude::WebGLState) -> R,
    ) -> R {
        if self.is_api_lost() {
            return lost;
        }
        self.sync(f)
    }

    /// `loseContext()`; false when already lost.
    pub fn lose(&self) -> bool {
        // What was recorded came before the loss.
        crate::webgl::run_recorded();
        if self.api_lost.swap(true, Ordering::AcqRel) {
            return false;
        }
        self.lost_error.store(true, Ordering::Release);
        self.programs.lock().clear();
        self.post(|state| state.lose_context());
        true
    }

    /// `restoreContext()`: back as a new context. False when not lost.
    pub fn restore(&self) -> bool {
        if !self.is_api_lost() {
            return false;
        }
        let stale_ids = self.objects.load(Ordering::Relaxed);
        self.post(move |state| state.restore_context(stale_ids));
        self.unpack.fetch_and(Self::WEBGL2, Ordering::AcqRel);
        self.lost_error.store(false, Ordering::Release);
        self.api_lost.store(false, Ordering::Release);
        true
    }

    #[allow(clippy::mut_from_ref)]
    fn inner_mut(&self) -> &mut canvas_webgl::prelude::WebGLState {
        debug_assert!(!self.threaded || crate::webgl::thread::on_gl_thread());
        unsafe { &mut *self.inner.get() }
    }

    fn post_impl(
        &self,
        flush: bool,
        f: impl FnOnce(&mut canvas_webgl::prelude::WebGLState) + Send + 'static,
    ) {
        crate::webgl::run_recorded();
        if !self.threaded {
            let _display = canvas_core::gpu::gl::lock_display();
            return f(self.inner_mut());
        }
        let state = StatePtr(self);
        let job = move || {
            let state = state;
            f(unsafe { &*state.0 }.inner_mut())
        };
        if flush || self.owner_thread != std::thread::current().id() {
            crate::webgl::thread::post_and_flush(job);
        } else {
            crate::webgl::thread::post(job);
        }
    }

    /// Runs `f` against an unthreaded context now, so it may borrow from the caller.
    pub(crate) fn run_now(&self, f: impl FnOnce(&mut canvas_webgl::prelude::WebGLState)) {
        debug_assert!(!self.threaded);
        crate::webgl::run_recorded();
        let _display = canvas_core::gpu::gl::lock_display();
        f(self.inner_mut())
    }

    /// Runs `f` against the context. A threaded context queues it behind earlier calls and
    /// returns at once, so it must own what it uses: copy anything borrowed from the caller.
    pub fn post(&self, f: impl FnOnce(&mut canvas_webgl::prelude::WebGLState) + Send + 'static) {
        self.post_impl(false, f);
    }

    fn post_and_flush(
        &self,
        f: impl FnOnce(&mut canvas_webgl::prelude::WebGLState) + Send + 'static,
    ) {
        self.post_impl(true, f);
    }

    #[cfg(any(target_os = "linux", target_os = "android", all(target_os = "windows", feature = "d3d")))]
    pub(crate) fn post_with_canvas_sources(
        &self,
        f: impl FnOnce(&mut canvas_webgl::prelude::WebGLState, &mut crate::webgl::canvas_source::Sources) + Send + 'static,
    ) {
        let outer = StatePtr(self);
        self.call(move |state| {
            let outer = outer;
            f(state, &mut unsafe { &*outer.0 }.canvas_sources.lock())
        });
    }

    /// `call` for an upload from `asset`: a threaded context uploads a copy taken now.
    pub(crate) fn post_with_asset(
        &self,
        asset: &canvas_core::image_asset::ImageAsset,
        f: impl FnOnce(&canvas_core::image_asset::ImageAsset, &mut canvas_webgl::prelude::WebGLState)
            + Send
            + 'static,
    ) {
        if self.is_api_lost() {
            return;
        }
        crate::webgl::run_recorded();
        if !self.threaded {
            let _display = canvas_core::gpu::gl::lock_display();
            return f(asset, self.inner_mut());
        }
        let asset = canvas_core::image_asset::ImageAsset::copy(asset).unwrap_or_default();
        self.call(move |state| f(&asset, state));
    }

    /// Runs `f` against the context and returns its result; a threaded context runs it after every
    /// queued call while the caller waits.
    pub fn sync<R>(&self, f: impl FnOnce(&mut canvas_webgl::prelude::WebGLState) -> R) -> R {
        crate::webgl::run_recorded();
        if !self.threaded {
            let _display = canvas_core::gpu::gl::lock_display();
            return f(self.inner_mut());
        }
        crate::webgl::thread::sync(|| f(self.inner_mut()))
    }

    /// Ends a frame. Never false while API-lost: hosts read a failure as a device loss.
    pub fn present(&self) -> bool {
        self.present_frame() || self.is_api_lost()
    }

    /// A threaded context queues the present, waiting only once it has `MAX_QUEUED_FRAMES`
    /// queued: something drawing outside requestAnimationFrame, which the JS side holds back,
    /// would otherwise queue frames without limit.
    fn present_frame(&self) -> bool {
        crate::webgl::run_recorded();
        if !self.threaded {
            let _display = canvas_core::gpu::gl::lock_display();
            #[cfg(target_os = "windows")]
            return self.inner_mut().present();
            #[cfg(not(target_os = "windows"))]
            return self.inner_mut().make_current_and_swap_buffers();
        }
        if self.lost.load(Ordering::Acquire) {
            return false;
        }
        if self.in_flight.load(Ordering::Acquire) >= MAX_QUEUED_FRAMES {
            crate::webgl::thread::sync(|| ());
        }
        crate::webgl::thread::frame_queued(self.behind, self.in_flight.fetch_add(1, Ordering::AcqRel));
        let state = StatePtr(self);
        crate::webgl::thread::post_and_flush(move || {
            let state = state;
            let this = unsafe { &*state.0 };
            if !this.detaching.load(Ordering::Acquire) {
                this.present_here(state);
            }
            crate::webgl::thread::frame_presented(this.behind, this.in_flight.fetch_sub(1, Ordering::AcqRel));
        });
        true
    }

    #[cfg(not(target_os = "windows"))]
    fn present_here(&self, _: StatePtr) {
        self.inner_mut().make_current_and_swap_buffers();
    }

    /// The WebGL thread's half of `present`. A frame the display isn't ready for is held and
    /// shown from the thread's retries: nothing here may wait on a display that could be
    /// hidden, as every other context on the thread would wait with it.
    #[cfg(target_os = "windows")]
    fn present_here(&self, state: StatePtr) {
        let inner = self.inner_mut();
        if !inner.present_or_hold() {
            if canvas_webgl::webgl::canvas_native_webgl_get_is_context_lost(inner) {
                self.lost.store(true, Ordering::Release);
            }
            return;
        }
        if inner.present_held() {
            crate::webgl::thread::retry(state.0 as usize, move || {
                let state = state;
                unsafe { &*state.0 }.inner_mut().present_held()
            });
        }
    }

    /// Runs `f` (which lets go of the window) after every queued call, skipping the presents queued
    /// meanwhile: they are for a window that is going away, and waiting on each would stall the
    /// caller for as many frames as the GPU is behind.
    pub fn detach<R>(&self, f: impl FnOnce(&mut canvas_webgl::prelude::WebGLState) -> R) -> R {
        self.detaching.store(true, Ordering::Release);
        let result = self.sync(f);
        self.detaching.store(false, Ordering::Release);
        result
    }

    /// The drawing buffer as an image (`canvas_native_webgl_read_drawing_buffer`), read on the
    /// thread that owns the context.
    pub(crate) fn read_drawing_buffer(&self) -> (i32, i32, Vec<u8>) {
        self.sync(|state| canvas_webgl::webgl::canvas_native_webgl_read_drawing_buffer(state))
    }

    /// Builds a context on the WebGL thread with `create`, which then owns it; falls back to
    /// building it here if that thread couldn't start.
    pub fn create_threaded(create: impl FnOnce() -> Option<WebGLState>) -> *mut WebGLState {
        if !crate::webgl::thread::available() {
            return create().map_or(std::ptr::null_mut(), |state| Box::into_raw(Box::new(state)));
        }
        let behind = crate::webgl::thread::behind_counter();
        let owner_thread = std::thread::current().id();
        crate::webgl::thread::sync(|| {
            create().map_or(std::ptr::null_mut(), |mut state| {
                state.threaded = true;
                state.behind = behind;
                state.owner_thread = owner_thread;
                Box::into_raw(Box::new(state))
            })
        })
    }
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_state_reference(state: *const WebGLState) {
    if state.is_null() {
        return;
    }
    unsafe { &*state }.refs.fetch_add(1, Ordering::Relaxed);
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_state_destroy(state: *mut WebGLState) {
    if state.is_null() {
        return;
    }
    let threaded = unsafe { &*state }.threaded;
    if threaded {
        crate::webgl::thread::flush();
    }
    if unsafe { &*state }.refs.fetch_sub(1, Ordering::AcqRel) != 1 {
        return;
    }
    crate::webgl::canvas_native_webgl_detach_commands(state);
    if threaded {
        // Queued after every job that uses it. Not waited on: a view lets go of its window first
        // (the no-surface update, which does wait), so nothing depends on this having run.
        let state = StatePtr(state);
        crate::webgl::thread::post_and_flush(move || {
            let state = state;
            crate::webgl::thread::cancel_retry(state.0 as usize);
            let _ = unsafe { Box::from_raw(state.0 as *mut WebGLState) };
        });
    } else {
        let _display = canvas_core::gpu::gl::lock_display();
        let _ = unsafe { Box::from_raw(state) };
    }
}

impl WebGLState {
    fn wrap(state: canvas_webgl::prelude::WebGLState) -> Self {
        let webgl2 = matches!(state.get_webgl_version(), WebGLVersion::V2);
        Self {
            unpack: std::sync::atomic::AtomicU8::new(if webgl2 { Self::WEBGL2 } else { 0 }),
            programs: Default::default(),
            objects: AtomicU32::new(0),
            #[cfg(any(
                target_os = "linux",
                target_os = "android",
                all(target_os = "windows", feature = "d3d"),
                all(feature = "gl", feature = "metal", any(target_os = "ios", target_os = "tvos"), not(target_abi = "macabi"))
            ))]
            canvas_sources: Default::default(),
            inner: UnsafeCell::new(state),
            refs: AtomicUsize::new(1),
            threaded: false,
            in_flight: AtomicU32::new(0),
            detaching: AtomicBool::new(false),
            lost: AtomicBool::new(false),
            api_lost: Default::default(),
            lost_error: AtomicBool::new(false),
            behind: crate::webgl::thread::behind_counter(),
            owner_thread: std::thread::current().id(),
            #[cfg(target_os = "windows")]
            xaml: ShownXaml::default(),
        }
    }
}

impl WebGLState {
    /// Runs `f` on the program's cached info, fetching it in one round trip the first time.
    fn with_program<R>(
        &self,
        program: u32,
        f: impl FnOnce(&mut canvas_webgl::webgl::ProgramInfo) -> R,
    ) -> R {
        if let Some(info) = self.programs.lock().get_mut(&program) {
            return f(info);
        }
        let info = self
            .sync(|state| canvas_webgl::webgl::canvas_native_webgl_program_info(program, state));
        f(self.programs.lock().entry(program).or_insert(info))
    }

    fn forget_program(&self, program: u32) {
        self.programs.lock().remove(&program);
    }

    /// A program that failed to link answers through GL, which raises the errors WebGL expects.
    fn linked(&self, program: u32) -> bool {
        self.with_program(program, |info| info.link_status)
    }

    pub fn uniform_location(&self, program: u32, name: &str) -> i32 {
        if self.is_api_lost() {
            return -1;
        }
        if !self.linked(program) {
            return self.sync(|state| {
                canvas_webgl::webgl::canvas_native_webgl_get_uniform_location(program, name, state)
            });
        }
        let found = self.with_program(program, |info| {
            info.uniform_locations
                .get(name)
                .map(|entry| Ok(entry.0))
                .or_else(|| info.array_element_type(name).map(Err))
        });
        match found {
            Some(Ok(location)) => location,
            // An array element past the first: its location is the driver's to give.
            Some(Err(uniform_type)) => {
                let location = self.sync(|state| {
                    canvas_webgl::webgl::canvas_native_webgl_get_uniform_location(
                        program, name, state,
                    )
                });
                if location >= 0 {
                    self.with_program(program, |info| {
                        info.insert_uniform(name, location, uniform_type)
                    });
                }
                location
            }
            None => -1,
        }
    }

    pub fn attrib_location(&self, program: u32, name: &str) -> i32 {
        if self.is_api_lost() {
            return -1;
        }
        if !self.linked(program) {
            return self.sync(|state| {
                canvas_webgl::webgl::canvas_native_webgl_get_attrib_location(program, name, state)
            });
        }
        self.with_program(program, |info| {
            info.attribute_locations.get(name).copied().unwrap_or(-1)
        })
    }

    fn active_info(
        &self,
        program: u32,
        index: u32,
        uniform: bool,
    ) -> canvas_webgl::prelude::WebGLActiveInfo {
        let cached = self.with_program(program, |info| {
            let list = if uniform {
                &info.uniforms
            } else {
                &info.attributes
            };
            list.get(index as usize).cloned()
        });
        match cached {
            Some(info) => info,
            // Out of range: GL raises INVALID_VALUE.
            None => self.sync(|state| {
                if uniform {
                    canvas_webgl::webgl::canvas_native_webgl_get_active_uniform(
                        program, index, state,
                    )
                } else {
                    canvas_webgl::webgl::canvas_native_webgl_get_active_attrib(
                        program, index, state,
                    )
                }
            }),
        }
    }

    fn program_parameter(&self, program: u32, pname: u32) -> canvas_webgl::prelude::WebGLResult {
        use canvas_webgl::prelude::WebGLResult;
        let cached = match pname {
            gl_bindings::LINK_STATUS => Some(WebGLResult::Boolean(
                self.with_program(program, |info| info.link_status),
            )),
            gl_bindings::ACTIVE_UNIFORMS => Some(WebGLResult::I32(
                self.with_program(program, |info| info.uniforms.len() as i32),
            )),
            gl_bindings::ACTIVE_ATTRIBUTES => Some(WebGLResult::I32(
                self.with_program(program, |info| info.attributes.len() as i32),
            )),
            _ => None,
        };
        cached.unwrap_or_else(|| {
            self.sync(|state| {
                canvas_webgl::webgl::canvas_native_webgl_get_program_parameter(
                    program, pname, state,
                )
            })
        })
    }

    fn uniform(&self, program: u32, location: i32) -> canvas_webgl::prelude::WebGLResult {
        let uniform_type =
            self.with_program(program, |info| info.location_types.get(&location).copied());
        self.sync(|state| match uniform_type {
            Some(uniform_type) => canvas_webgl::webgl::canvas_native_webgl_get_uniform_value(
                program,
                location,
                uniform_type,
                state,
            ),
            None => canvas_webgl::webgl::canvas_native_webgl_get_uniform(program, location, state),
        })
    }

    const UNPACK_FLIP_Y: u8 = 1;
    const UNPACK_PREMULTIPLY_ALPHA: u8 = 2;
    const WEBGL2: u8 = 4;

    fn mirror_pixel_storei(&self, pname: u32, param: i32) {
        let bit = match pname {
            canvas_webgl::prelude::WEBGL_UNPACK_FLIP_Y_WEBGL => Self::UNPACK_FLIP_Y,
            canvas_webgl::prelude::WEBGL_UNPACK_PREMULTIPLY_ALPHA_WEBGL => Self::UNPACK_PREMULTIPLY_ALPHA,
            _ => return,
        };
        if param == 1 {
            self.unpack.fetch_or(bit, Ordering::AcqRel);
        } else {
            self.unpack.fetch_and(!bit, Ordering::AcqRel);
        }
    }

    /// (`UNPACK_FLIP_Y_WEBGL`, `UNPACK_PREMULTIPLY_ALPHA_WEBGL`, WebGL 2) as the calling thread set them.
    pub(crate) fn unpack_flags(&self) -> (bool, bool, bool) {
        let bits = self.unpack.load(Ordering::Acquire);
        (bits & Self::UNPACK_FLIP_Y != 0, bits & Self::UNPACK_PREMULTIPLY_ALPHA != 0, bits & Self::WEBGL2 != 0)
    }

    #[cfg(target_os = "android")]
    pub fn new_with_view(
        view: *mut c_void,
        width: i32,
        height: i32,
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
    ) -> Option<Self> {
        let mut attr = canvas_core::context_attributes::ContextAttributes::new(
            alpha,
            antialias,
            depth,
            fail_if_major_performance_caveat,
            power_preference.into(),
            premultiplied_alpha,
            preserve_drawing_buffer,
            stencil,
            desynchronized,
            xr_compatible,
            false,
            version == WebGLVersion::V1,
            ColorSpace::Srgb,
        );

        let context = if !view.is_null() {
            let handle =
                raw_window_handle::AndroidNdkWindowHandle::new(NonNull::new(view).unwrap());
            let handle = raw_window_handle::RawWindowHandle::AndroidNdk(handle);
            GLContext::create_window_context(&mut attr, width, height, handle)
        } else {
            GLContext::create_offscreen_context(&mut attr, width, height)
        }?;

        Some(Self::wrap(
            canvas_webgl::prelude::WebGLState::new_with_context_attributes(
                context,
                version,
                attr.get_alpha(),
                attr.get_antialias(),
                attr.get_depth(),
                fail_if_major_performance_caveat,
                power_preference,
                premultiplied_alpha,
                attr.get_preserve_drawing_buffer(),
                attr.get_stencil(),
                desynchronized,
                xr_compatible,
                is_canvas,
                version == WebGLVersion::V1,
            ),
        ))
    }

    #[cfg(any(target_os = "ios", target_os = "macos", target_os = "visionos", target_os = "tvos"))]
    pub fn new_with_view(
        view: *mut c_void,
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
    ) -> Option<Self> {
        let mut attr = canvas_core::context_attributes::ContextAttributes::new(
            alpha,
            antialias,
            depth,
            fail_if_major_performance_caveat,
            power_preference.into(),
            premultiplied_alpha,
            preserve_drawing_buffer,
            stencil,
            desynchronized,
            xr_compatible,
            false,
            version == WebGLVersion::V1,
            ColorSpace::Srgb,
        );
        let context = GLContext::create_window_context(&mut attr, NonNull::new(view)?);
        Some(Self::wrap(
            canvas_webgl::prelude::WebGLState::new_with_context_attributes(
                context?,
                version,
                attr.get_alpha(),
                attr.get_antialias(),
                attr.get_depth(),
                fail_if_major_performance_caveat,
                power_preference,
                premultiplied_alpha,
                attr.get_preserve_drawing_buffer(),
                attr.get_stencil(),
                desynchronized,
                xr_compatible,
                is_canvas,
                version == WebGLVersion::V1,
            ),
        ))
    }
    pub fn new_with_context(
        context: GLContext,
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
    ) -> Self {
        Self::wrap(
            canvas_webgl::prelude::WebGLState::new_with_context_attributes(
                context,
                version,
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
                version == WebGLVersion::V1,
            ),
        )
    }
    /// The context itself, for a caller already on the thread that owns it (any thread for an
    /// unthreaded one). Everything else goes through `post` or `sync`.
    pub fn get_inner(&self) -> &canvas_webgl::prelude::WebGLState {
        crate::webgl::run_recorded();
        self.inner_mut()
    }

    pub fn get_inner_mut(&mut self) -> &mut canvas_webgl::prelude::WebGLState {
        crate::webgl::run_recorded();
        self.inner_mut()
    }
}

pub struct WebGLActiveInfo(pub(crate) canvas_webgl::prelude::WebGLActiveInfo);

#[no_mangle]
pub extern "C" fn canvas_native_webgl_active_info_destroy(info: *mut WebGLActiveInfo) {
    if info.is_null() {
        return;
    }
    let _ = unsafe { Box::from_raw(info) };
}

impl WebGLActiveInfo {
    pub fn get_name(&self) -> &str {
        self.0.get_name()
    }

    pub fn get_size(&self) -> i32 {
        self.0.get_size()
    }

    pub fn get_type(&self) -> u32 {
        self.0.get_type()
    }

    pub fn get_is_empty(&self) -> bool {
        self.0.get_is_empty()
    }
}

pub struct ContextAttributes(canvas_core::context_attributes::ContextAttributes);

#[no_mangle]
pub extern "C" fn canvas_native_context_attributes_destroy(attr: *mut ContextAttributes) {
    if attr.is_null() {
        return;
    }
    let _ = unsafe { Box::from_raw(attr) };
}

impl ContextAttributes {
    pub fn get_alpha(&self) -> bool {
        self.0.get_alpha()
    }
    pub fn get_antialias(&self) -> bool {
        self.0.get_antialias()
    }
    pub fn get_depth(&self) -> bool {
        self.0.get_depth()
    }
    pub fn get_fail_if_major_performance_caveat(&self) -> bool {
        self.0.get_fail_if_major_performance_caveat()
    }
    pub fn get_power_preference(&self) -> PowerPreference {
        self.0.get_power_preference()
    }
    pub fn get_premultiplied_alpha(&self) -> bool {
        self.0.get_premultiplied_alpha()
    }
    pub fn get_preserve_drawing_buffer(&self) -> bool {
        self.0.get_preserve_drawing_buffer()
    }
    pub fn get_stencil(&self) -> bool {
        self.0.get_stencil()
    }
    pub fn get_desynchronized(&self) -> bool {
        self.0.get_desynchronized()
    }
    pub fn get_xr_compatible(&self) -> bool {
        self.0.get_xr_compatible()
    }
}

pub struct WebGLFramebufferAttachmentParameter(
    canvas_webgl::prelude::WebGLFramebufferAttachmentParameter,
);

#[no_mangle]
pub extern "C" fn canvas_native_webgl_framebuffer_attachment_parameter_destroy(
    parameter: *mut WebGLFramebufferAttachmentParameter,
) {
    if parameter.is_null() {
        return;
    }
    let _ = unsafe { Box::from_raw(parameter) };
}

impl WebGLFramebufferAttachmentParameter {
    pub fn get_is_texture(&self) -> bool {
        self.0.get_is_texture()
    }

    pub fn get_is_renderbuffer(&self) -> bool {
        self.0.get_is_renderbuffer()
    }

    pub fn get_value(&self) -> i32 {
        self.0.get_value()
    }
}

pub struct WebGLShaderPrecisionFormat(canvas_webgl::prelude::WebGLShaderPrecisionFormat);

#[no_mangle]
pub extern "C" fn canvas_native_webgl_shader_precision_format_destroy(
    value: *mut WebGLShaderPrecisionFormat,
) {
    if value.is_null() {
        return;
    }
    let _ = unsafe { Box::from_raw(value) };
}

impl WebGLShaderPrecisionFormat {
    pub fn get_precision(&self) -> i32 {
        self.0.get_precision()
    }

    pub fn get_range_min(&self) -> i32 {
        self.0.get_range_min()
    }

    pub fn get_range_max(&self) -> i32 {
        self.0.get_range_max()
    }
}

/// `.1`: its context is threaded, so the typed extension's calls go to the WebGL thread too.
pub struct WebGLExtension(
    Option<Box<dyn canvas_webgl::prelude::WebGLExtension>>,
    bool,
    *const WebGLState,
);

impl WebGLExtension {
    /// An extension of `state`: its calls go where the context lives.
    pub fn new(extension: Option<Box<dyn canvas_webgl::prelude::WebGLExtension>>, state: &WebGLState) -> Self {
        Self(extension, state.is_threaded(), state)
    }
}

/// What a WebGL call returns while its context is lost: null, false or 0.
pub trait WhenLost {
    fn when_lost() -> Self;
}

macro_rules! when_lost_default {
    ($($t:ty),*) => {
        $(impl WhenLost for $t {
            fn when_lost() -> Self {
                Default::default()
            }
        })*
    };
}

when_lost_default!((), bool, i32, u32, i64, u64, isize, usize, f32, f64, String);

impl<T> WhenLost for Option<T> {
    fn when_lost() -> Self {
        None
    }
}

impl<T> WhenLost for Vec<T> {
    fn when_lost() -> Self {
        Vec::new()
    }
}

/// A none result, which bindings answer as null.
impl WhenLost for *mut WebGLResult {
    fn when_lost() -> Self {
        Box::into_raw(Box::new(WebGLResult(
            canvas_webgl::prelude::WebGLResult::None,
        )))
    }
}

macro_rules! when_lost_null {
    ($($t:ty),*) => {
        $(impl WhenLost for *mut $t {
            fn when_lost() -> Self {
                std::ptr::null_mut()
            }
        })*
    };
}

when_lost_null!(
    c_char,
    WebGLExtension,
    WebGLActiveInfo,
    ContextAttributes,
    WebGLFramebufferAttachmentParameter,
    WebGLShaderPrecisionFormat,
    U32Buffer,
    StringBuffer,
    super::gl2::WebGLSync,
    super::gl2::WebGLIndexedParameter
);

impl WhenLost for *const c_char {
    fn when_lost() -> Self {
        std::ptr::null()
    }
}

/// A reference on a context, for an extension that makes objects in it.
struct StateRef(*const WebGLState);

impl StateRef {
    fn new(state: *const WebGLState) -> Self {
        canvas_native_webgl_state_reference(state);
        Self(state)
    }

    fn get(&self) -> &WebGLState {
        unsafe { &*self.0 }
    }
}

impl Drop for StateRef {
    fn drop(&mut self) {
        canvas_native_webgl_state_destroy(self.0 as *mut WebGLState);
    }
}

#[derive(Clone, Copy)]
struct ExtPtr<T>(*const T);

// Only dereferenced on the WebGL thread, by a job that runs before the extension can be dropped:
// see `ext_post`.
unsafe impl<T> Send for ExtPtr<T> {}

/// Queues an extension call behind its context's earlier calls. The extension outlives the job
/// because `ext_drop` frees it behind the same queue.
fn ext_post<T: 'static>(threaded: bool, ext: &T, f: impl FnOnce(&T) + Send + 'static) {
    if !threaded {
        return f(ext);
    }
    let ext = ExtPtr(ext as *const T);
    crate::webgl::thread::post(move || {
        let ext = ext;
        f(unsafe { &*ext.0 })
    });
}

/// Frees an extension that `ext_post` may still reference. On a threaded context the drop is queued
/// behind the extension's pending calls; JS can finalize it while those calls are still batched.
fn ext_drop<T: 'static>(value: *mut T, threaded: bool) {
    if !threaded {
        drop(unsafe { Box::from_raw(value) });
        return;
    }
    let ext = ExtPtr(value as *const T);
    crate::webgl::thread::post(move || {
        let ext = ext;
        drop(unsafe { Box::from_raw(ext.0 as *mut T) })
    });
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_extension_destroy(value: *mut WebGLExtension) {
    if value.is_null() {
        return;
    }
    let _ = unsafe { Box::from_raw(value) };
}

impl WebGLExtension {
    pub fn is_none(&self) -> bool {
        self.0.is_none()
    }

    pub fn extension_type(&self) -> WebGLExtensionType {
        if self.is_none() {
            return WebGLExtensionType::WebGLExtensionTypeNone;
        }
        self.0.as_ref().unwrap().extension_type().into()
    }

    pub fn into_ext_disjoint_timer_query(self) -> Box<EXT_disjoint_timer_query> {
        Box::new(EXT_disjoint_timer_query(StateRef::new(self.2)))
    }

    pub fn into_ext_disjoint_timer_query_webgl2(self) -> Box<EXT_disjoint_timer_query_webgl2> {
        Box::new(EXT_disjoint_timer_query_webgl2(StateRef::new(self.2)))
    }

    pub fn into_webgl_multi_draw(self) -> Box<WEBGL_multi_draw> {
        Box::new(WEBGL_multi_draw(StateRef::new(self.2)))
    }

    pub fn into_angle_instanced_arrays(self) -> Box<ANGLE_instanced_arrays> {
        let threaded = self.1;
        let lost = unsafe { &*self.2 }.api_lost.clone();
        let ext = Box::into_raw(self.0.unwrap());
        let ext =
            unsafe { Box::from_raw(ext as *mut canvas_webgl::prelude::ANGLE_instanced_arrays) };
        Box::new(ANGLE_instanced_arrays(*ext, threaded, lost))
    }

    pub fn into_lose_context(self) -> Box<WEBGL_lose_context> {
        Box::new(WEBGL_lose_context(StateRef::new(self.2)))
    }

    pub fn into_draw_buffers(self) -> Box<WEBGL_draw_buffers> {
        let threaded = self.1;
        let lost = unsafe { &*self.2 }.api_lost.clone();
        let ext = Box::into_raw(self.0.unwrap());
        let ext = unsafe { Box::from_raw(ext as *mut canvas_webgl::prelude::WEBGL_draw_buffers) };
        Box::new(WEBGL_draw_buffers(*ext, threaded, lost))
    }

    pub fn into_oes_vertex_array_object(self) -> Box<OES_vertex_array_object> {
        Box::new(OES_vertex_array_object(StateRef::new(self.2)))
    }
}

#[allow(non_camel_case_types)]
pub struct EXT_blend_minmax;

#[no_mangle]
pub extern "C" fn canvas_native_webgl_EXT_blend_minmax_destroy(value: *mut EXT_blend_minmax) {
    if value.is_null() {
        return;
    }
    let _ = unsafe { Box::from_raw(value) };
}

#[allow(non_camel_case_types)]
pub struct EXT_color_buffer_half_float;

#[no_mangle]
pub extern "C" fn canvas_native_webgl_EXT_color_buffer_half_float_destroy(
    value: *mut EXT_color_buffer_half_float,
) {
    if value.is_null() {
        return;
    }
    let _ = unsafe { Box::from_raw(value) };
}

#[allow(non_camel_case_types)]
pub struct EXT_disjoint_timer_query(StateRef);

#[no_mangle]
pub extern "C" fn canvas_native_webgl_EXT_disjoint_timer_query_destroy(
    value: *mut EXT_disjoint_timer_query,
) {
    if value.is_null() {
        return;
    }
    let _ = unsafe { Box::from_raw(value) };
}

#[allow(non_camel_case_types)]
pub struct EXT_disjoint_timer_query_webgl2(StateRef);

#[no_mangle]
pub extern "C" fn canvas_native_webgl_EXT_disjoint_timer_query_webgl2_destroy(
    value: *mut EXT_disjoint_timer_query_webgl2,
) {
    if value.is_null() {
        return;
    }
    let _ = unsafe { Box::from_raw(value) };
}

#[allow(non_camel_case_types)]
pub struct EXT_texture_compression_bptc;

#[no_mangle]
pub extern "C" fn canvas_native_webgl_EXT_texture_compression_bptc_destroy(
    value: *mut EXT_texture_compression_bptc,
) {
    if value.is_null() {
        return;
    }
    let _ = unsafe { Box::from_raw(value) };
}

/// Whether WEBGL_compressed_texture_astc's `getSupportedProfiles` includes "hdr".
#[no_mangle]
pub extern "C" fn canvas_native_webgl_WEBGL_compressed_texture_astc_supports_hdr(
    ext: *const WebGLExtension,
) -> bool {
    let Some(ext) = (unsafe { ext.as_ref() }) else {
        return false;
    };
    match ext.0.as_ref() {
        Some(inner)
            if inner.extension_type()
                == canvas_webgl::prelude::WebGLExtensionType::WEBGL_compressed_texture_astc =>
        {
            let astc = &**inner as *const dyn canvas_webgl::prelude::WebGLExtension
                as *const canvas_webgl::prelude::WEBGL_compressed_texture_astc;
            unsafe { (*astc).hdr }
        }
        _ => false,
    }
}

#[allow(non_camel_case_types)]
pub struct WEBGL_multi_draw(StateRef);

#[no_mangle]
pub extern "C" fn canvas_native_webgl_WEBGL_multi_draw_destroy(value: *mut WEBGL_multi_draw) {
    if value.is_null() {
        return;
    }
    let _ = unsafe { Box::from_raw(value) };
}

#[allow(non_camel_case_types)]
pub struct EXT_sRGB;

#[no_mangle]
pub extern "C" fn canvas_native_webgl_EXT_sRGB_destroy(value: *mut EXT_sRGB) {
    if value.is_null() {
        return;
    }
    let _ = unsafe { Box::from_raw(value) };
}

#[allow(non_camel_case_types)]
pub struct EXT_shader_texture_lod(canvas_webgl::prelude::EXT_shader_texture_lod);

#[no_mangle]
pub extern "C" fn canvas_native_webgl_EXT_shader_texture_lod_destroy(
    value: *mut EXT_shader_texture_lod,
) {
    if value.is_null() {
        return;
    }
    let _ = unsafe { Box::from_raw(value) };
}

#[allow(non_camel_case_types)]
pub struct EXT_texture_filter_anisotropic;

#[no_mangle]
pub extern "C" fn canvas_native_webgl_EXT_texture_filter_anisotropic_destroy(
    value: *mut EXT_texture_filter_anisotropic,
) {
    if value.is_null() {
        return;
    }
    let _ = unsafe { Box::from_raw(value) };
}

#[allow(non_camel_case_types)]
pub struct OES_element_index_uint;

#[no_mangle]
pub extern "C" fn canvas_native_webgl_OES_element_index_uint_destroy(
    value: *mut OES_element_index_uint,
) {
    if value.is_null() {
        return;
    }
    let _ = unsafe { Box::from_raw(value) };
}

#[allow(non_camel_case_types)]
pub struct OES_standard_derivatives;

#[no_mangle]
pub extern "C" fn canvas_native_webgl_OES_standard_derivatives_destroy(
    value: *mut OES_standard_derivatives,
) {
    if value.is_null() {
        return;
    }
    let _ = unsafe { Box::from_raw(value) };
}

#[allow(non_camel_case_types)]
pub struct OES_texture_float(canvas_webgl::prelude::OES_texture_float);

#[no_mangle]
pub extern "C" fn canvas_native_webgl_OES_texture_float_destroy(value: *mut OES_texture_float) {
    if value.is_null() {
        return;
    }
    let _ = unsafe { Box::from_raw(value) };
}

#[allow(non_camel_case_types)]
pub struct OES_texture_float_linear(canvas_webgl::prelude::OES_texture_float_linear);

#[no_mangle]
pub extern "C" fn canvas_native_webgl_OES_texture_float_linear_destroy(
    value: *mut OES_texture_float_linear,
) {
    if value.is_null() {
        return;
    }
    let _ = unsafe { Box::from_raw(value) };
}

#[allow(non_camel_case_types)]
pub struct OES_texture_half_float;

#[no_mangle]
pub extern "C" fn canvas_native_webgl_OES_texture_half_float_destroy(
    value: *mut OES_texture_half_float,
) {
    if value.is_null() {
        return;
    }
    let _ = unsafe { Box::from_raw(value) };
}

#[allow(non_camel_case_types)]
pub struct OES_texture_half_float_linear(canvas_webgl::prelude::OES_texture_half_float_linear);

#[no_mangle]
pub extern "C" fn canvas_native_webgl_OES_texture_half_float_linear_destroy(
    value: *mut OES_texture_half_float_linear,
) {
    if value.is_null() {
        return;
    }
    let _ = unsafe { Box::from_raw(value) };
}

#[allow(non_camel_case_types)]
pub struct OES_vertex_array_object(StateRef);

#[no_mangle]
pub extern "C" fn canvas_native_webgl_OES_vertex_array_object_destroy(
    value: *mut OES_vertex_array_object,
) {
    if value.is_null() {
        return;
    }
    let _ = unsafe { Box::from_raw(value) };
}

#[allow(non_camel_case_types)]
pub struct WEBGL_color_buffer_float;

#[no_mangle]
pub extern "C" fn canvas_native_webgl_WEBGL_color_buffer_float_destroy(
    value: *mut WEBGL_color_buffer_float,
) {
    if value.is_null() {
        return;
    }
    let _ = unsafe { Box::from_raw(value) };
}

#[allow(non_camel_case_types)]
pub struct WEBGL_compressed_texture_atc;

#[no_mangle]
pub extern "C" fn canvas_native_webgl_WEBGL_compressed_texture_atc_destroy(
    value: *mut WEBGL_compressed_texture_atc,
) {
    if value.is_null() {
        return;
    }
    let _ = unsafe { Box::from_raw(value) };
}

#[allow(non_camel_case_types)]
pub struct WEBGL_compressed_texture_etc1;

#[no_mangle]
pub extern "C" fn canvas_native_webgl_WEBGL_compressed_texture_etc1_destroy(
    value: *mut WEBGL_compressed_texture_etc1,
) {
    if value.is_null() {
        return;
    }
    let _ = unsafe { Box::from_raw(value) };
}

#[allow(non_camel_case_types)]
pub struct WEBGL_compressed_texture_s3tc;

#[no_mangle]
pub extern "C" fn canvas_native_webgl_WEBGL_compressed_texture_s3tc_destroy(
    value: *mut WEBGL_compressed_texture_s3tc,
) {
    if value.is_null() {
        return;
    }
    let _ = unsafe { Box::from_raw(value) };
}

#[allow(non_camel_case_types)]
pub struct WEBGL_compressed_texture_s3tc_srgb;

#[no_mangle]
pub extern "C" fn canvas_native_webgl_WEBGL_compressed_texture_s3tc_srgb_destroy(
    value: *mut WEBGL_compressed_texture_s3tc_srgb,
) {
    if value.is_null() {
        return;
    }
    let _ = unsafe { Box::from_raw(value) };
}

#[allow(non_camel_case_types)]
pub struct WEBGL_compressed_texture_etc;

#[no_mangle]
pub extern "C" fn canvas_native_webgl_WEBGL_compressed_texture_etc_destroy(
    value: *mut WEBGL_compressed_texture_etc,
) {
    if value.is_null() {
        return;
    }
    let _ = unsafe { Box::from_raw(value) };
}

#[allow(non_camel_case_types)]
pub struct WEBGL_compressed_texture_pvrtc;

#[no_mangle]
pub extern "C" fn canvas_native_webgl_WEBGL_compressed_texture_pvrtc_destroy(
    value: *mut WEBGL_compressed_texture_pvrtc,
) {
    if value.is_null() {
        return;
    }
    let _ = unsafe { Box::from_raw(value) };
}

#[allow(non_camel_case_types)]
pub struct WEBGL_lose_context(StateRef);

#[no_mangle]
pub extern "C" fn canvas_native_webgl_WEBGL_lose_context_destroy(value: *mut WEBGL_lose_context) {
    if value.is_null() {
        return;
    }
    let _ = unsafe { Box::from_raw(value) };
}

#[allow(non_camel_case_types)]
pub struct ANGLE_instanced_arrays(
    canvas_webgl::prelude::ANGLE_instanced_arrays,
    bool,
    std::sync::Arc<AtomicBool>,
);

#[no_mangle]
pub extern "C" fn canvas_native_webgl_ANGLE_instanced_arrays_destroy(
    value: *mut ANGLE_instanced_arrays,
) {
    if value.is_null() {
        return;
    }
    let threaded = unsafe { (*value).1 };
    ext_drop(value, threaded);
}

#[allow(non_camel_case_types)]
pub struct WEBGL_depth_texture;

#[no_mangle]
pub extern "C" fn canvas_native_webgl_WEBGL_depth_texture_destroy(value: *mut WEBGL_depth_texture) {
    if value.is_null() {
        return;
    }
    let _ = unsafe { Box::from_raw(value) };
}

#[allow(non_camel_case_types)]
pub struct WEBGL_draw_buffers(
    canvas_webgl::prelude::WEBGL_draw_buffers,
    bool,
    std::sync::Arc<AtomicBool>,
);

#[no_mangle]
pub extern "C" fn canvas_native_webgl_WEBGL_draw_buffers_destroy(value: *mut WEBGL_draw_buffers) {
    if value.is_null() {
        return;
    }
    let _ = unsafe { Box::from_raw(value) };
}

pub struct WebGLResult(pub(crate) canvas_webgl::prelude::WebGLResult);

#[no_mangle]
pub extern "C" fn canvas_native_webgl_WebGLResult_destroy(value: *mut WebGLResult) {
    if value.is_null() {
        return;
    }
    let _ = unsafe { Box::from_raw(value) };
}

/* WebGLActiveInfo */

#[no_mangle]
pub extern "C" fn canvas_native_webgl_active_info_get_name(
    info: *const WebGLActiveInfo,
) -> *const c_char {
    if info.is_null() {
        return std::ptr::null();
    }
    let info = unsafe { &*info };
    CString::new(info.get_name()).unwrap().into_raw()
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_active_info_get_size(info: *const WebGLActiveInfo) -> i32 {
    if info.is_null() {
        return 0;
    }
    let info = unsafe { &*info };
    info.get_size()
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_active_info_get_type(info: *const WebGLActiveInfo) -> u32 {
    if info.is_null() {
        return 0;
    }
    let info = unsafe { &*info };
    info.get_type()
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_active_info_get_is_empty(
    info: *const WebGLActiveInfo,
) -> bool {
    if info.is_null() {
        return false;
    }
    let info = unsafe { &*info };
    info.get_is_empty()
}

/* WebGLActiveInfo */

/* WebGLShaderPrecisionFormat */

#[no_mangle]
pub extern "C" fn canvas_native_webgl_shader_precision_format_get_range_min(
    shader: *const WebGLShaderPrecisionFormat,
) -> i32 {
    if shader.is_null() {
        return 0;
    }
    let shader = unsafe { &*shader };
    shader.get_range_min()
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_shader_precision_format_get_range_max(
    shader: *const WebGLShaderPrecisionFormat,
) -> i32 {
    if shader.is_null() {
        return 0;
    }
    let shader = unsafe { &*shader };
    shader.get_range_max()
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_shader_precision_format_get_precision(
    shader: *const WebGLShaderPrecisionFormat,
) -> i32 {
    if shader.is_null() {
        return 0;
    }
    let shader = unsafe { &*shader };
    shader.get_precision()
}

/* WebGLShaderPrecisionFormat */

/* ContextAttributes */
#[no_mangle]
pub extern "C" fn canvas_native_webgl_context_attribute_get_get_alpha(
    attr: *const ContextAttributes,
) -> bool {
    if attr.is_null() {
        return false;
    }
    let attr = unsafe { &*attr };
    attr.get_alpha()
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_context_attribute_get_get_antialias(
    attr: *const ContextAttributes,
) -> bool {
    if attr.is_null() {
        return false;
    }
    let attr = unsafe { &*attr };
    attr.get_antialias()
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_context_attribute_get_get_depth(
    attr: *const ContextAttributes,
) -> bool {
    if attr.is_null() {
        return false;
    }
    let attr = unsafe { &*attr };
    attr.get_depth()
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_context_attribute_get_get_fail_if_major_performance_caveat(
    attr: *const ContextAttributes,
) -> bool {
    if attr.is_null() {
        return false;
    }
    let attr = unsafe { &*attr };
    attr.get_fail_if_major_performance_caveat()
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_context_attribute_get_get_power_preference(
    attr: *const ContextAttributes,
) -> i32 {
    if attr.is_null() {
        return 0;
    }
    let attr = unsafe { &*attr };
    attr.get_power_preference().into()
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_context_attribute_get_get_premultiplied_alpha(
    attr: *const ContextAttributes,
) -> bool {
    if attr.is_null() {
        return false;
    }
    let attr = unsafe { &*attr };
    attr.get_premultiplied_alpha()
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_context_attribute_get_get_preserve_drawing_buffer(
    attr: *const ContextAttributes,
) -> bool {
    if attr.is_null() {
        return false;
    }
    let attr = unsafe { &*attr };
    attr.get_preserve_drawing_buffer()
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_context_attribute_get_get_stencil(
    attr: *const ContextAttributes,
) -> bool {
    if attr.is_null() {
        return false;
    }
    let attr = unsafe { &*attr };
    attr.get_stencil()
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_context_attribute_get_get_desynchronized(
    attr: *const ContextAttributes,
) -> bool {
    if attr.is_null() {
        return false;
    }
    let attr = unsafe { &*attr };
    attr.get_desynchronized()
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_context_attribute_get_get_xr_compatible(
    attr: *const ContextAttributes,
) -> bool {
    if attr.is_null() {
        return false;
    }
    let attr = unsafe { &*attr };
    attr.get_xr_compatible()
}

/* ContextAttributes */

/* WebGLExtension */
#[no_mangle]
pub extern "C" fn canvas_native_webgl_context_extension_is_none(
    extension: *const WebGLExtension,
) -> bool {
    assert!(!extension.is_null());
    let extension = unsafe { &*extension };
    extension.is_none()
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_context_extension_get_type(
    extension: *const WebGLExtension,
) -> WebGLExtensionType {
    let extension = unsafe { &*extension };
    extension.extension_type().into()
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_context_extension_to_ext_disjoint_timer_query(
    extension: *mut WebGLExtension,
) -> *mut EXT_disjoint_timer_query {
    let extension = unsafe { Box::from_raw(&mut *extension) };
    Box::into_raw(extension.into_ext_disjoint_timer_query())
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_context_extension_to_ext_disjoint_timer_query_webgl2(
    extension: *mut WebGLExtension,
) -> *mut EXT_disjoint_timer_query_webgl2 {
    let extension = unsafe { Box::from_raw(&mut *extension) };
    Box::into_raw(extension.into_ext_disjoint_timer_query_webgl2())
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_context_extension_to_webgl_multi_draw(
    extension: *mut WebGLExtension,
) -> *mut WEBGL_multi_draw {
    let extension = unsafe { Box::from_raw(&mut *extension) };
    Box::into_raw(extension.into_webgl_multi_draw())
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_context_extension_to_angle_instanced_arrays(
    extension: *mut WebGLExtension,
) -> *mut ANGLE_instanced_arrays {
    let extension = unsafe { Box::from_raw(&mut *extension) };
    Box::into_raw(extension.into_angle_instanced_arrays())
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_context_extension_to_lose_context(
    extension: *mut WebGLExtension,
) -> *mut WEBGL_lose_context {
    let extension = unsafe { Box::from_raw(&mut *extension) };
    Box::into_raw(extension.into_lose_context())
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_context_extension_to_draw_buffers(
    extension: *mut WebGLExtension,
) -> *mut WEBGL_draw_buffers {
    let extension = unsafe { Box::from_raw(&mut *extension) };
    Box::into_raw(extension.into_draw_buffers())
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_context_extension_to_oes_vertex_array_object(
    extension: *mut WebGLExtension,
) -> *mut OES_vertex_array_object {
    let extension = unsafe { Box::from_raw(&mut *extension) };
    Box::into_raw(extension.into_oes_vertex_array_object())
}

/* WebGLExtension */

/* WebGLResult */
#[no_mangle]
pub extern "C" fn canvas_native_webgl_result_get_type(
    result: *const WebGLResult,
) -> WebGLResultType {
    assert!(!result.is_null());
    let result = unsafe { &*result };
    match result.0 {
        canvas_webgl::prelude::WebGLResult::Boolean(_) => WebGLResultType::Boolean,
        canvas_webgl::prelude::WebGLResult::I32Array(_) => WebGLResultType::I32Array,
        canvas_webgl::prelude::WebGLResult::U32Array(_) => WebGLResultType::U32Array,
        canvas_webgl::prelude::WebGLResult::F32Array(_) => WebGLResultType::F32Array,
        canvas_webgl::prelude::WebGLResult::BooleanArray(_) => WebGLResultType::BooleanArray,
        canvas_webgl::prelude::WebGLResult::U32(_) => WebGLResultType::U32,
        canvas_webgl::prelude::WebGLResult::I32(_) => WebGLResultType::I32,
        canvas_webgl::prelude::WebGLResult::F32(_) => WebGLResultType::F32,
        canvas_webgl::prelude::WebGLResult::String(_) => WebGLResultType::String,
        canvas_webgl::prelude::WebGLResult::None => WebGLResultType::None,
        canvas_webgl::prelude::WebGLResult::F64(_) => WebGLResultType::F64,
    }
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_result_get_bool(result: *const WebGLResult) -> bool {
    let result = unsafe { &*result };
    match result.0 {
        canvas_webgl::prelude::WebGLResult::Boolean(value) => value,
        _ => false,
    }
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_result_get_i32_array(
    result: *const WebGLResult,
) -> *mut I32Buffer {
    let result = unsafe { &*result };
    Box::into_raw(Box::new(I32Buffer::from(match &result.0 {
        canvas_webgl::prelude::WebGLResult::I32Array(value) => value.to_vec(),
        _ => Vec::new(),
    })))
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_result_into_i32_array(
    result: *mut WebGLResult,
) -> *mut I32Buffer {
    if result.is_null() {
        return std::ptr::null_mut();
    }
    let result = unsafe { *Box::from_raw(result) };
    Box::into_raw(Box::new(I32Buffer::from(match result.0 {
        canvas_webgl::prelude::WebGLResult::I32Array(value) => value,
        _ => Vec::new(),
    })))
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_result_get_u32_array(
    result: *const WebGLResult,
) -> *mut U32Buffer {
    let result = unsafe { &*result };
    Box::into_raw(Box::new(U32Buffer::from(match &result.0 {
        canvas_webgl::prelude::WebGLResult::U32Array(value) => value.to_vec(),
        _ => Vec::new(),
    })))
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_result_into_u32_array(
    result: *mut WebGLResult,
) -> *mut U32Buffer {
    if result.is_null() {
        return std::ptr::null_mut();
    }

    let result = unsafe { *Box::from_raw(result) };
    Box::into_raw(Box::new(U32Buffer::from(match result.0 {
        canvas_webgl::prelude::WebGLResult::U32Array(value) => value,
        _ => Vec::new(),
    })))
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_result_get_f32_array(
    result: *const WebGLResult,
) -> *mut F32Buffer {
    let result = unsafe { &*result };
    Box::into_raw(Box::new(F32Buffer::from(match &result.0 {
        canvas_webgl::prelude::WebGLResult::F32Array(value) => value.to_vec(),
        _ => Vec::new(),
    })))
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_result_into_f32_array(
    result: *mut WebGLResult,
) -> *mut F32Buffer {
    if result.is_null() {
        return std::ptr::null_mut();
    }
    let result = unsafe { *Box::from_raw(result) };

    Box::into_raw(Box::new(F32Buffer::from(match result.0 {
        canvas_webgl::prelude::WebGLResult::F32Array(value) => value,
        _ => Vec::new(),
    })))
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_result_get_bool_array(
    result: *const WebGLResult,
) -> *mut U8Buffer {
    let result = unsafe { &*result };
    Box::into_raw(Box::new(U8Buffer::from(match &result.0 {
        canvas_webgl::prelude::WebGLResult::BooleanArray(value) => unsafe {
            std::slice::from_raw_parts(value.as_ptr() as *const u8, value.len()).to_vec()
        },
        _ => Vec::new(),
    })))
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_result_into_bool_array(
    result: *mut WebGLResult,
) -> *mut BoolBuffer {
    if result.is_null() {
        return std::ptr::null_mut();
    }
    let result = unsafe { *Box::from_raw(result) };

    Box::into_raw(Box::new(BoolBuffer::from(match result.0 {
        canvas_webgl::prelude::WebGLResult::BooleanArray(value) => value,
        _ => Vec::new(),
    })))
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_result_get_u32(result: *const WebGLResult) -> u32 {
    let result = unsafe { &*result };
    match result.0 {
        canvas_webgl::prelude::WebGLResult::U32(value) => value,
        _ => 0,
    }
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_result_get_i32(result: *const WebGLResult) -> i32 {
    let result = unsafe { &*result };
    match result.0 {
        canvas_webgl::prelude::WebGLResult::I32(value) => value,
        _ => 0,
    }
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_result_get_f32(result: *const WebGLResult) -> f32 {
    let result = unsafe { &*result };
    match result.0 {
        canvas_webgl::prelude::WebGLResult::F32(value) => value,
        _ => 0.,
    }
}

/// Any numeric result as a double; the only lossless read of an `F64` (timer query) result.
#[no_mangle]
pub extern "C" fn canvas_native_webgl_result_get_f64(result: *const WebGLResult) -> f64 {
    let result = unsafe { &*result };
    match result.0 {
        canvas_webgl::prelude::WebGLResult::F64(value) => value,
        canvas_webgl::prelude::WebGLResult::F32(value) => value as f64,
        canvas_webgl::prelude::WebGLResult::I32(value) => value as f64,
        canvas_webgl::prelude::WebGLResult::U32(value) => value as f64,
        _ => 0.,
    }
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_result_get_string(
    result: *const WebGLResult,
) -> *const c_char {
    let result = unsafe { &*result };
    let ret;
    match result.0 {
        canvas_webgl::prelude::WebGLResult::String(ref result) => {
            let val = result.to_string_lossy();

            if val.contains("OpenGL ES 3.0") {
                return CString::new("WebGL 2.0 (OpenGL ES 3.0 NativeScript)")
                    .unwrap()
                    .into_raw();
            } else if val.contains("OpenGL ES 2.") {
                ret = CString::new("WebGL 1.0 (OpenGL ES 2.0 NativeScript)")
                    .unwrap()
                    .into_raw()
            } else {
                ret = result.clone().into_raw()
            }
        }
        _ => {
            ret = std::ptr::null_mut();
        }
    };
    ret
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_result_get_is_none(result: *const WebGLResult) -> bool {
    let result = unsafe { &*result };
    match result.0 {
        canvas_webgl::prelude::WebGLResult::None => true,
        _ => false,
    }
}

/* WebGLResult */

/* WebGLState */
#[no_mangle]
pub extern "C" fn canvas_native_webgl_state_get_unpack_colorspace_conversion_webgl(
    state: *mut WebGLState,
) -> i32 {
    let state = unsafe { &*state };
    state.sync(|state| state.get_unpack_colorspace_conversion_webgl())
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_state_get_flip_y(state: *mut WebGLState) -> bool {
    let state = unsafe { &*state };
    state.sync(|state| state.get_flip_y())
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_state_get_premultiplied_alpha(
    state: *mut WebGLState,
) -> bool {
    let state = unsafe { &*state };
    state.sync(|state| state.get_unpack_premultiply_alpha())
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_state_get_drawing_buffer_width(
    state: *mut WebGLState,
) -> i32 {
    let state = unsafe { &*state };
    state.call_sync(|state| state.get_drawing_buffer_width())
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_state_get_drawing_buffer_height(
    state: *mut WebGLState,
) -> i32 {
    let state = unsafe { &*state };
    state.call_sync(|state| state.get_drawing_buffer_height())
}

/* WebGLState */

/* EXT_disjoint_timer_query */
#[no_mangle]
pub extern "C" fn canvas_native_webgl_ext_disjoint_timer_query_create_query_ext(
    query: *const EXT_disjoint_timer_query,
) -> u32 {
    let query = unsafe { &*query };
    query.0.get().create_object(move |id, state| {
        canvas_webgl::prelude::EXT_disjoint_timer_query::create_query_ext(id, state)
    })
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_ext_disjoint_timer_query_delete_query_ext(
    value: u32,
    query: *const EXT_disjoint_timer_query,
) {
    let query = unsafe { &*query };
    query.0.get().call(move |state| {
        canvas_webgl::prelude::EXT_disjoint_timer_query::delete_query_ext(value, state)
    });
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_ext_disjoint_timer_query_is_query_ext(
    value: u32,
    query: *const EXT_disjoint_timer_query,
) -> bool {
    let query = unsafe { &*query };
    query.0.get().call_sync(|state| {
        canvas_webgl::prelude::EXT_disjoint_timer_query::is_query_ext(value, state)
    })
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_ext_disjoint_timer_query_begin_query_ext(
    target: u32,
    value: u32,
    query: *const EXT_disjoint_timer_query,
) {
    let query = unsafe { &*query };
    query.0.get().call(move |state| {
        canvas_webgl::prelude::EXT_disjoint_timer_query::begin_query_ext(target, value, state)
    });
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_ext_disjoint_timer_query_end_query_ext(
    target: u32,
    query: *const EXT_disjoint_timer_query,
) {
    let query = unsafe { &*query };
    query.0.get().call(move |state| {
        canvas_webgl::prelude::EXT_disjoint_timer_query::end_query_ext(target, state)
    });
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_ext_disjoint_timer_query_query_counter_ext(
    value: u32,
    target: u32,
    query: *const EXT_disjoint_timer_query,
) {
    let query = unsafe { &*query };
    query.0.get().call(move |state| {
        canvas_webgl::prelude::EXT_disjoint_timer_query::query_counter_ext(value, target, state)
    });
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_ext_disjoint_timer_query_get_query_ext(
    target: u32,
    pname: u32,
    query: *const EXT_disjoint_timer_query,
) -> i32 {
    let query = unsafe { &*query };
    query.0.get().call_sync(|state| {
        canvas_webgl::prelude::EXT_disjoint_timer_query::get_query_ext(target, pname, state)
    })
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_ext_disjoint_timer_query_get_query_object_ext(
    target: u32,
    pname: u32,
    query: *const EXT_disjoint_timer_query,
) -> *mut WebGLResult {
    let query = unsafe { &*query };
    query.0.get().call_sync(|state| {
        Box::into_raw(Box::new(WebGLResult(
            canvas_webgl::prelude::EXT_disjoint_timer_query::get_query_object_ext(
                target, pname, state,
            ),
        )))
    })
}

/* EXT_disjoint_timer_query */

#[no_mangle]
pub extern "C" fn canvas_native_webgl_ext_disjoint_timer_query_webgl2_query_counter_ext(
    value: u32,
    target: u32,
    query: *const EXT_disjoint_timer_query_webgl2,
) {
    let query = unsafe { &*query };
    query.0.get().call(move |state| {
        canvas_webgl::prelude::EXT_disjoint_timer_query_webgl2::query_counter_ext(
            value, target, state,
        )
    });
}

/* WEBGL_multi_draw */

/// `list[offset..offset + drawcount]`, copied for the GL thread, or the error WebGL raises: a
/// negative offset or count is INVALID_VALUE, a range past the end INVALID_OPERATION.
fn multi_draw_list(
    list: *const i32,
    len: usize,
    offset: i32,
    drawcount: i32,
) -> Result<Vec<i32>, u32> {
    if offset < 0 || drawcount < 0 {
        return Err(gl_bindings::INVALID_VALUE);
    }
    let (offset, drawcount) = (offset as usize, drawcount as usize);
    if offset.checked_add(drawcount).map_or(true, |end| end > len) {
        return Err(gl_bindings::INVALID_OPERATION);
    }
    if drawcount == 0 {
        return Ok(Vec::new());
    }
    Ok(unsafe { std::slice::from_raw_parts(list.add(offset), drawcount) }.to_vec())
}

fn multi_draw_post<const N: usize>(
    ext: *const WEBGL_multi_draw,
    lists: [Result<Vec<i32>, u32>; N],
    draw: impl FnOnce([Vec<i32>; N], &mut canvas_webgl::prelude::WebGLState) + Send + 'static,
) {
    let ext = unsafe { &*ext };
    let error = lists.iter().find_map(|list| list.as_ref().err().copied());
    if let Some(error) = error {
        ext.0.get().call(move |state| state.set_webgl_error(error));
        return;
    }
    let lists = lists.map(|list| list.unwrap_or_default());
    ext.0.get().call(move |state| draw(lists, state));
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_multi_draw_arrays(
    mode: u32,
    firsts: *const i32,
    firsts_len: usize,
    firsts_offset: i32,
    counts: *const i32,
    counts_len: usize,
    counts_offset: i32,
    drawcount: i32,
    ext: *const WEBGL_multi_draw,
) {
    let lists = [
        multi_draw_list(firsts, firsts_len, firsts_offset, drawcount),
        multi_draw_list(counts, counts_len, counts_offset, drawcount),
    ];
    multi_draw_post(ext, lists, move |[firsts, counts], state| {
        canvas_webgl::prelude::WEBGL_multi_draw::multi_draw_arrays(mode, &firsts, &counts, state)
    });
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_multi_draw_elements(
    mode: u32,
    counts: *const i32,
    counts_len: usize,
    counts_offset: i32,
    type_: u32,
    offsets: *const i32,
    offsets_len: usize,
    offsets_offset: i32,
    drawcount: i32,
    ext: *const WEBGL_multi_draw,
) {
    let lists = [
        multi_draw_list(counts, counts_len, counts_offset, drawcount),
        multi_draw_list(offsets, offsets_len, offsets_offset, drawcount),
    ];
    multi_draw_post(ext, lists, move |[counts, offsets], state| {
        canvas_webgl::prelude::WEBGL_multi_draw::multi_draw_elements(
            mode, &counts, type_, &offsets, state,
        )
    });
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_multi_draw_arrays_instanced(
    mode: u32,
    firsts: *const i32,
    firsts_len: usize,
    firsts_offset: i32,
    counts: *const i32,
    counts_len: usize,
    counts_offset: i32,
    instance_counts: *const i32,
    instance_counts_len: usize,
    instance_counts_offset: i32,
    drawcount: i32,
    ext: *const WEBGL_multi_draw,
) {
    let lists = [
        multi_draw_list(firsts, firsts_len, firsts_offset, drawcount),
        multi_draw_list(counts, counts_len, counts_offset, drawcount),
        multi_draw_list(instance_counts, instance_counts_len, instance_counts_offset, drawcount),
    ];
    multi_draw_post(ext, lists, move |[firsts, counts, instance_counts], state| {
        canvas_webgl::prelude::WEBGL_multi_draw::multi_draw_arrays_instanced(
            mode,
            &firsts,
            &counts,
            &instance_counts,
            state,
        )
    });
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_multi_draw_elements_instanced(
    mode: u32,
    counts: *const i32,
    counts_len: usize,
    counts_offset: i32,
    type_: u32,
    offsets: *const i32,
    offsets_len: usize,
    offsets_offset: i32,
    instance_counts: *const i32,
    instance_counts_len: usize,
    instance_counts_offset: i32,
    drawcount: i32,
    ext: *const WEBGL_multi_draw,
) {
    let lists = [
        multi_draw_list(counts, counts_len, counts_offset, drawcount),
        multi_draw_list(offsets, offsets_len, offsets_offset, drawcount),
        multi_draw_list(instance_counts, instance_counts_len, instance_counts_offset, drawcount),
    ];
    multi_draw_post(ext, lists, move |[counts, offsets, instance_counts], state| {
        canvas_webgl::prelude::WEBGL_multi_draw::multi_draw_elements_instanced(
            mode,
            &counts,
            type_,
            &offsets,
            &instance_counts,
            state,
        )
    });
}

/* WEBGL_multi_draw */

/* ANGLE_instanced_arrays */
#[no_mangle]
pub extern "C" fn canvas_native_webgl_angle_instanced_arrays_draw_arrays_instanced_angle(
    mode: u32,
    first: i32,
    count: i32,
    primcount: i32,
    arrays: *const ANGLE_instanced_arrays,
) {
    let arrays = unsafe { &*arrays };
    if arrays.2.load(Ordering::Acquire) {
        return;
    }
    ext_post(arrays.1, arrays, move |ext| {
        ext.0
            .draw_arrays_instanced_angle(mode, first, count, primcount)
    });
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_angle_instanced_arrays_draw_elements_instanced_angle(
    mode: u32,
    count: i32,
    type_: u32,
    offset: i32,
    primcount: i32,
    arrays: *const ANGLE_instanced_arrays,
) {
    let arrays = unsafe { &*arrays };
    if arrays.2.load(Ordering::Acquire) {
        return;
    }
    ext_post(arrays.1, arrays, move |ext| {
        ext.0
            .draw_elements_instanced_angle(mode, count, type_, offset, primcount)
    });
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_angle_instanced_arrays_vertex_attrib_divisor_angle(
    index: u32,
    divisor: u32,
    arrays: *const ANGLE_instanced_arrays,
) {
    let arrays = unsafe { &*arrays };
    if arrays.2.load(Ordering::Acquire) {
        return;
    }
    ext_post(arrays.1, arrays, move |ext| {
        ext.0.vertex_attrib_divisor_angle(index, divisor)
    });
}
/* ANGLE_instanced_arrays */

/* WEBGL_lose_context */
/// True when this call lost the context, so the caller fires `webglcontextlost`.
#[no_mangle]
pub extern "C" fn canvas_native_webgl_lose_context_lose_context(
    context: *const WEBGL_lose_context,
) -> bool {
    let context = unsafe { &*context };
    context.0.get().lose()
}

/// True when the context came back, so the caller fires `webglcontextrestored`.
#[no_mangle]
pub extern "C" fn canvas_native_webgl_lose_context_restore_context(
    context: *const WEBGL_lose_context,
) -> bool {
    let context = unsafe { &*context };
    let state = context.0.get();
    let restored = state.restore();
    if !restored {
        state.post(|state| state.set_webgl_error(gl_bindings::INVALID_OPERATION));
    }
    restored
}
/* WEBGL_lose_context */

/* WEBGL_draw_buffers */

#[no_mangle]
pub extern "C" fn canvas_native_webgl_draw_buffers_draw_buffers_webgl(
    buffers: *const u32,
    size: usize,
    context: *const WEBGL_draw_buffers,
) {
    assert!(!context.is_null());
    let buffers = unsafe { std::slice::from_raw_parts(buffers, size) };
    let context = unsafe { &*context };
    if context.2.load(Ordering::Acquire) {
        return;
    }
    let buffers = buffers.to_vec();
    ext_post(context.1, context, move |ext| {
        ext.0.draw_buffers_webgl(&buffers)
    });
}

/* WEBGL_draw_buffers */

/* OES_vertex_array_object */

#[no_mangle]
pub extern "C" fn canvas_native_webgl_oes_vertex_array_object_create_vertex_array_oes(
    object: *const OES_vertex_array_object,
) -> u32 {
    let object = unsafe { &*object };
    object.0.get().create_object(move |id, state| {
        canvas_webgl::prelude::OES_vertex_array_object::create_vertex_array_oes(id, state)
    })
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_oes_vertex_array_object_delete_vertex_array_oes(
    array_object: u32,
    object: *const OES_vertex_array_object,
) {
    let object = unsafe { &*object };
    object.0.get().call(move |state| {
        canvas_webgl::prelude::OES_vertex_array_object::delete_vertex_array_oes(array_object, state)
    });
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_oes_vertex_array_object_is_vertex_array_oes(
    array_object: u32,
    object: *const OES_vertex_array_object,
) -> bool {
    let object = unsafe { &*object };
    object.0.get().call_sync(|state| {
        canvas_webgl::prelude::OES_vertex_array_object::is_vertex_array_oes(array_object, state)
    })
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_oes_vertex_array_object_bind_vertex_array_oes(
    array_object: u32,
    object: *const OES_vertex_array_object,
) {
    let object = unsafe { &*object };
    object.0.get().call(move |state| {
        canvas_webgl::prelude::OES_vertex_array_object::bind_vertex_array_oes(array_object, state)
    });
}

/* OES_vertex_array_object */

#[cfg(target_os = "android")]
#[no_mangle]
pub extern "C" fn canvas_native_webgl_create(
    view: *mut c_void,
    width: i32,
    height: i32,
    version: i32,
    alpha: bool,
    antialias: bool,
    depth: bool,
    fail_if_major_performance_caveat: bool,
    power_preference: i32,
    premultiplied_alpha: bool,
    preserve_drawing_buffer: bool,
    stencil: bool,
    desynchronized: bool,
    xr_compatible: bool,
) -> *mut WebGLState {
    match (
        WebGLVersion::try_from(version).ok(),
        PowerPreference::try_from(power_preference).ok(),
    ) {
        (Some(version), Some(power_preference)) => {
            match WebGLState::new_with_view(
                view,
                width,
                height,
                version,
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
                false,
            ) {
                None => std::ptr::null_mut(),
                Some(state) => Box::into_raw(Box::new(state)),
            }
        }
        _ => std::ptr::null_mut(),
    }
}

#[cfg(any(target_os = "ios", target_os = "macos", target_os = "visionos", target_os = "tvos"))]
#[no_mangle]
pub extern "C" fn canvas_native_webgl_create(
    view: *mut c_void,
    version: i32,
    alpha: bool,
    antialias: bool,
    depth: bool,
    fail_if_major_performance_caveat: bool,
    power_preference: i32,
    premultiplied_alpha: bool,
    preserve_drawing_buffer: bool,
    stencil: bool,
    desynchronized: bool,
    xr_compatible: bool,
) -> *mut WebGLState {
    match (
        WebGLVersion::try_from(version).ok(),
        PowerPreference::try_from(power_preference).ok(),
    ) {
        (Some(version), Some(power_preference)) => {
            match WebGLState::new_with_view(
                view,
                version,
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
                false,
            ) {
                None => std::ptr::null_mut(),
                Some(state) => Box::into_raw(Box::new(state)),
            }
        }
        _ => std::ptr::null_mut(),
    }
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_create_no_window(
    width: i32,
    height: i32,
    version: i32,
    alpha: bool,
    antialias: bool,
    depth: bool,
    fail_if_major_performance_caveat: bool,
    power_preference: i32,
    premultiplied_alpha: bool,
    preserve_drawing_buffer: bool,
    stencil: bool,
    desynchronized: bool,
    xr_compatible: bool,
    is_canvas: bool,
) -> *mut WebGLState {
    match (
        WebGLVersion::try_from(version).ok(),
        PowerPreference::try_from(power_preference).ok(),
    ) {
        (Some(version), Some(power_preference)) => {
            match canvas_native_webgl_create_no_window_internal(
                width,
                height,
                version,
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
            ) {
                None => std::ptr::null_mut(),
                Some(state) => Box::into_raw(Box::new(state)),
            }
        }
        _ => std::ptr::null_mut(),
    }
}

/// `canvas_native_webgl_create`, for a context that lives on the WebGL thread.
#[cfg(target_os = "android")]
pub extern "C" fn canvas_native_webgl_create_threaded(
    view: *mut c_void,
    width: i32,
    height: i32,
    version: i32,
    alpha: bool,
    antialias: bool,
    depth: bool,
    fail_if_major_performance_caveat: bool,
    power_preference: i32,
    premultiplied_alpha: bool,
    preserve_drawing_buffer: bool,
    stencil: bool,
    desynchronized: bool,
    xr_compatible: bool,
) -> *mut WebGLState {
    let (Some(version), Some(power_preference)) = (
        WebGLVersion::try_from(version).ok(),
        PowerPreference::try_from(power_preference).ok(),
    ) else {
        return std::ptr::null_mut();
    };
    WebGLState::create_threaded(|| {
        WebGLState::new_with_view(
            view,
            width,
            height,
            version,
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
            false,
        )
    })
}

/// `canvas_native_webgl_create_no_window`, for a context that lives on the WebGL thread.
#[no_mangle]
pub extern "C" fn canvas_native_webgl_create_no_window_threaded(
    width: i32,
    height: i32,
    version: i32,
    alpha: bool,
    antialias: bool,
    depth: bool,
    fail_if_major_performance_caveat: bool,
    power_preference: i32,
    premultiplied_alpha: bool,
    preserve_drawing_buffer: bool,
    stencil: bool,
    desynchronized: bool,
    xr_compatible: bool,
    is_canvas: bool,
) -> *mut WebGLState {
    let (Some(version), Some(power_preference)) = (
        WebGLVersion::try_from(version).ok(),
        PowerPreference::try_from(power_preference).ok(),
    ) else {
        return std::ptr::null_mut();
    };
    WebGLState::create_threaded(|| {
        canvas_native_webgl_create_no_window_internal(
            width,
            height,
            version,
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
        )
    })
}

/// Windows: a WebGL context whose drawing buffer can be shown in a `SwapChainPanel`
/// (`canvas_native_webgl_attach_swap_chain_panel`). Null when ANGLE is unavailable.
#[cfg(target_os = "windows")]
#[no_mangle]
pub extern "C" fn canvas_native_webgl_create_d3d(
    width: i32,
    height: i32,
    version: i32,
    alpha: bool,
    antialias: bool,
    depth: bool,
    fail_if_major_performance_caveat: bool,
    power_preference: i32,
    premultiplied_alpha: bool,
    preserve_drawing_buffer: bool,
    stencil: bool,
    desynchronized: bool,
    xr_compatible: bool,
) -> *mut WebGLState {
    let (Ok(version), Ok(power_preference)) = (
        WebGLVersion::try_from(version),
        PowerPreference::try_from(power_preference),
    ) else {
        return std::ptr::null_mut();
    };
    create_d3d(
        width,
        height,
        version,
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
    )
    .map_or(std::ptr::null_mut(), |state| Box::into_raw(Box::new(state)))
}

/// `canvas_native_webgl_create_d3d`, for a context that lives on the WebGL thread.
#[cfg(target_os = "windows")]
#[no_mangle]
pub extern "C" fn canvas_native_webgl_create_d3d_threaded(
    width: i32,
    height: i32,
    version: i32,
    alpha: bool,
    antialias: bool,
    depth: bool,
    fail_if_major_performance_caveat: bool,
    power_preference: i32,
    premultiplied_alpha: bool,
    preserve_drawing_buffer: bool,
    stencil: bool,
    desynchronized: bool,
    xr_compatible: bool,
) -> *mut WebGLState {
    let (Ok(version), Ok(power_preference)) = (
        WebGLVersion::try_from(version),
        PowerPreference::try_from(power_preference),
    ) else {
        return std::ptr::null_mut();
    };
    WebGLState::create_threaded(|| {
        create_d3d(
            width,
            height,
            version,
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
        )
    })
}

#[cfg(target_os = "windows")]
fn create_d3d(
    width: i32,
    height: i32,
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
) -> Option<WebGLState> {
    let _display = canvas_core::gpu::gl::lock_display();
    let mut attrs = canvas_core::context_attributes::ContextAttributes::new(
        alpha,
        antialias,
        depth,
        fail_if_major_performance_caveat,
        power_preference.into(),
        premultiplied_alpha,
        preserve_drawing_buffer,
        stencil,
        desynchronized,
        xr_compatible,
        false,
        version == WebGLVersion::V1,
        ColorSpace::Srgb,
    );
    let ctx = GLContext::create_texture_context(&mut attrs, width, height)?;
    Some(WebGLState::wrap(canvas_webgl::prelude::WebGLState::new_with_context_attributes(
        ctx,
        version,
        attrs.get_alpha(),
        attrs.get_antialias(),
        attrs.get_depth(),
        attrs.get_fail_if_major_performance_caveat(),
        PowerPreference::from(attrs.get_power_preference()),
        attrs.get_premultiplied_alpha(),
        attrs.get_preserve_drawing_buffer(),
        attrs.get_stencil(),
        attrs.get_desynchronized(),
        attrs.get_xr_compatible(),
        false,
        version == WebGLVersion::V1,
    )))
}

#[cfg(target_os = "windows")]
impl WebGLState {
    /// UI thread: the XAML surface a threaded context presents into from now on (none: it moved
    /// to a panel). The one before shows its last frame.
    fn show_xaml(&self, handoff: Option<std::sync::Arc<canvas_core::gpu::dxgi::XamlHandoff>>) {
        let previous = match self.xaml.0.lock() {
            Ok(mut shown) => std::mem::replace(&mut *shown, handoff),
            Err(_) => None,
        };
        if let Some(previous) = previous {
            previous.end_draw();
        }
    }
}

/// Windows: shows a `canvas_native_webgl_create_d3d` context in a `SwapChainPanel` (any COM
/// pointer to it). UI thread.
#[cfg(target_os = "windows")]
#[no_mangle]
pub extern "C" fn canvas_native_webgl_attach_swap_chain_panel(state: *mut WebGLState, panel: *mut c_void) -> bool {
    if state.is_null() || panel.is_null() {
        return false;
    }
    if !unsafe { &*state }.is_threaded() {
        let _display = canvas_core::gpu::gl::lock_display();
        return unsafe { (*state).get_inner_mut().attach_swap_chain_panel(panel) };
    }
    unsafe { attach_swap_chain_panel_threaded(&*state, panel) }
}

/// UI thread. Made where the context presents; only binding it has to happen here.
#[cfg(target_os = "windows")]
pub(crate) unsafe fn attach_swap_chain_panel_threaded(state: &WebGLState, panel: *mut c_void) -> bool {
    let Some(swap_chain) = state.sync(|inner| inner.create_panel_swap_chain()) else {
        return false;
    };
    state.show_xaml(None);
    match unsafe { canvas_core::gpu::dxgi::bind_swap_chain(panel, windows::core::Interface::as_raw(&swap_chain)) } {
        Ok(()) => true,
        Err(error) => {
            log::error!("canvas: could not show the WebGL swapchain in its panel: {error}");
            false
        }
    }
}

/// UI thread.
#[cfg(target_os = "windows")]
pub(crate) fn detach_view_threaded(state: &WebGLState) {
    state.post_and_flush(|inner| inner.detach_view());
    state.show_xaml(None);
}

/// Windows: presents a `canvas_native_webgl_create_d3d` context into a XAML `SurfaceImageSource`
/// (any COM pointer to it, made at the drawing buffer's size) instead of a swapchain, so it blends
/// with the page. The rows are bottom-up: the host flips the image. UI thread.
#[cfg(target_os = "windows")]
#[no_mangle]
pub extern "C" fn canvas_native_webgl_attach_xaml_surface(state: *mut WebGLState, source: *mut c_void) -> bool {
    if state.is_null() || source.is_null() {
        return false;
    }
    if !unsafe { &*state }.is_threaded() {
        let _display = canvas_core::gpu::gl::lock_display();
        return unsafe { (*state).get_inner_mut().attach_xaml_surface(source) };
    }
    unsafe { attach_xaml_surface_threaded(&*state, source) }
}

/// UI thread.
#[cfg(target_os = "windows")]
pub(crate) unsafe fn attach_xaml_surface_threaded(state: &WebGLState, source: *mut c_void) -> bool {
    let Some(device) = canvas_core::gpu::gl::angle_d3d11_device() else {
        return false;
    };
    let (width, height) = state.get_dimensions();
    let handoff = match unsafe {
        canvas_core::gpu::dxgi::XamlHandoff::new(source, &device, width.max(1) as u32, height.max(1) as u32)
    } {
        Ok(handoff) => handoff,
        Err(error) => {
            log::error!("canvas: the XAML surface cannot be drawn from the WebGL thread: {error}");
            return false;
        }
    };
    let shared = std::sync::Arc::clone(&handoff);
    let attached = state.sync(move |inner| inner.attach_xaml_handoff(shared));
    if attached {
        state.show_xaml(Some(handoff));
    }
    attached
}

/// Windows: maps the drawing buffer into its panel (DIPs = pixels * scale + offset).
#[cfg(target_os = "windows")]
#[no_mangle]
pub extern "C" fn canvas_native_webgl_set_swap_chain_transform(
    state: *mut WebGLState,
    scale_x: f32,
    scale_y: f32,
    offset_x: f32,
    offset_y: f32,
) -> bool {
    if state.is_null() {
        return false;
    }
    let state = unsafe { &*state };
    if !state.is_threaded() {
        let _display = canvas_core::gpu::gl::lock_display();
        return state.get_inner().set_swap_chain_transform(scale_x, scale_y, offset_x, offset_y);
    }
    state.post(move |inner| {
        inner.set_swap_chain_transform(scale_x, scale_y, offset_x, offset_y);
    });
    true
}

/// Windows: resizes (and clears) a `canvas_native_webgl_create_d3d` drawing buffer. A threaded
/// context queues it, so it reports success.
#[cfg(target_os = "windows")]
#[no_mangle]
pub extern "C" fn canvas_native_webgl_resize_d3d(state: *mut WebGLState, width: i32, height: i32) -> bool {
    if state.is_null() {
        return false;
    }
    let state = unsafe { &mut *state };
    if !state.is_threaded() {
        let _display = canvas_core::gpu::gl::lock_display();
        return state.get_inner_mut().resize_texture_surface(width, height);
    }
    state.post(move |inner| {
        inner.resize_texture_surface(width, height);
    });
    true
}

/// Linux: resizes (and clears) the pbuffer drawing buffer.
#[cfg(target_os = "linux")]
#[no_mangle]
pub extern "C" fn canvas_native_webgl_resize_pbuffer(
    state: *mut WebGLState,
    width: i32,
    height: i32,
) -> bool {
    if state.is_null() {
        return false;
    }
    let state = unsafe { &mut *state };
    let resize = move |inner: &mut canvas_webgl::prelude::WebGLState| {
        inner.make_current();
        inner.resize_pbuffer(width, height);
    };
    if state.is_threaded() {
        state.post(resize);
    } else {
        resize(state.get_inner_mut());
    }
    true
}

/// Linux: the EGL context a (non-threaded) WebGL context renders with.
#[cfg(target_os = "linux")]
#[no_mangle]
pub extern "C" fn canvas_native_webgl_get_egl_context(
    state: *const WebGLState,
) -> *mut std::ffi::c_void {
    if state.is_null() || unsafe { &*state }.is_threaded() {
        return std::ptr::null_mut();
    }
    unsafe { &*state }.get_inner().gl_context().egl_context()
}

/// Linux: `hook(width, height)` gets every frame, on the thread that renders the context.
#[cfg(target_os = "linux")]
pub fn canvas_native_webgl_set_present_hook(state: &WebGLState, hook: canvas_core::gpu::gl::PresentHook) {
    if state.is_threaded() {
        state.post(move |inner| inner.gl_context().set_present_hook(Some(hook)));
    } else {
        state.get_inner().gl_context().set_present_hook(Some(hook));
    }
}

/// Ends a frame: presents it where the context is on screen (Windows panels), else flushes.
#[no_mangle]
pub extern "C" fn canvas_native_webgl_present(state: *mut WebGLState) -> bool {
    if state.is_null() {
        return false;
    }
    unsafe { &*state }.present()
}

pub(crate) fn canvas_native_webgl_create_no_window_internal(
    width: i32,
    height: i32,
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
) -> Option<WebGLState> {
    let _display = canvas_core::gpu::gl::lock_display();
    let mut attrs = canvas_core::context_attributes::ContextAttributes::new(
        alpha,
        antialias,
        depth,
        fail_if_major_performance_caveat,
        power_preference.into(),
        premultiplied_alpha,
        preserve_drawing_buffer,
        stencil,
        desynchronized,
        xr_compatible,
        is_canvas,
        version == WebGLVersion::V1,
        ColorSpace::Srgb,
    );

    let ctx = GLContext::create_offscreen_context(&mut attrs, width, height)?;

    Some(WebGLState::new_with_context(
        ctx,
        version,
        attrs.get_alpha(),
        attrs.get_antialias(),
        attrs.get_depth(),
        attrs.get_fail_if_major_performance_caveat(),
        PowerPreference::from(attrs.get_power_preference()),
        attrs.get_premultiplied_alpha(),
        attrs.get_preserve_drawing_buffer(),
        attrs.get_stencil(),
        attrs.get_desynchronized(),
        attrs.get_xr_compatible(),
        attrs.get_is_canvas(),
    ))
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_active_texture(texture: u32, state: *mut WebGLState) {
    let state = unsafe { &*state };
    state.call(move |state| canvas_webgl::webgl::canvas_native_webgl_active_texture(texture, state))
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_attach_shader(
    program: u32,
    shader: u32,
    state: *mut WebGLState,
) {
    let state = unsafe { &*state };
    state.call(move |state| {
        canvas_webgl::webgl::canvas_native_webgl_attach_shader(program, shader, state)
    })
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_bind_attrib_location(
    program: u32,
    index: u32,
    name: *const c_char,
    state: *mut WebGLState,
) {
    if name.is_null() {
        return;
    }
    let name = unsafe { CStr::from_ptr(name) };
    let name = name.to_string_lossy().into_owned();
    let state = unsafe { &*state };
    state.call(move |state| {
        canvas_webgl::webgl::canvas_native_webgl_bind_attrib_location(program, index, &name, state)
    })
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_bind_buffer(
    target: u32,
    buffer: u32,
    state: *mut WebGLState,
) {
    let state = unsafe { &*state };
    state.call(move |state| {
        canvas_webgl::webgl::canvas_native_webgl_bind_buffer(target, buffer, state)
    })
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_bind_frame_buffer(
    target: u32,
    framebuffer: u32,
    state: *mut WebGLState,
) {
    let state = unsafe { &*state };
    state.call(move |state| {
        canvas_webgl::webgl::canvas_native_webgl_bind_frame_buffer(target, framebuffer, state)
    })
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_bind_render_buffer(
    target: u32,
    renderbuffer: u32,
    state: *mut WebGLState,
) {
    let state = unsafe { &*state };
    state.call(move |state| {
        canvas_webgl::webgl::canvas_native_webgl_bind_render_buffer(target, renderbuffer, state)
    })
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_bind_texture(
    target: u32,
    texture: u32,
    state: *mut WebGLState,
) {
    let state = unsafe { &*state };
    state.call(move |state| {
        canvas_webgl::webgl::canvas_native_webgl_bind_texture(target, texture, state)
    })
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_blend_color(
    red: f32,
    green: f32,
    blue: f32,
    alpha: f32,
    state: *mut WebGLState,
) {
    let state = unsafe { &*state };
    state.call(move |state| {
        canvas_webgl::webgl::canvas_native_webgl_blend_color(red, green, blue, alpha, state)
    })
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_blend_equation_separate(
    mode_rgb: u32,
    mode_alpha: u32,
    state: *mut WebGLState,
) {
    let state = unsafe { &*state };
    state.call(move |state| {
        canvas_webgl::webgl::canvas_native_webgl_blend_equation_separate(
            mode_rgb, mode_alpha, state,
        )
    })
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_blend_equation(mode: u32, state: *mut WebGLState) {
    let state = unsafe { &*state };
    state.call(move |state| canvas_webgl::webgl::canvas_native_webgl_blend_equation(mode, state))
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_blend_func_separate(
    src_rgb: u32,
    dst_rgb: u32,
    src_alpha: u32,
    dst_alpha: u32,
    state: *mut WebGLState,
) {
    let state = unsafe { &*state };
    state.call(move |state| {
        canvas_webgl::webgl::canvas_native_webgl_blend_func_separate(
            src_rgb, dst_rgb, src_alpha, dst_alpha, state,
        )
    })
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_blend_func(
    sfactor: u32,
    dfactor: u32,
    state: *mut WebGLState,
) {
    let state = unsafe { &*state };
    state.call(move |state| {
        canvas_webgl::webgl::canvas_native_webgl_blend_func(sfactor, dfactor, state)
    })
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_buffer_data(
    target: u32,
    src_data: *const u8,
    size: usize,
    usage: u32,
    state: *mut WebGLState,
) {
    assert!(!state.is_null());
    let src_data = unsafe { std::slice::from_raw_parts(src_data, size) };
    let state = unsafe { &*state };
    let src_data = src_data.to_vec();
    state.call(move |state| {
        canvas_webgl::webgl::canvas_native_webgl_buffer_data(target, &src_data, usage, state)
    })
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_buffer_data_i8(
    target: u32,
    src_data: *const i8,
    size: usize,
    usage: u32,
    state: *mut WebGLState,
) {
    assert!(!state.is_null());
    let src_data = unsafe { std::slice::from_raw_parts(src_data, size) };
    let state = unsafe { &*state };
    let src_data = src_data.to_vec();
    state.call(move |state| {
        canvas_webgl::webgl::canvas_native_webgl_buffer_data_i8(target, &src_data, usage, state)
    })
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_buffer_data_u16(
    target: u32,
    src_data: *const u16,
    size: usize,
    usage: u32,
    state: *mut WebGLState,
) {
    assert!(!state.is_null());
    let src_data = unsafe { std::slice::from_raw_parts(src_data, size) };
    let state = unsafe { &*state };
    let src_data = src_data.to_vec();
    state.call(move |state| {
        canvas_webgl::webgl::canvas_native_webgl_buffer_data_u16(target, &src_data, usage, state)
    })
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_buffer_data_i16(
    target: u32,
    src_data: *const i16,
    size: usize,
    usage: u32,
    state: *mut WebGLState,
) {
    assert!(!state.is_null());
    let src_data = unsafe { std::slice::from_raw_parts(src_data, size) };
    let state = unsafe { &*state };
    let src_data = src_data.to_vec();
    state.call(move |state| {
        canvas_webgl::webgl::canvas_native_webgl_buffer_data_i16(target, &src_data, usage, state)
    })
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_buffer_data_u32(
    target: u32,
    src_data: *const u32,
    size: usize,
    usage: u32,
    state: *mut WebGLState,
) {
    assert!(!state.is_null());
    let src_data = unsafe { std::slice::from_raw_parts(src_data, size) };
    let state = unsafe { &*state };
    let src_data = src_data.to_vec();
    state.call(move |state| {
        canvas_webgl::webgl::canvas_native_webgl_buffer_data_u32(target, &src_data, usage, state)
    })
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_buffer_data_i32(
    target: u32,
    src_data: *const i32,
    size: usize,
    usage: u32,
    state: *mut WebGLState,
) {
    assert!(!state.is_null());
    let src_data = unsafe { std::slice::from_raw_parts(src_data, size) };
    let state = unsafe { &*state };
    let src_data = src_data.to_vec();
    state.call(move |state| {
        canvas_webgl::webgl::canvas_native_webgl_buffer_data_i32(target, &src_data, usage, state)
    })
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_buffer_data_f32(
    target: u32,
    src_data: *const f32,
    size: usize,
    usage: u32,
    state: *mut WebGLState,
) {
    let src_data = unsafe { std::slice::from_raw_parts(src_data, size) };
    let state = unsafe { &*state };
    let src_data = src_data.to_vec();
    state.call(move |state| {
        canvas_webgl::webgl::canvas_native_webgl_buffer_data_f32(target, &src_data, usage, state)
    })
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_buffer_data_f64(
    target: u32,
    src_data: *const f64,
    size: usize,
    usage: u32,
    state: *mut WebGLState,
) {
    let src_data = unsafe { std::slice::from_raw_parts(src_data, size) };
    let state = unsafe { &*state };
    let src_data = src_data.to_vec();
    state.call(move |state| {
        canvas_webgl::webgl::canvas_native_webgl_buffer_data_f64(target, &src_data, usage, state)
    })
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_buffer_data_none(
    target: u32,
    size: isize,
    usage: u32,
    state: *mut WebGLState,
) {
    let state = unsafe { &*state };
    state.call(move |state| {
        canvas_webgl::webgl::canvas_native_webgl_buffer_data_none(target, size, usage, state)
    })
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_buffer_sub_data(
    target: u32,
    offset: isize,
    src_data: *const u8,
    size: usize,
    state: *mut WebGLState,
) {
    assert!(!state.is_null());
    let src_data = unsafe { std::slice::from_raw_parts(src_data, size) };
    let state = unsafe { &*state };
    let src_data = src_data.to_vec();
    state.call(move |state| {
        canvas_webgl::webgl::canvas_native_webgl_buffer_sub_data(target, offset, &src_data, state)
    })
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_buffer_sub_data_i8(
    target: u32,
    offset: isize,
    src_data: *const i8,
    size: usize,
    state: *mut WebGLState,
) {
    assert!(!state.is_null());
    let src_data = unsafe { std::slice::from_raw_parts(src_data, size) };
    let state = unsafe { &*state };
    let src_data = src_data.to_vec();
    state.call(move |state| {
        canvas_webgl::webgl::canvas_native_webgl_buffer_sub_data_i8(
            target, offset, &src_data, state,
        )
    })
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_buffer_sub_data_i16(
    target: u32,
    offset: isize,
    src_data: *const i16,
    size: usize,
    state: *mut WebGLState,
) {
    assert!(!state.is_null());
    let src_data = unsafe { std::slice::from_raw_parts(src_data, size) };
    let state = unsafe { &*state };
    let src_data = src_data.to_vec();
    state.call(move |state| {
        canvas_webgl::webgl::canvas_native_webgl_buffer_sub_data_i16(
            target, offset, &src_data, state,
        )
    })
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_buffer_sub_data_u16(
    target: u32,
    offset: isize,
    src_data: *const u16,
    size: usize,
    state: *mut WebGLState,
) {
    assert!(!state.is_null());
    let src_data = unsafe { std::slice::from_raw_parts(src_data, size) };
    let state = unsafe { &*state };
    let src_data = src_data.to_vec();
    state.call(move |state| {
        canvas_webgl::webgl::canvas_native_webgl_buffer_sub_data_u16(
            target, offset, &src_data, state,
        )
    })
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_buffer_sub_data_i32(
    target: u32,
    offset: isize,
    src_data: *const i32,
    size: usize,
    state: *mut WebGLState,
) {
    assert!(!state.is_null());
    let src_data = unsafe { std::slice::from_raw_parts(src_data, size) };
    let state = unsafe { &*state };
    let src_data = src_data.to_vec();
    state.call(move |state| {
        canvas_webgl::webgl::canvas_native_webgl_buffer_sub_data_i32(
            target, offset, &src_data, state,
        )
    })
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_buffer_sub_data_u32(
    target: u32,
    offset: isize,
    src_data: *const u32,
    size: usize,
    state: *mut WebGLState,
) {
    assert!(!state.is_null());
    let src_data = unsafe { std::slice::from_raw_parts(src_data, size) };
    let state = unsafe { &*state };
    let src_data = src_data.to_vec();
    state.call(move |state| {
        canvas_webgl::webgl::canvas_native_webgl_buffer_sub_data_u32(
            target, offset, &src_data, state,
        )
    })
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_buffer_sub_data_f32(
    target: u32,
    offset: isize,
    src_data: *const f32,
    size: usize,
    state: *mut WebGLState,
) {
    assert!(!state.is_null());
    let src_data = unsafe { std::slice::from_raw_parts(src_data, size) };
    let state = unsafe { &*state };
    let src_data = src_data.to_vec();
    state.call(move |state| {
        canvas_webgl::webgl::canvas_native_webgl_buffer_sub_data_f32(
            target, offset, &src_data, state,
        )
    })
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_buffer_sub_data_f64(
    target: u32,
    offset: isize,
    src_data: *const f64,
    size: usize,
    state: *mut WebGLState,
) {
    assert!(!state.is_null());
    let src_data = unsafe { std::slice::from_raw_parts(src_data, size) };
    let state = unsafe { &*state };
    let src_data = src_data.to_vec();
    state.call(move |state| {
        canvas_webgl::webgl::canvas_native_webgl_buffer_sub_data_f64(
            target, offset, &src_data, state,
        )
    })
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_buffer_sub_data_none(
    target: u32,
    offset: isize,
    state: *mut WebGLState,
) {
    let state = unsafe { &*state };
    state.call(move |state| {
        canvas_webgl::webgl::canvas_native_webgl_buffer_sub_data_none(target, offset, state)
    })
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_check_frame_buffer_status(
    target: u32,
    state: *mut WebGLState,
) -> u32 {
    let state = unsafe { &*state };
    state.call_sync_or(gl_bindings::FRAMEBUFFER_UNSUPPORTED, |state| {
        canvas_webgl::webgl::canvas_native_webgl_check_frame_buffer_status(target, state)
    })
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_clear(mask: u32, state: *mut WebGLState) {
    let state = unsafe { &*state };
    state.call(move |state| canvas_webgl::webgl::canvas_native_webgl_clear(mask, state))
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_clear_color(
    red: f32,
    green: f32,
    blue: f32,
    alpha: f32,
    state: *mut WebGLState,
) {
    let state = unsafe { &*state };
    state.call(move |state| {
        canvas_webgl::webgl::canvas_native_webgl_clear_color(red, green, blue, alpha, state)
    })
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_clear_depth(depth: f32, state: *mut WebGLState) {
    let state = unsafe { &*state };
    state.call(move |state| canvas_webgl::webgl::canvas_native_webgl_clear_depth(depth, state))
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_clear_stencil(stencil: i32, state: *mut WebGLState) {
    let state = unsafe { &*state };
    state.call(move |state| canvas_webgl::webgl::canvas_native_webgl_clear_stencil(stencil, state))
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_color_mask(
    red: bool,
    green: bool,
    blue: bool,
    alpha: bool,
    state: *mut WebGLState,
) {
    let state = unsafe { &*state };
    state.call(move |state| {
        canvas_webgl::webgl::canvas_native_webgl_color_mask(red, green, blue, alpha, state)
    })
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_commit(_: *mut WebGLState) {
    // noop
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_compile_shader(shader: u32, state: *mut WebGLState) {
    let state = unsafe { &*state };
    state.call(move |state| canvas_webgl::webgl::canvas_native_webgl_compile_shader(shader, state))
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_compressed_tex_image2d(
    target: u32,
    level: i32,
    internalformat: u32,
    width: i32,
    height: i32,
    border: i32,
    pixels: *const u8,
    size: usize,
    state: *mut WebGLState,
) {
    assert!(!state.is_null());
    let pixels = unsafe { std::slice::from_raw_parts(pixels, size) };
    let state = unsafe { &*state };
    let pixels = pixels.to_vec();
    state.call(move |state| {
        canvas_webgl::webgl::canvas_native_webgl_compressed_tex_image2d(
            target,
            level,
            internalformat,
            width,
            height,
            border,
            &pixels,
            state,
        )
    })
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_compressed_tex_image2d_none(
    target: u32,
    level: i32,
    internalformat: u32,
    width: i32,
    height: i32,
    border: i32,
    state: *mut WebGLState,
) {
    let state = unsafe { &*state };
    state.call(move |state| {
        canvas_webgl::webgl::canvas_native_webgl_compressed_tex_image2d_none(
            target,
            level,
            internalformat,
            width,
            height,
            border,
            state,
        )
    })
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_compressed_tex_sub_image2d(
    target: u32,
    level: i32,
    xoffset: i32,
    yoffset: i32,
    width: i32,
    height: i32,
    format: u32,
    pixels: *const u8,
    size: usize,
    state: *mut WebGLState,
) {
    assert!(!state.is_null());
    let pixels = unsafe { std::slice::from_raw_parts(pixels, size) };
    let state = unsafe { &*state };
    let pixels = pixels.to_vec();
    state.call(move |state| {
        canvas_webgl::webgl::canvas_native_webgl_compressed_tex_sub_image2d(
            target, level, xoffset, yoffset, width, height, format, &pixels, state,
        )
    })
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_copy_tex_image2d(
    target: u32,
    level: i32,
    internalformat: u32,
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    border: i32,
    state: *mut WebGLState,
) {
    let state = unsafe { &*state };
    state.call(move |state| {
        canvas_webgl::webgl::canvas_native_webgl_copy_tex_image2d(
            target,
            level,
            internalformat,
            x,
            y,
            width,
            height,
            border,
            state,
        )
    })
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_copy_tex_sub_image2d(
    target: u32,
    level: i32,
    xoffset: i32,
    yoffset: i32,
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    state: *mut WebGLState,
) {
    let state = unsafe { &*state };
    state.call(move |state| {
        canvas_webgl::webgl::canvas_native_webgl_copy_tex_sub_image2d(
            target, level, xoffset, yoffset, x, y, width, height, state,
        )
    })
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_create_buffer(state: *mut WebGLState) -> u32 {
    let state = unsafe { &*state };
    state.create_object(canvas_webgl::webgl::canvas_native_webgl_create_buffer)
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_create_framebuffer(state: *mut WebGLState) -> u32 {
    let state = unsafe { &*state };
    state.create_object(canvas_webgl::webgl::canvas_native_webgl_create_framebuffer)
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_create_program(state: *mut WebGLState) -> u32 {
    let state = unsafe { &*state };
    state.create_object(canvas_webgl::webgl::canvas_native_webgl_create_program)
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_create_renderbuffer(state: *mut WebGLState) -> u32 {
    let state = unsafe { &*state };
    state.create_object(canvas_webgl::webgl::canvas_native_webgl_create_renderbuffer)
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_create_shader(
    shader_type: u32,
    state: *mut WebGLState,
) -> u32 {
    let state = unsafe { &*state };
    if shader_type != gl_bindings::VERTEX_SHADER && shader_type != gl_bindings::FRAGMENT_SHADER {
        state.call(|state| state.set_webgl_error(gl_bindings::INVALID_ENUM));
        return 0;
    }
    state.create_object(move |id, state| {
        canvas_webgl::webgl::canvas_native_webgl_create_shader(id, shader_type, state)
    })
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_create_texture(state: *mut WebGLState) -> u32 {
    let state = unsafe { &*state };
    state.create_object(canvas_webgl::webgl::canvas_native_webgl_create_texture)
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_cull_face(mode: u32, state: *mut WebGLState) {
    let state = unsafe { &*state };
    state.call(move |state| canvas_webgl::webgl::canvas_native_webgl_cull_face(mode, state))
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_delete_buffer(buffer: u32, state: *mut WebGLState) {
    let state = unsafe { &*state };
    state.call(move |state| canvas_webgl::webgl::canvas_native_webgl_delete_buffer(buffer, state))
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_delete_framebuffer(
    frame_buffer: u32,
    state: *mut WebGLState,
) {
    let state = unsafe { &*state };
    state.call(move |state| {
        canvas_webgl::webgl::canvas_native_webgl_delete_framebuffer(frame_buffer, state)
    })
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_delete_program(program: u32, state: *mut WebGLState) {
    let state = unsafe { &*state };
    state.forget_program(program);
    state.call(move |state| canvas_webgl::webgl::canvas_native_webgl_delete_program(program, state))
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_delete_renderbuffer(
    render_buffer: u32,
    state: *mut WebGLState,
) {
    let state = unsafe { &*state };
    state.call(move |state| {
        canvas_webgl::webgl::canvas_native_webgl_delete_renderbuffer(render_buffer, state)
    })
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_delete_shader(shader: u32, state: *mut WebGLState) {
    let state = unsafe { &*state };
    state.call(move |state| canvas_webgl::webgl::canvas_native_webgl_delete_shader(shader, state))
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_delete_texture(texture: u32, state: *mut WebGLState) {
    let state = unsafe { &*state };
    state.call(move |state| canvas_webgl::webgl::canvas_native_webgl_delete_texture(texture, state))
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_depth_func(func: u32, state: *mut WebGLState) {
    let state = unsafe { &*state };
    state.call(move |state| canvas_webgl::webgl::canvas_native_webgl_depth_func(func, state))
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_depth_mask(flag: bool, state: *mut WebGLState) {
    let state = unsafe { &*state };
    state.call(move |state| canvas_webgl::webgl::canvas_native_webgl_depth_mask(flag, state))
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_depth_range(z_near: f32, z_far: f32, state: *mut WebGLState) {
    let state = unsafe { &*state };
    state.call(move |state| {
        canvas_webgl::webgl::canvas_native_webgl_depth_range(z_near, z_far, state)
    })
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_detach_shader(
    program: u32,
    shader: u32,
    state: *mut WebGLState,
) {
    let state = unsafe { &*state };
    state.call(move |state| {
        canvas_webgl::webgl::canvas_native_webgl_detach_shader(program, shader, state)
    })
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_disable(cap: u32, state: *mut WebGLState) {
    let state = unsafe { &*state };
    state.call(move |state| canvas_webgl::webgl::canvas_native_webgl_disable(cap, state))
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_disable_vertex_attrib_array(
    index: u32,
    state: *mut WebGLState,
) {
    let state = unsafe { &*state };
    state.call(move |state| {
        canvas_webgl::webgl::canvas_native_webgl_disable_vertex_attrib_array(index, state)
    })
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_draw_arrays(
    mode: u32,
    first: i32,
    count: i32,
    state: *mut WebGLState,
) {
    let state = unsafe { &*state };
    state.call(move |state| {
        canvas_webgl::webgl::canvas_native_webgl_draw_arrays(mode, first, count, state)
    })
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_draw_elements(
    mode: u32,
    count: i32,
    element_type: u32,
    offset: isize,
    state: *mut WebGLState,
) {
    let state = unsafe { &*state };
    state.call(move |state| {
        canvas_webgl::webgl::canvas_native_webgl_draw_elements(
            mode,
            count,
            element_type,
            offset,
            state,
        )
    })
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_enable(cap: u32, state: *mut WebGLState) {
    let state = unsafe { &*state };
    state.call(move |state| canvas_webgl::webgl::canvas_native_webgl_enable(cap, state))
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_enable_vertex_attrib_array(
    index: u32,
    state: *mut WebGLState,
) {
    let state = unsafe { &*state };
    state.call(move |state| {
        canvas_webgl::webgl::canvas_native_webgl_enable_vertex_attrib_array(index, state)
    })
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_finish(state: *mut WebGLState) {
    let state = unsafe { &*state };
    state.call_sync(|state| canvas_webgl::webgl::canvas_native_webgl_finish(state))
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_flush(state: *mut WebGLState) {
    let state = unsafe { &*state };
    state.call_and_flush(move |state| canvas_webgl::webgl::canvas_native_webgl_flush(state))
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_framebuffer_renderbuffer(
    target: u32,
    attachment: u32,
    renderbuffertarget: u32,
    renderbuffer: u32,
    state: *mut WebGLState,
) {
    let state = unsafe { &*state };
    state.call(move |state| {
        canvas_webgl::webgl::canvas_native_webgl_framebuffer_renderbuffer(
            target,
            attachment,
            renderbuffertarget,
            renderbuffer,
            state,
        )
    })
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_framebuffer_texture2d(
    target: u32,
    attachment: u32,
    textarget: u32,
    texture: u32,
    level: i32,
    state: *mut WebGLState,
) {
    let state = unsafe { &*state };
    state.call(move |state| {
        canvas_webgl::webgl::canvas_native_webgl_framebuffer_texture2d(
            target, attachment, textarget, texture, level, state,
        )
    })
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_front_face(mode: u32, state: *mut WebGLState) {
    let state = unsafe { &*state };
    state.call(move |state| canvas_webgl::webgl::canvas_native_webgl_front_face(mode, state))
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_generate_mipmap(target: u32, state: *mut WebGLState) {
    let state = unsafe { &*state };
    state.call(move |state| canvas_webgl::webgl::canvas_native_webgl_generate_mipmap(target, state))
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_get_active_attrib(
    program: u32,
    index: u32,
    state: *mut WebGLState,
) -> *mut WebGLActiveInfo {
    let state = unsafe { &*state };
    if state.is_api_lost() {
        return std::ptr::null_mut();
    }
    Box::into_raw(Box::new(WebGLActiveInfo(
        state.active_info(program, index, false),
    )))
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_get_active_uniform(
    program: u32,
    index: u32,
    state: *mut WebGLState,
) -> *mut WebGLActiveInfo {
    let state = unsafe { &*state };
    if state.is_api_lost() {
        return std::ptr::null_mut();
    }
    Box::into_raw(Box::new(WebGLActiveInfo(
        state.active_info(program, index, true),
    )))
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_get_attached_shaders(
    program: u32,
    state: *mut WebGLState,
) -> *mut U32Buffer {
    let state = unsafe { &*state };
    state.call_sync(|state| {
        Box::into_raw(Box::new(U32Buffer::from(
            canvas_webgl::webgl::canvas_native_webgl_get_attached_shaders(program, state),
        )))
    })
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_get_attrib_location(
    program: u32,
    name: *const c_char,
    state: *mut WebGLState,
) -> i32 {
    assert!(!state.is_null());
    let name = unsafe { CStr::from_ptr(name) };
    let name = name.to_string_lossy();
    let state = unsafe { &*state };
    if state.is_api_lost() {
        return -1;
    }
    state.attrib_location(program, name.as_ref())
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_get_buffer_parameter(
    target: u32,
    pname: u32,
    state: *mut WebGLState,
) -> i32 {
    let state = unsafe { &*state };
    state.call_sync(|state| {
        canvas_webgl::webgl::canvas_native_webgl_get_buffer_parameter(target, pname, state)
    })
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_get_context_attributes(
    state: *mut WebGLState,
) -> *mut ContextAttributes {
    let state = unsafe { &*state };
    state.call_sync(|state| {
        Box::into_raw(Box::new(ContextAttributes(
            canvas_webgl::webgl::canvas_native_webgl_get_context_attributes(state),
        )))
    })
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_get_error(state: *mut WebGLState) -> u32 {
    let state = unsafe { &*state };
    if state.is_api_lost() {
        return if state.lost_error.swap(false, Ordering::AcqRel) {
            canvas_webgl::webgl::CONTEXT_LOST_WEBGL
        } else {
            gl_bindings::NO_ERROR
        };
    }
    state.sync(|state| canvas_webgl::webgl::canvas_native_webgl_get_error(state))
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_get_extension(
    name: *const c_char,
    state: *mut WebGLState,
) -> *mut WebGLExtension {
    assert!(!state.is_null());
    let name = unsafe { CStr::from_ptr(name) };
    let name = name.to_string_lossy();
    let state = unsafe { &*state };
    let extension = state.call_sync(|state| {
        let extension = canvas_webgl::webgl::canvas_native_webgl_get_extension(&name, state);
        if extension.is_some() && name == "WEBGL_multi_draw" {
            state.enable_multi_draw_shaders();
        }
        extension
    });
    Box::into_raw(Box::new(WebGLExtension::new(extension, state)))
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_get_framebuffer_attachment_parameter(
    target: u32,
    attachment: u32,
    pname: u32,
    state: *mut WebGLState,
) -> *mut WebGLFramebufferAttachmentParameter {
    let state = unsafe { &*state };
    state.call_sync(|state| {
        Box::into_raw(Box::new(WebGLFramebufferAttachmentParameter(
            canvas_webgl::webgl::canvas_native_webgl_get_framebuffer_attachment_parameter(
                target, attachment, pname, state,
            ),
        )))
    })
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_framebuffer_attachment_parameter_get_is_texture(
    param: *const WebGLFramebufferAttachmentParameter,
) -> bool {
    assert!(!param.is_null());
    let param = unsafe { &*param };
    param.get_is_texture()
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_framebuffer_attachment_parameter_get_is_renderbuffer(
    param: *const WebGLFramebufferAttachmentParameter,
) -> bool {
    assert!(!param.is_null());
    let param = unsafe { &*param };

    param.get_is_renderbuffer()
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_framebuffer_attachment_parameter_get_value(
    param: *const WebGLFramebufferAttachmentParameter,
) -> i32 {
    assert!(!param.is_null());
    let param = unsafe { &*param };
    param.get_value()
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_get_parameter(
    pname: u32,
    state: *mut WebGLState,
) -> *mut WebGLResult {
    let state = unsafe { &*state };
    state.call_sync(|state| {
        Box::into_raw(Box::new(WebGLResult(
            canvas_webgl::webgl::canvas_native_webgl_get_parameter(pname, state),
        )))
    })
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_get_program_info_log(
    program: u32,
    state: *mut WebGLState,
) -> *const c_char {
    let state = unsafe { &*state };
    state.call_sync(|state| {
        CString::new(canvas_webgl::webgl::canvas_native_webgl_get_program_info_log(program, state))
            .unwrap()
            .into_raw()
    })
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_get_program_parameter(
    program: u32,
    pname: u32,
    state: *mut WebGLState,
) -> *mut WebGLResult {
    let state = unsafe { &*state };
    if state.is_api_lost() {
        return Box::into_raw(Box::new(WebGLResult(
            canvas_webgl::prelude::WebGLResult::None,
        )));
    }
    Box::into_raw(Box::new(WebGLResult(
        state.program_parameter(program, pname),
    )))
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_get_renderbuffer_parameter(
    target: u32,
    pname: u32,
    state: *mut WebGLState,
) -> i32 {
    let state = unsafe { &*state };
    state.call_sync(|state| {
        canvas_webgl::webgl::canvas_native_webgl_get_renderbuffer_parameter(target, pname, state)
    })
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_get_shader_info_log(
    shader: u32,
    state: *mut WebGLState,
) -> *const c_char {
    let state = unsafe { &*state };
    state.call_sync(|state| {
        CString::new(canvas_webgl::webgl::canvas_native_webgl_get_shader_info_log(shader, state))
            .unwrap()
            .into_raw()
    })
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_get_shader_parameter(
    shader: u32,
    pname: u32,
    state: *mut WebGLState,
) -> *mut WebGLResult {
    let state = unsafe { &*state };
    state.call_sync(|state| {
        Box::into_raw(Box::new(WebGLResult(
            canvas_webgl::webgl::canvas_native_webgl_get_shader_parameter(shader, pname, state),
        )))
    })
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_get_shader_precision_format(
    shader_type: u32,
    precision_type: u32,
    state: *mut WebGLState,
) -> *mut WebGLShaderPrecisionFormat {
    let state = unsafe { &*state };
    state.call_sync(|state| {
        Box::into_raw(Box::new(WebGLShaderPrecisionFormat(
            canvas_webgl::webgl::canvas_native_webgl_get_shader_precision_format(
                shader_type,
                precision_type,
                state,
            ),
        )))
    })
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_get_shader_source(
    shader: u32,
    state: *mut WebGLState,
) -> *const c_char {
    let state = unsafe { &*state };
    state.call_sync(|state| {
        CString::new(canvas_webgl::webgl::canvas_native_webgl_get_shader_source(
            shader, state,
        ))
        .unwrap()
        .into_raw()
    })
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_get_supported_extensions(
    state: *mut WebGLState,
) -> *mut StringBuffer {
    let state = unsafe { &*state };
    state.call_sync(|state| {
        Box::into_raw(Box::new(StringBuffer::from(
            canvas_webgl::webgl::canvas_native_webgl_get_supported_extensions(state),
        )))
    })
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_get_supported_extensions_to_string(
    state: *mut WebGLState,
) -> *const c_char {
    let state = unsafe { &*state };
    state.call_sync(|state| {
        let ret = canvas_webgl::webgl::canvas_native_webgl_get_supported_extensions(state);

        CString::new(ret.join(",").to_string()).unwrap().into_raw()
    })
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_get_tex_parameter(
    target: u32,
    pname: u32,
    state: *mut WebGLState,
) -> i32 {
    let state = unsafe { &*state };
    state.call_sync(|state| {
        canvas_webgl::webgl::canvas_native_webgl_get_tex_parameter(target, pname, state)
    })
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_get_uniform_location(
    program: u32,
    name: *const c_char,
    state: *mut WebGLState,
) -> i32 {
    assert!(!state.is_null());
    assert!(!name.is_null());
    let name = unsafe { CStr::from_ptr(name) };
    let name = name.to_string_lossy();
    let state = unsafe { &*state };
    if state.is_api_lost() {
        return -1;
    }
    state.uniform_location(program, name.as_ref())
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_get_uniform(
    program: u32,
    location: i32,
    state: *mut WebGLState,
) -> *mut WebGLResult {
    let state = unsafe { &*state };
    if state.is_api_lost() {
        return Box::into_raw(Box::new(WebGLResult(
            canvas_webgl::prelude::WebGLResult::None,
        )));
    }
    Box::into_raw(Box::new(WebGLResult(state.uniform(program, location))))
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_get_vertex_attrib_offset(
    index: u32,
    pname: u32,
    state: *mut WebGLState,
) -> usize {
    let state = unsafe { &*state };
    state.call_sync(|state| {
        canvas_webgl::webgl::canvas_native_webgl_get_vertex_attrib_offset(index, pname, state)
    })
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_get_vertex_attrib(
    index: u32,
    pname: u32,
    state: *mut WebGLState,
) -> *mut WebGLResult {
    let state = unsafe { &*state };
    state.call_sync(|state| {
        Box::into_raw(Box::new(WebGLResult(
            canvas_webgl::webgl::canvas_native_webgl_get_vertex_attrib(index, pname, state),
        )))
    })
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_get_is_context_lost(state: *mut WebGLState) -> bool {
    if state.is_null() {
        return false;
    }
    let state = unsafe { &*state };
    if state.is_api_lost() {
        return true;
    }
    // A device loss is only tracked on Windows, where a threaded context's presents record it: no round
    // trip either way.
    if state.is_threaded() {
        return state.lost.load(Ordering::Acquire);
    }
    state.sync(|state| canvas_webgl::webgl::canvas_native_webgl_get_is_context_lost(state))
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_hint(target: u32, mode: u32, state: *mut WebGLState) {
    let state = unsafe { &*state };
    state.call(move |state| canvas_webgl::webgl::canvas_native_webgl_hint(target, mode, state))
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_is_buffer(buffer: u32, state: *mut WebGLState) -> bool {
    let state = unsafe { &*state };
    state.call_sync(|state| canvas_webgl::webgl::canvas_native_webgl_is_buffer(buffer, state))
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_is_enabled(cap: u32, state: *mut WebGLState) -> bool {
    let state = unsafe { &*state };
    state.call_sync(|state| canvas_webgl::webgl::canvas_native_webgl_is_enabled(cap, state))
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_is_framebuffer(
    framebuffer: u32,
    state: *mut WebGLState,
) -> bool {
    let state = unsafe { &*state };
    state.call_sync(|state| {
        canvas_webgl::webgl::canvas_native_webgl_is_framebuffer(framebuffer, state)
    })
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_is_program(program: u32, state: *mut WebGLState) -> bool {
    let state = unsafe { &*state };
    state.call_sync(|state| canvas_webgl::webgl::canvas_native_webgl_is_program(program, state))
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_is_renderbuffer(
    renderbuffer: u32,
    state: *mut WebGLState,
) -> bool {
    let state = unsafe { &*state };
    state.call_sync(|state| {
        canvas_webgl::webgl::canvas_native_webgl_is_renderbuffer(renderbuffer, state)
    })
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_is_shader(shader: u32, state: *mut WebGLState) -> bool {
    let state = unsafe { &*state };
    state.call_sync(|state| canvas_webgl::webgl::canvas_native_webgl_is_shader(shader, state))
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_is_texture(texture: u32, state: *mut WebGLState) -> bool {
    let state = unsafe { &*state };
    state.call_sync(|state| canvas_webgl::webgl::canvas_native_webgl_is_texture(texture, state))
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_line_width(width: f32, state: *mut WebGLState) {
    let state = unsafe { &*state };
    state.call(move |state| canvas_webgl::webgl::canvas_native_webgl_line_width(width, state))
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_link_program(program: u32, state: *mut WebGLState) {
    let state = unsafe { &*state };
    state.forget_program(program);
    state.call(move |state| canvas_webgl::webgl::canvas_native_webgl_link_program(program, state))
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_pixel_storei(pname: u32, param: i32, state: *mut WebGLState) {
    let state = unsafe { &*state };
    if state.is_api_lost() {
        return;
    }
    state.mirror_pixel_storei(pname, param);
    state.call(move |state| {
        canvas_webgl::webgl::canvas_native_webgl_pixel_storei(pname, param, state)
    })
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_polygon_offset(
    factor: f32,
    units: f32,
    state: *mut WebGLState,
) {
    assert!(!state.is_null());
    let state = unsafe { &*state };
    state.call(move |state| {
        canvas_webgl::webgl::canvas_native_webgl_polygon_offset(factor, units, state)
    })
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_read_pixels_u8(
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    format: u32,
    pixel_type: u32,
    pixels: *mut u8,
    size: usize,
    state: *mut WebGLState,
) {
    assert!(!state.is_null());
    let pixels = unsafe { std::slice::from_raw_parts_mut(pixels, size) };
    let state = unsafe { &*state };
    state.call_sync(|state| {
        canvas_webgl::webgl::canvas_native_webgl_read_pixels_u8(
            x, y, width, height, format, pixel_type, pixels, state,
        )
    })
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_read_pixels_u16(
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    format: u32,
    pixel_type: u32,
    pixels: *mut u16,
    size: usize,
    state: *mut WebGLState,
) {
    assert!(!state.is_null());
    let pixels = unsafe { std::slice::from_raw_parts_mut(pixels, size) };
    let state = unsafe { &*state };
    state.call_sync(|state| {
        canvas_webgl::webgl::canvas_native_webgl_read_pixels_u16(
            x, y, width, height, format, pixel_type, pixels, state,
        )
    })
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_read_pixels_f32(
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    format: u32,
    pixel_type: u32,
    pixels: *mut f32,
    size: usize,
    state: *mut WebGLState,
) {
    assert!(!state.is_null());
    let pixels = unsafe { std::slice::from_raw_parts_mut(pixels, size) };
    let state = unsafe { &*state };
    state.call_sync(|state| {
        canvas_webgl::webgl::canvas_native_webgl_read_pixels_f32(
            x, y, width, height, format, pixel_type, pixels, state,
        )
    })
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_renderbuffer_storage(
    target: u32,
    internal_format: u32,
    width: i32,
    height: i32,
    state: *mut WebGLState,
) {
    assert!(!state.is_null());
    let state = unsafe { &*state };
    state.call(move |state| {
        canvas_webgl::webgl::canvas_native_webgl_renderbuffer_storage(
            target,
            internal_format,
            width,
            height,
            state,
        )
    })
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_sample_coverage(
    value: f32,
    invert: bool,
    state: *mut WebGLState,
) {
    assert!(!state.is_null());
    let state = unsafe { &*state };
    state.call(move |state| {
        canvas_webgl::webgl::canvas_native_webgl_sample_coverage(value, invert, state)
    })
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_scissor(
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    state: *mut WebGLState,
) {
    assert!(!state.is_null());
    let state = unsafe { &*state };
    state.call(move |state| {
        canvas_webgl::webgl::canvas_native_webgl_scissor(x, y, width, height, state)
    })
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_shader_source(
    shader: u32,
    source: *const c_char,
    state: *mut WebGLState,
) {
    assert!(!state.is_null());
    assert!(!source.is_null());
    let source = unsafe { CStr::from_ptr(source) };
    let source = source.to_string_lossy().into_owned();
    let state = unsafe { &*state };
    state.call(move |state| {
        canvas_webgl::webgl::canvas_native_webgl_shader_source(shader, &source, state)
    })
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_stencil_func(
    func: u32,
    reference: i32,
    mask: u32,
    state: *mut WebGLState,
) {
    assert!(!state.is_null());
    let state = unsafe { &*state };
    state.call(move |state| {
        canvas_webgl::webgl::canvas_native_webgl_stencil_func(func, reference, mask, state)
    })
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_stencil_func_separate(
    face: u32,
    func: u32,
    reference: i32,
    mask: u32,
    state: *mut WebGLState,
) {
    let state = unsafe { &*state };
    state.call(move |state| {
        canvas_webgl::webgl::canvas_native_webgl_stencil_func_separate(
            face, func, reference, mask, state,
        )
    })
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_stencil_mask(mask: u32, state: *mut WebGLState) {
    assert!(!state.is_null());
    let state = unsafe { &*state };
    state.call(move |state| canvas_webgl::webgl::canvas_native_webgl_stencil_mask(mask, state))
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_stencil_mask_separate(
    face: u32,
    mask: u32,
    state: *mut WebGLState,
) {
    assert!(!state.is_null());
    let state = unsafe { &*state };
    state.call(move |state| {
        canvas_webgl::webgl::canvas_native_webgl_stencil_mask_separate(face, mask, state)
    })
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_stencil_op(
    fail: u32,
    zfail: u32,
    zpass: u32,
    state: *mut WebGLState,
) {
    assert!(!state.is_null());
    let state = unsafe { &*state };
    state.call(move |state| {
        canvas_webgl::webgl::canvas_native_webgl_stencil_op(fail, zfail, zpass, state)
    })
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_stencil_op_separate(
    face: u32,
    fail: u32,
    zfail: u32,
    zpass: u32,
    state: *mut WebGLState,
) {
    let state = unsafe { &*state };
    state.call(move |state| {
        canvas_webgl::webgl::canvas_native_webgl_stencil_op_separate(
            face, fail, zfail, zpass, state,
        )
    })
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_tex_image2d_image_none(
    target: i32,
    level: i32,
    internalformat: i32,
    format: i32,
    image_type: i32,
    state: *mut WebGLState,
) {
    let state = unsafe { &*state };
    state.call(move |state| {
        canvas_webgl::webgl::canvas_native_webgl_tex_image2d_image_none(
            target,
            level,
            internalformat,
            format,
            image_type,
            state,
        )
    })
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_tex_image2d_canvas2d(
    target: i32,
    level: i32,
    internalformat: i32,
    format: i32,
    image_type: i32,
    canvas: *mut CanvasRenderingContext2D,
    state: *mut WebGLState,
) {
    assert!(!canvas.is_null());
    assert!(!state.is_null());
    let canvas = unsafe { &mut *canvas };
    let state = unsafe { &*state };

    if crate::webgl::canvas_source::copy_on_gpu(
        canvas,
        state,
        target as u32,
        level,
        Some(internalformat),
        0,
        0,
        format as u32,
        image_type as u32,
    ) {
        return;
    }

    let (width, height) = canvas.context.dimensions();

    let mut bytes = vec![0u8; (width * height * 4.) as usize];

    canvas.read_pixels_into(bytes.as_mut_slice(), (0, 0), (width as i32, height as i32));

    state.call(move |state| {
        let mut bytes = bytes;
        if state.get_unpack_premultiply_alpha() {
            crate::webgl::canvas_source::premultiply_in_place(&mut bytes);
        }
        canvas_webgl::webgl::canvas_native_webgl_tex_image2d(
            target,
            level,
            internalformat,
            width as i32,
            height as i32,
            0,
            format,
            image_type,
            bytes.as_slice(),
            state,
        )
    });
}

/// `false` when the WebGPU canvas has no frame to read (not configured, or not an 8-bit format).
#[no_mangle]
pub extern "C" fn canvas_native_webgl_tex_image2d_webgpu(
    target: i32,
    level: i32,
    internalformat: i32,
    format: i32,
    image_type: i32,
    webgpu: *const crate::webgpu::gpu_canvas_context::CanvasGPUCanvasContext,
    state: *mut WebGLState,
) -> bool {
    assert!(!state.is_null());
    assert!(!webgpu.is_null());
    let state = unsafe { &*state };
    let Some((width, height, pixels)) =
        crate::webgpu::gpu_canvas_context::read_rgba8(unsafe { &*webgpu })
    else {
        return false;
    };
    state.call(move |state| {
        canvas_webgl::webgl::canvas_native_webgl_tex_image2d(
            target,
            level,
            internalformat,
            width as i32,
            height as i32,
            0,
            format,
            image_type,
            pixels.as_slice(),
            state,
        )
    });
    true
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_tex_image2d_webgl(
    target: i32,
    level: i32,
    internalformat: i32,
    format: i32,
    image_type: i32,
    webgl: *mut WebGLState,
    state: *mut WebGLState,
) {
    assert!(!state.is_null());
    assert!(!webgl.is_null());
    let state = unsafe { &*state };
    let webgl = unsafe { &*webgl };
    let (width, height, pixels) = webgl.read_drawing_buffer();
    state.call(move |state| {
        canvas_webgl::webgl::canvas_native_webgl_tex_image2d(
            target,
            level,
            internalformat,
            width,
            height,
            0,
            format,
            image_type,
            pixels.as_slice(),
            state,
        )
    });
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_tex_image2d(
    target: i32,
    level: i32,
    internalformat: i32,
    width: i32,
    height: i32,
    border: i32,
    format: i32,
    image_type: i32,
    buf: *const u8,
    size: usize,
    state: *mut WebGLState,
) {
    assert!(!state.is_null());
    let buf = unsafe { std::slice::from_raw_parts(buf, size) };
    let state = unsafe { &*state };
    let buf = buf.to_vec();
    state.call(move |state| {
        canvas_webgl::webgl::canvas_native_webgl_tex_image2d(
            target,
            level,
            internalformat,
            width,
            height,
            border,
            format,
            image_type,
            &buf,
            state,
        )
    })
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_tex_image2d_none(
    target: i32,
    level: i32,
    internalformat: i32,
    width: i32,
    height: i32,
    border: i32,
    format: i32,
    image_type: i32,
    state: *mut WebGLState,
) {
    assert!(!state.is_null());
    let state = unsafe { &*state };
    state.call(move |state| {
        canvas_webgl::webgl::canvas_native_webgl_tex_image2d_none(
            target,
            level,
            internalformat,
            width,
            height,
            border,
            format,
            image_type,
            state,
        )
    })
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_tex_image2d_image_asset(
    target: i32,
    level: i32,
    internalformat: i32,
    format: i32,
    image_type: i32,
    image_asset: *const ImageAsset,
    state: *mut WebGLState,
) {
    assert!(!state.is_null());
    assert!(!image_asset.is_null());
    let image_asset = unsafe { &*image_asset };
    let state = unsafe { &*state };
    state.post_with_asset(&image_asset.0, move |snapshot, state| {
        canvas_webgl::webgl::canvas_native_webgl_tex_image2d_asset(
            target,
            level,
            internalformat,
            format,
            image_type,
            snapshot,
            state,
        )
    })
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_tex_parameterf(
    target: u32,
    pname: u32,
    param: f32,
    state: *mut WebGLState,
) {
    assert!(!state.is_null());
    let state = unsafe { &*state };
    state.call(move |state| {
        canvas_webgl::webgl::canvas_native_webgl_tex_parameterf(target, pname, param, state)
    })
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_tex_parameteri(
    target: u32,
    pname: u32,
    param: i32,
    state: *mut WebGLState,
) {
    assert!(!state.is_null());
    let state = unsafe { &*state };
    state.call(move |state| {
        canvas_webgl::webgl::canvas_native_webgl_tex_parameteri(target, pname, param, state)
    })
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_tex_sub_image2d_asset(
    target: u32,
    level: i32,
    xoffset: i32,
    yoffset: i32,
    format: u32,
    image_type: i32,
    asset: *const ImageAsset,
    state: *mut WebGLState,
) {
    assert!(!state.is_null());
    assert!(!asset.is_null());
    let asset = unsafe { &*asset };
    let state = unsafe { &*state };
    state.post_with_asset(&asset.0, move |snapshot, state| {
        canvas_webgl::webgl::canvas_native_webgl_tex_sub_image2d_asset(
            target, level, xoffset, yoffset, format, image_type, snapshot, state,
        )
    })
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_tex_sub_image2d_canvas2d(
    target: u32,
    level: i32,
    xoffset: i32,
    yoffset: i32,
    format: u32,
    image_type: i32,
    canvas: *mut CanvasRenderingContext2D,
    state: *mut WebGLState,
) {
    assert!(!state.is_null());
    assert!(!canvas.is_null());
    let state = unsafe { &*state };
    let canvas = unsafe { &mut *canvas };

    if crate::webgl::canvas_source::copy_on_gpu(
        canvas,
        state,
        target,
        level,
        None,
        xoffset,
        yoffset,
        format,
        image_type as u32,
    ) {
        return;
    }

    let (width, height) = canvas.context.dimensions();

    let mut bytes = vec![0u8; (width * height * 4.) as usize];

    canvas.read_pixels_into(bytes.as_mut_slice(), (0, 0), (width as i32, height as i32));

    state.call(move |state| {
        let mut bytes = bytes;
        if state.get_unpack_premultiply_alpha() {
            crate::webgl::canvas_source::premultiply_in_place(&mut bytes);
        }
        canvas_webgl::webgl::canvas_native_webgl_tex_sub_image2d(
            target,
            level,
            xoffset,
            yoffset,
            width as i32,
            height as i32,
            format,
            image_type,
            bytes.as_slice(),
            state,
        )
    });
}

/// `false` when the WebGPU canvas has no frame to read; see `canvas_native_webgl_tex_image2d_webgpu`.
#[no_mangle]
pub extern "C" fn canvas_native_webgl_tex_sub_image2d_webgpu(
    target: u32,
    level: i32,
    xoffset: i32,
    yoffset: i32,
    format: u32,
    image_type: i32,
    webgpu: *const crate::webgpu::gpu_canvas_context::CanvasGPUCanvasContext,
    state: *mut WebGLState,
) -> bool {
    assert!(!state.is_null());
    assert!(!webgpu.is_null());
    let state = unsafe { &*state };
    let Some((width, height, pixels)) =
        crate::webgpu::gpu_canvas_context::read_rgba8(unsafe { &*webgpu })
    else {
        return false;
    };
    state.call(move |state| {
        canvas_webgl::webgl::canvas_native_webgl_tex_sub_image2d(
            target,
            level,
            xoffset,
            yoffset,
            width as i32,
            height as i32,
            format,
            image_type,
            pixels.as_slice(),
            state,
        )
    });
    true
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_tex_sub_image2d_webgl(
    target: u32,
    level: i32,
    xoffset: i32,
    yoffset: i32,
    format: u32,
    image_type: i32,
    webgl: *mut WebGLState,
    state: *mut WebGLState,
) {
    assert!(!state.is_null());
    assert!(!webgl.is_null());
    let state = unsafe { &*state };
    let webgl = unsafe { &*webgl };
    let (width, height, pixels) = webgl.read_drawing_buffer();
    state.call(move |state| {
        canvas_webgl::webgl::canvas_native_webgl_tex_sub_image2d(
            target,
            level,
            xoffset,
            yoffset,
            width,
            height,
            format,
            image_type,
            pixels.as_slice(),
            state,
        )
    });
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_tex_sub_image2d(
    target: u32,
    level: i32,
    xoffset: i32,
    yoffset: i32,
    width: i32,
    height: i32,
    format: u32,
    image_type: i32,
    buf: *const u8,
    size: usize,
    state: *mut WebGLState,
) {
    assert!(!state.is_null());
    let buf = unsafe { std::slice::from_raw_parts(buf, size) };
    let state = unsafe { &*state };
    let buf = buf.to_vec();
    state.call(move |state| {
        canvas_webgl::webgl::canvas_native_webgl_tex_sub_image2d(
            target, level, xoffset, yoffset, width, height, format, image_type, &buf, state,
        )
    })
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_tex_sub_image2d_offset(
    target: u32,
    level: i32,
    xoffset: i32,
    yoffset: i32,
    width: i32,
    height: i32,
    format: u32,
    image_type: i32,
    offset: i64,
    state: *mut WebGLState,
) {
    assert!(!state.is_null());
    let state = unsafe { &*state };
    state.call(move |state| {
        canvas_webgl::webgl::canvas_native_webgl_tex_sub_image2d_offset(
            target, level, xoffset, yoffset, width, height, format, image_type, offset, state,
        )
    })
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_uniform1f(location: i32, v0: f32, state: *mut WebGLState) {
    assert!(!state.is_null());
    let state = unsafe { &*state };
    state.call(move |state| canvas_webgl::webgl::canvas_native_webgl_uniform1f(location, v0, state))
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_uniform1fv(
    location: i32,
    value: *const f32,
    size: usize,
    state: *mut WebGLState,
) {
    assert!(!state.is_null());
    let state = unsafe { &*state };
    let value = copy_small(value, size);
    state.call(move |state| {
        canvas_webgl::webgl::canvas_native_webgl_uniform1fv(location, value.as_slice(), state)
    })
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_uniform1i(location: i32, v0: i32, state: *mut WebGLState) {
    assert!(!state.is_null());
    let state = unsafe { &*state };
    state.call(move |state| canvas_webgl::webgl::canvas_native_webgl_uniform1i(location, v0, state))
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_uniform1iv(
    location: i32,
    value: *const i32,
    size: usize,
    state: *mut WebGLState,
) {
    assert!(!state.is_null());
    let state = unsafe { &*state };
    let value = copy_small(value, size);
    state.call(move |state| {
        canvas_webgl::webgl::canvas_native_webgl_uniform1iv(location, value.as_slice(), state)
    })
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_uniform2f(
    location: i32,
    v0: f32,
    v1: f32,
    state: *mut WebGLState,
) {
    assert!(!state.is_null());
    let state = unsafe { &*state };
    state.call(move |state| {
        canvas_webgl::webgl::canvas_native_webgl_uniform2f(location, v0, v1, state)
    })
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_uniform2fv(
    location: i32,
    value: *const f32,
    size: usize,
    state: *mut WebGLState,
) {
    assert!(!state.is_null());
    let state = unsafe { &*state };
    let value = copy_small(value, size);
    state.call(move |state| {
        canvas_webgl::webgl::canvas_native_webgl_uniform2fv(location, value.as_slice(), state)
    })
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_uniform2i(
    location: i32,
    v0: i32,
    v1: i32,
    state: *mut WebGLState,
) {
    assert!(!state.is_null());
    let state = unsafe { &*state };
    state.call(move |state| {
        canvas_webgl::webgl::canvas_native_webgl_uniform2i(location, v0, v1, state)
    })
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_uniform2iv(
    location: i32,
    value: *const i32,
    size: usize,
    state: *mut WebGLState,
) {
    assert!(!state.is_null());
    let state = unsafe { &*state };
    let value = copy_small(value, size);
    state.call(move |state| {
        canvas_webgl::webgl::canvas_native_webgl_uniform2iv(location, value.as_slice(), state)
    })
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_uniform3f(
    location: i32,
    v0: f32,
    v1: f32,
    v2: f32,
    state: *mut WebGLState,
) {
    assert!(!state.is_null());
    let state = unsafe { &*state };
    state.call(move |state| {
        canvas_webgl::webgl::canvas_native_webgl_uniform3f(location, v0, v1, v2, state)
    })
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_uniform3fv(
    location: i32,
    value: *const f32,
    size: usize,
    state: *mut WebGLState,
) {
    assert!(!state.is_null());
    let state = unsafe { &*state };
    let value = copy_small(value, size);
    state.call(move |state| {
        canvas_webgl::webgl::canvas_native_webgl_uniform3fv(location, value.as_slice(), state)
    })
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_uniform3i(
    location: i32,
    v0: i32,
    v1: i32,
    v2: i32,
    state: *mut WebGLState,
) {
    assert!(!state.is_null());
    let state = unsafe { &*state };
    state.call(move |state| {
        canvas_webgl::webgl::canvas_native_webgl_uniform3i(location, v0, v1, v2, state)
    })
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_uniform3iv(
    location: i32,
    value: *const i32,
    size: usize,
    state: *mut WebGLState,
) {
    assert!(!state.is_null());
    let state = unsafe { &*state };
    let value = copy_small(value, size);
    state.call(move |state| {
        canvas_webgl::webgl::canvas_native_webgl_uniform3iv(location, value.as_slice(), state)
    })
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_uniform4f(
    location: i32,
    v0: f32,
    v1: f32,
    v2: f32,
    v3: f32,
    state: *mut WebGLState,
) {
    assert!(!state.is_null());
    let state = unsafe { &*state };
    state.call(move |state| {
        canvas_webgl::webgl::canvas_native_webgl_uniform4f(location, v0, v1, v2, v3, state)
    })
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_uniform4fv(
    location: i32,
    value: *const f32,
    size: usize,
    state: *mut WebGLState,
) {
    assert!(!state.is_null());
    let state = unsafe { &*state };
    let value = copy_small(value, size);
    state.call(move |state| {
        canvas_webgl::webgl::canvas_native_webgl_uniform4fv(location, value.as_slice(), state)
    })
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_uniform4i(
    location: i32,
    v0: i32,
    v1: i32,
    v2: i32,
    v3: i32,
    state: *mut WebGLState,
) {
    assert!(!state.is_null());
    let state = unsafe { &*state };
    state.call(move |state| {
        canvas_webgl::webgl::canvas_native_webgl_uniform4i(location, v0, v1, v2, v3, state)
    })
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_uniform4iv(
    location: i32,
    value: *const i32,
    size: usize,
    state: *mut WebGLState,
) {
    assert!(!state.is_null());
    let state = unsafe { &*state };
    let value = copy_small(value, size);
    state.call(move |state| {
        canvas_webgl::webgl::canvas_native_webgl_uniform4iv(location, value.as_slice(), state)
    })
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_uniform_matrix2fv(
    location: i32,
    transpose: bool,
    value: *const f32,
    size: usize,
    state: *mut WebGLState,
) {
    assert!(!state.is_null());
    let state = unsafe { &*state };
    let value = copy_small(value, size);
    state.call(move |state| {
        canvas_webgl::webgl::canvas_native_webgl_uniform_matrix2fv(
            location, transpose, value.as_slice(), state,
        )
    })
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_uniform_matrix3fv(
    location: i32,
    transpose: bool,
    value: *const f32,
    size: usize,
    state: *mut WebGLState,
) {
    assert!(!state.is_null());
    let state = unsafe { &*state };
    let value = copy_small(value, size);
    state.call(move |state| {
        canvas_webgl::webgl::canvas_native_webgl_uniform_matrix3fv(
            location, transpose, value.as_slice(), state,
        )
    })
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_uniform_matrix4fv(
    location: i32,
    transpose: bool,
    value: *const f32,
    size: usize,
    state: *mut WebGLState,
) {
    assert!(!state.is_null());
    let state = unsafe { &*state };
    let value = copy_small(value, size);
    state.call(move |state| {
        canvas_webgl::webgl::canvas_native_webgl_uniform_matrix4fv(
            location, transpose, value.as_slice(), state,
        )
    })
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_use_program(program: u32, state: *mut WebGLState) {
    assert!(!state.is_null());
    let state = unsafe { &*state };
    state.call(move |state| canvas_webgl::webgl::canvas_native_webgl_use_program(program, state))
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_validate_program(program: u32, state: *mut WebGLState) {
    assert!(!state.is_null());
    let state = unsafe { &*state };
    state.call(move |state| {
        canvas_webgl::webgl::canvas_native_webgl_validate_program(program, state)
    })
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_vertex_attrib1f(index: u32, v0: f32, state: *mut WebGLState) {
    assert!(!state.is_null());
    let state = unsafe { &*state };
    state.call(move |state| {
        canvas_webgl::webgl::canvas_native_webgl_vertex_attrib1f(index, v0, state)
    })
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_vertex_attrib1fv(
    index: u32,
    value: *const f32,
    size: usize,
    state: *mut WebGLState,
) {
    assert!(!state.is_null());
    let state = unsafe { &*state };
    let value = copy_small(value, size);
    state.call(move |state| {
        canvas_webgl::webgl::canvas_native_webgl_vertex_attrib1fv(index, value.as_slice(), state)
    })
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_vertex_attrib2f(
    index: u32,
    v0: f32,
    v1: f32,
    state: *mut WebGLState,
) {
    assert!(!state.is_null());
    let state = unsafe { &*state };
    state.call(move |state| {
        canvas_webgl::webgl::canvas_native_webgl_vertex_attrib2f(index, v0, v1, state)
    })
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_vertex_attrib2fv(
    index: u32,
    value: *const f32,
    size: usize,
    state: *mut WebGLState,
) {
    assert!(!state.is_null());
    let state = unsafe { &*state };
    let value = copy_small(value, size);
    state.call(move |state| {
        canvas_webgl::webgl::canvas_native_webgl_vertex_attrib2fv(index, value.as_slice(), state)
    })
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_vertex_attrib3f(
    index: u32,
    v0: f32,
    v1: f32,
    v2: f32,
    state: *mut WebGLState,
) {
    assert!(!state.is_null());
    let state = unsafe { &*state };
    state.call(move |state| {
        canvas_webgl::webgl::canvas_native_webgl_vertex_attrib3f(index, v0, v1, v2, state)
    })
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_vertex_attrib3fv(
    index: u32,
    value: *const f32,
    size: usize,
    state: *mut WebGLState,
) {
    assert!(!state.is_null());
    let state = unsafe { &*state };
    let value = copy_small(value, size);
    state.call(move |state| {
        canvas_webgl::webgl::canvas_native_webgl_vertex_attrib3fv(index, value.as_slice(), state)
    })
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_vertex_attrib4f(
    index: u32,
    v0: f32,
    v1: f32,
    v2: f32,
    v3: f32,
    state: *mut WebGLState,
) {
    assert!(!state.is_null());
    let state = unsafe { &*state };
    state.call(move |state| {
        canvas_webgl::webgl::canvas_native_webgl_vertex_attrib4f(index, v0, v1, v2, v3, state)
    })
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_vertex_attrib4fv(
    index: u32,
    value: *const f32,
    size: usize,
    state: *mut WebGLState,
) {
    assert!(!state.is_null());
    let state = unsafe { &*state };
    let value = copy_small(value, size);
    state.call(move |state| {
        canvas_webgl::webgl::canvas_native_webgl_vertex_attrib4fv(index, value.as_slice(), state)
    })
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_vertex_attrib_pointer(
    index: u32,
    size: i32,
    d_type: u32,
    normalized: bool,
    stride: i32,
    offset: isize,
    state: *mut WebGLState,
) {
    assert!(!state.is_null());
    let state = unsafe { &*state };
    state.call(move |state| {
        canvas_webgl::webgl::canvas_native_webgl_vertex_attrib_pointer(
            index, size, d_type, normalized, stride, offset, state,
        )
    })
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_viewport(
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    state: *mut WebGLState,
) {
    assert!(!state.is_null());
    let state = unsafe { &*state };
    state.call(move |state| {
        canvas_webgl::webgl::canvas_native_webgl_viewport(x, y, width, height, state)
    })
}

/* WebXR hooks */

#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct XRGraphicsBinding {
    pub egl_display: *mut c_void,
    pub egl_config: *mut c_void,
    pub egl_context: *mut c_void,
    pub d3d11_device: *mut c_void,
    pub width: u32,
    pub height: u32,
}

impl Default for XRGraphicsBinding {
    fn default() -> Self {
        Self {
            egl_display: std::ptr::null_mut(),
            egl_config: std::ptr::null_mut(),
            egl_context: std::ptr::null_mut(),
            d3d11_device: std::ptr::null_mut(),
            width: 0,
            height: 0,
        }
    }
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_set_xr_compatible(
    compatible: bool,
    state: *mut WebGLState,
) {
    if state.is_null() {
        return;
    }
    let state = unsafe { &*state };
    state.call_sync(|state| state.set_xr_compatible(compatible));
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_create_xr_opaque_framebuffer(
    color_texture: u32,
    depth_texture: u32,
    width: u32,
    height: u32,
    depth: bool,
    stencil: bool,
    antialias: bool,
    state: *mut WebGLState,
) -> u32 {
    if state.is_null() {
        return 0;
    }
    let state = unsafe { &*state };
    state.call_sync(|state| {
        state.create_xr_opaque_framebuffer_with_textures(
            color_texture,
            depth_texture,
            width,
            height,
            depth,
            stencil,
            antialias,
        )
    })
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_set_xr_opaque_framebuffer_active(
    framebuffer: u32,
    active: bool,
    state: *mut WebGLState,
) {
    if state.is_null() || framebuffer == 0 {
        return;
    }
    let state = unsafe { &*state };
    state.call_sync(|state| state.set_xr_opaque_framebuffer_active(framebuffer, active));
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_attach_xr_opaque_framebuffer_color_texture(
    framebuffer: u32,
    gl_texture: u32,
    state: *mut WebGLState,
) {
    if state.is_null() || framebuffer == 0 {
        return;
    }
    let state = unsafe { &*state };
    state.call_sync(|state| {
        state.attach_xr_opaque_framebuffer_color_texture(framebuffer, gl_texture)
    });
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_destroy_xr_opaque_framebuffer(
    framebuffer: u32,
    state: *mut WebGLState,
) {
    if state.is_null() || framebuffer == 0 {
        return;
    }
    let state = unsafe { &*state };
    state.call_sync(|state| state.destroy_xr_opaque_framebuffer(framebuffer));
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_flush_xr(state: *mut WebGLState) {
    if state.is_null() {
        return;
    }
    let state = unsafe { &*state };
    state.call_sync(|state| canvas_webgl::webgl::canvas_native_webgl_flush(state));
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_get_xr_graphics_binding(
    state: *mut WebGLState,
) -> XRGraphicsBinding {
    if state.is_null() {
        return XRGraphicsBinding::default();
    }
    let state = unsafe { &*state };
    state.sync(|state| {
        let (width, height) = state.get_dimensions();
        let gl = state.gl_context();
        #[cfg(target_os = "windows")]
        let binding = XRGraphicsBinding {
            egl_display: gl.egl_display_ptr(),
            egl_config: gl.egl_config_ptr(),
            egl_context: gl.egl_context_ptr(),
            d3d11_device: gl.angle_d3d11_device_ptr(),
            width: width.max(0) as u32,
            height: height.max(0) as u32,
        };
        #[cfg(target_os = "linux")]
        let binding = XRGraphicsBinding {
            egl_display: gl.egl_display_ptr(),
            egl_config: gl.egl_config_ptr(),
            egl_context: gl.egl_context_ptr(),
            d3d11_device: std::ptr::null_mut(),
            width: width.max(0) as u32,
            height: height.max(0) as u32,
        };
        #[cfg(target_os = "android")]
        let binding = XRGraphicsBinding {
            egl_display: gl.display_ptr(),
            egl_config: gl.config_ptr(),
            egl_context: gl.context_ptr(),
            d3d11_device: std::ptr::null_mut(),
            width: width.max(0) as u32,
            height: height.max(0) as u32,
        };
        #[cfg(not(any(target_os = "windows", target_os = "linux", target_os = "android")))]
        let binding = {
            let _ = gl;
            XRGraphicsBinding {
                width: width.max(0) as u32,
                height: height.max(0) as u32,
                ..XRGraphicsBinding::default()
            }
        };
        binding
    })
}
