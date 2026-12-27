//! Opaque framebuffers: what an immersive session's XRWebGLLayer renders into. The runtime's
//! swapchain image is attached for the length of one XR frame.

use crate::prelude::{ObjectKind, WebGLState, WebGLVersion};
#[cfg(target_os = "windows")]
use std::collections::HashMap;
#[cfg(target_os = "windows")]
use std::rc::Rc;

const FRAMEBUFFER_SRGB_EXT: u32 = 0x8DB9;
const MAX_SAMPLES_EXT: u32 = 0x8D57;
const SAMPLES: i32 = 4;

#[derive(Clone, Copy, Debug, Default)]
pub struct XrFramebufferOptions {
    pub width: u32,
    pub height: u32,
    pub depth: bool,
    pub stencil: bool,
    pub antialias: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Multisample {
    #[default]
    None,
    /// EXT_multisampled_render_to_texture: the driver resolves into the texture itself.
    Implicit(i32),
    /// A multisampled renderbuffer, blitted into the texture when the frame ends.
    Blit(i32),
}

#[derive(Clone, Default)]
pub struct XrFramebuffer {
    options: XrFramebufferOptions,
    pub active: bool,
    pub color_texture: u32,
    owns_color_texture: bool,
    framebuffer: u32,
    resolve_framebuffer: u32,
    color_renderbuffer: u32,
    color_format: u32,
    depth_stencil: u32,
    multisample: Multisample,
    #[cfg(target_os = "windows")]
    d3d11_images: HashMap<usize, (Rc<canvas_core::gpu::gl::D3D11TextureImage>, u32)>,
}

impl std::fmt::Debug for XrFramebuffer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("XrFramebuffer")
            .field("options", &self.options)
            .field("active", &self.active)
            .field("color_texture", &self.color_texture)
            .field("multisample", &self.multisample)
            .finish()
    }
}

/// The framebuffer, texture and renderbuffer bindings, put back on drop.
struct SavedBindings {
    webgl2: bool,
    draw: i32,
    read: i32,
    texture: i32,
    renderbuffer: i32,
}

impl SavedBindings {
    unsafe fn new(webgl2: bool) -> Self {
        let mut saved = Self {
            webgl2,
            draw: 0,
            read: 0,
            texture: 0,
            renderbuffer: 0,
        };
        gl_bindings::GetIntegerv(gl_bindings::FRAMEBUFFER_BINDING, &mut saved.draw);
        if webgl2 {
            gl_bindings::GetIntegerv(gl_bindings::READ_FRAMEBUFFER_BINDING, &mut saved.read);
        }
        gl_bindings::GetIntegerv(gl_bindings::TEXTURE_BINDING_2D, &mut saved.texture);
        gl_bindings::GetIntegerv(gl_bindings::RENDERBUFFER_BINDING, &mut saved.renderbuffer);
        saved
    }
}

impl Drop for SavedBindings {
    fn drop(&mut self) {
        unsafe {
            gl_bindings::BindFramebuffer(gl_bindings::FRAMEBUFFER, self.draw as u32);
            if self.webgl2 && self.read != self.draw {
                gl_bindings::BindFramebuffer(gl_bindings::READ_FRAMEBUFFER, self.read as u32);
            }
            gl_bindings::BindTexture(gl_bindings::TEXTURE_2D, self.texture as u32);
            gl_bindings::BindRenderbuffer(gl_bindings::RENDERBUFFER, self.renderbuffer as u32);
        }
    }
}

pub(crate) fn extension(name: &str) -> bool {
    // ANGLE's extensions are off until asked for.
    #[cfg(target_os = "windows")]
    return crate::angle::enable_gl_extension(name);
    #[cfg(not(target_os = "windows"))]
    unsafe {
        let list = gl_bindings::GetString(gl_bindings::EXTENSIONS);
        !list.is_null()
            && std::ffi::CStr::from_ptr(list as *const _)
                .to_string_lossy()
                .split(' ')
                .any(|extension| extension == name)
    }
}

fn gl_ready(state: &WebGLState) -> bool {
    state.make_current() && gl_bindings::GenFramebuffers::is_loaded()
}

