//! A 2D canvas as a WebGL texture source.

use crate::c2d::CanvasRenderingContext2D;
use crate::webgl::WebGLState;

/// For the readback, which is unpremultiplied, when `UNPACK_PREMULTIPLY_ALPHA_WEBGL` is set.
pub(crate) fn premultiply_in_place(pixels: &mut [u8]) {
    for pixel in pixels.chunks_exact_mut(4) {
        let alpha = pixel[3] as u32;
        if alpha != 255 {
            for channel in &mut pixel[..3] {
                *channel = ((*channel as u32 * alpha + 127) / 255) as u8;
            }
        }
    }
}

/// Where an upload lands: the texture bound to `target`, at (`x`, `y`) of `level`.
#[derive(Clone, Copy)]
#[allow(dead_code)]
struct Upload {
    target: u32,
    level: i32,
    /// texImage2D: allocate `level` at the canvas size with this internal format first.
    allocate: Option<i32>,
    x: i32,
    y: i32,
    format: u32,
    type_: u32,
    webgl2: bool,
}

/// Copies the canvas into the texture bound to `target` with no readback. `false`: use the
/// readback.
#[allow(clippy::too_many_arguments)]
pub(crate) fn copy_on_gpu(
    canvas: &mut CanvasRenderingContext2D,
    state: &WebGLState,
    target: u32,
    level: i32,
    allocate: Option<i32>,
    x: i32,
    y: i32,
    format: u32,
    type_: u32,
) -> bool {
    if !platform::SUPPORTED || format != gl_bindings::RGBA || type_ != gl_bindings::UNSIGNED_BYTE {
        return false;
    }
    let (flip_y, premultiply, webgl2) = state.unpack_flags();
    // Sized formats are WebGL 2 only; anything else is validated by the readback path.
    let allowed = |internal: i32| internal == gl_bindings::RGBA as i32 || (webgl2 && internal == gl_bindings::RGBA8 as i32);
    if allocate.is_some_and(|internal| !allowed(internal)) {
        return false;
    }
    let upload = Upload {
        target,
        level,
        allocate,
        x,
        y,
        format,
        type_,
        webgl2,
    };
    platform::copy(canvas, state, flip_y, premultiply, upload)
}

/// On the WebGL thread: `source`, a `width` x `height` texture of this context whose first row is
/// the canvas's top, copied into the upload's texture. Touches only the framebuffer binding it
/// restores (the read binding on WebGL 2) and, for WebGL 2, the unpack buffer while allocating.
#[allow(dead_code)]
unsafe fn copy_from(source: u32, width: i32, height: i32, upload: Upload) {
    let mut framebuffer = 0;
    gl_bindings::GenFramebuffers(1, &mut framebuffer);
    with_read_framebuffer(framebuffer, upload, || {
        gl_bindings::FramebufferTexture2D(read_target(upload), gl_bindings::COLOR_ATTACHMENT0, gl_bindings::TEXTURE_2D, source, 0);
    });
    copy_from_framebuffer(framebuffer, width, height, upload);
    gl_bindings::DeleteFramebuffers(1, &framebuffer);
}

/// The binding a copy reads through: WebGL 1 has no read framebuffer of its own.
#[allow(dead_code)]
fn read_target(upload: Upload) -> u32 {
    if upload.webgl2 {
        gl_bindings::READ_FRAMEBUFFER
    } else {
        gl_bindings::FRAMEBUFFER
    }
}

#[allow(dead_code)]
unsafe fn with_read_framebuffer(framebuffer: u32, upload: Upload, f: impl FnOnce()) {
    let binding = if upload.webgl2 {
        gl_bindings::READ_FRAMEBUFFER_BINDING
    } else {
        gl_bindings::FRAMEBUFFER_BINDING
    };
    let mut previous = 0;
    gl_bindings::GetIntegerv(binding, &mut previous);
    gl_bindings::BindFramebuffer(read_target(upload), framebuffer);
    f();
    gl_bindings::BindFramebuffer(read_target(upload), previous as u32);
}

/// `copy_from` through `framebuffer`, whose colour attachment is the source.
#[allow(dead_code)]
unsafe fn copy_from_framebuffer(framebuffer: u32, width: i32, height: i32, upload: Upload) {
    with_read_framebuffer(framebuffer, upload, || copy_bound(width, height, upload));
}

#[allow(dead_code)]
unsafe fn copy_bound(width: i32, height: i32, upload: Upload) {
    if let Some(internal) = upload.allocate {
        let mut unpack_buffer = 0;
        if upload.webgl2 {
            gl_bindings::GetIntegerv(gl_bindings::PIXEL_UNPACK_BUFFER_BINDING, &mut unpack_buffer);
            gl_bindings::BindBuffer(gl_bindings::PIXEL_UNPACK_BUFFER, 0);
        }
        gl_bindings::TexImage2D(
            upload.target,
            upload.level,
            internal,
            width,
            height,
            0,
            upload.format,
            upload.type_,
            std::ptr::null(),
        );
        if unpack_buffer != 0 {
            gl_bindings::BindBuffer(gl_bindings::PIXEL_UNPACK_BUFFER, unpack_buffer as u32);
        }
    }
    gl_bindings::CopyTexSubImage2D(upload.target, upload.level, upload.x, upload.y, 0, 0, width, height);
}

/// A canvas that could not share a texture: its pixels, unpremultiplied, top row first.
/// Source and destination rects for a drawing buffer of the given size.
pub(crate) type Rects<'a> = &'a dyn Fn(f32, f32) -> ((f32, f32, f32, f32), (f32, f32, f32, f32));

/// `false`: read the drawing buffer back instead.
pub(crate) fn draw_on_gpu(canvas: &mut CanvasRenderingContext2D, state: &WebGLState, rects: Rects) -> bool {
    platform::draw_webgl(canvas, state, rects)
}

#[cfg(any(target_os = "linux", target_os = "android", all(target_os = "windows", feature = "d3d")))]
struct Pixels(Vec<u8>, i32, i32);

#[cfg(any(target_os = "linux", target_os = "android", all(target_os = "windows", feature = "d3d")))]
impl Pixels {
    fn read(context: &mut canvas_2d::context::Context) -> Self {
        let (width, height) = context.dimensions();
        let (width, height) = (width as i32, height as i32);
        let mut pixels = vec![0u8; (width.max(0) * height.max(0) * 4) as usize];
        context.get_pixels_format(&mut pixels, (0, 0), (width, height), canvas_2d::context::ColorType::RGBA8888);
        Self(pixels, width, height)
    }