unsafe fn new_texture() -> u32 {
    let mut texture = 0;
    gl_bindings::GenTextures(1, &mut texture);
    gl_bindings::BindTexture(gl_bindings::TEXTURE_2D, texture);
    for (pname, value) in [
        (gl_bindings::TEXTURE_MIN_FILTER, gl_bindings::LINEAR),
        (gl_bindings::TEXTURE_MAG_FILTER, gl_bindings::LINEAR),
        (gl_bindings::TEXTURE_WRAP_S, gl_bindings::CLAMP_TO_EDGE),
        (gl_bindings::TEXTURE_WRAP_T, gl_bindings::CLAMP_TO_EDGE),
    ] {
        gl_bindings::TexParameteri(gl_bindings::TEXTURE_2D, pname, value as i32);
    }
    texture
}

unsafe fn delete_renderbuffer(renderbuffer: &mut u32) {
    if *renderbuffer != 0 {
        gl_bindings::DeleteRenderbuffers(1, renderbuffer);
        *renderbuffer = 0;
    }
}

impl XrFramebuffer {
    fn size(&self) -> (i32, i32) {
        (self.options.width as i32, self.options.height as i32)
    }

    unsafe fn choose_multisample(&self, webgl2: bool) -> Multisample {
        if !self.options.antialias {
            return Multisample::None;
        }
        let mut max = 0;
        if extension("GL_EXT_multisampled_render_to_texture")
            && gl_bindings::FramebufferTexture2DMultisampleEXT::is_loaded()
        {
            gl_bindings::GetIntegerv(MAX_SAMPLES_EXT, &mut max);
            if max > 1 {
                return Multisample::Implicit(max.min(SAMPLES));
            }
        }
        if webgl2 {
            gl_bindings::GetIntegerv(gl_bindings::MAX_SAMPLES, &mut max);
            if max > 1 {
                return Multisample::Blit(max.min(SAMPLES));
            }
        }
        Multisample::None
    }

    unsafe fn renderbuffer_storage(&self, format: u32) {
        let (width, height) = self.size();
        match self.multisample {
            Multisample::None => {
                gl_bindings::RenderbufferStorage(gl_bindings::RENDERBUFFER, format, width, height)
            }
            Multisample::Implicit(samples) => gl_bindings::RenderbufferStorageMultisampleEXT(
                gl_bindings::RENDERBUFFER,
                samples,
                format,
                width,
                height,
            ),
            Multisample::Blit(samples) => gl_bindings::RenderbufferStorageMultisample(
                gl_bindings::RENDERBUFFER,
                samples,
                format,
                width,
                height,
            ),
        }
    }

    /// Makes the GL objects. Whatever was bound must have been saved.
    unsafe fn allocate(&mut self, webgl2: bool) {
        self.multisample = self.choose_multisample(webgl2);
        gl_bindings::GenFramebuffers(1, &mut self.framebuffer);
        if matches!(self.multisample, Multisample::Blit(_)) {
            gl_bindings::GenFramebuffers(1, &mut self.resolve_framebuffer);
        }
        gl_bindings::BindFramebuffer(gl_bindings::FRAMEBUFFER, self.framebuffer);

        let XrFramebufferOptions { depth, stencil, .. } = self.options;
        let packed = webgl2 || (depth && stencil) || extension("GL_OES_packed_depth_stencil");
        let format = match (depth, stencil) {
            (false, false) => return,
            (true, false) if webgl2 => gl_bindings::DEPTH_COMPONENT24,
            (true, false) => gl_bindings::DEPTH_COMPONENT16,
            // Stencil on its own is often unrenderable.
            (_, true) if packed => gl_bindings::DEPTH24_STENCIL8,
            (_, true) => gl_bindings::STENCIL_INDEX8,
        };
        gl_bindings::GenRenderbuffers(1, &mut self.depth_stencil);
        gl_bindings::BindRenderbuffer(gl_bindings::RENDERBUFFER, self.depth_stencil);
        self.renderbuffer_storage(format);
        // Both points rather than DEPTH_STENCIL_ATTACHMENT, which ES 2 lacks.
        for (wanted, attachment) in [
            (depth, gl_bindings::DEPTH_ATTACHMENT),
            (stencil, gl_bindings::STENCIL_ATTACHMENT),
        ] {
            if wanted {
                gl_bindings::FramebufferRenderbuffer(
                    gl_bindings::FRAMEBUFFER,
                    attachment,
                    gl_bindings::RENDERBUFFER,
                    self.depth_stencil,
                );
            }
        }
    }

    unsafe fn allocate_color_texture(&mut self, webgl2: bool) {
        let (width, height) = self.size();
        self.color_texture = new_texture();
        self.owns_color_texture = true;
        let format = if webgl2 {
            gl_bindings::RGBA8
        } else {
            gl_bindings::RGBA
        };
        gl_bindings::TexImage2D(
            gl_bindings::TEXTURE_2D,
            0,
            format as i32,
            width,
            height,
            0,
            gl_bindings::RGBA,
            gl_bindings::UNSIGNED_BYTE,
            std::ptr::null(),
        );
    }

    unsafe fn attach_color(&mut self) {
        let texture = self.color_texture;
        match self.multisample {
            Multisample::None => {
                gl_bindings::BindFramebuffer(gl_bindings::FRAMEBUFFER, self.framebuffer);
                gl_bindings::FramebufferTexture2D(
                    gl_bindings::FRAMEBUFFER,
                    gl_bindings::COLOR_ATTACHMENT0,
                    gl_bindings::TEXTURE_2D,
                    texture,
                    0,
                );
            }
            Multisample::Implicit(samples) => {
                gl_bindings::BindFramebuffer(gl_bindings::FRAMEBUFFER, self.framebuffer);
                gl_bindings::FramebufferTexture2DMultisampleEXT(
                    gl_bindings::FRAMEBUFFER,
                    gl_bindings::COLOR_ATTACHMENT0,
                    gl_bindings::TEXTURE_2D,
                    texture,
                    0,
                    samples,
                );
            }
            Multisample::Blit(_) => {
                gl_bindings::BindFramebuffer(gl_bindings::FRAMEBUFFER, self.resolve_framebuffer);
                gl_bindings::FramebufferTexture2D(
                    gl_bindings::FRAMEBUFFER,
                    gl_bindings::COLOR_ATTACHMENT0,
                    gl_bindings::TEXTURE_2D,
                    texture,
                    0,
                );
                // A resolve needs the same format on both sides.
                let mut encoding = 0;
                gl_bindings::GetFramebufferAttachmentParameteriv(
                    gl_bindings::FRAMEBUFFER,
                    gl_bindings::COLOR_ATTACHMENT0,
                    gl_bindings::FRAMEBUFFER_ATTACHMENT_COLOR_ENCODING,
                    &mut encoding,
                );
                let format = if encoding as u32 == gl_bindings::SRGB {
                    gl_bindings::SRGB8_ALPHA8
                } else {
                    gl_bindings::RGBA8
                };
                if format == self.color_format {
                    return;
                }
                self.color_format = format;
                delete_renderbuffer(&mut self.color_renderbuffer);
                gl_bindings::GenRenderbuffers(1, &mut self.color_renderbuffer);
                gl_bindings::BindRenderbuffer(gl_bindings::RENDERBUFFER, self.color_renderbuffer);
                self.renderbuffer_storage(format);
                gl_bindings::BindFramebuffer(gl_bindings::FRAMEBUFFER, self.framebuffer);
                gl_bindings::FramebufferRenderbuffer(
                    gl_bindings::FRAMEBUFFER,
                    gl_bindings::COLOR_ATTACHMENT0,
                    gl_bindings::RENDERBUFFER,
                    self.color_renderbuffer,
                );
            }
        }
    }