    fn upload(self, state: &mut canvas_webgl::prelude::WebGLState, upload: Upload) {
        let Self(mut pixels, width, height) = self;
        if state.get_unpack_premultiply_alpha() {
            premultiply_in_place(&mut pixels);
        }
        match upload.allocate {
            Some(internal) => canvas_webgl::webgl::canvas_native_webgl_tex_image2d(
                upload.target as i32,
                upload.level,
                internal,
                width,
                height,
                0,
                upload.format as i32,
                upload.type_ as i32,
                &pixels,
                state,
            ),
            None => canvas_webgl::webgl::canvas_native_webgl_tex_sub_image2d(
                upload.target,
                upload.level,
                upload.x,
                upload.y,
                width,
                height,
                upload.format,
                upload.type_ as i32,
                &pixels,
                state,
            ),
        }
    }
}

/// Linux/Android: the canvas draws into a texture of its GL context, which this context reads
/// through an EGLImage; EGL fences order the two.
#[cfg(any(target_os = "linux", target_os = "android"))]
mod platform {
    use super::*;
    use canvas_2d::context::gl_share::GlShare;
    use canvas_core::gpu::gl::{GlFence, SharedImage};
    use std::sync::{Arc, Mutex};

    pub(super) const SUPPORTED: bool = true;

    /// Copied into a texture the canvas reads through an EGLImage; EGL fences order the two.
    pub(super) fn draw_webgl(canvas: &mut CanvasRenderingContext2D, state: &WebGLState, rects: Rects) -> bool {
        if !canvas.is_gl() {
            return false;
        }
        let Some(buffer) = state.sync(|gl| unsafe { state.canvas_sources.lock().share_drawing_buffer(gl) }) else {
            return false;
        };
        let (width, height) = (buffer.width, buffer.height);
        let make: canvas_2d::context::recording::ExternalImage = Box::new(move |context: &mut canvas_2d::context::Context| {
            let buffer = buffer;
            let gpu = context.gpu_context()?;
            let mut texture = 0;
            unsafe {
                gl_bindings::GenTextures(1, &mut texture);
                if !buffer.image.attach(texture) {
                    gl_bindings::DeleteTextures(1, &texture);
                    return None;
                }
                buffer.written.wait();
            }
            // Skia caches GL state, and a texture was just bound under it.
            gpu.reset(None);
            let info = skia_safe::gpu::gl::TextureInfo {
                target: gl_bindings::TEXTURE_2D,
                id: texture,
                format: gl_bindings::RGBA8,
                protected: skia_safe::gpu::Protected::No,
            };
            let backend = unsafe { skia_safe::gpu::backend_textures::make_gl((width, height), skia_safe::gpu::Mipmapped::No, info, "") };
            let alpha_type = match (buffer.alpha, buffer.premultiplied) {
                (false, _) => skia_safe::AlphaType::Opaque,
                (true, true) => skia_safe::AlphaType::Premul,
                (true, false) => skia_safe::AlphaType::Unpremul,
            };
            // Bottom-left: the rows are in GL order.
            let Some(image) = skia_safe::Image::from_texture(
                gpu,
                &backend,
                skia_safe::gpu::SurfaceOrigin::BottomLeft,
                skia_safe::ColorType::RGBA8888,
                alpha_type,
                None,
            ) else {
                unsafe { gl_bindings::DeleteTextures(1, &texture) };
                return None;
            };
            let release: canvas_2d::context::recording::ExternalRelease = Box::new(move |context: &mut canvas_2d::context::Context| {
                if let Some(gpu) = context.gpu_context() {
                    gpu.flush_and_submit();
                }
                // The WebGL context waits on this before copying into the image again.
                buffer.done();
                unsafe { gl_bindings::DeleteTextures(1, &texture) };
            });
            Some((image, release))
        });
        let ((sx, sy, sw, sh), (dx, dy, dw, dh)) = rects(width as f32, height as f32);
        canvas.get_context_mut().draw_external_image(
            width,
            height,
            skia_safe::Rect::from_xywh(sx, sy, sw, sh),
            skia_safe::Rect::from_xywh(dx, dy, dw, dh),
            make,
        );
        true
    }

    enum Reading {
        /// Free once the reader's fence has passed.
        Done(Option<GlFence>),
        InUse,
    }

    /// A copy of the drawing buffer for a canvas to read, until it calls `done`.
    pub(super) struct DrawingBuffer {
        image: Arc<SharedImage>,
        width: i32,
        height: i32,
        written: GlFence,
        alpha: bool,
        premultiplied: bool,
        reader: Arc<Mutex<Reading>>,
    }

    impl DrawingBuffer {
        /// With the reader's context current, once its reads are queued.
        fn done(self) {
            let fence = GlFence::insert();
            if let Ok(mut reading) = self.reader.lock() {
                *reading = Reading::Done(Some(fence));
            }
        }
    }

    impl Drop for DrawingBuffer {
        fn drop(&mut self) {
            // Dropped unread.
            if let Ok(mut reading) = self.reader.lock() {
                if matches!(*reading, Reading::InUse) {
                    *reading = Reading::Done(None);
                }
            }
        }
    }

    struct Copy {
        texture: u32,
        image: Arc<SharedImage>,
        width: i32,
        height: i32,
        reader: Arc<Mutex<Reading>>,
    }

    /// Copies a context keeps; a draw while all are being read gets its own.
    const KEPT_COPIES: usize = 2;

    impl Copy {
        /// The context current.
        unsafe fn new(width: i32, height: i32) -> Option<Self> {
            let mut texture = 0;
            let mut bound = 0;
            gl_bindings::GetIntegerv(gl_bindings::TEXTURE_BINDING_2D, &mut bound);
            gl_bindings::GenTextures(1, &mut texture);
            gl_bindings::BindTexture(gl_bindings::TEXTURE_2D, texture);
            gl_bindings::TexParameteri(gl_bindings::TEXTURE_2D, gl_bindings::TEXTURE_MIN_FILTER, gl_bindings::NEAREST as i32);
            gl_bindings::TexParameteri(gl_bindings::TEXTURE_2D, gl_bindings::TEXTURE_MAG_FILTER, gl_bindings::NEAREST as i32);
            // Unsized: valid on GLES 2 as well as 3.
            gl_bindings::TexImage2D(
                gl_bindings::TEXTURE_2D,
                0,
                gl_bindings::RGBA as i32,
                width,
                height,
                0,
                gl_bindings::RGBA,
                gl_bindings::UNSIGNED_BYTE,
                std::ptr::null(),
            );
            gl_bindings::BindTexture(gl_bindings::TEXTURE_2D, bound as u32);
            match SharedImage::new(texture) {
                Some(image) => Some(Self {
                    texture,
                    image: Arc::new(image),
                    width,
                    height,
                    reader: Arc::new(Mutex::new(Reading::Done(None))),
                }),
                None => {
                    gl_bindings::DeleteTextures(1, &texture);
                    None
                }
            }
        }