    unsafe fn clear(&self) {
        gl_bindings::BindFramebuffer(gl_bindings::FRAMEBUFFER, self.framebuffer);
        gl_bindings::Disable(gl_bindings::SCISSOR_TEST);
        gl_bindings::ColorMask(1, 1, 1, 1);
        gl_bindings::ClearColor(0., 0., 0., 0.);
        let mut mask = gl_bindings::COLOR_BUFFER_BIT;
        if self.options.depth {
            gl_bindings::DepthMask(1);
            gl_bindings::ClearDepthf(1.);
            mask |= gl_bindings::DEPTH_BUFFER_BIT;
        }
        if self.options.stencil {
            gl_bindings::StencilMaskSeparate(gl_bindings::FRONT, 0xFFFFFFFF);
            gl_bindings::ClearStencil(0);
            mask |= gl_bindings::STENCIL_BUFFER_BIT;
        }
        gl_bindings::Clear(mask);
    }

    /// Finishes the image, and tells tiled GPUs that depth need not be written out.
    unsafe fn resolve(&self, webgl2: bool, scissor: bool) {
        if matches!(self.multisample, Multisample::Blit(_)) {
            let (width, height) = self.size();
            gl_bindings::BindFramebuffer(gl_bindings::READ_FRAMEBUFFER, self.framebuffer);
            gl_bindings::BindFramebuffer(gl_bindings::DRAW_FRAMEBUFFER, self.resolve_framebuffer);
            gl_bindings::Disable(gl_bindings::SCISSOR_TEST);
            gl_bindings::BlitFramebuffer(
                0,
                0,
                width,
                height,
                0,
                0,
                width,
                height,
                gl_bindings::COLOR_BUFFER_BIT,
                gl_bindings::NEAREST,
            );
            if scissor {
                gl_bindings::Enable(gl_bindings::SCISSOR_TEST);
            }
        }
        if webgl2 {
            let mut attachments = Vec::with_capacity(3);
            if self.options.depth {
                attachments.push(gl_bindings::DEPTH_ATTACHMENT);
            }
            if self.options.stencil {
                attachments.push(gl_bindings::STENCIL_ATTACHMENT);
            }
            if self.resolve_framebuffer != 0 {
                attachments.push(gl_bindings::COLOR_ATTACHMENT0);
            }
            gl_bindings::BindFramebuffer(gl_bindings::FRAMEBUFFER, self.framebuffer);
            gl_bindings::InvalidateFramebuffer(
                gl_bindings::FRAMEBUFFER,
                attachments.len() as i32,
                attachments.as_ptr(),
            );
        }
    }

    unsafe fn delete(&mut self) {
        for framebuffer in [&self.framebuffer, &self.resolve_framebuffer] {
            if *framebuffer != 0 {
                gl_bindings::DeleteFramebuffers(1, framebuffer);
            }
        }
        delete_renderbuffer(&mut self.color_renderbuffer);
        delete_renderbuffer(&mut self.depth_stencil);
        if self.owns_color_texture {
            gl_bindings::DeleteTextures(1, &self.color_texture);
        }
        #[cfg(target_os = "windows")]
        for (_, texture) in self.d3d11_images.values() {
            gl_bindings::DeleteTextures(1, texture);
        }
    }
}

/// Which framebuffer objects JS has bound, by id, and the opaque ones among them.
#[derive(Clone, Debug, Default)]
pub(crate) struct XrFramebuffers {
    opaque: rustc_hash::FxHashMap<u32, XrFramebuffer>,
    draw: u32,
    read: u32,
    srgb_control: Option<bool>,
}

impl WebGLState {
    pub fn set_xr_compatible(&mut self, compatible: bool) {
        self.get_attributes_mut().set_xr_compatible(compatible);
    }

    pub fn is_xr_framebuffer(&self, id: u32) -> bool {
        self.xr().opaque.contains_key(&id)
    }

    /// Whether JS may bind framebuffer `id`: an opaque one only during its session's frame.
    pub(crate) fn can_bind_framebuffer(&self, id: u32) -> bool {
        self.xr().opaque.get(&id).map_or(true, |fb| fb.active)
    }

    pub fn is_xr_framebuffer_bound(&self, target: u32) -> bool {
        let xr = self.xr();
        // Nothing to look up unless the app uses XR.
        !xr.opaque.is_empty()
            && xr.opaque.contains_key(match target {
                gl_bindings::READ_FRAMEBUFFER => &xr.read,
                _ => &xr.draw,
            })
    }

    pub(crate) fn set_bound_framebuffer(&mut self, target: u32, id: u32) {
        let was_opaque = self.is_xr_framebuffer_bound(gl_bindings::DRAW_FRAMEBUFFER);
        {
            let mut xr = self.xr_mut();
            if target != gl_bindings::READ_FRAMEBUFFER {
                xr.draw = id;
            }
            if target != gl_bindings::DRAW_FRAMEBUFFER {
                xr.read = id;
            }
        }
        let opaque = self.is_xr_framebuffer_bound(gl_bindings::DRAW_FRAMEBUFFER);
        if opaque != was_opaque {
            self.set_srgb_encoding(!opaque);
        }
    }

    #[cfg(any(target_os = "ios", target_os = "visionos", target_os = "tvos"))]
    pub(crate) fn is_default_framebuffer_bound(&self, target: u32) -> bool {
        let xr = self.xr();
        match target {
            gl_bindings::READ_FRAMEBUFFER => xr.read == 0,
            _ => xr.draw == 0,
        }
    }

    pub(crate) fn forget_bound_framebuffer(&mut self, id: u32) {
        let (draw, read) = {
            let xr = self.xr();
            (xr.draw == id, xr.read == id)
        };
        if draw {
            self.set_bound_framebuffer(gl_bindings::DRAW_FRAMEBUFFER, 0);
        }
        if read {
            self.set_bound_framebuffer(gl_bindings::READ_FRAMEBUFFER, 0);
        }
    }

    /// Apps write colours to an opaque framebuffer already encoded, as they do to a canvas; an
    /// sRGB swapchain image must not encode them again.
    fn set_srgb_encoding(&mut self, enabled: bool) {
        if !gl_ready(self) {
            return;
        }
        let known = self.xr().srgb_control;
        let supported = known.unwrap_or_else(|| extension("GL_EXT_sRGB_write_control"));
        self.xr_mut().srgb_control = Some(supported);
        if supported {
            unsafe {
                if enabled {
                    gl_bindings::Enable(FRAMEBUFFER_SRGB_EXT);
                } else {
                    gl_bindings::Disable(FRAMEBUFFER_SRGB_EXT);
                }
            }
        }
    }

    pub fn create_xr_framebuffer(&mut self, id: u32, mut options: XrFramebufferOptions) {
        options.width = options.width.max(1);
        options.height = options.height.max(1);
        let mut framebuffer = XrFramebuffer {
            options,
            ..Default::default()
        };
        if gl_ready(self) {
            let webgl2 = self.get_webgl_version() == WebGLVersion::V2;
            unsafe {
                let _saved = SavedBindings::new(webgl2);
                framebuffer.allocate(webgl2);
            }
            self.add_object(ObjectKind::Framebuffer, id, framebuffer.framebuffer);
        }
        self.xr_mut().opaque.insert(id, framebuffer);
    }

    /// Attaches this frame's swapchain image, a GL texture.
    pub fn attach_xr_color_texture(&mut self, id: u32, texture: u32) {
        let Some(mut framebuffer) = self.xr_mut().opaque.remove(&id) else {
            return;
        };
        if gl_ready(self) {
            let webgl2 = self.get_webgl_version() == WebGLVersion::V2;
            unsafe {
                let _saved = SavedBindings::new(webgl2);
                if framebuffer.owns_color_texture {
                    gl_bindings::DeleteTextures(1, &framebuffer.color_texture);
                    framebuffer.owns_color_texture = false;
                }
                framebuffer.color_texture = texture;
                framebuffer.attach_color();
            }
        } else {
            framebuffer.color_texture = texture;
        }
        self.xr_mut().opaque.insert(id, framebuffer);
    }