        fn is_free(&self) -> bool {
            self.reader.lock().is_ok_and(|reading| matches!(*reading, Reading::Done(_)))
        }

        /// The context current. A reader still holding the image keeps its memory.
        unsafe fn delete(self) {
            gl_bindings::DeleteTextures(1, &self.texture);
        }
    }

    /// GLES 3 can copy from a multisampled default framebuffer. GetString sets no GL error.
    unsafe fn is_es3() -> bool {
        let version = gl_bindings::GetString(gl_bindings::VERSION);
        !version.is_null()
            && std::ffi::CStr::from_ptr(version as *const std::ffi::c_char)
                .to_bytes()
                .strip_prefix(b"OpenGL ES ")
                .is_some_and(|rest| rest.first().is_some_and(|major| *major >= b'3'))
    }

    impl Sources {
        /// On the WebGL thread. None: only a readback can take it.
        pub(super) unsafe fn share_drawing_buffer(&mut self, gl: &mut canvas_webgl::prelude::WebGLState) -> Option<DrawingBuffer> {
            gl.make_current();
            let (width, height) = (gl.get_drawing_buffer_width(), gl.get_drawing_buffer_height());
            if width <= 0 || height <= 0 {
                return None;
            }
            let webgl2 = gl.get_webgl_version() == canvas_webgl::prelude::WebGLVersion::V2;
            let (mut active, mut bound, mut framebuffer, mut read_framebuffer) = (0, 0, 0, 0);
            gl_bindings::GetIntegerv(gl_bindings::FRAMEBUFFER_BINDING, &mut framebuffer);
            if webgl2 {
                gl_bindings::GetIntegerv(gl_bindings::READ_FRAMEBUFFER_BINDING, &mut read_framebuffer);
            }
            canvas_webgl::webgl::canvas_native_webgl_bind_frame_buffer(gl_bindings::FRAMEBUFFER, 0, gl);
            let restore_framebuffers = || {
                gl_bindings::BindFramebuffer(gl_bindings::FRAMEBUFFER, framebuffer as u32);
                if webgl2 {
                    gl_bindings::BindFramebuffer(gl_bindings::READ_FRAMEBUFFER, read_framebuffer as u32);
                }
            };
            let mut samples = 0;
            gl_bindings::GetIntegerv(gl_bindings::SAMPLE_BUFFERS, &mut samples);
            if samples > 0 && !*self.es3.get_or_insert_with(|| is_es3()) {
                restore_framebuffers();
                return None;
            }

            let mut i = 0;
            while i < self.copies.len() {
                if (self.copies[i].width, self.copies[i].height) != (width, height) && self.copies[i].is_free() {
                    self.copies.remove(i).delete();
                } else {
                    i += 1;
                }
            }
            let index = match self.copies.iter().position(|copy| (copy.width, copy.height) == (width, height) && copy.is_free()) {
                Some(index) => index,
                None => match Copy::new(width, height) {
                    Some(copy) => {
                        self.copies.push(copy);
                        self.copies.len() - 1
                    }
                    None => {
                        restore_framebuffers();
                        return None;
                    }
                },
            };
            let copy = &self.copies[index];
            let fence = match copy.reader.lock().map(|mut reading| std::mem::replace(&mut *reading, Reading::InUse)) {
                Ok(Reading::Done(fence)) => fence,
                _ => None,
            };
            if let Some(fence) = fence {
                fence.wait();
            }

            gl_bindings::GetIntegerv(gl_bindings::ACTIVE_TEXTURE, &mut active);
            gl_bindings::ActiveTexture(gl_bindings::TEXTURE0);
            gl_bindings::GetIntegerv(gl_bindings::TEXTURE_BINDING_2D, &mut bound);
            gl_bindings::BindTexture(gl_bindings::TEXTURE_2D, copy.texture);
            // ES2 has it, so WebGL1 contexts can use it too.
            gl_bindings::CopyTexSubImage2D(gl_bindings::TEXTURE_2D, 0, 0, 0, 0, 0, width, height);
            gl_bindings::BindTexture(gl_bindings::TEXTURE_2D, bound as u32);
            gl_bindings::ActiveTexture(active as u32);
            restore_framebuffers();

            let buffer = DrawingBuffer {
                image: Arc::clone(&copy.image),
                width,
                height,
                written: GlFence::insert(),
                alpha: gl.get_alpha(),
                premultiplied: gl.get_premultiplied_alpha(),
                reader: Arc::clone(&copy.reader),
            };
            if self.copies.len() > KEPT_COPIES {
                self.copies.remove(index).delete();
            }
            Some(buffer)
        }
    }

    enum Source {
        Shared(GlShare),
        Pixels(Pixels),
    }

    pub(super) fn copy(canvas: &mut CanvasRenderingContext2D, state: &WebGLState, flip_y: bool, premultiply: bool, upload: Upload) -> bool {
        // A threaded canvas's stand-in reports CPU; its real context answers on its thread.
        if !canvas.is_threaded() && canvas.engine() != crate::c2d::Engine::GL {
            return false;
        }
        let (tx, rx) = std::sync::mpsc::sync_channel(1);
        canvas.post_to_pixels_source(move |context| {
            let source = match context.share_gl(flip_y, premultiply) {
                Some(share) => Source::Shared(share),
                None => Source::Pixels(Pixels::read(context)),
            };
            let _ = tx.send(source);
        });
        state.post_with_canvas_sources(move |state, sources| {
            // Disconnected: the canvas went before its thread got to it.
            let Ok(source) = rx.recv() else {
                return;
            };
            state.make_current();
            match source {
                Source::Shared(share) => unsafe { sources.copy(share, upload) },
                Source::Pixels(pixels) => pixels.upload(state, upload),
            }
        });
        true
    }

    struct Alias {
        id: u64,
        image: Arc<SharedImage>,
        texture: u32,
        framebuffer: u32,
    }

    /// Its GL objects go with the context.
    #[derive(Default)]
    pub(crate) struct Sources {
        aliases: Vec<Alias>,
        copies: Vec<Copy>,
        es3: Option<bool>,
    }