    /// `attach_xr_color_texture` for a swapchain of `ID3D11Texture2D`s, on ANGLE's own device.
    #[cfg(target_os = "windows")]
    pub fn attach_xr_d3d11_texture(&mut self, id: u32, texture: usize) {
        if texture == 0 || !gl_ready(self) {
            return;
        }
        let known = {
            let xr = self.xr();
            let Some(framebuffer) = xr.opaque.get(&id) else {
                return;
            };
            framebuffer.d3d11_images.get(&texture).map(|(_, gl)| *gl)
        };
        let gl = known.or_else(|| {
            let image = unsafe { canvas_core::gpu::gl::D3D11TextureImage::from_raw(texture as _) }?;
            let gl = unsafe {
                let _saved = SavedBindings::new(self.get_webgl_version() == WebGLVersion::V2);
                new_texture()
            };
            if !image.attach(gl) {
                unsafe { gl_bindings::DeleteTextures(1, &gl) };
                return None;
            }
            let mut xr = self.xr_mut();
            xr.opaque
                .get_mut(&id)?
                .d3d11_images
                .insert(texture, (Rc::new(image), gl));
            Some(gl)
        });
        if let Some(gl) = gl {
            self.attach_xr_color_texture(id, gl);
        }
    }

    /// Opens or closes `id` for the length of a frame: cleared as it opens, resolved and unbound
    /// as it closes.
    pub fn set_xr_framebuffer_active(&mut self, id: u32, active: bool) {
        let Some(mut framebuffer) = self.xr_mut().opaque.remove(&id) else {
            return;
        };
        let was_active = std::mem::replace(&mut framebuffer.active, active);
        let webgl2 = self.get_webgl_version() == WebGLVersion::V2;
        let ready = framebuffer.framebuffer != 0 && gl_ready(self);
        if ready && active && !was_active {
            unsafe {
                let _saved = SavedBindings::new(webgl2);
                if framebuffer.color_texture == 0 {
                    framebuffer.allocate_color_texture(webgl2);
                    framebuffer.attach_color();
                }
                framebuffer.clear();
            }
            crate::webgl::restore_state_after_clear(self);
        }
        let (draw, read) = {
            let xr = self.xr();
            (xr.draw == id, xr.read == id)
        };
        let scissor = self.get_scissor_enabled();
        self.xr_mut().opaque.insert(id, framebuffer);
        if active || !was_active {
            return;
        }
        // Unbound first: that turns sRGB encoding back on, which the resolve needs.
        match (draw, read) {
            (true, true) => self.bind_default_framebuffer(gl_bindings::FRAMEBUFFER),
            (true, false) => self.bind_default_framebuffer(gl_bindings::DRAW_FRAMEBUFFER),
            (false, true) => self.bind_default_framebuffer(gl_bindings::READ_FRAMEBUFFER),
            _ => {}
        }
        if ready {
            unsafe {
                let _saved = SavedBindings::new(webgl2);
                if let Some(framebuffer) = self.xr().opaque.get(&id) {
                    framebuffer.resolve(webgl2, scissor);
                }
            }
        }
    }

    fn bind_default_framebuffer(&mut self, target: u32) {
        crate::webgl::canvas_native_webgl_bind_frame_buffer(target, 0, self);
    }

    pub fn destroy_xr_framebuffer(&mut self, id: u32) {
        self.forget_bound_framebuffer(id);
        let framebuffer = self.xr_mut().opaque.remove(&id);
        self.remove_object(ObjectKind::Framebuffer, id);
        if let Some(mut framebuffer) = framebuffer {
            if framebuffer.framebuffer != 0 && gl_ready(self) {
                unsafe { framebuffer.delete() };
            }
        }
    }

    pub(crate) fn destroy_xr_framebuffers(&mut self) {
        let ids: Vec<u32> = self.xr().opaque.keys().copied().collect();
        for id in ids {
            self.destroy_xr_framebuffer(id);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::webgl::{
        canvas_native_webgl_bind_frame_buffer, canvas_native_webgl_delete_framebuffer,
        canvas_native_webgl_framebuffer_renderbuffer, canvas_native_webgl_framebuffer_texture2d,
        canvas_native_webgl_get_error,
    };
    use crate::webgl2::canvas_native_webgl2_framebuffer_texture_layer;
    use gl_bindings::{FRAMEBUFFER, INVALID_OPERATION, NO_ERROR};

    const ID: u32 = 5;

    fn state_with_framebuffer() -> WebGLState {
        let mut state = WebGLState::detached(WebGLVersion::V2);
        state.create_xr_framebuffer(
            ID,
            XrFramebufferOptions {
                width: 1024,
                height: 512,
                depth: true,
                ..Default::default()
            },
        );
        // No GL here to name it.
        state.add_object(ObjectKind::Framebuffer, ID, 50);
        state
    }

    #[test]
    fn xr_compatible_can_change_after_creation() {
        let mut state = state_with_framebuffer();
        assert!(!state.get_context_attributes().get_xr_compatible());
        state.set_xr_compatible(true);
        assert!(state.get_context_attributes().get_xr_compatible());
    }

    #[test]
    fn deleting_an_opaque_framebuffer_is_invalid() {
        let mut state = state_with_framebuffer();
        canvas_native_webgl_delete_framebuffer(ID, &mut state);
        assert_eq!(canvas_native_webgl_get_error(&mut state), INVALID_OPERATION);
        assert!(state.is_xr_framebuffer(ID));
        assert!(state.object_name(ObjectKind::Framebuffer, ID).is_some());

        state.destroy_xr_framebuffer(ID);
        assert!(!state.is_xr_framebuffer(ID));
        assert!(state.object_name(ObjectKind::Framebuffer, ID).is_none());
    }

    #[test]
    fn it_binds_only_during_a_frame() {
        let mut state = state_with_framebuffer();
        canvas_native_webgl_bind_frame_buffer(FRAMEBUFFER, ID, &mut state);
        assert_eq!(canvas_native_webgl_get_error(&mut state), INVALID_OPERATION);
        assert!(!state.is_xr_framebuffer_bound(FRAMEBUFFER));

        state.set_xr_framebuffer_active(ID, true);
        canvas_native_webgl_bind_frame_buffer(FRAMEBUFFER, ID, &mut state);
        assert_eq!(state.take_webgl_error(), NO_ERROR);
        assert!(state.is_xr_framebuffer_bound(FRAMEBUFFER));
        assert!(state.is_xr_framebuffer_bound(gl_bindings::READ_FRAMEBUFFER));

        state.set_xr_framebuffer_active(ID, false);
        assert!(!state.is_xr_framebuffer_bound(FRAMEBUFFER));
        assert!(!state.is_xr_framebuffer_bound(gl_bindings::READ_FRAMEBUFFER));
        canvas_native_webgl_bind_frame_buffer(FRAMEBUFFER, ID, &mut state);
        assert_eq!(canvas_native_webgl_get_error(&mut state), INVALID_OPERATION);
    }

    #[test]
    fn its_attachments_cannot_be_changed() {
        let mut state = state_with_framebuffer();
        state.add_object(ObjectKind::Texture, 7, 70);
        state.add_object(ObjectKind::Renderbuffer, 8, 80);
        state.set_xr_framebuffer_active(ID, true);
        canvas_native_webgl_bind_frame_buffer(FRAMEBUFFER, ID, &mut state);

        canvas_native_webgl_framebuffer_texture2d(
            FRAMEBUFFER,
            gl_bindings::COLOR_ATTACHMENT0,
            gl_bindings::TEXTURE_2D,
            7,
            0,
            &mut state,
        );
        assert_eq!(canvas_native_webgl_get_error(&mut state), INVALID_OPERATION);
        canvas_native_webgl_framebuffer_renderbuffer(
            gl_bindings::DRAW_FRAMEBUFFER,
            gl_bindings::DEPTH_ATTACHMENT,
            gl_bindings::RENDERBUFFER,
            8,
            &mut state,
        );
        assert_eq!(canvas_native_webgl_get_error(&mut state), INVALID_OPERATION);
        canvas_native_webgl2_framebuffer_texture_layer(
            gl_bindings::READ_FRAMEBUFFER,
            gl_bindings::COLOR_ATTACHMENT0,
            7,
            0,
            0,
            &mut state,
        );
        assert_eq!(canvas_native_webgl_get_error(&mut state), INVALID_OPERATION);
    }
}