    impl std::fmt::Debug for Sources {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.debug_struct("Sources").field("aliases", &self.aliases.len()).finish()
        }
    }

    impl Sources {
        /// The context current.
        pub(super) unsafe fn copy(&mut self, share: GlShare, upload: Upload) {
            // Images only this context still holds: their canvas let go of them.
            self.aliases.retain(|alias| {
                let keep = alias.id == share.id || Arc::strong_count(&alias.image) > 1;
                if !keep {
                    gl_bindings::DeleteFramebuffers(1, &alias.framebuffer);
                    gl_bindings::DeleteTextures(1, &alias.texture);
                }
                keep
            });
            let framebuffer = match self.aliases.iter().find(|alias| alias.id == share.id) {
                Some(alias) => alias.framebuffer,
                None => {
                    let mut texture = 0;
                    gl_bindings::GenTextures(1, &mut texture);
                    if !share.image.attach(texture) {
                        gl_bindings::DeleteTextures(1, &texture);
                        return;
                    }
                    let mut framebuffer = 0;
                    gl_bindings::GenFramebuffers(1, &mut framebuffer);
                    with_read_framebuffer(framebuffer, upload, || {
                        gl_bindings::FramebufferTexture2D(
                            read_target(upload),
                            gl_bindings::COLOR_ATTACHMENT0,
                            gl_bindings::TEXTURE_2D,
                            texture,
                            0,
                        );
                    });
                    self.aliases.push(Alias {
                        id: share.id,
                        image: Arc::clone(&share.image),
                        texture,
                        framebuffer,
                    });
                    framebuffer
                }
            };
            share.written.wait();
            copy_from_framebuffer(framebuffer, share.width, share.height, upload);
            share.done();
        }
    }
}

#[cfg(any(target_os = "linux", target_os = "android"))]
pub(crate) use platform::Sources;

/// Windows: the canvas (D3D12) draws into a shared texture that ANGLE's D3D11 device opens and
/// this context reads through an EGLImage; shared fences order the two devices.
#[cfg(all(target_os = "windows", feature = "d3d"))]
mod platform {
    use super::*;
    use canvas_2d::context::d3d_share::{D3DShare, D3DShareHandles};
    use canvas_core::gpu::gl::D3D11TextureImage;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Arc, OnceLock};
    use windows::core::Interface;
    use windows::Win32::Graphics::Direct3D11::{ID3D11Device1, ID3D11Device5, ID3D11DeviceContext4, ID3D11Fence, ID3D11Texture2D};
    use windows::Win32::Graphics::Dxgi::IDXGIDevice;

    pub(super) const SUPPORTED: bool = true;

    pub(super) fn draw_webgl(_canvas: &mut CanvasRenderingContext2D, _state: &WebGLState, _rects: Rects) -> bool {
        false
    }

    /// Cleared once ANGLE cannot use a canvas's texture: later uploads read back.
    static WORKS: AtomicBool = AtomicBool::new(true);

    struct Angle {
        device1: ID3D11Device1,
        device5: ID3D11Device5,
        context: ID3D11DeviceContext4,
        luid: u64,
    }

    // D3D11 devices are free-threaded; ANGLE's immediate context is multithread protected.
    unsafe impl Send for Angle {}
    unsafe impl Sync for Angle {}

    fn angle() -> Option<&'static Angle> {
        static ANGLE: OnceLock<Option<Angle>> = OnceLock::new();
        ANGLE
            .get_or_init(|| unsafe {
                let device = canvas_core::gpu::gl::angle_d3d11_device()?;
                let adapter = device.cast::<IDXGIDevice>().ok()?.GetAdapter().ok()?;
                let luid = adapter.GetDesc().ok()?.AdapterLuid;
                Some(Angle {
                    device1: device.cast().ok()?,
                    device5: device.cast().ok()?,
                    context: device.GetImmediateContext().ok()?.cast().ok()?,
                    luid: luid.LowPart as u64 | ((luid.HighPart as u32 as u64) << 32),
                })
            })
            .as_ref()
    }

    enum Source {
        Shared(D3DShare),
        Pixels(Pixels),
    }

    pub(super) fn copy(canvas: &mut CanvasRenderingContext2D, state: &WebGLState, flip_y: bool, premultiply: bool, upload: Upload) -> bool {
        if !WORKS.load(Ordering::Relaxed) {
            return false;
        }
        // A threaded canvas's stand-in reports CPU; its real context answers on its thread.
        if !canvas.is_threaded() && canvas.engine() != crate::c2d::Engine::D3D {
            return false;
        }
        let Some(luid) = angle().map(|angle| angle.luid) else {
            return false;
        };
        let (tx, rx) = std::sync::mpsc::sync_channel(1);
        canvas.post_to_pixels_source(move |context| {
            let source = match context.share_d3d(flip_y, premultiply, luid) {
                Some(share) => Source::Shared(share),
                None => Source::Pixels(Pixels::read(context)),
            };
            let _ = tx.send(source);
        });
        state.post_with_canvas_sources(move |state, sources| {
            // Disconnected: the canvas went before its thread got to it.
            let Ok(source) = rx.recv() else {
                return;
            };
            state.make_current();
            match source {
                Source::Shared(share) => {
                    if !unsafe { sources.copy(share, upload) } {
                        log::warn!("canvas: ANGLE could not read a 2D canvas's texture; uploads read back instead");
                        WORKS.store(false, Ordering::Relaxed);
                    }
                }
                Source::Pixels(pixels) => pixels.upload(state, upload),
            }
        });
        true
    }

    struct Alias {
        id: u64,
        handles: Arc<D3DShareHandles>,
        written: ID3D11Fence,
        read: ID3D11Fence,
        _texture: ID3D11Texture2D,
        _image: D3D11TextureImage,
        texture: u32,
        framebuffer: u32,
    }

    // Only touched on the context's thread.
    unsafe impl Send for Alias {}

    impl Alias {
        /// The context current.
        unsafe fn open(angle: &Angle, share: &D3DShare, upload: Upload) -> Option<Self> {
            let handles = &share.handles;
            let texture: ID3D11Texture2D = angle.device1.OpenSharedResource1(handles.texture.0).ok()?;
            let fence = |handle: &canvas_2d::context::d3d_share::SharedHandle| -> Option<ID3D11Fence> {
                let mut fence = None;
                angle.device5.OpenSharedFence(handle.0, &mut fence).ok()?;
                fence
            };
            let written = fence(&handles.written)?;
            let read = fence(&handles.read)?;
            let image = D3D11TextureImage::new(&texture)?;
            // WebGL contexts expose no GL extension until it is requested.
            if !canvas_webgl::angle::enable_gl_extension("GL_OES_EGL_image") {
                return None;
            }
            let mut gl_texture = 0;
            gl_bindings::GenTextures(1, &mut gl_texture);
            if !image.attach(gl_texture) {
                gl_bindings::DeleteTextures(1, &gl_texture);
                return None;
            }
            let mut framebuffer = 0;
            gl_bindings::GenFramebuffers(1, &mut framebuffer);
            let mut complete = false;
            with_read_framebuffer(framebuffer, upload, || {
                gl_bindings::FramebufferTexture2D(read_target(upload), gl_bindings::COLOR_ATTACHMENT0, gl_bindings::TEXTURE_2D, gl_texture, 0);
                complete = gl_bindings::CheckFramebufferStatus(read_target(upload)) == gl_bindings::FRAMEBUFFER_COMPLETE;
            });
            if !complete {
                gl_bindings::DeleteFramebuffers(1, &framebuffer);
                gl_bindings::DeleteTextures(1, &gl_texture);
                return None;
            }
            Some(Self {
                id: share.id,
                handles: Arc::clone(handles),
                written,
                read,
                _texture: texture,
                _image: image,
                texture: gl_texture,
                framebuffer,
            })
        }

        /// The context current.
        unsafe fn delete(self) {
            gl_bindings::DeleteFramebuffers(1, &self.framebuffer);
            gl_bindings::DeleteTextures(1, &self.texture);
        }
    }

    /// Its GL objects go with the context.
    #[derive(Default)]
    pub(crate) struct Sources {
        aliases: Vec<Alias>,
    }

    impl std::fmt::Debug for Sources {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.debug_struct("Sources").field("aliases", &self.aliases.len()).finish()
        }
    }

    impl Sources {
        /// The context current. `false`: the texture could not be used, nothing was copied.
        pub(super) unsafe fn copy(&mut self, share: D3DShare, upload: Upload) -> bool {
            let Some(angle) = angle() else {
                return false;
            };
            // Textures only this context still holds: their canvas let go of them.
            let mut i = 0;
            while i < self.aliases.len() {
                let alias = &self.aliases[i];
                if alias.id != share.id && Arc::strong_count(&alias.handles) == 1 {
                    self.aliases.swap_remove(i).delete();
                } else {
                    i += 1;
                }
            }
            let index = match self.aliases.iter().position(|alias| alias.id == share.id) {
                Some(index) => index,
                None => {
                    let Some(alias) = Alias::open(angle, &share, upload) else {
                        return false;
                    };
                    self.aliases.push(alias);
                    self.aliases.len() - 1
                }
            };
            let alias = &self.aliases[index];
            // A wait flushes the context: skipped once the canvas's GPU work is done.
            if alias.written.GetCompletedValue() < share.written_value
                && angle.context.Wait(&alias.written, share.written_value).is_err()
            {
                return false;
            }
            copy_from_framebuffer(alias.framebuffer, share.width, share.height, upload);
            // ANGLE has issued the copy to its immediate context, so the signal goes after it.
            // Flushed now, so the canvas need not wait for this context's next flush to draw
            // into the texture again.
            if angle.context.Signal(&alias.read, share.read_value).is_ok() {
                share.done();
            }
            gl_bindings::Flush();
            true
        }
    }
}

#[cfg(all(target_os = "windows", feature = "d3d"))]
pub(crate) use platform::Sources;

/// iOS/tvOS: the canvas (Metal) is blitted into an IOSurface-backed pixel buffer on its own
/// queue, which this context (EAGL) reads as a texture once the blit has finished. Mac Catalyst
/// is `target_os = "ios"` but has no OpenGLES, so it takes the fallback.
#[cfg(all(feature = "gl", feature = "metal", any(target_os = "ios", target_os = "tvos"), not(target_abi = "macabi")))]
mod platform {
    use super::*;
    use objc2::rc::Retained;
    use objc2::runtime::AnyObject;
    use objc2_foundation::{NSDictionary, NSNumber, NSString};
    use std::ffi::c_void;
    use std::sync::{Arc, Condvar, Mutex};

    pub(super) const SUPPORTED: bool = true;

    type CFTypeRef = *const c_void;

    const PIXEL_FORMAT_32BGRA: u32 = u32::from_be_bytes(*b"BGRA");
    const MTL_PIXEL_FORMAT_BGRA8_UNORM: usize = 80;
    const GL_BGRA_EXT: u32 = 0x80E1;

    #[link(name = "CoreVideo", kind = "framework")]
    extern "C" {
        static kCVPixelBufferIOSurfacePropertiesKey: CFTypeRef;
        static kCVPixelBufferMetalCompatibilityKey: CFTypeRef;
        static kCVPixelBufferOpenGLESCompatibilityKey: CFTypeRef;
        static kCVPixelBufferOpenGLESTextureCacheCompatibilityKey: CFTypeRef;
        static kCVPixelBufferPixelFormatTypeKey: CFTypeRef;
        static kCVPixelBufferWidthKey: CFTypeRef;
        static kCVPixelBufferHeightKey: CFTypeRef;
        fn CVPixelBufferPoolCreate(
            allocator: CFTypeRef,
            pool_attributes: CFTypeRef,
            pixel_buffer_attributes: CFTypeRef,
            out: *mut *mut c_void,
        ) -> i32;
        fn CVPixelBufferPoolCreatePixelBuffer(allocator: CFTypeRef, pool: *mut c_void, out: *mut *mut c_void) -> i32;
        fn CVMetalTextureCacheCreate(
            allocator: CFTypeRef,
            cache_attributes: CFTypeRef,
            device: *const c_void,
            texture_attributes: CFTypeRef,
            out: *mut *mut c_void,
        ) -> i32;
        fn CVMetalTextureCacheCreateTextureFromImage(
            allocator: CFTypeRef,
            cache: *mut c_void,
            image: *mut c_void,
            attributes: CFTypeRef,
            format: usize,
            width: usize,
            height: usize,
            plane: usize,
            out: *mut *mut c_void,
        ) -> i32;
        fn CVMetalTextureGetTexture(texture: *mut c_void) -> *mut c_void;
        fn CVOpenGLESTextureCacheCreate(
            allocator: CFTypeRef,
            cache_attributes: CFTypeRef,
            context: *const c_void,
            texture_attributes: CFTypeRef,
            out: *mut *mut c_void,
        ) -> i32;
        fn CVOpenGLESTextureCacheCreateTextureFromImage(
            allocator: CFTypeRef,
            cache: *mut c_void,
            image: *mut c_void,
            attributes: CFTypeRef,
            target: u32,
            internal_format: i32,
            width: i32,
            height: i32,
            format: u32,
            type_: u32,
            plane: usize,
            out: *mut *mut c_void,
        ) -> i32;
        fn CVOpenGLESTextureGetName(texture: *mut c_void) -> u32;
        fn CVOpenGLESTextureCacheFlush(cache: *mut c_void, options: u64);
        fn CVPixelBufferLockBaseAddress(buffer: *mut c_void, flags: u64) -> i32;
        fn CVPixelBufferUnlockBaseAddress(buffer: *mut c_void, flags: u64) -> i32;
        fn CVPixelBufferGetBaseAddress(buffer: *mut c_void) -> *mut c_void;
        fn CVPixelBufferGetBytesPerRow(buffer: *mut c_void) -> usize;
    }

    #[link(name = "CoreFoundation", kind = "framework")]
    extern "C" {
        fn CFRelease(value: CFTypeRef);
    }

    /// A +1 CoreFoundation object, released on drop; CF objects may cross threads.
    struct Owned(*mut c_void);
    unsafe impl Send for Owned {}
    impl Drop for Owned {
        fn drop(&mut self) {
            if !self.0.is_null() {
                unsafe { CFRelease(self.0) };
            }
        }
    }

    /// Set once the canvas's blit into the pixel buffer has finished.
    #[derive(Clone, Default)]
    struct Done(Arc<(Mutex<bool>, Condvar)>);
    impl Done {
        fn set(&self) {
            let (lock, signal) = &*self.0;
            if let Ok(mut done) = lock.lock() {
                *done = true;
            }
            signal.notify_all();
        }
        fn wait(&self) {
            let (lock, signal) = &*self.0;
            if let Ok(mut done) = lock.lock() {
                while !*done {
                    match signal.wait(done) {
                        Ok(next) => done = next,
                        Err(_) => return,
                    }
                }
            }
        }
    }

    /// One texture cache per device, for the canvases' blits.
    fn metal_cache(device: usize) -> Option<usize> {
        static CACHE: Mutex<Option<(usize, usize)>> = Mutex::new(None);
        let mut slot = CACHE.lock().ok()?;
        if let Some((cached_device, cache)) = *slot {
            if cached_device == device {
                return Some(cache);
            }
        }
        let mut cache = std::ptr::null_mut();
        let status = unsafe {
            CVMetalTextureCacheCreate(std::ptr::null(), std::ptr::null(), device as *const c_void, std::ptr::null(), &mut cache)
        };
        if status != 0 || cache.is_null() {
            return None;
        }
        // Kept for the life of the process, like the device.
        *slot = Some((device, cache as usize));
        Some(cache as usize)
    }

    /// From a pool per size: a buffer comes back once nothing (Metal or GL) still uses it.
    fn pixel_buffer(width: usize, height: usize) -> Option<Owned> {
        static POOLS: Mutex<Vec<((usize, usize), usize)>> = Mutex::new(Vec::new());
        const MAX_POOLS: usize = 16;
        let mut pools = POOLS.lock().ok()?;
        let pool = match pools.iter().position(|(size, _)| *size == (width, height)) {
            Some(index) => {
                let entry = pools.remove(index);
                pools.push(entry);
                entry.1
            }
            None => unsafe {
                let surface: Retained<NSDictionary<NSString, AnyObject>> = NSDictionary::new();
                let yes = NSNumber::new_bool(true);
                let format = NSNumber::new_u32(PIXEL_FORMAT_32BGRA);
                let w = NSNumber::new_usize(width);
                let h = NSNumber::new_usize(height);
                let keys: [&NSString; 7] = [
                    &*(kCVPixelBufferIOSurfacePropertiesKey as *const NSString),
                    &*(kCVPixelBufferMetalCompatibilityKey as *const NSString),
                    &*(kCVPixelBufferOpenGLESCompatibilityKey as *const NSString),
                    &*(kCVPixelBufferOpenGLESTextureCacheCompatibilityKey as *const NSString),
                    &*(kCVPixelBufferPixelFormatTypeKey as *const NSString),
                    &*(kCVPixelBufferWidthKey as *const NSString),
                    &*(kCVPixelBufferHeightKey as *const NSString),
                ];
                let values: [&AnyObject; 7] = [&surface, &yes, &yes, &yes, &format, &w, &h];
                let attributes = NSDictionary::from_slices(&keys, &values);
                let mut pool = std::ptr::null_mut();
                let status = CVPixelBufferPoolCreate(
                    std::ptr::null(),
                    std::ptr::null(),
                    Retained::as_ptr(&attributes) as CFTypeRef,
                    &mut pool,
                );
                if status != 0 || pool.is_null() {
                    return None;
                }
                if pools.len() == MAX_POOLS {
                    let (_, oldest) = pools.remove(0);
                    CFRelease(oldest as CFTypeRef);
                }
                pools.push(((width, height), pool as usize));
                pool as usize
            },
        };
        let mut buffer = std::ptr::null_mut();
        let status = unsafe { CVPixelBufferPoolCreatePixelBuffer(std::ptr::null(), pool as *mut c_void, &mut buffer) };
        (status == 0 && !buffer.is_null()).then(|| Owned(buffer))
    }

    /// When GL cannot use the pixel buffer: upload what the blit wrote there through memory.
    unsafe fn upload_from_memory(buffer: &Owned, width: usize, height: usize, upload: Upload) {
        const READ_ONLY: u64 = 1;
        if CVPixelBufferLockBaseAddress(buffer.0, READ_ONLY) != 0 {
            return;
        }
        let base = CVPixelBufferGetBaseAddress(buffer.0) as *const u8;
        let stride = CVPixelBufferGetBytesPerRow(buffer.0);
        let mut pixels = vec![0u8; width * height * 4];
        if !base.is_null() {
            for row in 0..height {
                let source = std::slice::from_raw_parts(base.add(row * stride), width * 4);
                let target = &mut pixels[row * width * 4..(row + 1) * width * 4];
                for (to, from) in target.chunks_exact_mut(4).zip(source.chunks_exact(4)) {
                    to.copy_from_slice(&[from[2], from[1], from[0], from[3]]);
                }
            }
        }
        CVPixelBufferUnlockBaseAddress(buffer.0, READ_ONLY);
        let mut unpack_buffer = 0;
        if upload.webgl2 {
            gl_bindings::GetIntegerv(gl_bindings::PIXEL_UNPACK_BUFFER_BINDING, &mut unpack_buffer);
            gl_bindings::BindBuffer(gl_bindings::PIXEL_UNPACK_BUFFER, 0);
        }
        let mut alignment = 4;
        gl_bindings::GetIntegerv(gl_bindings::UNPACK_ALIGNMENT, &mut alignment);
        gl_bindings::PixelStorei(gl_bindings::UNPACK_ALIGNMENT, 4);
        let data = pixels.as_ptr() as *const c_void;
        match upload.allocate {
            Some(internal) => gl_bindings::TexImage2D(
                upload.target,
                upload.level,
                internal,
                width as i32,
                height as i32,
                0,
                upload.format,
                upload.type_,
                data,
            ),
            None => gl_bindings::TexSubImage2D(
                upload.target,
                upload.level,
                upload.x,
                upload.y,
                width as i32,
                height as i32,
                upload.format,
                upload.type_,
                data,
            ),
        }
        gl_bindings::PixelStorei(gl_bindings::UNPACK_ALIGNMENT, alignment);
        if unpack_buffer != 0 {
            gl_bindings::BindBuffer(gl_bindings::PIXEL_UNPACK_BUFFER, unpack_buffer as u32);
        }
    }

    pub(super) fn copy(canvas: &mut CanvasRenderingContext2D, state: &WebGLState, flip_y: bool, premultiply: bool, upload: Upload) -> bool {
        // A blit cannot flip or unpremultiply.
        if flip_y || !premultiply {
            return false;
        }
        // Asks the real context: a threaded canvas's own engine is its recorder's.
        let device = canvas.metal_device();
        if device == 0 {
            return false;
        }
        let (width, height) = canvas.get_context().dimensions();
        let (width, height) = (width as usize, height as usize);
        if width == 0 || height == 0 {
            return false;
        }
        let Some(cache) = metal_cache(device) else {
            return false;
        };
        let Some(buffer) = pixel_buffer(width, height) else {
            return false;
        };
        let mut metal_texture = std::ptr::null_mut();
        let status = unsafe {
            CVMetalTextureCacheCreateTextureFromImage(
                std::ptr::null(),
                cache as *mut c_void,
                buffer.0,
                std::ptr::null(),
                MTL_PIXEL_FORMAT_BGRA8_UNORM,
                width,
                height,
                0,
                &mut metal_texture,
            )
        };
        if status != 0 || metal_texture.is_null() {
            return false;
        }
        let metal_texture = Owned(metal_texture);

        let done = Done::default();
        let written = done.clone();
        canvas.post_to_pixels_source(move |context| {
            let metal_texture = metal_texture;
            let target = unsafe { CVMetalTextureGetTexture(metal_texture.0) };
            if !target.is_null() {
                context.copy_to_metal_texture(target, std::ptr::null(), 0, true);
            }
            written.set();
        });

        state.post(move |state| unsafe {
            let buffer = buffer;
            done.wait();
            state.make_current();
            let context: *mut AnyObject = objc2::msg_send![objc2::class!(EAGLContext), currentContext];
            if context.is_null() {
                upload_from_memory(&buffer, width, height, upload);
                return;
            }
            let mut gl_cache = std::ptr::null_mut();
            if CVOpenGLESTextureCacheCreate(std::ptr::null(), std::ptr::null(), context as *const c_void, std::ptr::null(), &mut gl_cache) != 0 {
                upload_from_memory(&buffer, width, height, upload);
                return;
            }
            let gl_cache = Owned(gl_cache);
            let mut bound = 0;
            gl_bindings::GetIntegerv(gl_bindings::TEXTURE_BINDING_2D, &mut bound);
            let mut texture = std::ptr::null_mut();
            let status = CVOpenGLESTextureCacheCreateTextureFromImage(
                std::ptr::null(),
                gl_cache.0,
                buffer.0,
                std::ptr::null(),
                gl_bindings::TEXTURE_2D,
                gl_bindings::RGBA as i32,
                width as i32,
                height as i32,
                GL_BGRA_EXT,
                gl_bindings::UNSIGNED_BYTE,
                0,
                &mut texture,
            );
            gl_bindings::BindTexture(gl_bindings::TEXTURE_2D, bound as u32);
            if status != 0 || texture.is_null() {
                upload_from_memory(&buffer, width, height, upload);
                return;
            }
            let texture = Owned(texture);
            copy_from(CVOpenGLESTextureGetName(texture.0), width as i32, height as i32, upload);
            drop(texture);
            drop(gl_cache);
        });
        true
    }
    /// Its GL objects go with the context.
    #[derive(Default)]
    pub(crate) struct Sources {
        /// Keyed by the EAGLContext, which the cache retains.
        gl_cache: Option<(usize, Owned)>,
    }

    impl std::fmt::Debug for Sources {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.debug_struct("Sources").field("gl_cache", &self.gl_cache.is_some()).finish()
        }
    }

    /// A GL view of `buffer` in the current EAGL context, and its cache.
    unsafe fn gl_texture(sources: &mut Sources, buffer: &Owned, width: usize, height: usize) -> Option<(Owned, *mut c_void)> {
        let context: *mut AnyObject = objc2::msg_send![objc2::class!(EAGLContext), currentContext];
        if context.is_null() {
            return None;
        }
        let cache = match &sources.gl_cache {
            Some((owner, cache)) if *owner == context as usize => cache.0,
            _ => {
                let mut cache = std::ptr::null_mut();
                if CVOpenGLESTextureCacheCreate(std::ptr::null(), std::ptr::null(), context as *const c_void, std::ptr::null(), &mut cache) != 0 {
                    return None;
                }
                sources.gl_cache = Some((context as usize, Owned(cache)));
                cache
            }
        };
        let mut texture = std::ptr::null_mut();
        let status = CVOpenGLESTextureCacheCreateTextureFromImage(
            std::ptr::null(),
            cache,
            buffer.0,
            std::ptr::null(),
            gl_bindings::TEXTURE_2D,
            gl_bindings::RGBA as i32,
            width as i32,
            height as i32,
            GL_BGRA_EXT,
            gl_bindings::UNSIGNED_BYTE,
            0,
            &mut texture,
        );
        (status == 0 && !texture.is_null()).then(|| (Owned(texture), cache))
    }

    /// On the WebGL thread: the drawing buffer in a pixel buffer, rows in GL order.
    unsafe fn copy_drawing_buffer(gl: &mut canvas_webgl::prelude::WebGLState, sources: &mut Sources) -> Option<(Owned, usize, usize, bool, bool)> {
        gl.make_current();
        let (width, height) = (gl.get_drawing_buffer_width(), gl.get_drawing_buffer_height());
        if width <= 0 || height <= 0 {
            return None;
        }
        let (width, height) = (width as usize, height as usize);
        let buffer = pixel_buffer(width, height)?;
        let (target, cache) = gl_texture(sources, &buffer, width, height)?;
        let webgl2 = gl.get_webgl_version() == canvas_webgl::prelude::WebGLVersion::V2;

        let (mut active, mut bound, mut framebuffer, mut read_framebuffer) = (0, 0, 0, 0);
        gl_bindings::GetIntegerv(gl_bindings::ACTIVE_TEXTURE, &mut active);
        gl_bindings::ActiveTexture(gl_bindings::TEXTURE0);
        gl_bindings::GetIntegerv(gl_bindings::TEXTURE_BINDING_2D, &mut bound);
        gl_bindings::GetIntegerv(gl_bindings::FRAMEBUFFER_BINDING, &mut framebuffer);
        if webgl2 {
            gl_bindings::GetIntegerv(gl_bindings::READ_FRAMEBUFFER_BINDING, &mut read_framebuffer);
        }

        gl_bindings::BindTexture(gl_bindings::TEXTURE_2D, CVOpenGLESTextureGetName(target.0));
        // Null binds the view's framebuffer on iOS.
        canvas_webgl::webgl::canvas_native_webgl_bind_frame_buffer(gl_bindings::FRAMEBUFFER, 0, gl);
        // ES2 has it, so WebGL1 contexts can use it too.
        gl_bindings::CopyTexSubImage2D(gl_bindings::TEXTURE_2D, 0, 0, 0, 0, 0, width as i32, height as i32);
        // Metal reads the surface next and does not wait for GL.
        gl_bindings::Finish();

        gl_bindings::BindFramebuffer(gl_bindings::FRAMEBUFFER, framebuffer as u32);
        if webgl2 {
            gl_bindings::BindFramebuffer(gl_bindings::READ_FRAMEBUFFER, read_framebuffer as u32);
        }
        gl_bindings::BindTexture(gl_bindings::TEXTURE_2D, bound as u32);
        gl_bindings::ActiveTexture(active as u32);
        drop(target);
        // Frees the texture just released.
        CVOpenGLESTextureCacheFlush(cache, 0);
        Some((buffer, width, height, gl.get_alpha(), gl.get_premultiplied_alpha()))
    }

    /// A pixel buffer and its Metal view, kept until the canvas's GPU has read them.
    struct MetalFrame {
        texture: Owned,
        _buffer: Owned,
    }

    /// Copied into an IOSurface pixel buffer the canvas draws as a Metal texture.
    pub(super) fn draw_webgl(canvas: &mut CanvasRenderingContext2D, state: &WebGLState, rects: Rects) -> bool {
        use skia_safe::gpu;
        let device = canvas.metal_device();
        if device == 0 {
            return false;
        }
        let Some(cache) = metal_cache(device) else {
            return false;
        };
        let Some((buffer, width, height, alpha, premultiplied)) = state.sync(|gl| unsafe { copy_drawing_buffer(gl, &mut state.canvas_sources.lock()) }) else {
            return false;
        };
        let mut metal_texture = std::ptr::null_mut();
        let status = unsafe {
            CVMetalTextureCacheCreateTextureFromImage(
                std::ptr::null(),
                cache as *mut c_void,
                buffer.0,
                std::ptr::null(),
                MTL_PIXEL_FORMAT_BGRA8_UNORM,
                width,
                height,
                0,
                &mut metal_texture,
            )
        };
        if status != 0 || metal_texture.is_null() {
            return false;
        }
        let frame = MetalFrame { texture: Owned(metal_texture), _buffer: buffer };
        let alpha_type = match (alpha, premultiplied) {
            (false, _) => skia_safe::AlphaType::Opaque,
            (true, true) => skia_safe::AlphaType::Premul,
            (true, false) => skia_safe::AlphaType::Unpremul,
        };
        let (w, h) = (width as i32, height as i32);
        let make: canvas_2d::context::recording::ExternalImage = Box::new(move |context: &mut canvas_2d::context::Context| {
            let frame = frame;
            let target = unsafe { CVMetalTextureGetTexture(frame.texture.0) };
            if target.is_null() {
                return None;
            }
            let info = unsafe { gpu::mtl::TextureInfo::new(target as gpu::mtl::Handle) };
            let texture = unsafe { gpu::backend_textures::make_mtl((w, h), gpu::Mipmapped::No, &info, "") };
            // Bottom-left: the rows are in GL order.
            let image = skia_safe::Image::from_texture(
                context.gpu_context()?,
                &texture,
                gpu::SurfaceOrigin::BottomLeft,
                skia_safe::ColorType::BGRA8888,
                alpha_type,
                None,
            )?;
            let release: canvas_2d::context::recording::ExternalRelease = Box::new(move |context: &mut canvas_2d::context::Context| {
                // The pool may hand the buffer out again once it is released.
                if let Some(gpu) = context.gpu_context() {
                    gpu.flush_submit_and_sync_cpu();
                }
                drop(frame);
            });
            Some((image, release))
        });
        let ((sx, sy, sw, sh), (dx, dy, dw, dh)) = rects(width as f32, height as f32);
        canvas.get_context_mut().draw_external_image(
            w,
            h,
            skia_safe::Rect::from_xywh(sx, sy, sw, sh),
            skia_safe::Rect::from_xywh(dx, dy, dw, dh),
            make,
        );
        true
    }
}

#[cfg(all(feature = "gl", feature = "metal", any(target_os = "ios", target_os = "tvos"), not(target_abi = "macabi")))]
pub(crate) use platform::Sources;

#[cfg(not(any(
    target_os = "linux",
    target_os = "android",
    all(target_os = "windows", feature = "d3d"),
    all(feature = "gl", feature = "metal", any(target_os = "ios", target_os = "tvos"), not(target_abi = "macabi"))
)))]
mod platform {
    use super::*;

    pub(super) const SUPPORTED: bool = false;

    pub(super) fn draw_webgl(_canvas: &mut CanvasRenderingContext2D, _state: &WebGLState, _rects: Rects) -> bool {
        false
    }

    pub(super) fn copy(_canvas: &mut CanvasRenderingContext2D, _state: &WebGLState, _flip_y: bool, _premultiply: bool, _upload: Upload) -> bool {
        false
    }
}
