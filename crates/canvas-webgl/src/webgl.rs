#![allow(dead_code)]
#![allow(non_upper_case_globals)]

use canvas_core::context_attributes::ContextAttributes;
use canvas_core::image_asset::ImageAsset;
use std::ffi::{CStr, CString};
use std::os::raw::{c_char, c_uchar, c_void};

use crate::prelude::*;
use crate::utils;
use crate::utils::gl::bytes_per_pixel;

pub fn canvas_native_webgl_resized(state: &mut WebGLState) {
    state.resized();
}

pub fn canvas_native_webgl_active_texture(texture: u32, state: &mut WebGLState) {
    state.make_current();
    unsafe {
        gl_bindings::ActiveTexture(texture);
    }
}

pub fn canvas_native_webgl_attach_shader(program: u32, shader: u32, state: &mut WebGLState) {
    let Some(program) = state.object(ObjectKind::Program, program) else {
        return;
    };
    let Some(shader) = state.object(ObjectKind::Shader, shader) else {
        return;
    };
    state.make_current();
    unsafe {
        gl_bindings::AttachShader(program, shader);
    }
}

pub fn canvas_native_webgl_bind_attrib_location(
    program: u32,
    index: u32,
    name: &str,
    state: &mut WebGLState,
) {
    let Some(program) = state.object(ObjectKind::Program, program) else {
        return;
    };
    state.make_current();
    let name = CString::new(name).unwrap();
    unsafe {
        gl_bindings::BindAttribLocation(program, index, name.as_ptr());
    }
}

pub fn canvas_native_webgl_bind_buffer(target: u32, buffer: u32, state: &mut WebGLState) {
    let Some(buffer) = state.object(ObjectKind::Buffer, buffer) else {
        return;
    };
    state.make_current();
    unsafe {
        gl_bindings::BindBuffer(target, buffer);
    }
}

#[cfg(not(any(target_os = "ios", target_os = "visionos", target_os = "tvos")))]
pub fn canvas_native_webgl_bind_frame_buffer(
    target: u32,
    framebuffer: u32,
    state: &mut WebGLState,
) {
    if !state.can_bind_framebuffer(framebuffer) {
        state.set_webgl_error(gl_bindings::INVALID_OPERATION);
        return;
    }
    let id = framebuffer;
    let Some(framebuffer) = state.object(ObjectKind::Framebuffer, framebuffer) else {
        return;
    };
    state.set_bound_framebuffer(target, id);
    if !state.make_current() {
        return;
    }
    unsafe {
        gl_bindings::BindFramebuffer(target, framebuffer);
    }
}

#[cfg(any(target_os = "ios", target_os = "visionos", target_os = "tvos"))]
pub fn canvas_native_webgl_bind_frame_buffer(
    target: u32,
    framebuffer: u32,
    state: &mut WebGLState,
) {
    if !state.can_bind_framebuffer(framebuffer) {
        state.set_webgl_error(gl_bindings::INVALID_OPERATION);
        return;
    }
    let id = framebuffer;
    let Some(framebuffer) = state.object(ObjectKind::Framebuffer, framebuffer) else {
        return;
    };
    state.set_bound_framebuffer(target, id);
    if !state.make_current() {
        return;
    }
    // will bind to default buffer
    if framebuffer == 0 {
        state.context.bind_drawable_to(target);
        return;
    }
    unsafe {
        gl_bindings::BindFramebuffer(target, framebuffer);
    }
}

/// Maps BACK, COLOR, DEPTH and STENCIL to attachments: the iOS canvas is a framebuffer object.
#[cfg(any(target_os = "ios", target_os = "visionos", target_os = "tvos"))]
pub(crate) fn attachment_name(target: u32, name: u32, state: &WebGLState) -> u32 {
    if !state.is_default_framebuffer_bound(target) {
        return name;
    }
    match name {
        gl_bindings::BACK | gl_bindings::COLOR => gl_bindings::COLOR_ATTACHMENT0,
        gl_bindings::DEPTH => gl_bindings::DEPTH_ATTACHMENT,
        gl_bindings::STENCIL => gl_bindings::STENCIL_ATTACHMENT,
        name => name,
    }
}

#[cfg(not(any(target_os = "ios", target_os = "visionos", target_os = "tvos")))]
pub(crate) fn attachment_name(_target: u32, name: u32, _state: &WebGLState) -> u32 {
    name
}

pub fn canvas_native_webgl_bind_render_buffer(
    target: u32,
    renderbuffer: u32,
    state: &mut WebGLState,
) {
    let Some(renderbuffer) = state.object(ObjectKind::Renderbuffer, renderbuffer) else {
        return;
    };
    state.make_current();
    unsafe {
        gl_bindings::BindRenderbuffer(target, renderbuffer);
    }
}

pub fn canvas_native_webgl_bind_texture(target: u32, texture: u32, state: &mut WebGLState) {
    let Some(texture) = state.object(ObjectKind::Texture, texture) else {
        return;
    };
    state.make_current();
    unsafe {
        gl_bindings::BindTexture(target, texture);
    }
}

pub fn canvas_native_webgl_blend_color(
    red: f32,
    green: f32,
    blue: f32,
    alpha: f32,
    state: &mut WebGLState,
) {
    state.make_current();
    unsafe {
        gl_bindings::BlendColor(red, green, blue, alpha);
    }
}

pub fn canvas_native_webgl_blend_equation_separate(
    mode_rgb: u32,
    mode_alpha: u32,
    state: &mut WebGLState,
) {
    state.make_current();
    unsafe {
        gl_bindings::BlendEquationSeparate(mode_rgb, mode_alpha);
    }
}

pub fn canvas_native_webgl_blend_equation(mode: u32, state: &mut WebGLState) {
    state.make_current();
    unsafe {
        gl_bindings::BlendEquation(mode);
    }
}

pub fn canvas_native_webgl_blend_func_separate(
    src_rgb: u32,
    dst_rgb: u32,
    src_alpha: u32,
    dst_alpha: u32,
    state: &mut WebGLState,
) {
    state.make_current();
    unsafe {
        gl_bindings::BlendFuncSeparate(src_rgb, dst_rgb, src_alpha, dst_alpha);
    }
}

pub fn canvas_native_webgl_blend_func(sfactor: u32, dfactor: u32, state: &mut WebGLState) {
    state.make_current();
    unsafe {
        gl_bindings::BlendFunc(sfactor, dfactor);
    }
}

pub fn canvas_native_webgl_buffer_data(
    target: u32,
    src_data: &[u8],
    usage: u32,
    state: &mut WebGLState,
) {
    state.make_current();
    unsafe {
        gl_bindings::BufferData(
            target,
            src_data.len().try_into().unwrap(),
            src_data.as_ptr() as *const c_void,
            usage,
        );
    }
}

pub fn canvas_native_webgl_buffer_data_i8(
    target: u32,
    src_data: &[i8],
    usage: u32,
    state: &mut WebGLState,
) {
    state.make_current();
    unsafe {
        gl_bindings::BufferData(
            target,
            src_data.len().try_into().unwrap(),
            src_data.as_ptr() as *const c_void,
            usage,
        );
    }
}

pub fn canvas_native_webgl_buffer_data_i16(
    target: u32,
    src_data: &[i16],
    usage: u32,
    state: &mut WebGLState,
) {
    state.make_current();
    let len = src_data.len() * std::mem::size_of::<i16>();
    unsafe {
        gl_bindings::BufferData(
            target,
            len.try_into().unwrap(),
            src_data.as_ptr() as *const c_void,
            usage,
        );
    }
}

pub fn canvas_native_webgl_buffer_data_u16(
    target: u32,
    src_data: &[u16],
    usage: u32,
    state: &mut WebGLState,
) {
    state.make_current();
    let len = src_data.len() * std::mem::size_of::<u16>();
    unsafe {
        gl_bindings::BufferData(
            target,
            len.try_into().unwrap(),
            src_data.as_ptr() as *const c_void,
            usage,
        );
    }
}

pub fn canvas_native_webgl_buffer_data_f32(
    target: u32,
    src_data: &[f32],
    usage: u32,
    state: &mut WebGLState,
) {
    state.make_current();
    let len = src_data.len() * std::mem::size_of::<f32>();
    unsafe {
        gl_bindings::BufferData(
            target,
            len.try_into().unwrap(),
            src_data.as_ptr() as *const c_void,
            usage,
        );
    }
}

pub fn canvas_native_webgl_buffer_data_f64(
    target: u32,
    src_data: &[f64],
    usage: u32,
    state: &mut WebGLState,
) {
    state.make_current();
    let len = src_data.len() * std::mem::size_of::<f64>();
    unsafe {
        gl_bindings::BufferData(
            target,
            len.try_into().unwrap(),
            src_data.as_ptr() as *const c_void,
            usage,
        );
    }
}

pub fn canvas_native_webgl_buffer_data_i32(
    target: u32,
    src_data: &[i32],
    usage: u32,
    state: &mut WebGLState,
) {
    state.make_current();
    let len = src_data.len() * std::mem::size_of::<i32>();
    unsafe {
        gl_bindings::BufferData(
            target,
            len.try_into().unwrap(),
            src_data.as_ptr() as *const c_void,
            usage,
        );
    }
}

pub fn canvas_native_webgl_buffer_data_u32(
    target: u32,
    src_data: &[u32],
    usage: u32,
    state: &mut WebGLState,
) {
    state.make_current();
    let len = src_data.len() * std::mem::size_of::<u32>();
    unsafe {
        gl_bindings::BufferData(
            target,
            len.try_into().unwrap(),
            src_data.as_ptr() as *const c_void,
            usage,
        );
    }
}

pub fn canvas_native_webgl_buffer_data_none(
    target: u32,
    size: isize,
    usage: u32,
    state: &mut WebGLState,
) {
    state.make_current();
    unsafe {
        gl_bindings::BufferData(target, size.try_into().unwrap(), std::ptr::null(), usage);
    }
}

pub fn canvas_native_webgl_buffer_sub_data(
    target: u32,
    offset: isize,
    src_data: &[u8],
    state: &mut WebGLState,
) {
    state.make_current();
    unsafe {
        gl_bindings::BufferSubData(
            target,
            offset.try_into().unwrap(),
            src_data.len().try_into().unwrap(),
            src_data.as_ptr() as *const c_void,
        );
    }
}

pub fn canvas_native_webgl_buffer_sub_data_i8(
    target: u32,
    offset: isize,
    src_data: &[i8],
    state: &mut WebGLState,
) {
    state.make_current();
    unsafe {
        gl_bindings::BufferSubData(
            target,
            offset.try_into().unwrap(),
            src_data.len().try_into().unwrap(),
            src_data.as_ptr() as *const c_void,
        );
    }
}

pub fn canvas_native_webgl_buffer_sub_data_i16(
    target: u32,
    offset: isize,
    src_data: &[i16],
    state: &mut WebGLState,
) {
    state.make_current();
    unsafe {
        gl_bindings::BufferSubData(
            target,
            offset.try_into().unwrap(),
            <usize as TryInto<isize>>::try_into(src_data.len()).unwrap()
                * std::mem::size_of::<i16>() as isize,
            src_data.as_ptr() as *const c_void,
        );
    }
}

pub fn canvas_native_webgl_buffer_sub_data_u16(
    target: u32,
    offset: isize,
    src_data: &[u16],
    state: &mut WebGLState,
) {
    state.make_current();
    unsafe {
        gl_bindings::BufferSubData(
            target,
            offset.try_into().unwrap(),
            <usize as TryInto<isize>>::try_into(src_data.len()).unwrap()
                * std::mem::size_of::<u16>() as isize,
            src_data.as_ptr() as *const c_void,
        );
    }
}

pub fn canvas_native_webgl_buffer_sub_data_i32(
    target: u32,
    offset: isize,
    src_data: &[i32],
    state: &mut WebGLState,
) {
    state.make_current();
    unsafe {
        gl_bindings::BufferSubData(
            target,
            offset.try_into().unwrap(),
            <usize as TryInto<isize>>::try_into(src_data.len()).unwrap()
                * std::mem::size_of::<i32>() as isize,
            src_data.as_ptr() as *const c_void,
        );
    }
}

pub fn canvas_native_webgl_buffer_sub_data_u32(
    target: u32,
    offset: isize,
    src_data: &[u32],
    state: &mut WebGLState,
) {
    state.make_current();
    unsafe {
        gl_bindings::BufferSubData(
            target,
            offset.try_into().unwrap(),
            <usize as TryInto<isize>>::try_into(src_data.len()).unwrap()
                * std::mem::size_of::<u32>() as isize,
            src_data.as_ptr() as *const c_void,
        );
    }
}

pub fn canvas_native_webgl_buffer_sub_data_f32(
    target: u32,
    offset: isize,
    src_data: &[f32],
    state: &mut WebGLState,
) {
    state.make_current();
    unsafe {
        gl_bindings::BufferSubData(
            target,
            offset.try_into().unwrap(),
            <usize as TryInto<isize>>::try_into(src_data.len()).unwrap()
                * std::mem::size_of::<f32>() as isize,
            src_data.as_ptr() as *const c_void,
        );
    }
}

pub fn canvas_native_webgl_buffer_sub_data_f64(
    target: u32,
    offset: isize,
    src_data: &[f64],
    state: &mut WebGLState,
) {
    state.make_current();
    unsafe {
        gl_bindings::BufferSubData(
            target,
            offset.try_into().unwrap(),
            <usize as TryInto<isize>>::try_into(src_data.len()).unwrap()
                * std::mem::size_of::<f64>() as isize,
            src_data.as_ptr() as *const c_void,
        );
    }
}

pub fn canvas_native_webgl_buffer_sub_data_none(
    target: u32,
    offset: isize,
    state: &mut WebGLState,
) {
    state.make_current();
    unsafe {
        gl_bindings::BufferSubData(target, offset.try_into().unwrap(), 0, std::ptr::null());
    }
}

pub fn canvas_native_webgl_check_frame_buffer_status(target: u32, state: &mut WebGLState) -> u32 {
    state.make_current();
    unsafe { gl_bindings::CheckFramebufferStatus(target) }
}

/// Clears the whole drawing buffer to its defaults, as a canvas resize does, leaving the
/// context's own state as it was.
pub fn clear_drawing_buffer(state: &mut WebGLState) {
    state.make_current();
    unsafe {
        let mut framebuffer = 0;
        gl_bindings::GetIntegerv(gl_bindings::FRAMEBUFFER_BINDING, &mut framebuffer);
        if framebuffer != 0 {
            gl_bindings::BindFramebuffer(gl_bindings::FRAMEBUFFER, 0);
        }
        gl_bindings::Disable(gl_bindings::SCISSOR_TEST);
        gl_bindings::ClearColor(0., 0., 0., 0.);
        gl_bindings::ColorMask(1u8, 1u8, 1u8, 1u8);
        let mut clear_mask = gl_bindings::COLOR_BUFFER_BIT;
        if state.get_depth() {
            gl_bindings::ClearDepthf(1.);
            clear_mask |= gl_bindings::DEPTH_BUFFER_BIT;
            gl_bindings::DepthMask(1u8);
        }
        if state.get_stencil() {
            gl_bindings::ClearStencil(0);
            clear_mask |= gl_bindings::STENCIL_BUFFER_BIT;
            gl_bindings::StencilMaskSeparate(gl_bindings::FRONT, 0xFFFFFFFF);
        }
        gl_bindings::Clear(clear_mask);
        restore_state_after_clear(state);
        if framebuffer != 0 {
            gl_bindings::BindFramebuffer(gl_bindings::FRAMEBUFFER, framebuffer as u32);
        }
    }
}

pub(crate) fn restore_state_after_clear(state: &mut WebGLState) {
    // Restore the state that the context set.
    state.make_current();
    if state.get_scissor_enabled() {
        unsafe { gl_bindings::Enable(gl_bindings::SCISSOR_TEST) }
    }

    unsafe {
        let clear_color = state.get_clear_color();
        let color_mask = state.get_color_mask();
        gl_bindings::ClearColor(
            clear_color[0],
            clear_color[1],
            clear_color[2],
            clear_color[3],
        );
        gl_bindings::ColorMask(
            color_mask[0] as u8,
            color_mask[1] as u8,
            color_mask[2] as u8,
            color_mask[3] as u8,
        );
        gl_bindings::ClearDepthf(state.get_clear_depth());
        gl_bindings::ClearStencil(state.get_clear_stencil());
        gl_bindings::StencilMaskSeparate(gl_bindings::FRONT, state.get_stencil_mask());
        gl_bindings::DepthMask(state.get_depth_mask() as u8);
    }
}

pub fn canvas_native_webgl_clear(mask: u32, state: &mut WebGLState) {
    state.make_current();
    unsafe { gl_bindings::Clear(mask) }
}

pub fn canvas_native_webgl_clear_color(
    red: f32,
    green: f32,
    blue: f32,
    alpha: f32,
    state: &mut WebGLState,
) {
    state.make_current();
    state.set_clear_color([red, green, blue, alpha]);
    unsafe { gl_bindings::ClearColor(red, green, blue, alpha) }
}

pub fn canvas_native_webgl_clear_depth(depth: f32, state: &mut WebGLState) {
    state.make_current();
    state.set_clear_depth(depth);
    unsafe { gl_bindings::ClearDepthf(depth) }
}

pub fn canvas_native_webgl_clear_stencil(stencil: i32, state: &mut WebGLState) {
    state.make_current();
    state.set_clear_stencil(stencil);
    unsafe { gl_bindings::ClearStencil(stencil) }
}

pub fn canvas_native_webgl_color_mask(
    red: bool,
    green: bool,
    blue: bool,
    alpha: bool,
    state: &mut WebGLState,
) {
    state.make_current();
    state.set_color_mask([red, green, blue, alpha]);
    unsafe { gl_bindings::ColorMask(red as u8, green as u8, blue as u8, alpha as u8) }
}

pub fn canvas_native_webgl_commit(_: &mut WebGLState) {
    // noop
}

pub fn canvas_native_webgl_compile_shader(shader: u32, state: &mut WebGLState) {
    let Some(shader) = state.object(ObjectKind::Shader, shader) else {
        return;
    };
    state.make_current();
    unsafe { gl_bindings::CompileShader(shader) }
}

pub fn canvas_native_webgl_compressed_tex_image2d(
    target: u32,
    level: i32,
    internalformat: u32,
    width: i32,
    height: i32,
    border: i32,
    pixels: &[u8],
    state: &mut WebGLState,
) {
    state.make_current();
    unsafe {
        gl_bindings::CompressedTexImage2D(
            target,
            level,
            internalformat,
            width,
            height,
            border,
            pixels.len().try_into().unwrap(),
            pixels.as_ptr() as *const c_void,
        )
    }
}

pub fn canvas_native_webgl_compressed_tex_image2d_none(
    target: u32,
    level: i32,
    internalformat: u32,
    width: i32,
    height: i32,
    border: i32,
    state: &mut WebGLState,
) {
    state.make_current();
    unsafe {
        gl_bindings::CompressedTexImage2D(
            target,
            level,
            internalformat,
            width,
            height,
            border,
            0,
            0 as _,
        )
    }
}

pub fn canvas_native_webgl_compressed_tex_sub_image2d(
    target: u32,
    level: i32,
    xoffset: i32,
    yoffset: i32,
    width: i32,
    height: i32,
    format: u32,
    pixels: &[u8],
    state: &mut WebGLState,
) {
    state.make_current();
    unsafe {
        gl_bindings::CompressedTexSubImage2D(
            target,
            level,
            xoffset,
            yoffset,
            width,
            height,
            format,
            pixels.len().try_into().unwrap(),
            pixels.as_ptr() as *const c_void,
        )
    }
}

pub fn canvas_native_webgl_copy_tex_image2d(
    target: u32,
    level: i32,
    internalformat: u32,
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    border: i32,
    state: &mut WebGLState,
) {
    if webgl1_rejects(state, internalformat, None) {
        return;
    }
    state.make_current();
    #[cfg(target_os = "android")]
    let _resolved = ResolvedRead::take(state, x, y, width, height);
    unsafe {
        gl_bindings::CopyTexImage2D(target, level, internalformat, x, y, width, height, border)
    }
}

pub fn canvas_native_webgl_copy_tex_sub_image2d(
    target: u32,
    level: i32,
    xoffset: i32,
    yoffset: i32,
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    state: &mut WebGLState,
) {
    state.make_current();
    #[cfg(target_os = "android")]
    let _resolved = ResolvedRead::take(state, x, y, width, height);
    unsafe { gl_bindings::CopyTexSubImage2D(target, level, xoffset, yoffset, x, y, width, height) }
}

pub fn canvas_native_webgl_create_buffer(id: u32, state: &mut WebGLState) {
    state.make_current();
    let mut name = 0;
    unsafe { gl_bindings::GenBuffers(1, &mut name) };
    state.add_object(ObjectKind::Buffer, id, name);
}

pub fn canvas_native_webgl_create_framebuffer(id: u32, state: &mut WebGLState) {
    state.make_current();
    let mut name = 0;
    unsafe { gl_bindings::GenFramebuffers(1, &mut name) };
    state.add_object(ObjectKind::Framebuffer, id, name);
}

pub fn canvas_native_webgl_create_program(id: u32, state: &mut WebGLState) {
    state.make_current();
    let name = unsafe { gl_bindings::CreateProgram() };
    state.add_object(ObjectKind::Program, id, name);
}

pub fn canvas_native_webgl_create_renderbuffer(id: u32, state: &mut WebGLState) {
    state.make_current();
    let mut name = 0;
    unsafe { gl_bindings::GenRenderbuffers(1, &mut name) };
    state.add_object(ObjectKind::Renderbuffer, id, name);
}

pub fn canvas_native_webgl_create_shader(id: u32, shader_type: u32, state: &mut WebGLState) {
    state.make_current();
    let name = unsafe { gl_bindings::CreateShader(shader_type) };
    state.add_object(ObjectKind::Shader, id, name);
}

pub fn canvas_native_webgl_create_texture(id: u32, state: &mut WebGLState) {
    state.make_current();
    let mut name = 0;
    unsafe { gl_bindings::GenTextures(1, &mut name) };
    state.add_object(ObjectKind::Texture, id, name);
}

pub fn canvas_native_webgl_cull_face(mode: u32, state: &mut WebGLState) {
    state.make_current();
    unsafe { gl_bindings::CullFace(mode) }
}

pub fn canvas_native_webgl_delete_buffer(buffer: u32, state: &mut WebGLState) {
    let Some(buffer) = state.remove_object(ObjectKind::Buffer, buffer) else {
        return;
    };
    state.make_current();
    let buf = [buffer];
    unsafe { gl_bindings::DeleteBuffers(1, buf.as_ptr()) }
}

pub fn canvas_native_webgl_delete_framebuffer(frame_buffer: u32, state: &mut WebGLState) {
    if state.is_xr_framebuffer(frame_buffer) {
        state.set_webgl_error(gl_bindings::INVALID_OPERATION);
        return;
    }
    let id = frame_buffer;
    let Some(frame_buffer) = state.remove_object(ObjectKind::Framebuffer, frame_buffer) else {
        return;
    };
    #[cfg(any(target_os = "ios", target_os = "visionos", target_os = "tvos"))]
    let was_default = (
        state.is_default_framebuffer_bound(gl_bindings::DRAW_FRAMEBUFFER),
        state.is_default_framebuffer_bound(gl_bindings::READ_FRAMEBUFFER),
    );
    state.forget_bound_framebuffer(id);
    if !state.make_current() {
        return;
    }
    let buf = [frame_buffer];
    unsafe { gl_bindings::DeleteFramebuffers(1, buf.as_ptr()) }
    // Framebuffer 0 is not the canvas on iOS.
    #[cfg(any(target_os = "ios", target_os = "visionos", target_os = "tvos"))]
    {
        let draw = !was_default.0 && state.is_default_framebuffer_bound(gl_bindings::DRAW_FRAMEBUFFER);
        let read = !was_default.1 && state.is_default_framebuffer_bound(gl_bindings::READ_FRAMEBUFFER);
        match (draw, read) {
            (true, true) => state.context.bind_drawable_to(gl_bindings::FRAMEBUFFER),
            (true, false) => state.context.bind_drawable_to(gl_bindings::DRAW_FRAMEBUFFER),
            (false, true) => state.context.bind_drawable_to(gl_bindings::READ_FRAMEBUFFER),
            (false, false) => {}
        }
    }
}

pub fn canvas_native_webgl_delete_program(program: u32, state: &mut WebGLState) {
    let Some(program) = state.remove_object(ObjectKind::Program, program) else {
        return;
    };
    state.forget_program_draw_id(program);
    state.make_current();
    unsafe { gl_bindings::DeleteProgram(program) }
}

pub fn canvas_native_webgl_delete_renderbuffer(render_buffer: u32, state: &mut WebGLState) {
    let Some(render_buffer) = state.remove_object(ObjectKind::Renderbuffer, render_buffer) else {
        return;
    };
    state.make_current();
    let buf = [render_buffer];
    unsafe { gl_bindings::DeleteRenderbuffers(1, buf.as_ptr()) }
}

pub fn canvas_native_webgl_delete_shader(shader: u32, state: &mut WebGLState) {
    let Some(shader) = state.remove_object(ObjectKind::Shader, shader) else {
        return;
    };
    state.set_shader_source(shader, None);
    state.make_current();
    unsafe { gl_bindings::DeleteShader(shader) }
}

pub fn canvas_native_webgl_delete_texture(texture: u32, state: &mut WebGLState) {
    let Some(texture) = state.remove_object(ObjectKind::Texture, texture) else {
        return;
    };
    state.make_current();
    let buf = [texture];
    unsafe { gl_bindings::DeleteTextures(1, buf.as_ptr()) }
}

pub fn canvas_native_webgl_depth_func(func: u32, state: &mut WebGLState) {
    state.make_current();
    unsafe { gl_bindings::DepthFunc(func) }
}

pub fn canvas_native_webgl_depth_mask(flag: bool, state: &mut WebGLState) {
    state.make_current();
    state.set_depth_mask(flag);
    unsafe { gl_bindings::DepthMask(flag as u8) }
}

pub fn canvas_native_webgl_depth_range(z_near: f32, z_far: f32, state: &mut WebGLState) {
    state.make_current();
    unsafe { gl_bindings::DepthRangef(z_near, z_far) }
}

pub fn canvas_native_webgl_detach_shader(program: u32, shader: u32, state: &mut WebGLState) {
    let Some(program) = state.object(ObjectKind::Program, program) else {
        return;
    };
    let Some(shader) = state.object(ObjectKind::Shader, shader) else {
        return;
    };
    state.make_current();
    unsafe { gl_bindings::DetachShader(program, shader) }
}

pub fn canvas_native_webgl_disable(cap: u32, state: &mut WebGLState) {
    state.make_current();
    if cap == gl_bindings::SCISSOR_TEST {
        state.set_scissor_enabled(false);
    }
    unsafe { gl_bindings::Disable(cap) }
}

pub fn canvas_native_webgl_disable_vertex_attrib_array(index: u32, state: &mut WebGLState) {
    state.make_current();
    unsafe { gl_bindings::DisableVertexAttribArray(index) }
}

pub fn canvas_native_webgl_draw_arrays(mode: u32, first: i32, count: i32, state: &mut WebGLState) {
    state.make_current();
    unsafe { gl_bindings::DrawArrays(mode, first, count) }
}

pub fn canvas_native_webgl_draw_elements(
    mode: u32,
    count: i32,
    element_type: u32,
    offset: isize,
    state: &mut WebGLState,
) {
    if !valid_element_offset(element_type, offset, state) {
        return;
    }
    state.make_current();
    unsafe { gl_bindings::DrawElements(mode, count, element_type, offset as *const c_void) }
}

/// GL would read a bad offset as a client pointer.
pub(crate) fn valid_element_offset(element_type: u32, offset: isize, state: &WebGLState) -> bool {
    let size = match element_type {
        gl_bindings::UNSIGNED_SHORT => 2,
        gl_bindings::UNSIGNED_INT => 4,
        _ => 1,
    };
    let error = if offset < 0 {
        gl_bindings::INVALID_VALUE
    } else if offset % size != 0 {
        gl_bindings::INVALID_OPERATION
    } else {
        return true;
    };
    state.set_webgl_error(error);
    false
}

pub fn canvas_native_webgl_enable(cap: u32, state: &mut WebGLState) {
    state.make_current();
    if cap == gl_bindings::SCISSOR_TEST {
        state.set_scissor_enabled(true);
    }
    unsafe { gl_bindings::Enable(cap) }
}

pub fn canvas_native_webgl_enable_vertex_attrib_array(index: u32, state: &mut WebGLState) {
    state.make_current();
    unsafe { gl_bindings::EnableVertexAttribArray(index) }
}

pub fn canvas_native_webgl_finish(state: &mut WebGLState) {
    state.make_current();
    unsafe { gl_bindings::Finish() }
}

pub fn canvas_native_webgl_flush(state: &mut WebGLState) {
    state.make_current();
    unsafe { gl_bindings::Flush() }
}

pub fn canvas_native_webgl_framebuffer_renderbuffer(
    target: u32,
    attachment: u32,
    renderbuffertarget: u32,
    renderbuffer: u32,
    state: &mut WebGLState,
) {
    if state.is_xr_framebuffer_bound(target) {
        state.set_webgl_error(gl_bindings::INVALID_OPERATION);
        return;
    }
    let Some(renderbuffer) = state.object(ObjectKind::Renderbuffer, renderbuffer) else {
        return;
    };
    state.make_current();
    unsafe {
        gl_bindings::FramebufferRenderbuffer(target, attachment, renderbuffertarget, renderbuffer)
    }
}

pub fn canvas_native_webgl_framebuffer_texture2d(
    target: u32,
    attachment: u32,
    textarget: u32,
    texture: u32,
    level: i32,
    state: &mut WebGLState,
) {
    if state.is_xr_framebuffer_bound(target) {
        state.set_webgl_error(gl_bindings::INVALID_OPERATION);
        return;
    }
    let Some(texture) = state.object(ObjectKind::Texture, texture) else {
        return;
    };
    state.make_current();
    unsafe { gl_bindings::FramebufferTexture2D(target, attachment, textarget, texture, level) }
}

pub fn canvas_native_webgl_front_face(mode: u32, state: &mut WebGLState) {
    state.make_current();
    unsafe { gl_bindings::FrontFace(mode) }
}

pub fn canvas_native_webgl_generate_mipmap(target: u32, state: &mut WebGLState) {
    state.make_current();
    unsafe { gl_bindings::GenerateMipmap(target) }
}

/// The string GL wrote: its reported length, not a NUL scan, so an empty buffer gives "" safely.
pub(crate) fn gl_written_string(buffer: &[u8], written: i32) -> String {
    let written = (written.max(0) as usize).min(buffer.len());
    let bytes = &buffer[..written];
    let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());

    String::from_utf8_lossy(&bytes[..end]).into_owned()
}

/// A name buffer for `GetActive*`, with a fallback size when the driver reports none
pub(crate) fn gl_name_buffer(max_length: i32) -> Vec<u8> {
    const FALLBACK: usize = 256;

    let size = if max_length > 0 {
        max_length as usize
    } else {
        FALLBACK
    };

    vec![0u8; size]
}

pub fn canvas_native_webgl_get_active_attrib(
    program: u32,
    index: u32,
    state: &mut WebGLState,
) -> WebGLActiveInfo {
    let Some(program) = state.object(ObjectKind::Program, program) else {
        return WebGLActiveInfo::empty();
    };
    state.make_current();
    let mut length = 0i32;
    let mut size = 0i32;
    let mut info_type = 0u32;
    let mut name_length = 0i32;
    unsafe {
        gl_bindings::GetProgramiv(
            program,
            gl_bindings::ACTIVE_ATTRIBUTE_MAX_LENGTH,
            &mut length,
        )
    }
    let mut name_buffer = gl_name_buffer(length);

    unsafe {
        gl_bindings::GetActiveAttrib(
            program,
            index,
            name_buffer.len() as i32,
            &mut name_length,
            &mut size,
            &mut info_type,
            name_buffer.as_mut_ptr() as *mut c_char,
        )
    }

    WebGLActiveInfo::new(
        gl_written_string(&name_buffer, name_length),
        size,
        info_type,
    )
}

pub fn canvas_native_webgl_get_active_uniform(
    program: u32,
    index: u32,
    state: &mut WebGLState,
) -> WebGLActiveInfo {
    let Some(program) = state.object(ObjectKind::Program, program) else {
        return WebGLActiveInfo::empty();
    };
    state.make_current();
    let mut length = 0i32;
    let mut size = 0i32;
    let mut info_type = 0u32;
    let mut name_length = 0i32;
    unsafe {
        gl_bindings::GetProgramiv(program, gl_bindings::ACTIVE_UNIFORM_MAX_LENGTH, &mut length)
    }
    let mut name_buffer = gl_name_buffer(length);

    unsafe {
        gl_bindings::GetActiveUniform(
            program,
            index,
            name_buffer.len() as i32,
            &mut name_length,
            &mut size,
            &mut info_type,
            name_buffer.as_mut_ptr() as *mut c_char,
        )
    }

    uniform_info(WebGLActiveInfo::new(
        gl_written_string(&name_buffer, name_length),
        size,
        info_type,
    ))
}

pub fn canvas_native_webgl_get_attached_shaders(program: u32, state: &mut WebGLState) -> Vec<u32> {
    let Some(program) = state.object(ObjectKind::Program, program) else {
        return Vec::new();
    };
    state.make_current();
    let mut count = 0i32;
    unsafe { gl_bindings::GetProgramiv(program, gl_bindings::ATTACHED_SHADERS, &mut count) }
    let mut shaders = vec![0u32; count as usize];
    let mut len = 0;
    unsafe { gl_bindings::GetAttachedShaders(program, count, &mut len, shaders.as_mut_ptr()) }
    shaders.truncate(len.max(0) as usize);
    shaders
        .into_iter()
        .map(|shader| state.object_id(ObjectKind::Shader, shader))
        .collect()
}

pub fn canvas_native_webgl_get_attrib_location(
    program: u32,
    name: &str,
    state: &mut WebGLState,
) -> i32 {
    let Some(program) = state.object(ObjectKind::Program, program) else {
        return -1;
    };
    state.make_current();
    let name = CString::new(name).unwrap();
    let ret = unsafe { gl_bindings::GetAttribLocation(program, name.as_ptr()) };

    ret
}

pub fn canvas_native_webgl_get_buffer_parameter(
    target: u32,
    pname: u32,
    state: &mut WebGLState,
) -> i32 {
    state.make_current();
    let mut params = 0i32;
    unsafe { gl_bindings::GetBufferParameteriv(target, pname, &mut params) }

    params
}

pub fn canvas_native_webgl_get_context_attributes(state: &WebGLState) -> ContextAttributes {
    state.get_context_attributes()
}

pub fn canvas_native_webgl_get_error(state: &mut WebGLState) -> u32 {
    let error = state.take_webgl_error();
    if error != 0 {
        return error;
    }
    state.make_current();
    unsafe { gl_bindings::GetError() }
}

const SRGB_EXT: u32 = 0x8C40;
const SRGB_ALPHA_EXT: u32 = 0x8C42;

/// The unsized formats WebGL 1 takes, its extensions' included.
fn is_webgl1_format(format: u32) -> bool {
    matches!(
        format,
        gl_bindings::ALPHA
            | gl_bindings::RGB
            | gl_bindings::RGBA
            | gl_bindings::LUMINANCE
            | gl_bindings::LUMINANCE_ALPHA
            | gl_bindings::DEPTH_COMPONENT
            | gl_bindings::DEPTH_STENCIL
            | SRGB_EXT
            | SRGB_ALPHA_EXT
    )
}

/// WebGL 1 has no sized internal formats, which a GLES 3 driver would accept: `internalformat`
/// must be one of its formats and equal `format`. Records the error and returns true when not.
pub fn webgl1_rejects(state: &WebGLState, internalformat: u32, format: Option<u32>) -> bool {
    if !matches!(state.get_webgl_version(), WebGLVersion::V1) {
        return false;
    }
    let error = if !is_webgl1_format(internalformat) || format.is_some_and(|f| !is_webgl1_format(f)) {
        INVALID_ENUM
    } else if format.is_some_and(|f| f != internalformat) {
        INVALID_OPERATION
    } else {
        return false;
    };
    state.set_webgl_error(error);
    true
}

#[cfg(target_os = "windows")]
pub fn canvas_native_webgl_get_extension(
    name: &str,
    state: &mut WebGLState,
) -> Option<Box<dyn WebGLExtension>> {
    crate::angle::get_extension(name, state)
}

#[cfg(not(any(target_os = "ios", target_os = "macos", target_os = "visionos", target_os = "tvos", target_os = "windows")))]
pub fn canvas_native_webgl_get_extension(
    name: &str,
    state: &mut WebGLState,
) -> Option<Box<dyn WebGLExtension>> {
    if name.eq("WEBGL_lose_context") {
        return Some(Box::new(WEBGL_lose_context::new(state)));
    }

    state.make_current();
    let version = state.get_webgl_version();

    // Core in ES 3.
    if version == WebGLVersion::V1 && context_is_es3() {
        match name {
            "ANGLE_instanced_arrays" => return Some(Box::new(ANGLE_instanced_arrays::new(state))),
            "OES_vertex_array_object" => {
                return Some(Box::new(OES_vertex_array_object::new(state)))
            }
            "WEBGL_draw_buffers" => return Some(Box::new(WEBGL_draw_buffers::new(state))),
            _ => {}
        }
    }

    let extensions = unsafe { gl_bindings::GetString(gl_bindings::EXTENSIONS) };

    if extensions.is_null() {
        return None;
    }
    // API_LEVEL
    #[allow(non_snake_case)]
    let JELLY_BEAN_MR2 = 18;

    let ext = unsafe { CStr::from_ptr(std::mem::transmute(extensions)) };
    let extensions = ext.to_string_lossy();

    let extension = if name.eq("EXT_blend_minmax") {
        if extensions.contains("GL_EXT_blend_minmax") {
            return Some(Box::new(EXT_blend_minmax::new()));
        }
        None
    } else if name.eq("EXT_color_buffer_half_float")
        && extensions.contains("GL_EXT_color_buffer_half_float")
    {
        return Some(Box::new(EXT_color_buffer_half_float::new()));
    } else if name.eq("EXT_disjoint_timer_query")
        && version == WebGLVersion::V1
        && extensions.contains("GL_EXT_disjoint_timer_query")
    {
        return Some(Box::new(EXT_disjoint_timer_query::new()));
    } else if name.eq("EXT_disjoint_timer_query_webgl2")
        && version == WebGLVersion::V2
        && extensions.contains("GL_EXT_disjoint_timer_query")
    {
        return Some(Box::new(EXT_disjoint_timer_query_webgl2));
    } else if name.eq("EXT_texture_compression_bptc")
        && extensions.contains("GL_EXT_texture_compression_bptc")
    {
        return Some(Box::new(EXT_texture_compression_bptc));
    } else if name.eq("WEBGL_compressed_texture_s3tc_srgb")
        && extensions.contains("GL_EXT_texture_compression_s3tc_srgb")
    {
        return Some(Box::new(WEBGL_compressed_texture_s3tc_srgb::new()));
    } else if name.eq("WEBGL_multi_draw") && (version == WebGLVersion::V2 || context_is_es3()) {
        return Some(Box::new(WEBGL_multi_draw));
    } else if name.eq("WEBGL_compressed_texture_astc") {
        return astc(&extensions);
    } else if name.eq("WEBGL_debug_renderer_info") {
        return Some(Box::new(WEBGL_debug_renderer_info));
    } else if name.eq("WEBGL_clip_cull_distance") {
        return clip_cull_distance(&extensions, version, state);
    } else if name.eq("EXT_sRGB") && extensions.contains("GL_EXT_sRGB") {
        return Some(Box::new(EXT_sRGB::new()));
    } else if name.eq("EXT_shader_texture_lod") && extensions.contains("GL_EXT_shader_texture_lod")
    {
        return Some(Box::new(EXT_shader_texture_lod::new()));
    } else if name.eq("EXT_texture_filter_anisotropic")
        && extensions.contains("GL_EXT_texture_filter_anisotropic")
    {
        return Some(Box::new(EXT_texture_filter_anisotropic::new()));
    } else if name.eq("KHR_parallel_shader_compile")
        && extensions.contains("GL_KHR_parallel_shader_compile")
    {
        return Some(Box::new(KHR_parallel_shader_compile::new()));
    } else if name.eq("OES_element_index_uint") && extensions.contains("GL_OES_element_index_uint")
    {
        return Some(Box::new(OES_element_index_uint::new()));
    } else if name.eq("OES_standard_derivatives")
        && extensions.contains("GL_OES_standard_derivatives")
    {
        return Some(Box::new(OES_standard_derivatives::new()));
    } else if name.eq("OES_texture_float")
        && (extensions.contains("GL_OES_texture_float") || version == WebGLVersion::V2)
    {
        return Some(Box::new(OES_texture_float::new()));
    } else if name.eq("OES_texture_float_linear")
        && (extensions.contains("GL_OES_texture_float_linear") || version == WebGLVersion::V2)
    {
        return Some(Box::new(OES_texture_float_linear::new()));
    } else if name.eq("OES_texture_half_float") && extensions.contains("GL_OES_texture_half_float")
    {
        return Some(Box::new(OES_texture_half_float::new()));
    } else if name.eq("OES_texture_half_float_linear")
        && extensions.contains("GL_OES_texture_half_float_linear")
    {
        return Some(Box::new(OES_texture_half_float_linear::new()));
    } else if name.eq("OES_vertex_array_object")
        && extensions.contains("GL_OES_vertex_array_object")
    {
        return if get_sdk_version() >= JELLY_BEAN_MR2 {
            Some(Box::new(OES_vertex_array_object::new(state)))
        } else {
            None
        };
    } else if name.eq("EXT_color_buffer_float")
        && version == WebGLVersion::V2
        && (extensions.contains("GL_EXT_color_buffer_float") || es_version_at_least(3, 2))
    {
        // Core in GLES 3.2.
        return Some(Box::new(WEBGL_color_buffer_float::new()));
    } else if name.eq("WEBGL_color_buffer_float")
        && extensions.contains("GL_OES_packed_depth_stencil")
    {
        return Some(Box::new(WEBGL_color_buffer_float::new()));
    } else if name.eq("WEBGL_compressed_texture_atc")
        && extensions.contains("GL_AMD_compressed_ATC_texture")
    {
        return Some(Box::new(WEBGL_compressed_texture_atc::new()));
    } else if name.eq("WEBGL_compressed_texture_etc1")
        && extensions.contains("GL_OES_compressed_ETC1_RGB8_texture")
    {
        return Some(Box::new(WEBGL_compressed_texture_etc1::new()));
    } else if name.eq("WEBGL_compressed_texture_s3tc")
        && extensions.contains("GL_EXT_texture_compression_dxt1")
        && extensions.contains("GL_EXT_texture_compression_s3tc")
    {
        return Some(Box::new(WEBGL_compressed_texture_s3tc::new()));
    } else if name.eq("WEBGL_compressed_texture_etc") {
        return if version == WebGLVersion::V2 {
            return Some(Box::new(WEBGL_compressed_texture_etc::new()));
        } else {
            None
        };
    } else if name.eq("WEBGL_compressed_texture_pvrtc")
        && extensions.contains("GL_IMG_texture_compression_pvrtc")
    {
        return Some(Box::new(WEBGL_compressed_texture_pvrtc::new()));
    } else if name.eq("WEBGL_depth_texture") && extensions.contains("GL_OES_depth_texture") {
        return Some(Box::new(WEBGL_depth_texture::new()));
    } else if name.eq("WEBGL_draw_buffers") {
        if get_sdk_version() >= JELLY_BEAN_MR2 {
            if version == WebGLVersion::V2 || extensions.contains("GL_EXT_draw_buffers") {
                return Some(Box::new(WEBGL_draw_buffers::new(state)));
            } else {
                None
            }
        } else {
            None
        }
    } else {
        None
    };

    extension
}

#[cfg(any(target_os = "ios", target_os = "macos", target_os = "visionos", target_os = "tvos"))]
pub fn canvas_native_webgl_get_extension(
    name: &str,
    state: &mut WebGLState,
) -> Option<Box<dyn WebGLExtension>> {
    if name.eq("WEBGL_lose_context") {
        return Some(Box::new(WEBGL_lose_context::new(state)));
    }
    state.make_current();
    let version = state.get_webgl_version();
    let extensions = unsafe { gl_bindings::GetString(gl_bindings::EXTENSIONS) };

    if extensions.is_null() {
        return None;
    }

    let ext = unsafe { CStr::from_ptr(std::mem::transmute(extensions)) };
    let extensions = ext.to_string_lossy();

    // WebGL 1 offers ANGLE_instanced_arrays unconditionally here, which is all this needs.
    if name == "WEBGL_multi_draw" {
        return Some(Box::new(WEBGL_multi_draw));
    } else if name == "WEBGL_compressed_texture_astc" {
        return astc(&extensions);
    } else if name == "WEBGL_debug_renderer_info" {
        return Some(Box::new(WEBGL_debug_renderer_info));
    } else if name == "WEBGL_clip_cull_distance" {
        return clip_cull_distance(&extensions, version, state);
    } else if name == "WEBGL_compressed_texture_pvrtc"
        && extensions.contains("GL_IMG_texture_compression_pvrtc")
    {
        return Some(Box::new(WEBGL_compressed_texture_pvrtc::new()));
    } else if name == "WEBGL_compressed_texture_etc1" {
        return Some(Box::new(WEBGL_compressed_texture_etc1::new()));
    }

    if version == WebGLVersion::V2 {
        match name {
            "EXT_blend_minmax" => {
                return Some(Box::new(EXT_blend_minmax::new()));
            }
            "WEBGL_compressed_texture_etc" => {
                return Some(Box::new(WEBGL_compressed_texture_etc::new()));
            }
            "WEBGL_depth_texture" => {
                return Some(Box::new(WEBGL_depth_texture::new()));
            }
            "WEBGL_color_buffer_float" => {
                return Some(Box::new(WEBGL_color_buffer_float::new()));
            }
            "OES_texture_half_float" => {
                return Some(Box::new(OES_texture_half_float::new()));
            }
            "OES_texture_half_float_linear" => {
                return Some(Box::new(OES_texture_half_float_linear::new()));
            }
            "OES_texture_float" => {
                return Some(Box::new(OES_texture_float::new()));
            }
            "OES_element_index_uint" => {
                return Some(Box::new(OES_element_index_uint::new()));
            }
            "OES_fbo_render_mipmap" => {
                return Some(Box::new(OES_fbo_render_mipmap::new()));
            }
            "OES_standard_derivatives" => {
                return Some(Box::new(OES_standard_derivatives::new()));
            }
            "OES_texture_float_linear" => {
                return Some(Box::new(OES_texture_float_linear::new()));
            }
            "OES_depth_texture" => {
                return Some(Box::new(WEBGL_depth_texture::new()));
            }
            "WEBGL_draw_buffers" => {
                return Some(Box::new(WEBGL_draw_buffers::new(state)));
            }
            _ => {}
        }
    }

    if name == "ANGLE_instanced_arrays" {
        return Some(Box::new(ANGLE_instanced_arrays::new(state)));
    }

    if name == "OES_vertex_array_object" && version == WebGLVersion::V1 {
        return Some(Box::new(OES_vertex_array_object::new(state)));
    }

    if extensions.contains(name) {
        return match name {
            "EXT_blend_minmax" => return Some(Box::new(EXT_blend_minmax::new())),
            "WEBGL_color_buffer_float" | "EXT_color_buffer_float" => {
                return Some(Box::new(WEBGL_color_buffer_float::new()))
            }
            "EXT_color_buffer_half_float" => {
                return Some(Box::new(EXT_color_buffer_half_float::new()))
            }
            "EXT_sRGB" => return Some(Box::new(EXT_sRGB::new())),
            "EXT_shader_texture_lod" => return Some(Box::new(EXT_shader_texture_lod::new())),
            "EXT_texture_filter_anisotropic"
                if extensions.contains("GL_EXT_texture_filter_anisotropic") =>
            {
                return Some(Box::new(EXT_texture_filter_anisotropic::new()))
            }
            "OES_element_index_uint" => return Some(Box::new(OES_element_index_uint::new())),
            "OES_fbo_render_mipmap" => return Some(Box::new(OES_fbo_render_mipmap::new())),
            "OES_standard_derivatives" => return Some(Box::new(OES_standard_derivatives::new())),
            "OES_texture_float_linear" => return Some(Box::new(OES_texture_float_linear::new())),
            "OES_texture_half_float" => return Some(Box::new(OES_texture_half_float::new())),
            "OES_texture_half_float_linear" => {
                return Some(Box::new(OES_texture_half_float_linear::new()))
            }
            "OES_depth_texture" => return Some(Box::new(WEBGL_depth_texture::new())),
            // N/A
            //EXT_float_blend
            //EXT_frag_depth
            //EXT_texture_compression_bptc
            //EXT_texture_compression_rgtc
            //OVR_multiview2
            //WEBGL_compressed_texture_astc
            //WEBGL_compressed_texture_atc
            //WEBGL_compressed_texture_s3tc
            //WEBGL_compressed_texture_s3tc_srgb
            //WEBGL_debug_renderer_info
            //EBGL_debug_shaders
            _ => None,
        };
    }

    None
}

pub fn canvas_native_webgl_get_framebuffer_attachment_parameter(
    target: u32,
    attachment: u32,
    pname: u32,
    state: &mut WebGLState,
) -> WebGLFramebufferAttachmentParameter {
    state.make_current();
    let attachment = attachment_name(target, attachment, state);
    let mut params = 0i32;
    let mut result = WebGLFramebufferAttachmentParameter::default();
    if pname == gl_bindings::FRAMEBUFFER_ATTACHMENT_OBJECT_NAME {
        unsafe {
            gl_bindings::GetFramebufferAttachmentParameteriv(target, attachment, pname, &mut params)
        };
        let mut name = 0i32;
        unsafe {
            gl_bindings::GetFramebufferAttachmentParameteriv(
                target,
                attachment,
                gl_bindings::FRAMEBUFFER_ATTACHMENT_OBJECT_TYPE,
                &mut name,
            )
        };
        match name as u32 {
            gl_bindings::RENDERBUFFER => {
                result.is_renderbuffer = true;
                result.value = state.object_id(ObjectKind::Renderbuffer, params as u32) as i32
            }
            gl_bindings::TEXTURE => {
                result.is_texture = true;
                result.value = state.object_id(ObjectKind::Texture, params as u32) as i32
            }
            _ => result.value = params,
        }
    } else {
        unsafe {
            gl_bindings::GetFramebufferAttachmentParameteriv(target, attachment, pname, &mut params)
        };
        result.value = params;
    }

    result
}

pub(crate) fn binding_kind(pname: u32) -> Option<ObjectKind> {
    Some(match pname {
        gl_bindings::ARRAY_BUFFER_BINDING
        | gl_bindings::ELEMENT_ARRAY_BUFFER_BINDING
        | gl_bindings::COPY_READ_BUFFER_BINDING
        | gl_bindings::COPY_WRITE_BUFFER_BINDING
        | gl_bindings::PIXEL_PACK_BUFFER_BINDING
        | gl_bindings::PIXEL_UNPACK_BUFFER_BINDING
        | gl_bindings::TRANSFORM_FEEDBACK_BUFFER_BINDING
        | gl_bindings::UNIFORM_BUFFER_BINDING => ObjectKind::Buffer,
        gl_bindings::FRAMEBUFFER_BINDING | gl_bindings::READ_FRAMEBUFFER_BINDING => {
            ObjectKind::Framebuffer
        }
        gl_bindings::RENDERBUFFER_BINDING => ObjectKind::Renderbuffer,
        gl_bindings::TEXTURE_BINDING_2D
        | gl_bindings::TEXTURE_BINDING_CUBE_MAP
        | gl_bindings::TEXTURE_BINDING_3D
        | gl_bindings::TEXTURE_BINDING_2D_ARRAY => ObjectKind::Texture,
        gl_bindings::CURRENT_PROGRAM => ObjectKind::Program,
        gl_bindings::SAMPLER_BINDING => ObjectKind::Sampler,
        gl_bindings::TRANSFORM_FEEDBACK_BINDING => ObjectKind::TransformFeedback,
        gl_bindings::VERTEX_ARRAY_BINDING => ObjectKind::VertexArray,
        _ => return None,
    })
}

// BLEND_EQUATION & BLEND_EQUATION_RGB are the same
#[allow(unreachable_patterns)]
pub fn canvas_native_webgl_get_parameter(pname: u32, state: &mut WebGLState) -> WebGLResult {
    state.make_current();

    let ret = match pname {
        gl_bindings::ACTIVE_TEXTURE
        | gl_bindings::ALPHA_BITS
        | gl_bindings::ARRAY_BUFFER_BINDING
        | gl_bindings::BLEND_DST_ALPHA
        | gl_bindings::BLEND_DST_RGB
        | gl_bindings::BLEND_EQUATION
        | gl_bindings::BLEND_EQUATION_ALPHA
        | gl_bindings::BLEND_EQUATION_RGB
        | gl_bindings::BLEND_SRC_ALPHA
        | gl_bindings::BLEND_SRC_RGB
        | gl_bindings::BLUE_BITS
        | gl_bindings::CULL_FACE_MODE
        | gl_bindings::CURRENT_PROGRAM
        | gl_bindings::DEPTH_BITS
        | gl_bindings::DEPTH_FUNC
        | gl_bindings::ELEMENT_ARRAY_BUFFER_BINDING
        | gl_bindings::FRAMEBUFFER_BINDING
        | gl_bindings::FRONT_FACE
        | gl_bindings::GENERATE_MIPMAP_HINT
        | gl_bindings::GREEN_BITS
        | gl_bindings::IMPLEMENTATION_COLOR_READ_FORMAT
        | gl_bindings::IMPLEMENTATION_COLOR_READ_TYPE
        | gl_bindings::MAX_COMBINED_TEXTURE_IMAGE_UNITS
        | gl_bindings::MAX_CUBE_MAP_TEXTURE_SIZE
        | gl_bindings::MAX_FRAGMENT_UNIFORM_VECTORS
        | gl_bindings::MAX_RENDERBUFFER_SIZE
        | gl_bindings::MAX_TEXTURE_IMAGE_UNITS
        | gl_bindings::MAX_TEXTURE_SIZE
        | gl_bindings::MAX_VARYING_VECTORS
        | gl_bindings::MAX_VERTEX_ATTRIBS
        | gl_bindings::MAX_VERTEX_TEXTURE_IMAGE_UNITS
        | gl_bindings::MAX_VERTEX_UNIFORM_VECTORS
        | gl_bindings::PACK_ALIGNMENT
        | gl_bindings::RED_BITS
        | gl_bindings::RENDERBUFFER_BINDING
        | gl_bindings::SAMPLE_BUFFERS
        | gl_bindings::SAMPLES
        | gl_bindings::STENCIL_BACK_FAIL
        | gl_bindings::STENCIL_BACK_FUNC
        | gl_bindings::STENCIL_BACK_PASS_DEPTH_FAIL
        | gl_bindings::STENCIL_BACK_PASS_DEPTH_PASS
        | gl_bindings::STENCIL_BACK_REF
        | gl_bindings::STENCIL_BACK_VALUE_MASK
        | gl_bindings::STENCIL_BACK_WRITEMASK
        | gl_bindings::STENCIL_BITS
        | gl_bindings::STENCIL_CLEAR_VALUE
        | gl_bindings::STENCIL_FAIL
        | gl_bindings::STENCIL_FUNC
        | gl_bindings::STENCIL_PASS_DEPTH_FAIL
        | gl_bindings::STENCIL_PASS_DEPTH_PASS
        | gl_bindings::STENCIL_REF
        | gl_bindings::STENCIL_VALUE_MASK
        | gl_bindings::STENCIL_WRITEMASK
        | gl_bindings::SUBPIXEL_BITS
        | gl_bindings::TEXTURE_BINDING_2D
        | gl_bindings::TEXTURE_BINDING_CUBE_MAP
        | gl_bindings::UNPACK_ALIGNMENT => {
            let mut param = 0i32;
            unsafe { gl_bindings::GetIntegerv(pname, &mut param) };
            if let Some(kind) = binding_kind(pname) {
                param = state.object_id(kind, param as u32) as i32;
            }
            if (pname == gl_bindings::TEXTURE_BINDING_2D
                || pname == gl_bindings::TEXTURE_BINDING_CUBE_MAP
                || pname == gl_bindings::RENDERBUFFER_BINDING
                || pname == gl_bindings::FRAMEBUFFER_BINDING)
                && param == 0
            {
                return WebGLResult::None;
            }
            return WebGLResult::I32(param);
        }
        gl_bindings::ALIASED_LINE_WIDTH_RANGE
        | gl_bindings::ALIASED_POINT_SIZE_RANGE
        | gl_bindings::DEPTH_RANGE => {
            let mut param: Vec<f32> = vec![0., 0.];
            unsafe { gl_bindings::GetFloatv(pname, param.as_mut_ptr()) }
            return WebGLResult::F32Array(param);
        }
        gl_bindings::BLEND_COLOR | gl_bindings::COLOR_CLEAR_VALUE => {
            let mut param: Vec<f32> = vec![0., 0., 0., 0.];
            unsafe { gl_bindings::GetFloatv(pname, param.as_mut_ptr()) };
            return WebGLResult::F32Array(param);
        }
        gl_bindings::BLEND
        | gl_bindings::CULL_FACE
        | gl_bindings::DEPTH_TEST
        | gl_bindings::DEPTH_WRITEMASK
        | gl_bindings::DITHER
        | gl_bindings::POLYGON_OFFSET_FILL
        | gl_bindings::SAMPLE_COVERAGE_INVERT
        | gl_bindings::SCISSOR_TEST
        | gl_bindings::STENCIL_TEST => {
            let mut param = 0 as c_uchar;
            unsafe { gl_bindings::GetBooleanv(pname, &mut param) };
            return WebGLResult::Boolean(param == 1);
        }
        WEBGL_UNPACK_PREMULTIPLY_ALPHA_WEBGL => {
            return WebGLResult::Boolean(state.get_unpack_premultiply_alpha());
        }
        WEBGL_UNPACK_FLIP_Y_WEBGL => {
            return WebGLResult::Boolean(state.get_flip_y());
        }
        WEBGL_UNPACK_COLORSPACE_CONVERSION_WEBGL => {
            return WebGLResult::U32(state.get_unpack_colorspace_conversion_webgl() as u32);
        }
        gl_bindings::COLOR_WRITEMASK => {
            let mut param: Vec<bool> = vec![false, false, false, false];
            unsafe { gl_bindings::GetBooleanv(pname, param.as_mut_ptr() as *mut c_uchar) };
            return WebGLResult::BooleanArray(param);
        }
        gl_bindings::COMPRESSED_TEXTURE_FORMATS => {
            let mut count = 0i32;
            unsafe {
                gl_bindings::GetIntegerv(gl_bindings::NUM_COMPRESSED_TEXTURE_FORMATS, &mut count)
            }
            let mut params: Vec<i32> = vec![0i32; count as usize];
            unsafe {
                gl_bindings::GetIntegerv(
                    gl_bindings::COMPRESSED_TEXTURE_FORMATS,
                    params.as_mut_ptr(),
                )
            }
            return WebGLResult::I32Array(params);
        }
        MAX_TEXTURE_MAX_ANISOTROPY_EXT => {
            if !crate::xr::extension("GL_EXT_texture_filter_anisotropic") {
                return WebGLResult::None;
            }
            let mut param = 0f32;
            unsafe { gl_bindings::GetFloatv(pname, &mut param) }
            return WebGLResult::F32(param);
        }
        gl_bindings::DEPTH_CLEAR_VALUE
        | gl_bindings::LINE_WIDTH
        | gl_bindings::POLYGON_OFFSET_FACTOR
        | gl_bindings::POLYGON_OFFSET_UNITS
        | gl_bindings::SAMPLE_COVERAGE_VALUE => {
            let mut param = 0f32;
            unsafe { gl_bindings::GetFloatv(pname, &mut param) }
            return WebGLResult::F32(param);
        }
        gl_bindings::MAX_VIEWPORT_DIMS => {
            let mut params: Vec<i32> = vec![0, 0];
            unsafe { gl_bindings::GetIntegerv(pname, params.as_mut_ptr()) }
            return WebGLResult::I32Array(params);
        }
        gl_bindings::SCISSOR_BOX | gl_bindings::VIEWPORT => {
            let mut params: Vec<i32> = vec![0, 0, 0, 0];
            unsafe { gl_bindings::GetIntegerv(pname, params.as_mut_ptr()) }
            return WebGLResult::I32Array(params);
        }
        gl_bindings::RENDERER
        | gl_bindings::SHADING_LANGUAGE_VERSION
        | gl_bindings::VENDOR
        | gl_bindings::VERSION
        | WEBGL_debug_renderer_info::UNMASKED_VENDOR_WEBGL
        | WEBGL_debug_renderer_info::UNMASKED_RENDERER_WEBGL => {
            let pname = match pname {
                WEBGL_debug_renderer_info::UNMASKED_VENDOR_WEBGL => gl_bindings::VENDOR,
                WEBGL_debug_renderer_info::UNMASKED_RENDERER_WEBGL => gl_bindings::RENDERER,
                pname => pname,
            };
            let params = unsafe { gl_bindings::GetString(pname) };
            if params.is_null() {
                return WebGLResult::None;
            }
            unsafe {
                return WebGLResult::String(CString::from(CStr::from_ptr(std::mem::transmute(
                    params,
                ))));
            }
        }
        timer::GPU_DISJOINT_EXT => timer::gpu_disjoint(),
        timer::TIMESTAMP_EXT => timer::timestamp(state),
        _ => WebGLResult::None,
    };

    ret
}

pub fn canvas_native_webgl_get_program_info_log(program: u32, state: &mut WebGLState) -> String {
    let Some(program) = state.object(ObjectKind::Program, program) else {
        return String::new();
    };
    state.make_current();
    let mut length = 0i32;
    unsafe { gl_bindings::GetProgramiv(program, gl_bindings::INFO_LOG_LENGTH, &mut length) }
    let mut info = vec![0; length as usize];
    let mut len = 0;
    unsafe {
        gl_bindings::GetProgramInfoLog(program, length, &mut len, info.as_mut_ptr() as *mut c_char)
    }

    if len == 0 {
        return String::with_capacity(0);
    }
    info.shrink_to(len.try_into().unwrap());
    let c_str = unsafe { CStr::from_ptr(info.as_ptr()) };
    c_str.to_string_lossy().to_string()
}

const MAX_TEXTURE_MAX_ANISOTROPY_EXT: u32 = 0x84FF;

/// KHR_parallel_shader_compile
pub const COMPLETION_STATUS_KHR: u32 = 0x91B1;

pub fn canvas_native_webgl_get_program_parameter(
    program: u32,
    pname: u32,
    state: &mut WebGLState,
) -> WebGLResult {
    let Some(program) = state.object(ObjectKind::Program, program) else {
        return WebGLResult::None;
    };
    state.make_current();
    let mut param = 0i32;
    unsafe { gl_bindings::GetProgramiv(program, pname, &mut param) }

    match pname {
        gl_bindings::DELETE_STATUS
        | gl_bindings::LINK_STATUS
        | gl_bindings::VALIDATE_STATUS
        | COMPLETION_STATUS_KHR => {
            if param as u32 == gl_bindings::TRUE as u32 {
                return WebGLResult::Boolean(true);
            }
            return WebGLResult::Boolean(false);
        }
        gl_bindings::ATTACHED_SHADERS
        | gl_bindings::ACTIVE_ATTRIBUTES
        | gl_bindings::ACTIVE_UNIFORMS => {
            return WebGLResult::I32(param);
        }
        // WebGL2 program queries.
        gl_bindings::ACTIVE_UNIFORM_BLOCKS
        | gl_bindings::TRANSFORM_FEEDBACK_VARYINGS
        | gl_bindings::TRANSFORM_FEEDBACK_BUFFER_MODE
            if state.get_version() == WebGLVersion::V2 =>
        {
            return WebGLResult::I32(param);
        }
        _ => WebGLResult::None,
    }
}

pub fn canvas_native_webgl_get_renderbuffer_parameter(
    target: u32,
    pname: u32,
    state: &mut WebGLState,
) -> i32 {
    state.make_current();
    let mut params = 0i32;
    unsafe { gl_bindings::GetRenderbufferParameteriv(target, pname, &mut params) }

    params
}

pub fn canvas_native_webgl_get_shader_info_log(shader: u32, state: &mut WebGLState) -> String {
    let Some(shader) = state.object(ObjectKind::Shader, shader) else {
        return String::new();
    };
    state.make_current();
    let mut length = 0i32;
    unsafe { gl_bindings::GetShaderiv(shader, gl_bindings::INFO_LOG_LENGTH, &mut length) }

    if length == 0 {
        return String::new();
    }

    let mut log = vec![0; length as usize];
    let mut len = 0;
    unsafe {
        gl_bindings::GetShaderInfoLog(shader, length, &mut len, log.as_mut_ptr() as *mut c_char)
    }

    log.shrink_to(len.try_into().unwrap());
    let c_str = unsafe { CStr::from_ptr(log.as_ptr()) };
    c_str.to_string_lossy().to_string()
}

pub fn canvas_native_webgl_get_shader_parameter(
    shader: u32,
    pname: u32,
    state: &mut WebGLState,
) -> WebGLResult {
    let Some(shader) = state.object(ObjectKind::Shader, shader) else {
        return WebGLResult::None;
    };
    state.make_current();
    let mut params = 0i32;
    unsafe { gl_bindings::GetShaderiv(shader, pname, &mut params) }

    return match pname {
        gl_bindings::DELETE_STATUS | gl_bindings::COMPILE_STATUS | COMPLETION_STATUS_KHR => {
            if params as u32 == gl_bindings::TRUE as u32 {
                WebGLResult::Boolean(true)
            } else {
                WebGLResult::Boolean(false)
            }
        }
        _ => WebGLResult::U32(params as u32),
    };
}

pub fn canvas_native_webgl_get_shader_precision_format(
    shader_type: u32,
    precision_type: u32,
    state: &mut WebGLState,
) -> WebGLShaderPrecisionFormat {
    state.make_current();
    let mut range = [0i32; 2];
    let mut precision = 0i32;
    unsafe {
        gl_bindings::GetShaderPrecisionFormat(
            shader_type,
            precision_type,
            range.as_mut_ptr(),
            &mut precision,
        )
    }

    WebGLShaderPrecisionFormat::new(precision, range[0], range[1])
}

#[cfg(not(target_os = "windows"))]
fn rewritten_source(shader: u32, source: &str, state: &WebGLState) -> Option<String> {
    let clip_cull = (state.clip_cull_shaders() && source.contains("GL_ANGLE_clip_cull_distance"))
        .then(|| crate::multi_draw::rename_identifier(source, "GL_ANGLE_clip_cull_distance", "GL_EXT_clip_cull_distance"));
    let source = clip_cull.as_deref().unwrap_or(source);
    if !state.multi_draw_shaders() || !source.contains("GL_ANGLE_multi_draw") {
        return clip_cull;
    }
    let mut shader_type = 0;
    unsafe { gl_bindings::GetShaderiv(shader, gl_bindings::SHADER_TYPE, &mut shader_type) };
    crate::multi_draw::rewrite(source, shader_type as u32 == gl_bindings::VERTEX_SHADER).or(clip_cull)
}

#[cfg(target_os = "windows")]
fn rewritten_source(_: u32, _: &str, _: &WebGLState) -> Option<String> {
    None
}

pub(crate) fn uniform_info(info: WebGLActiveInfo) -> WebGLActiveInfo {
    if info.get_name() == crate::multi_draw::DRAW_ID {
        return WebGLActiveInfo::new("gl_DrawID".to_string(), info.get_size(), info.get_type());
    }
    info
}

pub fn canvas_native_webgl_get_shader_source(shader: u32, state: &mut WebGLState) -> String {
    let Some(shader) = state.object(ObjectKind::Shader, shader) else {
        return String::new();
    };
    if let Some(source) = state.shader_source(shader) {
        return source;
    }
    state.make_current();
    let mut length = 0i32;
    unsafe { gl_bindings::GetShaderiv(shader, gl_bindings::SHADER_SOURCE_LENGTH, &mut length) }
    let mut source = vec![0; length as usize];
    let mut len = 0;
    unsafe {
        gl_bindings::GetShaderSource(shader, length, &mut len, source.as_mut_ptr() as *mut c_char)
    }

    source.shrink_to(len.try_into().unwrap());
    let c_str = unsafe { CStr::from_ptr(source.as_ptr()) };
    c_str.to_string_lossy().to_string()
}

#[cfg(target_os = "windows")]
pub fn canvas_native_webgl_get_supported_extensions(state: &mut WebGLState) -> Vec<String> {
    crate::angle::get_supported_extensions(state)
}

/// Every WebGL extension this library implements, with the WebGL versions it exists in.
#[cfg(not(target_os = "windows"))]
const WEBGL_EXTENSIONS: &[(&str, bool, bool)] = &[
    ("ANGLE_instanced_arrays", true, false),
    ("EXT_blend_minmax", true, false),
    ("EXT_color_buffer_float", false, true),
    ("EXT_color_buffer_half_float", true, true),
    ("EXT_disjoint_timer_query", true, false),
    ("EXT_disjoint_timer_query_webgl2", false, true),
    ("EXT_sRGB", true, false),
    ("EXT_shader_texture_lod", true, false),
    ("EXT_texture_compression_bptc", true, true),
    ("EXT_texture_filter_anisotropic", true, true),
    ("KHR_parallel_shader_compile", true, true),
    ("OES_element_index_uint", true, false),
    ("OES_fbo_render_mipmap", true, false),
    ("OES_standard_derivatives", true, false),
    ("OES_texture_float", true, false),
    ("OES_texture_float_linear", true, true),
    ("OES_texture_half_float", true, false),
    ("OES_texture_half_float_linear", true, false),
    ("OES_vertex_array_object", true, false),
    ("WEBGL_clip_cull_distance", false, true),
    ("WEBGL_color_buffer_float", true, false),
    ("WEBGL_compressed_texture_astc", true, true),
    ("WEBGL_compressed_texture_atc", true, true),
    ("WEBGL_compressed_texture_etc", true, true),
    ("WEBGL_compressed_texture_etc1", true, true),
    ("WEBGL_compressed_texture_pvrtc", true, true),
    ("WEBGL_compressed_texture_s3tc", true, true),
    ("WEBGL_compressed_texture_s3tc_srgb", true, true),
    ("WEBGL_debug_renderer_info", true, true),
    ("WEBGL_depth_texture", true, false),
    ("WEBGL_draw_buffers", true, false),
    ("WEBGL_lose_context", true, true),
    ("WEBGL_multi_draw", true, true),
];

/// The WebGL names `getExtension` hands out on this context; scripts check this list by name.
#[cfg(not(target_os = "windows"))]
pub fn canvas_native_webgl_get_supported_extensions(state: &mut WebGLState) -> Vec<String> {
    let v2 = state.get_webgl_version() == WebGLVersion::V2;
    WEBGL_EXTENSIONS
        .iter()
        .filter(|(_, in_v1, in_v2)| if v2 { *in_v2 } else { *in_v1 })
        .filter(|(name, _, _)| canvas_native_webgl_get_extension(name, state).is_some())
        .map(|(name, _, _)| name.to_string())
        .collect()
}

#[cfg(not(target_os = "windows"))]
fn clip_cull_distance(
    extensions: &str,
    version: WebGLVersion,
    state: &WebGLState,
) -> Option<Box<dyn WebGLExtension>> {
    let listed = |name: &str| extensions.split(' ').any(|e| e == name);
    if version != WebGLVersion::V2 {
        return None;
    }
    if !listed("GL_ANGLE_clip_cull_distance") {
        if !listed("GL_EXT_clip_cull_distance") {
            return None;
        }
        state.enable_clip_cull_shaders();
    }
    Some(Box::new(WEBGL_clip_cull_distance))
}

#[cfg(not(target_os = "windows"))]
fn astc(extensions: &str) -> Option<Box<dyn WebGLExtension>> {
    let listed = |name: &str| extensions.split(' ').any(|e| e == name);
    listed("GL_KHR_texture_compression_astc_ldr").then(|| {
        Box::new(WEBGL_compressed_texture_astc {
            hdr: listed("GL_KHR_texture_compression_astc_hdr"),
        }) as Box<dyn WebGLExtension>
    })
}

/// Whether the context is OpenGL ES 3 or later (core instancing). Parses `VERSION`: asking ES 2
/// for `MAJOR_VERSION` would leave an error for the app's next `getError`.
#[cfg(not(any(target_os = "ios", target_os = "macos", target_os = "visionos", target_os = "tvos", target_os = "windows")))]
fn context_is_es3() -> bool {
    let version = unsafe { gl_bindings::GetString(gl_bindings::VERSION) };
    if version.is_null() {
        return false;
    }
    let version = unsafe { CStr::from_ptr(version as *const c_char) }.to_string_lossy();
    version
        .strip_prefix("OpenGL ES ")
        .and_then(|v| v.chars().next())
        .and_then(|c| c.to_digit(10))
        .is_some_and(|major| major >= 3)
}

/// Whether the context is at least GLES `major`.`minor`; ES 3 contexts only.
#[cfg(not(any(target_os = "ios", target_os = "macos", target_os = "visionos", target_os = "tvos", target_os = "windows")))]
fn es_version_at_least(major: i32, minor: i32) -> bool {
    let (mut have_major, mut have_minor) = (0, 0);

    unsafe {
        gl_bindings::GetIntegerv(gl_bindings::MAJOR_VERSION, &mut have_major);
        gl_bindings::GetIntegerv(gl_bindings::MINOR_VERSION, &mut have_minor);
    }

    (have_major, have_minor) >= (major, minor)
}

pub fn canvas_native_webgl_get_tex_parameter(
    target: u32,
    pname: u32,
    state: &mut WebGLState,
) -> i32 {
    state.make_current();
    let mut params = 0i32;
    unsafe { gl_bindings::GetTexParameteriv(target, pname, &mut params) }

    return params;
}

pub fn canvas_native_webgl_get_uniform_location(
    program: u32,
    name: &str,
    state: &mut WebGLState,
) -> i32 {
    let Some(program) = state.object(ObjectKind::Program, program) else {
        return -1;
    };
    state.make_current();
    let name = CString::new(name).unwrap();
    let ret = unsafe { gl_bindings::GetUniformLocation(program, name.as_ptr()) };

    ret
}

/// What a linked program exposes, fetched in one go so the caller can answer `getUniformLocation`,
/// `getActiveUniform`, `getAttribLocation` and the like without a round trip.
#[derive(Clone, Debug, Default)]
pub struct ProgramInfo {
    pub link_status: bool,
    pub uniforms: Vec<WebGLActiveInfo>,
    pub attributes: Vec<WebGLActiveInfo>,
    /// Name -> (location, type). An array is under both `u` and `u[0]`; its other elements are
    /// added by `insert_uniform` as they are asked for.
    pub uniform_locations: rustc_hash::FxHashMap<String, (i32, u32)>,
    pub location_types: rustc_hash::FxHashMap<i32, u32>,
    pub attribute_locations: rustc_hash::FxHashMap<String, i32>,
}

impl ProgramInfo {
    /// The type of `name` when it is an element past the first of an active uniform array.
    pub fn array_element_type(&self, name: &str) -> Option<u32> {
        let (base, index) = name.strip_suffix(']')?.rsplit_once('[')?;
        let index: i32 = index.parse().ok()?;
        self.uniforms.iter().find_map(|info| {
            let array = info.get_name().strip_suffix("[0]")?;
            (array == base && index < info.get_size()).then(|| info.get_type())
        })
    }

    pub fn insert_uniform(&mut self, name: &str, location: i32, uniform_type: u32) {
        self.uniform_locations
            .insert(name.to_string(), (location, uniform_type));
        self.location_types.insert(location, uniform_type);
    }
}

type GetActive = unsafe fn(u32, u32, i32, *mut i32, *mut i32, *mut u32, *mut c_char);

fn active_info(program: u32, index: u32, name: &mut [u8], get: GetActive) -> WebGLActiveInfo {
    let mut length = 0;
    let mut size = 0;
    let mut info_type = 0;
    unsafe {
        get(
            program,
            index,
            name.len() as i32,
            &mut length,
            &mut size,
            &mut info_type,
            name.as_mut_ptr() as *mut c_char,
        )
    }
    WebGLActiveInfo::new(gl_written_string(name, length), size, info_type)
}

pub fn canvas_native_webgl_program_info(program: u32, state: &mut WebGLState) -> ProgramInfo {
    let Some(program) = state.object(ObjectKind::Program, program) else {
        return ProgramInfo::default();
    };
    state.make_current();
    let mut info = ProgramInfo::default();
    let mut status = 0;
    unsafe { gl_bindings::GetProgramiv(program, gl_bindings::LINK_STATUS, &mut status) }
    info.link_status = status == gl_bindings::TRUE as i32;
    if !info.link_status {
        return info;
    }

    let mut count = 0;
    let mut max_length = 0;
    unsafe {
        gl_bindings::GetProgramiv(program, gl_bindings::ACTIVE_UNIFORMS, &mut count);
        gl_bindings::GetProgramiv(
            program,
            gl_bindings::ACTIVE_UNIFORM_MAX_LENGTH,
            &mut max_length,
        );
    }
    let mut name = gl_name_buffer(max_length);
    for index in 0..count.max(0) as u32 {
        let uniform = active_info(program, index, &mut name, gl_bindings::GetActiveUniform);
        let name = uniform.get_name().to_string();
        if let Ok(c_name) = CString::new(name.as_str()) {
            let location = unsafe { gl_bindings::GetUniformLocation(program, c_name.as_ptr()) };
            if location >= 0 {
                info.insert_uniform(&name, location, uniform.get_type());
                if let Some(base) = name.strip_suffix("[0]") {
                    info.uniform_locations
                        .insert(base.to_string(), (location, uniform.get_type()));
                }
            }
        }
        info.uniforms.push(uniform_info(uniform));
    }

    unsafe {
        gl_bindings::GetProgramiv(program, gl_bindings::ACTIVE_ATTRIBUTES, &mut count);
        gl_bindings::GetProgramiv(
            program,
            gl_bindings::ACTIVE_ATTRIBUTE_MAX_LENGTH,
            &mut max_length,
        );
    }
    let mut name = gl_name_buffer(max_length);
    for index in 0..count.max(0) as u32 {
        let attribute = active_info(program, index, &mut name, gl_bindings::GetActiveAttrib);
        if let Ok(c_name) = CString::new(attribute.get_name()) {
            let location = unsafe { gl_bindings::GetAttribLocation(program, c_name.as_ptr()) };
            info.attribute_locations
                .insert(attribute.get_name().to_string(), location);
        }
        info.attributes.push(attribute);
    }
    info
}

/// The type of the uniform at `location`, found without a cached `ProgramInfo`: array elements past
/// the first have locations of their own, so each is looked up.
fn uniform_type_at(program: u32, location: i32, state: &mut WebGLState) -> Option<u32> {
    let info = canvas_native_webgl_program_info(program, state);
    if let Some(uniform_type) = info.location_types.get(&location) {
        return Some(*uniform_type);
    }
    for uniform in &info.uniforms {
        let Some(base) = uniform.get_name().strip_suffix("[0]") else {
            continue;
        };
        for element in 1..uniform.get_size() {
            let Ok(name) = CString::new(format!("{base}[{element}]")) else {
                break;
            };
            if unsafe { gl_bindings::GetUniformLocation(program, name.as_ptr()) } == location {
                return Some(uniform.get_type());
            }
        }
    }
    None
}

pub fn canvas_native_webgl_get_uniform(
    program: u32,
    location: i32,
    state: &mut WebGLState,
) -> WebGLResult {
    let Some(program) = state.object(ObjectKind::Program, program) else {
        return WebGLResult::None;
    };
    state.make_current();
    match uniform_type_at(program, location, state) {
        Some(uniform_type) => {
            uniform_value(program, location, uniform_type)
        }
        None => WebGLResult::None,
    }
}

/// The value of the uniform at `location`, read as `uniform_type`.
pub fn canvas_native_webgl_get_uniform_value(
    program: u32,
    location: i32,
    uniform_type: u32,
    state: &mut WebGLState,
) -> WebGLResult {
    let Some(program) = state.object(ObjectKind::Program, program) else {
        return WebGLResult::None;
    };
    state.make_current();
    uniform_value(program, location, uniform_type)
}

fn uniform_value(program: u32, location: i32, uniform_type: u32) -> WebGLResult {
    let floats = |count: usize| {
        let mut value = vec![0f32; count];
        unsafe { gl_bindings::GetUniformfv(program, location, value.as_mut_ptr()) }
        value
    };
    let ints = |count: usize| {
        let mut value = vec![0i32; count];
        unsafe { gl_bindings::GetUniformiv(program, location, value.as_mut_ptr()) }
        value
    };
    let uints = |count: usize| {
        let mut value = vec![0u32; count];
        unsafe { gl_bindings::GetUniformuiv(program, location, value.as_mut_ptr()) }
        value
    };

    match uniform_type {
        gl_bindings::FLOAT => WebGLResult::F32(floats(1)[0]),
        gl_bindings::FLOAT_VEC2 => WebGLResult::F32Array(floats(2)),
        gl_bindings::FLOAT_VEC3 => WebGLResult::F32Array(floats(3)),
        gl_bindings::FLOAT_VEC4 | gl_bindings::FLOAT_MAT2 => WebGLResult::F32Array(floats(4)),
        gl_bindings::FLOAT_MAT2x3 | gl_bindings::FLOAT_MAT3x2 => WebGLResult::F32Array(floats(6)),
        gl_bindings::FLOAT_MAT2x4 | gl_bindings::FLOAT_MAT4x2 => WebGLResult::F32Array(floats(8)),
        gl_bindings::FLOAT_MAT3 => WebGLResult::F32Array(floats(9)),
        gl_bindings::FLOAT_MAT3x4 | gl_bindings::FLOAT_MAT4x3 => WebGLResult::F32Array(floats(12)),
        gl_bindings::FLOAT_MAT4 => WebGLResult::F32Array(floats(16)),
        gl_bindings::INT
        | gl_bindings::SAMPLER_2D
        | gl_bindings::SAMPLER_CUBE
        | gl_bindings::SAMPLER_3D
        | gl_bindings::SAMPLER_2D_SHADOW
        | gl_bindings::SAMPLER_2D_ARRAY
        | gl_bindings::SAMPLER_2D_ARRAY_SHADOW
        | gl_bindings::SAMPLER_CUBE_SHADOW
        | gl_bindings::INT_SAMPLER_2D
        | gl_bindings::INT_SAMPLER_3D
        | gl_bindings::INT_SAMPLER_CUBE
        | gl_bindings::INT_SAMPLER_2D_ARRAY
        | gl_bindings::UNSIGNED_INT_SAMPLER_2D
        | gl_bindings::UNSIGNED_INT_SAMPLER_3D
        | gl_bindings::UNSIGNED_INT_SAMPLER_CUBE
        | gl_bindings::UNSIGNED_INT_SAMPLER_2D_ARRAY => WebGLResult::I32(ints(1)[0]),
        gl_bindings::INT_VEC2 => WebGLResult::I32Array(ints(2)),
        gl_bindings::INT_VEC3 => WebGLResult::I32Array(ints(3)),
        gl_bindings::INT_VEC4 => WebGLResult::I32Array(ints(4)),
        gl_bindings::UNSIGNED_INT => WebGLResult::U32(uints(1)[0]),
        gl_bindings::UNSIGNED_INT_VEC2 => WebGLResult::U32Array(uints(2)),
        gl_bindings::UNSIGNED_INT_VEC3 => WebGLResult::U32Array(uints(3)),
        gl_bindings::UNSIGNED_INT_VEC4 => WebGLResult::U32Array(uints(4)),
        gl_bindings::BOOL => WebGLResult::Boolean(ints(1)[0] != 0),
        gl_bindings::BOOL_VEC2 => WebGLResult::BooleanArray(ints(2).iter().map(|v| *v != 0).collect()),
        gl_bindings::BOOL_VEC3 => WebGLResult::BooleanArray(ints(3).iter().map(|v| *v != 0).collect()),
        gl_bindings::BOOL_VEC4 => WebGLResult::BooleanArray(ints(4).iter().map(|v| *v != 0).collect()),
        _ => WebGLResult::None,
    }
}

pub fn canvas_native_webgl_get_vertex_attrib_offset(
    index: u32,
    pname: u32,
    state: &mut WebGLState,
) -> usize {
    state.make_current();
    let mut offset = std::ptr::null_mut();
    unsafe { gl_bindings::GetVertexAttribPointerv(index, pname, &mut offset) }

    offset as usize
}

pub fn canvas_native_webgl_get_vertex_attrib(
    index: u32,
    pname: u32,
    state: &mut WebGLState,
) -> WebGLResult {
    state.make_current();
    if pname == gl_bindings::CURRENT_VERTEX_ATTRIB {
        let mut params: Vec<f32> = vec![0., 0., 0., 0.];
        unsafe { gl_bindings::GetVertexAttribfv(index, pname, params.as_mut_ptr()) }

        return WebGLResult::F32Array(params);
    }
    let mut params = 0i32;
    unsafe { gl_bindings::GetVertexAttribiv(index, pname, &mut params) }

    match pname {
        gl_bindings::VERTEX_ATTRIB_ARRAY_ENABLED
        | gl_bindings::VERTEX_ATTRIB_ARRAY_NORMALIZED
        | gl_bindings::VERTEX_ATTRIB_ARRAY_INTEGER => WebGLResult::Boolean(params == 1),
        gl_bindings::VERTEX_ATTRIB_ARRAY_BUFFER_BINDING => {
            WebGLResult::U32(state.object_id(ObjectKind::Buffer, params as u32))
        }
        gl_bindings::VERTEX_ATTRIB_ARRAY_SIZE
        | gl_bindings::VERTEX_ATTRIB_ARRAY_STRIDE
        | gl_bindings::VERTEX_ATTRIB_ARRAY_TYPE
        | gl_bindings::VERTEX_ATTRIB_ARRAY_DIVISOR => WebGLResult::I32(params),
        _ => WebGLResult::None,
    }
}

/// Windows (ANGLE) contexts are created with reset notification.
#[cfg(target_os = "windows")]
pub fn canvas_native_webgl_get_is_context_lost(state: &mut WebGLState) -> bool {
    state.context.is_lost()
}

#[cfg(not(target_os = "windows"))]
pub fn canvas_native_webgl_get_is_context_lost(_state: &mut WebGLState) -> bool {
    // TODO improve
    false
}

pub fn canvas_native_webgl_hint(target: u32, mode: u32, state: &mut WebGLState) {
    state.make_current();
    unsafe { gl_bindings::Hint(target, mode) }
}

pub fn canvas_native_webgl_is_buffer(buffer: u32, state: &mut WebGLState) -> bool {
    let Some(buffer) = state.object_name(ObjectKind::Buffer, buffer) else {
        return false;
    };
    state.make_current();
    let ret = unsafe { gl_bindings::IsBuffer(buffer) == 1 };

    ret
}

pub fn canvas_native_webgl_is_enabled(cap: u32, state: &mut WebGLState) -> bool {
    state.make_current();
    let ret = unsafe { gl_bindings::IsEnabled(cap) == 1 };

    ret
}

pub fn canvas_native_webgl_is_framebuffer(framebuffer: u32, state: &mut WebGLState) -> bool {
    let Some(framebuffer) = state.object_name(ObjectKind::Framebuffer, framebuffer) else {
        return false;
    };
    state.make_current();
    let ret = unsafe { gl_bindings::IsFramebuffer(framebuffer) == 1 };

    ret
}

pub fn canvas_native_webgl_is_program(program: u32, state: &mut WebGLState) -> bool {
    let Some(program) = state.object_name(ObjectKind::Program, program) else {
        return false;
    };
    state.make_current();
    let ret = unsafe { gl_bindings::IsProgram(program) == 1 };

    ret
}

pub fn canvas_native_webgl_is_renderbuffer(renderbuffer: u32, state: &mut WebGLState) -> bool {
    let Some(renderbuffer) = state.object_name(ObjectKind::Renderbuffer, renderbuffer) else {
        return false;
    };
    state.make_current();
    let ret = unsafe { gl_bindings::IsRenderbuffer(renderbuffer) == 1 };

    ret
}

pub fn canvas_native_webgl_is_shader(shader: u32, state: &mut WebGLState) -> bool {
    let Some(shader) = state.object_name(ObjectKind::Shader, shader) else {
        return false;
    };
    state.make_current();
    let ret = unsafe { gl_bindings::IsShader(shader) == 1 };

    ret
}

pub fn canvas_native_webgl_is_texture(texture: u32, state: &mut WebGLState) -> bool {
    let Some(texture) = state.object_name(ObjectKind::Texture, texture) else {
        return false;
    };
    state.make_current();
    let ret = unsafe { gl_bindings::IsTexture(texture) == 1 };

    ret
}

pub fn canvas_native_webgl_line_width(width: f32, state: &mut WebGLState) {
    state.make_current();
    unsafe { gl_bindings::LineWidth(width) }
}

pub fn canvas_native_webgl_link_program(program: u32, state: &mut WebGLState) {
    let Some(program) = state.object(ObjectKind::Program, program) else {
        return;
    };
    state.make_current();
    unsafe { gl_bindings::LinkProgram(program) }
    // Queried again when needed: querying it now would wait for the link to finish.
    state.forget_program_active_uniform_blocks(program);
    state.forget_program_draw_id(program);
}

pub fn canvas_native_webgl_pixel_storei(pname: u32, param: i32, state: &mut WebGLState) {
    match pname {
        gl_bindings::UNPACK_ALIGNMENT | gl_bindings::PACK_ALIGNMENT => unsafe {
            state.make_current();
            gl_bindings::PixelStorei(pname, param);
        },
        WEBGL_UNPACK_FLIP_Y_WEBGL => {
            if param == 1 {
                state.set_flip_y(true);
            } else {
                state.set_flip_y(false);
            }
        }
        WEBGL_UNPACK_PREMULTIPLY_ALPHA_WEBGL => {
            state.set_unpack_premultiply_alpha(param == 1);
        }
        WEBGL_UNPACK_COLORSPACE_CONVERSION_WEBGL => {
            state.set_unpack_colorspace_conversion_webgl(param);
        }
        _ => {}
    }
}

pub fn canvas_native_webgl_polygon_offset(factor: f32, units: f32, state: &mut WebGLState) {
    state.make_current();
    unsafe { gl_bindings::PolygonOffset(factor, units) }
}

pub fn canvas_native_webgl_read_pixels_u8(
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    format: u32,
    pixel_type: u32,
    pixels: &mut [u8],
    state: &mut WebGLState,
) {
    state.make_current();
    unsafe {
        gl_bindings::ReadPixels(
            x,
            y,
            width,
            height,
            format,
            pixel_type,
            pixels.as_mut_ptr() as *mut c_void,
        )
    }
}

pub fn canvas_native_webgl_read_pixels_u16(
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    format: u32,
    pixel_type: u32,
    pixels: &mut [u16],
    state: &mut WebGLState,
) {
    state.make_current();
    unsafe {
        gl_bindings::ReadPixels(
            x,
            y,
            width,
            height,
            format,
            pixel_type,
            pixels.as_mut_ptr() as *mut c_void,
        )
    }
}

pub fn canvas_native_webgl_read_pixels_f32(
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    format: u32,
    pixel_type: u32,
    pixels: &mut [f32],
    state: &mut WebGLState,
) {
    state.make_current();
    unsafe {
        gl_bindings::ReadPixels(
            x,
            y,
            width,
            height,
            format,
            pixel_type,
            pixels.as_mut_ptr() as *mut c_void,
        )
    }
}

pub fn canvas_native_webgl_renderbuffer_storage(
    target: u32,
    internal_format: u32,
    width: i32,
    height: i32,
    state: &mut WebGLState,
) {
    state.make_current();
    unsafe {
        renderbuffer_storage_initialized(state, internal_format, || {
            gl_bindings::RenderbufferStorage(target, internal_format, width, height)
        })
    }
}

pub fn canvas_native_webgl_sample_coverage(value: f32, invert: bool, state: &mut WebGLState) {
    state.make_current();
    unsafe { gl_bindings::SampleCoverage(value, invert as u8) }
}

pub fn canvas_native_webgl_scissor(
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    state: &mut WebGLState,
) {
    state.make_current();
    unsafe { gl_bindings::Scissor(x, y, width, height) }
}

pub fn canvas_native_webgl_shader_source(shader: u32, source: &str, state: &mut WebGLState) {
    let Some(shader) = state.object(ObjectKind::Shader, shader) else {
        return;
    };
    state.make_current();
    let rewritten = rewritten_source(shader, source, state);
    let rewritten =
        crate::zero_init::rewrite(rewritten.as_deref().unwrap_or(source)).or(rewritten);
    state.set_shader_source(shader, rewritten.is_some().then(|| source.to_string()));
    let src = CString::new(rewritten.as_deref().unwrap_or(source)).unwrap();
    unsafe { gl_bindings::ShaderSource(shader, 1, &src.as_ptr(), std::ptr::null()) }
}

pub fn canvas_native_webgl_stencil_func(
    func: u32,
    reference: i32,
    mask: u32,
    state: &mut WebGLState,
) {
    state.make_current();
    unsafe { gl_bindings::StencilFunc(func, reference, mask) }
}

pub fn canvas_native_webgl_stencil_func_separate(
    face: u32,
    func: u32,
    reference: i32,
    mask: u32,
    state: &mut WebGLState,
) {
    state.make_current();
    match face {
        gl_bindings::FRONT_AND_BACK => {
            state.set_stencil_func_ref(reference);
            state.set_stencil_func_ref_back(reference);
            state.set_stencil_func_mask(mask);
            state.set_stencil_func_mask_back(mask);
        }
        gl_bindings::FRONT => {
            state.set_stencil_func_ref(reference);
            state.set_stencil_func_mask(mask);
        }
        gl_bindings::BACK => {
            state.set_stencil_func_ref_back(reference);
            state.set_stencil_func_mask_back(mask);
        }
        _ => {}
    }
    unsafe { gl_bindings::StencilFuncSeparate(face, func, reference, mask) }
}

pub fn canvas_native_webgl_stencil_mask(mask: u32, state: &mut WebGLState) {
    state.make_current();
    state.set_stencil_mask(mask);
    state.set_stencil_mask_back(mask);
    unsafe { gl_bindings::StencilMask(mask) }
}

pub fn canvas_native_webgl_stencil_mask_separate(face: u32, mask: u32, state: &mut WebGLState) {
    state.make_current();
    match face {
        gl_bindings::FRONT_AND_BACK => {
            state.set_stencil_mask(mask);
            state.set_stencil_mask_back(mask);
        }
        gl_bindings::FRONT => {
            state.set_stencil_mask(mask);
        }
        gl_bindings::BACK => {
            state.set_stencil_mask_back(mask);
        }
        _ => {}
    }
    unsafe { gl_bindings::StencilMaskSeparate(face, mask) }
}

pub fn canvas_native_webgl_stencil_op(fail: u32, zfail: u32, zpass: u32, state: &WebGLState) {
    state.make_current();
    unsafe { gl_bindings::StencilOp(fail, zfail, zpass) }
}

pub fn canvas_native_webgl_stencil_op_separate(
    face: u32,
    fail: u32,
    zfail: u32,
    zpass: u32,
    state: &WebGLState,
) {
    state.make_current();
    unsafe { gl_bindings::StencilOpSeparate(face, fail, zfail, zpass) }
}

/// Decoded images have no row padding, whatever `UNPACK_ALIGNMENT` the app has set.
pub(crate) struct TightRows(i32);

impl TightRows {
    pub(crate) fn new() -> Self {
        let mut alignment = 0;
        unsafe {
            gl_bindings::GetIntegerv(gl_bindings::UNPACK_ALIGNMENT, &mut alignment);
            gl_bindings::PixelStorei(gl_bindings::UNPACK_ALIGNMENT, 1);
        }
        TightRows(alignment)
    }
}

impl Drop for TightRows {
    fn drop(&mut self) {
        unsafe { gl_bindings::PixelStorei(gl_bindings::UNPACK_ALIGNMENT, self.0) }
    }
}

pub fn canvas_native_webgl_tex_image2d_asset(
    target: i32,
    level: i32,
    internalformat: i32,
    format: i32,
    image_type: i32,
    asset: &ImageAsset,
    state: &WebGLState,
) {
    if webgl1_rejects(state, internalformat as u32, Some(format as u32)) {
        return;
    }
    let mut is_rgba = false;
    let bytes = match format as u32 {
        gl_bindings::RGBA => {
            is_rgba = true;
            None
        }
        gl_bindings::RGB => asset.get_rgb_bytes(),
        gl_bindings::LUMINANCE => asset.get_luminance_bytes(),
        gl_bindings::LUMINANCE_ALPHA => asset.get_luminance_alpha_bytes(),
        gl_bindings::ALPHA => asset.get_alpha_bytes(),
        _ => None,
    };

    if is_rgba {
        asset.with_bytes_dimension(|bytes, dimension| {
            state.make_current();
            let _rows = TightRows::new();
            unsafe {
                if state.get_flip_y() {
                    let mut buffer = bytes.to_vec();
                    utils::gl::flip_in_place(
                        buffer.as_mut_ptr(),
                        buffer.len(),
                        (bytes_per_pixel(image_type as u32, format as u32) * dimension.0) as usize,
                        dimension.1 as usize,
                    );

                    gl_bindings::TexImage2D(
                        target as u32,
                        level,
                        internalformat,
                        dimension.0 as i32,
                        dimension.1 as i32,
                        0,
                        format as u32,
                        image_type as u32,
                        buffer.as_ptr() as *const c_void,
                    );

                    return;
                }

                gl_bindings::TexImage2D(
                    target as u32,
                    level,
                    internalformat,
                    dimension.0 as i32,
                    dimension.1 as i32,
                    0,
                    format as u32,
                    image_type as u32,
                    bytes.as_ptr() as *const c_void,
                );
            }
        });
        return;
    }

    if let Some(bytes) = bytes {
        let dimension = asset.dimensions();
        state.make_current();
        let _rows = TightRows::new();
        unsafe {
            if state.get_flip_y() {
                let mut buffer = bytes;
                utils::gl::flip_in_place(
                    buffer.as_mut_ptr(),
                    buffer.len(),
                    (bytes_per_pixel(image_type as u32, format as u32) * dimension.0) as usize,
                    dimension.1 as usize,
                );

                gl_bindings::TexImage2D(
                    target as u32,
                    level,
                    internalformat,
                    dimension.0 as i32,
                    dimension.1 as i32,
                    0,
                    format as u32,
                    image_type as u32,
                    buffer.as_ptr() as *const c_void,
                );

                return;
            }

            gl_bindings::TexImage2D(
                target as u32,
                level,
                internalformat,
                dimension.0 as i32,
                dimension.1 as i32,
                0,
                format as u32,
                image_type as u32,
                bytes.as_ptr() as *const c_void,
            );
        }
    }
}

/// The context's drawing buffer as an image (a WebGL canvas used as an image source): RGBA8, top
/// row first, from its default framebuffer whatever it has bound. Leaves `source` current.
pub fn canvas_native_webgl_read_drawing_buffer(source: &mut WebGLState) -> (i32, i32, Vec<u8>) {
    source.make_current();
    let width = source.get_drawing_buffer_width();
    let height = source.get_drawing_buffer_height();
    let row = (width * 4) as usize;
    let mut buf = vec![0u8; row * height as usize];
    let is_webgl2 = source.get_webgl_version() == WebGLVersion::V2;
    unsafe {
        let mut framebuffer = 0;
        gl_bindings::GetIntegerv(gl_bindings::FRAMEBUFFER_BINDING, &mut framebuffer);
        let mut pack_buffer = 0;
        let mut pack_alignment = 4;
        gl_bindings::GetIntegerv(gl_bindings::PACK_ALIGNMENT, &mut pack_alignment);
        if is_webgl2 {
            gl_bindings::GetIntegerv(gl_bindings::PIXEL_PACK_BUFFER_BINDING, &mut pack_buffer);
            gl_bindings::BindBuffer(gl_bindings::PIXEL_PACK_BUFFER, 0);
        }
        // The drawing buffer: framebuffer 0, or on iOS the view's own (what binding null means).
        canvas_native_webgl_bind_frame_buffer(gl_bindings::FRAMEBUFFER, 0, source);
        gl_bindings::PixelStorei(gl_bindings::PACK_ALIGNMENT, 4);
        gl_bindings::ReadPixels(
            0,
            0,
            width,
            height,
            gl_bindings::RGBA,
            gl_bindings::UNSIGNED_BYTE,
            buf.as_mut_ptr() as *mut c_void,
        );
        gl_bindings::PixelStorei(gl_bindings::PACK_ALIGNMENT, pack_alignment);
        gl_bindings::BindFramebuffer(gl_bindings::FRAMEBUFFER, framebuffer as u32);
        if is_webgl2 {
            gl_bindings::BindBuffer(gl_bindings::PIXEL_PACK_BUFFER, pack_buffer as u32);
        }
    }
    // GL reads bottom-up; an image is top-down.
    let rows = height as usize;
    for y in 0..rows / 2 {
        let (upper, lower) = buf.split_at_mut((rows - 1 - y) * row);
        upper[y * row..(y + 1) * row].swap_with_slice(&mut lower[..row]);
    }
    (width, height, buf)
}

/// `source`'s drawing buffer (`canvas_native_webgl_read_drawing_buffer`) for upload into
/// `context`, which is current again afterwards.
pub fn canvas_native_webgl_read_webgl_pixels(
    source: &mut WebGLState,
    context: &mut WebGLState,
) -> (i32, i32, Vec<u8>) {
    context.remove_if_current();
    let pixels = canvas_native_webgl_read_drawing_buffer(source);
    context.make_current();
    pixels
}

//    texImage2D(target, level, internalformat, width, height, border, format, type)
//    texImage2D(target, level, internalformat, width, height, border, format, type, pixels) // pixels is instance of ArrayBufferView
//    texImage2D(target, level, internalformat, format, type)
//    texImage2D(target, level, internalformat, format, type, pixels)

pub fn canvas_native_webgl_tex_image2d_image_none(
    target: i32,
    level: i32,
    internalformat: i32,
    format: i32,
    image_type: i32,
    state: &WebGLState,
) {
    if webgl1_rejects(state, internalformat as u32, Some(format as u32)) {
        return;
    }
    state.make_current();
    unsafe {
        gl_bindings::TexImage2D(
            target as u32,
            level,
            internalformat,
            0,
            0,
            0,
            format as u32,
            image_type as u32,
            std::ptr::null(),
        );
    }
}

pub fn canvas_native_webgl_tex_image2d(
    target: i32,
    level: i32,
    internalformat: i32,
    width: i32,
    height: i32,
    border: i32,
    format: i32,
    image_type: i32,
    buf: &[u8],
    state: &WebGLState,
) {
    if webgl1_rejects(state, internalformat as u32, Some(format as u32)) {
        return;
    }
    state.make_current();

    unsafe {
        if state.get_flip_y() {
            let mut buffer = buf.to_vec();
            utils::gl::flip_in_place(
                buffer.as_mut_ptr(),
                buffer.len(),
                (bytes_per_pixel(image_type as u32, format as u32) as i32 * width) as usize,
                height as usize,
            );

            gl_bindings::TexImage2D(
                target as u32,
                level,
                internalformat,
                width,
                height,
                border,
                format as u32,
                image_type as u32,
                buffer.as_ptr() as *const c_void,
            );

            return;
        }

        gl_bindings::TexImage2D(
            target as u32,
            level,
            internalformat,
            width,
            height,
            border,
            format as u32,
            image_type as u32,
            buf.as_ptr() as *const c_void,
        );
    }
}

pub fn canvas_native_webgl_tex_image2d_none(
    target: i32,
    level: i32,
    internalformat: i32,
    width: i32,
    height: i32,
    border: i32,
    format: i32,
    image_type: i32,
    state: &WebGLState,
) {
    if webgl1_rejects(state, internalformat as u32, Some(format as u32)) {
        return;
    }
    state.make_current();
    unsafe {
        tex_image_zeroed(
            state,
            target as u32,
            level,
            internalformat,
            width,
            height,
            None,
            border,
            format as u32,
            image_type as u32,
        );
    }
}

/// Uploads from tightly packed memory, whatever unpack state the app has set.
struct DefaultUnpack {
    _rows: TightRows,
    layout: Option<[i32; 5]>,
    buffer: i32,
}

impl DefaultUnpack {
    const LAYOUT: [u32; 5] = [
        gl_bindings::UNPACK_ROW_LENGTH,
        gl_bindings::UNPACK_IMAGE_HEIGHT,
        gl_bindings::UNPACK_SKIP_PIXELS,
        gl_bindings::UNPACK_SKIP_ROWS,
        gl_bindings::UNPACK_SKIP_IMAGES,
    ];

    unsafe fn new(webgl2: bool) -> Self {
        let mut buffer = 0;
        let layout = webgl2.then(|| {
            gl_bindings::GetIntegerv(gl_bindings::PIXEL_UNPACK_BUFFER_BINDING, &mut buffer);
            if buffer != 0 {
                gl_bindings::BindBuffer(gl_bindings::PIXEL_UNPACK_BUFFER, 0);
            }
            Self::LAYOUT.map(|pname| {
                let mut value = 0;
                gl_bindings::GetIntegerv(pname, &mut value);
                gl_bindings::PixelStorei(pname, 0);
                value
            })
        });
        Self {
            _rows: TightRows::new(),
            layout,
            buffer,
        }
    }
}

impl Drop for DefaultUnpack {
    fn drop(&mut self) {
        unsafe {
            for (pname, value) in Self::LAYOUT.iter().zip(self.layout.iter().flatten()) {
                gl_bindings::PixelStorei(*pname, *value);
            }
            if self.buffer != 0 {
                gl_bindings::BindBuffer(gl_bindings::PIXEL_UNPACK_BUFFER, self.buffer as u32);
            }
        }
    }
}

/// `TexImage2D`, or `TexImage3D` with `depth`, with no data. WebGL textures start zeroed, and at
/// depth 1, where GL leaves them undefined.
pub(crate) unsafe fn tex_image_zeroed(
    state: &WebGLState,
    target: u32,
    level: i32,
    internalformat: i32,
    width: i32,
    height: i32,
    depth: Option<i32>,
    border: i32,
    format: u32,
    type_: u32,
) {
    let allocate = |pixels: *const c_void| match depth {
        Some(depth) => gl_bindings::TexImage3D(
            target,
            level,
            internalformat,
            width,
            height,
            depth,
            border,
            format,
            type_,
            pixels,
        ),
        None => gl_bindings::TexImage2D(
            target,
            level,
            internalformat,
            width,
            height,
            border,
            format,
            type_,
            pixels,
        ),
    };
    let webgl2 = state.get_webgl_version() == WebGLVersion::V2;

    // ANGLE (Windows) initializes resources itself.
    if cfg!(target_os = "windows") || width <= 0 || height <= 0 || depth.is_some_and(|d| d <= 0) {
        return allocate(std::ptr::null());
    }
    if webgl2 {
        let mut unpack = 0;
        gl_bindings::GetIntegerv(gl_bindings::PIXEL_UNPACK_BUFFER_BINDING, &mut unpack);
        if unpack != 0 {
            return allocate(std::ptr::null());
        }
    }

    let face = (gl_bindings::TEXTURE_CUBE_MAP_POSITIVE_X..=gl_bindings::TEXTURE_CUBE_MAP_NEGATIVE_Z)
        .contains(&target);
    let buffers = match format {
        gl_bindings::DEPTH_COMPONENT => gl_bindings::DEPTH_BUFFER_BIT,
        gl_bindings::DEPTH_STENCIL => gl_bindings::DEPTH_BUFFER_BIT | gl_bindings::STENCIL_BUFFER_BIT,
        _ => gl_bindings::COLOR_BUFFER_BIT,
    };
    let clearable = depth.is_none()
        && (target == gl_bindings::TEXTURE_2D || face)
        && if buffers == gl_bindings::COLOR_BUFFER_BIT {
            (webgl2 || level == 0)
                && format == gl_bindings::RGBA
                && type_ == gl_bindings::UNSIGNED_BYTE
                && (internalformat == gl_bindings::RGBA as i32
                    || internalformat == gl_bindings::RGBA8 as i32)
        } else {
            webgl2
        };
    if clearable {
        if !allocated(state, || allocate(std::ptr::null())) {
            return;
        }
        if clear_levels(buffers, webgl2, target, level..level + 1, 1) {
            return;
        }
    }

    let count = (width as usize)
        .checked_mul(height as usize)
        .and_then(|n| n.checked_mul(depth.unwrap_or(1) as usize));
    let Some(pixels) = count.and_then(|count| initial_pixels(format, type_, count)) else {
        return allocate(std::ptr::null());
    };
    let _unpack = DefaultUnpack::new(webgl2);
    allocate(pixels.as_ptr() as *const c_void);
}

/// `TexStorage2D`, or `TexStorage3D` with `depth`, starting as [`tex_image_zeroed`] does.
pub(crate) unsafe fn tex_storage_zeroed(
    state: &WebGLState,
    target: u32,
    levels: i32,
    internalformat: u32,
    width: i32,
    height: i32,
    depth: Option<i32>,
) {
    let allocate = || match depth {
        Some(depth) => {
            gl_bindings::TexStorage3D(target, levels, internalformat, width, height, depth)
        }
        None => gl_bindings::TexStorage2D(target, levels, internalformat, width, height),
    };
    // ANGLE (Windows) initializes resources itself.
    if cfg!(target_os = "windows") {
        return allocate();
    }
    if !allocated(state, allocate) {
        return;
    }

    let layers = depth.unwrap_or(1);
    let block = compressed_block(internalformat);
    if block.is_none() && clear_levels(attachments(internalformat), true, target, 0..levels, layers)
    {
        return;
    }

    let _unpack = DefaultUnpack::new(true);
    let faces = if target == gl_bindings::TEXTURE_CUBE_MAP {
        gl_bindings::TEXTURE_CUBE_MAP_POSITIVE_X..=gl_bindings::TEXTURE_CUBE_MAP_NEGATIVE_Z
    } else {
        target..=target
    };
    for level in 0..levels {
        let (width, height) = ((width >> level).max(1), (height >> level).max(1));
        let layers = layers_at(target, layers, level);
        if let Some((block_width, block_height, bytes)) = block {
            let blocks = (width as usize).div_ceil(block_width) * (height as usize).div_ceil(block_height);
            let zeros = vec![0u8; blocks * bytes * layers as usize];
            let (size, zeros) = (zeros.len() as i32, zeros.as_ptr() as *const c_void);
            for face in faces.clone() {
                if depth.is_some() {
                    gl_bindings::CompressedTexSubImage3D(
                        face, level, 0, 0, 0, width, height, layers, internalformat, size, zeros,
                    );
                } else {
                    gl_bindings::CompressedTexSubImage2D(
                        face, level, 0, 0, width, height, internalformat, size, zeros,
                    );
                }
            }
        } else if let Some((format, type_)) = upload_format(internalformat) {
            let count = width as usize * height as usize * layers as usize;
            let Some(pixels) = initial_pixels(format, type_, count) else {
                break;
            };
            let pixels = pixels.as_ptr() as *const c_void;
            for face in faces.clone() {
                if depth.is_some() {
                    gl_bindings::TexSubImage3D(
                        face, level, 0, 0, 0, width, height, layers, format, type_, pixels,
                    );
                } else {
                    gl_bindings::TexSubImage2D(
                        face, level, 0, 0, width, height, format, type_, pixels,
                    );
                }
            }
        }
    }
    // The app did not make these calls.
    for _ in 0..8 {
        if gl_bindings::GetError() == gl_bindings::NO_ERROR {
            break;
        }
    }
}

/// Runs `allocate`, and returns whether GL accepted it. A refused call keeps the old storage.
unsafe fn allocated(state: &WebGLState, allocate: impl FnOnce()) -> bool {
    let earlier = gl_bindings::GetError();
    if earlier != gl_bindings::NO_ERROR {
        state.set_webgl_error(earlier);
    }
    allocate();
    let error = gl_bindings::GetError();
    if error != gl_bindings::NO_ERROR {
        state.set_webgl_error(error);
    }
    error == gl_bindings::NO_ERROR
}

/// Zeros, or depth 1 with stencil 0.
fn initial_pixels(format: u32, type_: u32, count: usize) -> Option<Vec<u8>> {
    let pixel: &[u8] = match (format, type_) {
        (gl_bindings::DEPTH_COMPONENT, gl_bindings::UNSIGNED_SHORT) => &[0xFF; 2],
        (gl_bindings::DEPTH_COMPONENT, gl_bindings::FLOAT) => &1f32.to_ne_bytes(),
        (gl_bindings::DEPTH_COMPONENT, _) => &[0xFF; 4],
        (gl_bindings::DEPTH_STENCIL, gl_bindings::FLOAT_32_UNSIGNED_INT_24_8_REV) => {
            &(1f32.to_bits() as u64).to_le_bytes()
        }
        (gl_bindings::DEPTH_STENCIL, _) => &0xFFFF_FF00u32.to_ne_bytes(),
        _ => {
            let size = count.checked_mul(bytes_per_pixel(type_, format) as usize)?;
            return (size > 0).then(|| vec![0; size]);
        }
    };
    count.checked_mul(pixel.len())?;
    Some(pixel.repeat(count))
}

/// The format and type that upload a sized format GL cannot always render to.
fn upload_format(internalformat: u32) -> Option<(u32, u32)> {
    use gl_bindings::*;
    Some(match internalformat {
        SRGB8 => (RGB, UNSIGNED_BYTE),
        R8_SNORM => (RED, BYTE),
        RG8_SNORM => (RG, BYTE),
        RGB8_SNORM => (RGB, BYTE),
        RGBA8_SNORM => (RGBA, BYTE),
        RGB9_E5 => (RGB, UNSIGNED_INT_5_9_9_9_REV),
        R11F_G11F_B10F => (RGB, UNSIGNED_INT_10F_11F_11F_REV),
        R16F => (RED, HALF_FLOAT),
        RG16F => (RG, HALF_FLOAT),
        RGB16F => (RGB, HALF_FLOAT),
        RGBA16F => (RGBA, HALF_FLOAT),
        R32F => (RED, FLOAT),
        RG32F => (RG, FLOAT),
        RGB32F => (RGB, FLOAT),
        RGBA32F => (RGBA, FLOAT),
        RGB8UI => (RGB_INTEGER, UNSIGNED_BYTE),
        RGB8I => (RGB_INTEGER, BYTE),
        RGB16UI => (RGB_INTEGER, UNSIGNED_SHORT),
        RGB16I => (RGB_INTEGER, SHORT),
        RGB32UI => (RGB_INTEGER, UNSIGNED_INT),
        RGB32I => (RGB_INTEGER, INT),
        _ => return None,
    })
}

/// Width, height and bytes of a compressed format's block.
fn compressed_block(internalformat: u32) -> Option<(usize, usize, usize)> {
    const ASTC: [(usize, usize); 14] = [
        (4, 4),
        (5, 4),
        (5, 5),
        (6, 5),
        (6, 6),
        (8, 5),
        (8, 6),
        (8, 8),
        (10, 5),
        (10, 6),
        (10, 8),
        (10, 10),
        (12, 10),
        (12, 12),
    ];
    Some(match internalformat {
        // S3TC, RGTC, BPTC, ETC2 and EAC
        0x83F0..=0x83F1 | 0x8C4C..=0x8C4D | 0x8DBB..=0x8DBC => (4, 4, 8),
        0x83F2..=0x83F3 | 0x8C4E..=0x8C4F | 0x8DBD..=0x8DBE | 0x8E8C..=0x8E8F => (4, 4, 16),
        0x9270..=0x9271 | 0x9274..=0x9277 => (4, 4, 8),
        0x9272..=0x9273 | 0x9278..=0x9279 => (4, 4, 16),
        0x93B0..=0x93BD | 0x93D0..=0x93DD => {
            let (width, height) = ASTC[(internalformat & 0xF) as usize];
            (width, height, 16)
        }
        _ => return None,
    })
}

/// Only a 3D texture has fewer layers at smaller levels.
fn layers_at(target: u32, layers: i32, level: i32) -> i32 {
    if target == gl_bindings::TEXTURE_3D {
        (layers >> level).max(1)
    } else {
        layers
    }
}

/// Clears `levels` of the texture bound to `target` through a framebuffer. `false` when they
/// cannot be attached to one.
unsafe fn clear_levels(
    buffers: u32,
    webgl2: bool,
    target: u32,
    levels: std::ops::Range<i32>,
    layers: i32,
) -> bool {
    const POSITIVE_X: u32 = gl_bindings::TEXTURE_CUBE_MAP_POSITIVE_X;
    let face = (POSITIVE_X..=gl_bindings::TEXTURE_CUBE_MAP_NEGATIVE_Z).contains(&target);
    let cube = target == gl_bindings::TEXTURE_CUBE_MAP;
    let layered = matches!(target, gl_bindings::TEXTURE_2D_ARRAY | gl_bindings::TEXTURE_3D);
    let mut texture = 0;
    gl_bindings::GetIntegerv(
        match target {
            gl_bindings::TEXTURE_2D_ARRAY => gl_bindings::TEXTURE_BINDING_2D_ARRAY,
            gl_bindings::TEXTURE_3D => gl_bindings::TEXTURE_BINDING_3D,
            _ if face || cube => gl_bindings::TEXTURE_BINDING_CUBE_MAP,
            _ => gl_bindings::TEXTURE_BINDING_2D,
        },
        &mut texture,
    );
    let texture = texture as u32;
    let images = levels.flat_map(|level| {
        let count = if cube { 6 } else { layers_at(target, layers, level) };
        (0..count).map(move |layer| (level, layer))
    });
    clear_attachments(buffers, webgl2, images, |binding, attachment, (level, layer)| {
        if layered {
            gl_bindings::FramebufferTextureLayer(binding, attachment, texture, level, layer);
        } else {
            let target = if cube { POSITIVE_X + layer as u32 } else { target };
            gl_bindings::FramebufferTexture2D(binding, attachment, target, texture, level);
        }
    })
}

/// The buffers that a sized format has.
fn attachments(internal_format: u32) -> u32 {
    match internal_format {
        gl_bindings::DEPTH_COMPONENT16
        | gl_bindings::DEPTH_COMPONENT24
        | gl_bindings::DEPTH_COMPONENT32F => gl_bindings::DEPTH_BUFFER_BIT,
        gl_bindings::DEPTH24_STENCIL8 | gl_bindings::DEPTH32F_STENCIL8 => {
            gl_bindings::DEPTH_BUFFER_BIT | gl_bindings::STENCIL_BUFFER_BIT
        }
        gl_bindings::STENCIL_INDEX8 => gl_bindings::STENCIL_BUFFER_BIT,
        _ => gl_bindings::COLOR_BUFFER_BIT,
    }
}

/// WebGL storage starts cleared; GL leaves it undefined.
pub(crate) unsafe fn renderbuffer_storage_initialized(
    state: &WebGLState,
    internal_format: u32,
    allocate: impl FnOnce(),
) {
    // ANGLE clears it.
    if cfg!(target_os = "windows") {
        return allocate();
    }
    if !allocated(state, allocate) {
        return;
    }
    let mut renderbuffer = 0;
    gl_bindings::GetIntegerv(gl_bindings::RENDERBUFFER_BINDING, &mut renderbuffer);
    clear_attachments(
        attachments(internal_format),
        state.get_webgl_version() == WebGLVersion::V2,
        [()],
        |binding, attachment, _| {
            gl_bindings::FramebufferRenderbuffer(
                binding,
                attachment,
                gl_bindings::RENDERBUFFER,
                renderbuffer as u32,
            )
        },
    );
}

/// Clears each of `images`, which `attach` puts on a framebuffer's attachment point. Returns
/// `false` when the framebuffer is incomplete.
unsafe fn clear_attachments<T: Copy>(
    buffers: u32,
    webgl2: bool,
    images: impl IntoIterator<Item = T>,
    attach: impl Fn(u32, u32, T),
) -> bool {
    let attach_all = |binding, image| {
        for (buffer, attachment) in [
            (gl_bindings::COLOR_BUFFER_BIT, gl_bindings::COLOR_ATTACHMENT0),
            (gl_bindings::DEPTH_BUFFER_BIT, gl_bindings::DEPTH_ATTACHMENT),
            (gl_bindings::STENCIL_BUFFER_BIT, gl_bindings::STENCIL_ATTACHMENT),
        ] {
            if buffers & buffer != 0 {
                attach(binding, attachment, image);
            }
        }
    };
    let mut images = images.into_iter();
    let Some(first) = images.next() else {
        return true;
    };
    let (binding, binding_query) = if webgl2 {
        (gl_bindings::DRAW_FRAMEBUFFER, gl_bindings::DRAW_FRAMEBUFFER_BINDING)
    } else {
        (gl_bindings::FRAMEBUFFER, gl_bindings::FRAMEBUFFER_BINDING)
    };
    let mut previous = 0;
    gl_bindings::GetIntegerv(binding_query, &mut previous);

    let mut framebuffer = 0;
    gl_bindings::GenFramebuffers(1, &mut framebuffer);
    gl_bindings::BindFramebuffer(binding, framebuffer);
    attach_all(binding, first);
    let complete = gl_bindings::CheckFramebufferStatus(binding) == gl_bindings::FRAMEBUFFER_COMPLETE;
    if complete {
        let mut color = [0f32; 4];
        let mut color_mask = [0u8; 4];
        let mut depth = 0f32;
        let mut depth_mask = 0u8;
        let mut stencil = 0;
        let mut stencil_mask = 0;
        gl_bindings::GetFloatv(gl_bindings::COLOR_CLEAR_VALUE, color.as_mut_ptr());
        gl_bindings::GetBooleanv(gl_bindings::COLOR_WRITEMASK, color_mask.as_mut_ptr());
        gl_bindings::GetFloatv(gl_bindings::DEPTH_CLEAR_VALUE, &mut depth);
        gl_bindings::GetBooleanv(gl_bindings::DEPTH_WRITEMASK, &mut depth_mask);
        gl_bindings::GetIntegerv(gl_bindings::STENCIL_CLEAR_VALUE, &mut stencil);
        gl_bindings::GetIntegerv(gl_bindings::STENCIL_WRITEMASK, &mut stencil_mask);
        let scissor = gl_bindings::IsEnabled(gl_bindings::SCISSOR_TEST) != 0;
        let discard = webgl2 && gl_bindings::IsEnabled(gl_bindings::RASTERIZER_DISCARD) != 0;

        gl_bindings::ClearColor(0., 0., 0., 0.);
        gl_bindings::ColorMask(1, 1, 1, 1);
        gl_bindings::ClearDepthf(1.);
        gl_bindings::DepthMask(1);
        gl_bindings::ClearStencil(0);
        gl_bindings::StencilMaskSeparate(gl_bindings::FRONT, u32::MAX);
        gl_bindings::Disable(gl_bindings::SCISSOR_TEST);
        if discard {
            gl_bindings::Disable(gl_bindings::RASTERIZER_DISCARD);
        }
        clear_bound(buffers, binding, webgl2);
        for image in images {
            attach_all(binding, image);
            clear_bound(buffers, binding, webgl2);
        }

        gl_bindings::ClearColor(color[0], color[1], color[2], color[3]);
        gl_bindings::ColorMask(color_mask[0], color_mask[1], color_mask[2], color_mask[3]);
        gl_bindings::ClearDepthf(depth);
        gl_bindings::DepthMask(depth_mask);
        gl_bindings::ClearStencil(stencil);
        gl_bindings::StencilMaskSeparate(gl_bindings::FRONT, stencil_mask as u32);
        if scissor {
            gl_bindings::Enable(gl_bindings::SCISSOR_TEST);
        }
        if discard {
            gl_bindings::Enable(gl_bindings::RASTERIZER_DISCARD);
        }
    }
    gl_bindings::BindFramebuffer(binding, previous as u32);
    gl_bindings::DeleteFramebuffers(1, &framebuffer);
    complete
}

unsafe fn clear_bound(buffers: u32, binding: u32, webgl2: bool) {
    if webgl2 && buffers == gl_bindings::COLOR_BUFFER_BIT {
        // glClear does not cover integer formats.
        let mut kind = 0;
        gl_bindings::GetFramebufferAttachmentParameteriv(
            binding,
            gl_bindings::COLOR_ATTACHMENT0,
            gl_bindings::FRAMEBUFFER_ATTACHMENT_COMPONENT_TYPE,
            &mut kind,
        );
        match kind as u32 {
            gl_bindings::INT => {
                return gl_bindings::ClearBufferiv(gl_bindings::COLOR, 0, [0i32; 4].as_ptr())
            }
            gl_bindings::UNSIGNED_INT => {
                return gl_bindings::ClearBufferuiv(gl_bindings::COLOR, 0, [0u32; 4].as_ptr())
            }
            _ => {}
        }
    }
    gl_bindings::Clear(buffers);
}

pub fn canvas_native_webgl_tex_parameterf(target: u32, pname: u32, param: f32, state: &WebGLState) {
    state.make_current();
    unsafe { gl_bindings::TexParameterf(target, pname, param) }
}

pub fn canvas_native_webgl_tex_parameteri(target: u32, pname: u32, param: i32, state: &WebGLState) {
    state.make_current();
    unsafe { gl_bindings::TexParameteri(target, pname, param) }
}

pub fn canvas_native_webgl_tex_sub_image2d_asset(
    target: u32,
    level: i32,
    xoffset: i32,
    yoffset: i32,
    format: u32,
    image_type: i32,
    asset: &ImageAsset,
    state: &WebGLState,
) {
    let mut is_rgba = false;
    let bytes = match format {
        gl_bindings::RGBA => {
            is_rgba = true;
            None
        }
        gl_bindings::RGB => asset.get_rgb_bytes(),
        gl_bindings::LUMINANCE => asset.get_luminance_bytes(),
        gl_bindings::LUMINANCE_ALPHA => asset.get_luminance_alpha_bytes(),
        gl_bindings::ALPHA => asset.get_alpha_bytes(),
        _ => None,
    };

    if is_rgba {
        asset.with_bytes_dimension(|bytes, dimension| {
            state.make_current();
            let _rows = TightRows::new();
            if state.get_flip_y() {
                let mut buffer = bytes.to_vec();
                utils::gl::flip_in_place(
                    buffer.as_mut_ptr(),
                    bytes.len(),
                    (bytes_per_pixel(image_type as u32, format) * dimension.0) as usize,
                    dimension.1 as usize,
                );

                unsafe {
                    gl_bindings::TexSubImage2D(
                        target,
                        level,
                        xoffset,
                        yoffset,
                        dimension.0 as i32,
                        dimension.1 as i32,
                        format,
                        image_type as u32,
                        buffer.as_ptr() as *const c_void,
                    );
                }

                return;
            }
            unsafe {
                gl_bindings::TexSubImage2D(
                    target,
                    level,
                    xoffset,
                    yoffset,
                    dimension.0 as i32,
                    dimension.1 as i32,
                    format,
                    image_type as u32,
                    bytes.as_ptr() as *const c_void,
                );
            }
        });
        return;
    }

    if let Some(bytes) = bytes {
        let dimension = asset.dimensions();
        state.make_current();
        let _rows = TightRows::new();
        if state.get_flip_y() {
            let mut buffer = bytes;
            utils::gl::flip_in_place(
                buffer.as_mut_ptr(),
                buffer.len(),
                (bytes_per_pixel(image_type as u32, format) * dimension.0) as usize,
                dimension.1 as usize,
            );

            unsafe {
                gl_bindings::TexSubImage2D(
                    target,
                    level,
                    xoffset,
                    yoffset,
                    dimension.0 as i32,
                    dimension.1 as i32,
                    format,
                    image_type as u32,
                    buffer.as_ptr() as *const c_void,
                );
            }

            return;
        }
        unsafe {
            gl_bindings::TexSubImage2D(
                target,
                level,
                xoffset,
                yoffset,
                dimension.0 as i32,
                dimension.1 as i32,
                format,
                image_type as u32,
                bytes.as_ptr() as *const c_void,
            );
        }
    }
}

pub fn canvas_native_webgl_tex_sub_image2d(
    target: u32,
    level: i32,
    xoffset: i32,
    yoffset: i32,
    width: i32,
    height: i32,
    format: u32,
    image_type: i32,
    buf: &[u8],
    state: &WebGLState,
) {
    state.make_current();
    if state.get_flip_y() {
        let mut buffer = buf.to_vec();
        utils::gl::flip_in_place(
            buffer.as_mut_ptr(),
            buf.len(),
            (bytes_per_pixel(image_type as u32, format) as i32 * width) as usize,
            height as usize,
        );

        unsafe {
            gl_bindings::TexSubImage2D(
                target,
                level,
                xoffset,
                yoffset,
                width,
                height,
                format,
                image_type as u32,
                buffer.as_ptr() as *const c_void,
            );
        }

        return;
    }
    unsafe {
        gl_bindings::TexSubImage2D(
            target,
            level,
            xoffset,
            yoffset,
            width,
            height,
            format,
            image_type as u32,
            buf.as_ptr() as *const c_void,
        );
    }
}

pub fn canvas_native_webgl_tex_sub_image2d_offset(
    target: u32,
    level: i32,
    xoffset: i32,
    yoffset: i32,
    width: i32,
    height: i32,
    format: u32,
    image_type: i32,
    offset: i64,
    state: &WebGLState,
) {
    state.make_current();

    unsafe {
        gl_bindings::TexSubImage2D(
            target,
            level,
            xoffset,
            yoffset,
            width,
            height,
            format,
            image_type as u32,
            offset as *const c_void,
        );
    }
}

pub fn canvas_native_webgl_uniform1f(location: i32, v0: f32, state: &WebGLState) {
    state.make_current();
    unsafe { gl_bindings::Uniform1f(location, v0) }
}

pub fn canvas_native_webgl_uniform1fv(location: i32, value: &[f32], state: &WebGLState) {
    state.make_current();
    unsafe {
        let count = value.len();
        gl_bindings::Uniform1fv(location, count.try_into().unwrap(), value.as_ptr())
    }
}

pub fn canvas_native_webgl_uniform1i(location: i32, v0: i32, state: &WebGLState) {
    state.make_current();
    unsafe { gl_bindings::Uniform1i(location, v0) }
}

pub fn canvas_native_webgl_uniform1iv(location: i32, value: &[i32], state: &WebGLState) {
    state.make_current();
    unsafe {
        let count = value.len();
        gl_bindings::Uniform1iv(location, count.try_into().unwrap(), value.as_ptr())
    }
}

pub fn canvas_native_webgl_uniform2f(location: i32, v0: f32, v1: f32, state: &WebGLState) {
    state.make_current();
    unsafe { gl_bindings::Uniform2f(location, v0, v1) }
}

pub fn canvas_native_webgl_uniform2fv(location: i32, value: &[f32], state: &WebGLState) {
    state.make_current();
    unsafe {
        let count = value.len() / 2;
        gl_bindings::Uniform2fv(location, count.try_into().unwrap(), value.as_ptr())
    }
}

pub fn canvas_native_webgl_uniform2i(location: i32, v0: i32, v1: i32, state: &WebGLState) {
    state.make_current();
    unsafe { gl_bindings::Uniform2i(location, v0, v1) }
}

pub fn canvas_native_webgl_uniform2iv(location: i32, value: &[i32], state: &WebGLState) {
    state.make_current();
    unsafe {
        let count = value.len() / 2;
        gl_bindings::Uniform2iv(location, count.try_into().unwrap(), value.as_ptr())
    }
}

pub fn canvas_native_webgl_uniform3f(location: i32, v0: f32, v1: f32, v2: f32, state: &WebGLState) {
    state.make_current();
    unsafe { gl_bindings::Uniform3f(location, v0, v1, v2) }
}

pub fn canvas_native_webgl_uniform3fv(location: i32, value: &[f32], state: &WebGLState) {
    state.make_current();
    unsafe {
        let count = value.len() / 3;
        gl_bindings::Uniform3fv(location, count.try_into().unwrap(), value.as_ptr())
    }
}

pub fn canvas_native_webgl_uniform3i(location: i32, v0: i32, v1: i32, v2: i32, state: &WebGLState) {
    state.make_current();
    unsafe { gl_bindings::Uniform3i(location, v0, v1, v2) }
}

pub fn canvas_native_webgl_uniform3iv(location: i32, value: &[i32], state: &WebGLState) {
    state.make_current();
    unsafe {
        let count = value.len() / 3;
        gl_bindings::Uniform3iv(location, count.try_into().unwrap(), value.as_ptr())
    }
}

pub fn canvas_native_webgl_uniform4f(
    location: i32,
    v0: f32,
    v1: f32,
    v2: f32,
    v3: f32,
    state: &WebGLState,
) {
    state.make_current();
    unsafe { gl_bindings::Uniform4f(location, v0, v1, v2, v3) }
}

pub fn canvas_native_webgl_uniform4fv(location: i32, value: &[f32], state: &WebGLState) {
    state.make_current();
    unsafe {
        let count = value.len() / 4;
        gl_bindings::Uniform4fv(location, count.try_into().unwrap(), value.as_ptr())
    }
}

pub fn canvas_native_webgl_uniform4i(
    location: i32,
    v0: i32,
    v1: i32,
    v2: i32,
    v3: i32,
    state: &WebGLState,
) {
    state.make_current();
    unsafe { gl_bindings::Uniform4i(location, v0, v1, v2, v3) }
}

pub fn canvas_native_webgl_uniform4iv(location: i32, value: &[i32], state: &WebGLState) {
    state.make_current();
    unsafe {
        let count = value.len() / 4;
        gl_bindings::Uniform4iv(location, count.try_into().unwrap(), value.as_ptr())
    }
}

pub fn canvas_native_webgl_uniform_matrix2fv(
    location: i32,
    transpose: bool,
    value: &[f32],
    state: &WebGLState,
) {
    state.make_current();
    unsafe {
        let count = value.len() / 4;
        gl_bindings::UniformMatrix2fv(
            location,
            count.try_into().unwrap(),
            transpose as u8,
            value.as_ptr(),
        )
    }
}

pub fn canvas_native_webgl_uniform_matrix3fv(
    location: i32,
    transpose: bool,
    value: &[f32],
    state: &WebGLState,
) {
    state.make_current();
    unsafe {
        let count = value.len() / 9;
        gl_bindings::UniformMatrix3fv(
            location,
            count.try_into().unwrap(),
            transpose as u8,
            value.as_ptr(),
        )
    }
}

pub fn canvas_native_webgl_uniform_matrix4fv(
    location: i32,
    transpose: bool,
    value: &[f32],
    state: &WebGLState,
) {
    state.make_current();
    unsafe {
        let count = value.len() / 16;
        gl_bindings::UniformMatrix4fv(
            location,
            count.try_into().unwrap(),
            transpose as u8,
            value.as_ptr(),
        )
    }
}

pub fn canvas_native_webgl_use_program(program: u32, state: &WebGLState) {
    let Some(program) = state.object(ObjectKind::Program, program) else {
        return;
    };
    state.make_current();
    unsafe { gl_bindings::UseProgram(program) }
}

pub fn canvas_native_webgl_validate_program(program: u32, state: &WebGLState) {
    let Some(program) = state.object(ObjectKind::Program, program) else {
        return;
    };
    state.make_current();
    unsafe { gl_bindings::ValidateProgram(program) }
}

pub fn canvas_native_webgl_vertex_attrib1f(index: u32, v0: f32, state: &WebGLState) {
    state.make_current();
    unsafe { gl_bindings::VertexAttrib1f(index, v0) }
}

pub fn canvas_native_webgl_vertex_attrib1fv(index: u32, value: &[f32], state: &WebGLState) {
    state.make_current();
    unsafe { gl_bindings::VertexAttrib1fv(index, value.as_ptr()) }
}

pub fn canvas_native_webgl_vertex_attrib2f(index: u32, v0: f32, v1: f32, state: &WebGLState) {
    state.make_current();
    unsafe { gl_bindings::VertexAttrib2f(index, v0, v1) }
}

pub fn canvas_native_webgl_vertex_attrib2fv(index: u32, value: &[f32], state: &WebGLState) {
    state.make_current();
    unsafe { gl_bindings::VertexAttrib2fv(index, value.as_ptr()) }
}

pub fn canvas_native_webgl_vertex_attrib3f(
    index: u32,
    v0: f32,
    v1: f32,
    v2: f32,
    state: &WebGLState,
) {
    state.make_current();
    unsafe { gl_bindings::VertexAttrib3f(index, v0, v1, v2) }
}

pub fn canvas_native_webgl_vertex_attrib3fv(index: u32, value: &[f32], state: &WebGLState) {
    state.make_current();
    unsafe { gl_bindings::VertexAttrib3fv(index, value.as_ptr()) }
}

pub fn canvas_native_webgl_vertex_attrib4f(
    index: u32,
    v0: f32,
    v1: f32,
    v2: f32,
    v3: f32,
    state: &WebGLState,
) {
    state.make_current();
    unsafe { gl_bindings::VertexAttrib4f(index, v0, v1, v2, v3) }
}

pub fn canvas_native_webgl_vertex_attrib4fv(index: u32, value: &[f32], state: &WebGLState) {
    state.make_current();
    unsafe { gl_bindings::VertexAttrib4fv(index, value.as_ptr()) }
}

pub fn canvas_native_webgl_vertex_attrib_pointer(
    index: u32,
    size: i32,
    d_type: u32,
    normalized: bool,
    stride: i32,
    offset: isize,
    state: &WebGLState,
) {
    state.make_current();
    unsafe {
        gl_bindings::VertexAttribPointer(
            index,
            size,
            d_type,
            normalized as u8,
            stride,
            offset as *mut c_void,
        )
    }
}

pub fn canvas_native_webgl_viewport(x: i32, y: i32, width: i32, height: i32, state: &WebGLState) {
    state.make_current();
    unsafe { gl_bindings::Viewport(x, y, width, height) }
}

pub const DEPTH_BUFFER_BIT: u32 = 0x00000100;

pub const STENCIL_BUFFER_BIT: u32 = 0x00000400;

pub const COLOR_BUFFER_BIT: u32 = 0x00004000;

pub const POINTS: u32 = 0x0000;

pub const LINES: u32 = 0x0001;

pub const LINE_LOOP: u32 = 0x0002;

pub const LINE_STRIP: u32 = 0x0003;

pub const TRIANGLES: u32 = 0x0004;

pub const TRIANGLE_STRIP: u32 = 0x0005;

pub const TRIANGLE_FAN: u32 = 0x0006;

pub const ZERO: u32 = 0;

pub const ONE: u32 = 1;

pub const SRC_COLOR: u32 = 0x0300;

pub const ONE_MINUS_SRC_COLOR: u32 = 0x0301;

pub const SRC_ALPHA: u32 = 0x0302;

pub const ONE_MINUS_SRC_ALPHA: u32 = 0x0303;

pub const DST_ALPHA: u32 = 0x0304;

pub const ONE_MINUS_DST_ALPHA: u32 = 0x0305;

pub const DST_COLOR: u32 = 0x0306;

pub const ONE_MINUS_DST_COLOR: u32 = 0x0307;

pub const SRC_ALPHA_SATURATE: u32 = 0x0308;

pub const CONSTANT_COLOR: u32 = 0x8001;

pub const ONE_MINUS_CONSTANT_COLOR: u32 = 0x8002;

pub const CONSTANT_ALPHA: u32 = 0x8003;

pub const ONE_MINUS_CONSTANT_ALPHA: u32 = 0x8004;

/* Blending equations */
pub const FUNC_ADD: u32 = 0x8006;

pub const FUNC_SUBTRACT: u32 = 0x800A;

pub const FUNC_REVERSE_SUBTRACT: u32 = 0x800B;

pub const BLEND_EQUATION: u32 = 0x8009;

pub const BLEND_EQUATION_RGB: u32 = 0x8009;

pub const BLEND_EQUATION_ALPHA: u32 = 0x883D;

pub const BLEND_DST_RGB: u32 = 0x80C8;

pub const BLEND_SRC_RGB: u32 = 0x80C9;

pub const BLEND_DST_ALPHA: u32 = 0x80CA;

pub const BLEND_SRC_ALPHA: u32 = 0x80CB;

pub const BLEND_COLOR: u32 = 0x8005;

pub const ARRAY_BUFFER_BINDING: u32 = 0x8894;

pub const ELEMENT_ARRAY_BUFFER_BINDING: u32 = 0x8895;

pub const LINE_WIDTH: u32 = 0x0B21;

pub const ALIASED_POINT_SIZE_RANGE: u32 = 0x846D;

pub const ALIASED_LINE_WIDTH_RANGE: u32 = 0x846E;

pub const CULL_FACE_MODE: u32 = 0x0B45;

pub const FRONT_FACE: u32 = 0x0B46;

pub const DEPTH_RANGE: u32 = 0x0B70;

pub const DEPTH_WRITEMASK: u32 = 0x0B72;

pub const DEPTH_CLEAR_VALUE: u32 = 0x0B73;

pub const DEPTH_FUNC: u32 = 0x0B74;

pub const STENCIL_CLEAR_VALUE: u32 = 0x0B91;

pub const STENCIL_FUNC: u32 = 0x0B92;

pub const STENCIL_FAIL: u32 = 0x0B94;

pub const STENCIL_PASS_DEPTH_FAIL: u32 = 0x0B95;

pub const STENCIL_PASS_DEPTH_PASS: u32 = 0x0B96;

pub const STENCIL_REF: u32 = 0x0B97;

pub const STENCIL_VALUE_MASK: u32 = 0x0B93;

pub const STENCIL_WRITEMASK: u32 = 0x0B98;

pub const STENCIL_BACK_FUNC: u32 = 0x8800;

pub const STENCIL_BACK_FAIL: u32 = 0x8801;

pub const STENCIL_BACK_PASS_DEPTH_FAIL: u32 = 0x8802;

pub const STENCIL_BACK_PASS_DEPTH_PASS: u32 = 0x8803;

pub const STENCIL_BACK_REF: u32 = 0x8CA3;

pub const STENCIL_BACK_VALUE_MASK: u32 = 0x8CA4;

pub const STENCIL_BACK_WRITEMASK: u32 = 0x8CA5;

pub const VIEWPORT: u32 = 0x0BA2;

pub const SCISSOR_BOX: u32 = 0x0C10;

pub const COLOR_CLEAR_VALUE: u32 = 0x0C22;

pub const COLOR_WRITEMASK: u32 = 0x0C23;

pub const UNPACK_ALIGNMENT: u32 = 0x0CF5;

pub const PACK_ALIGNMENT: u32 = 0x0D05;

pub const MAX_TEXTURE_SIZE: u32 = 0x0D33;

pub const MAX_VIEWPORT_DIMS: u32 = 0x0D3A;

pub const SUBPIXEL_BITS: u32 = 0x0D50;

pub const RED_BITS: u32 = 0x0D52;

pub const GREEN_BITS: u32 = 0x0D53;

pub const BLUE_BITS: u32 = 0x0D54;

pub const ALPHA_BITS: u32 = 0x0D55;

pub const DEPTH_BITS: u32 = 0x0D56;

pub const STENCIL_BITS: u32 = 0x0D57;

pub const POLYGON_OFFSET_UNITS: u32 = 0x2A00;

pub const POLYGON_OFFSET_FACTOR: u32 = 0x8038;

pub const TEXTURE_BINDING_2D: u32 = 0x8069;

pub const SAMPLE_BUFFERS: u32 = 0x80A8;

pub const SAMPLES: u32 = 0x80A9;

pub const SAMPLE_COVERAGE_VALUE: u32 = 0x80AA;

pub const SAMPLE_COVERAGE_INVERT: u32 = 0x80AB;

pub const COMPRESSED_TEXTURE_FORMATS: u32 = 0x86A3;

pub const VENDOR: u32 = 0x1F00;

pub const RENDERER: u32 = 0x1F01;

pub const VERSION: u32 = 0x1F02;

pub const IMPLEMENTATION_COLOR_READ_TYPE: u32 = 0x8B9A;

pub const IMPLEMENTATION_COLOR_READ_FORMAT: u32 = 0x8B9B;

pub const BROWSER_DEFAULT_WEBGL: u32 = 0x9244;

pub const STATIC_DRAW: u32 = 0x88E4;

pub const STREAM_DRAW: u32 = 0x88E0;

pub const DYNAMIC_DRAW: u32 = 0x88E8;

pub const ARRAY_BUFFER: u32 = 0x8892;

pub const ELEMENT_ARRAY_BUFFER: u32 = 0x8893;

pub const BUFFER_SIZE: u32 = 0x8764;

pub const BUFFER_USAGE: u32 = 0x8765;

pub const CURRENT_VERTEX_ATTRIB: u32 = 0x8626;

pub const VERTEX_ATTRIB_ARRAY_ENABLED: u32 = 0x8622;

pub const VERTEX_ATTRIB_ARRAY_SIZE: u32 = 0x8623;

pub const VERTEX_ATTRIB_ARRAY_STRIDE: u32 = 0x8624;

pub const VERTEX_ATTRIB_ARRAY_TYPE: u32 = 0x8625;

pub const VERTEX_ATTRIB_ARRAY_NORMALIZED: u32 = 0x886A;

pub const VERTEX_ATTRIB_ARRAY_POINTER: u32 = 0x8645;

pub const VERTEX_ATTRIB_ARRAY_BUFFER_BINDING: u32 = 0x889F;

pub const CULL_FACE: u32 = 0x0B44;

pub const FRONT: u32 = 0x0404;

pub const BACK: u32 = 0x0405;

pub const FRONT_AND_BACK: u32 = 0x0408;

pub const BLEND: u32 = 0x0BE2;

pub const DEPTH_TEST: u32 = 0x0B71;

pub const DITHER: u32 = 0x0BD0;

pub const POLYGON_OFFSET_FILL: u32 = 0x8037;

pub const SAMPLE_ALPHA_TO_COVERAGE: u32 = 0x809E;

pub const SAMPLE_COVERAGE: u32 = 0x80A0;

pub const SCISSOR_TEST: u32 = 0x0C11;

pub const STENCIL_TEST: u32 = 0x0B90;

/* Errors */
pub const NO_ERROR: u32 = 0;

pub const INVALID_ENUM: u32 = 0x0500;

pub const INVALID_VALUE: u32 = 0x0501;

pub const INVALID_OPERATION: u32 = 0x0502;

pub const OUT_OF_MEMORY: u32 = 0x0505;

pub const CONTEXT_LOST_WEBGL: u32 = 0x9242;

pub const CW: u32 = 0x0900;

pub const CCW: u32 = 0x0901;

pub const DONT_CARE: u32 = 0x1100;

pub const FASTEST: u32 = 0x1101;

pub const NICEST: u32 = 0x1102;

pub const GENERATE_MIPMAP_HINT: u32 = 0x8192;

pub const BYTE: u32 = 0x1400;

pub const UNSIGNED_BYTE: u32 = 0x1401;

pub const SHORT: u32 = 0x1402;

pub const UNSIGNED_SHORT: u32 = 0x1403;

pub const INT: u32 = 0x1404;

pub const UNSIGNED_INT: u32 = 0x1405;

pub const FLOAT: u32 = 0x1406;

pub const DEPTH_COMPONENT: u32 = 0x1902;

pub const ALPHA: u32 = 0x1906;

pub const RGB: u32 = 0x1907;

/* Clearing buffers */

pub const RGBA: u32 = 0x1908;

pub const LUMINANCE: u32 = 0x1909;

pub const LUMINANCE_ALPHA: u32 = 0x190A;

/* Clearing buffers */

/* Rendering primitives */

pub const UNSIGNED_SHORT_4_4_4_4: u32 = 0x8033;

pub const UNSIGNED_SHORT_5_5_5_1: u32 = 0x8034;

pub const UNSIGNED_SHORT_5_6_5: u32 = 0x8363;

pub const FRAGMENT_SHADER: u32 = 0x8B30;

pub const VERTEX_SHADER: u32 = 0x8B31;

pub const COMPILE_STATUS: u32 = 0x8B81;

pub const DELETE_STATUS: u32 = 0x8B80;

/* Rendering primitives */

/* Blending modes */

pub const LINK_STATUS: u32 = 0x8B82;

pub const VALIDATE_STATUS: u32 = 0x8B83;

pub const ATTACHED_SHADERS: u32 = 0x8B85;

pub const ACTIVE_ATTRIBUTES: u32 = 0x8B89;

pub const ACTIVE_UNIFORMS: u32 = 0x8B86;

pub const MAX_VERTEX_ATTRIBS: u32 = 0x8869;

pub const MAX_VERTEX_UNIFORM_VECTORS: u32 = 0x8DFB;

pub const MAX_VARYING_VECTORS: u32 = 0x8DFC;

pub const MAX_COMBINED_TEXTURE_IMAGE_UNITS: u32 = 0x8B4D;

pub const MAX_VERTEX_TEXTURE_IMAGE_UNITS: u32 = 0x8B4C;

pub const MAX_TEXTURE_IMAGE_UNITS: u32 = 0x8872;

pub const MAX_FRAGMENT_UNIFORM_VECTORS: u32 = 0x8DFD;

pub const SHADER_TYPE: u32 = 0x8B4F;

pub const SHADING_LANGUAGE_VERSION: u32 = 0x8B8C;

pub const CURRENT_PROGRAM: u32 = 0x8B8D;

/* Blending modes */

pub const NEVER: u32 = 0x0200;

pub const LESS: u32 = 0x0201;

pub const EQUAL: u32 = 0x0202;

/* Blending equations */

/* Getting GL parameter information */

pub const LEQUAL: u32 = 0x0203;

pub const GREATER: u32 = 0x0204;

pub const NOTEQUAL: u32 = 0x0205;

pub const GEQUAL: u32 = 0x0206;

pub const ALWAYS: u32 = 0x0207;

pub const KEEP: u32 = 0x1E00;

pub const REPLACE: u32 = 0x1E01;

pub const INCR: u32 = 0x1E02;

pub const DECR: u32 = 0x1E03;

pub const INVERT: u32 = 0x150A;

pub const INCR_WRAP: u32 = 0x8507;

pub const DECR_WRAP: u32 = 0x8508;

pub const NEAREST: u32 = 0x2600;

pub const LINEAR: u32 = 0x2601;

pub const NEAREST_MIPMAP_NEAREST: u32 = 0x2700;

pub const LINEAR_MIPMAP_NEAREST: u32 = 0x2701;

pub const NEAREST_MIPMAP_LINEAR: u32 = 0x2702;

pub const LINEAR_MIPMAP_LINEAR: u32 = 0x2703;

pub const TEXTURE_MAG_FILTER: u32 = 0x2800;

pub const TEXTURE_MIN_FILTER: u32 = 0x2801;

pub const TEXTURE_WRAP_S: u32 = 0x2802;

pub const TEXTURE_WRAP_T: u32 = 0x2803;

pub const TEXTURE_2D: u32 = 0x0DE1;

pub const TEXTURE: u32 = 0x1702;

pub const TEXTURE_CUBE_MAP: u32 = 0x8513;

pub const TEXTURE_BINDING_CUBE_MAP: u32 = 0x8514;

pub const TEXTURE_CUBE_MAP_POSITIVE_X: u32 = 0x8515;

pub const TEXTURE_CUBE_MAP_NEGATIVE_X: u32 = 0x8516;

pub const TEXTURE_CUBE_MAP_POSITIVE_Y: u32 = 0x8517;

pub const TEXTURE_CUBE_MAP_NEGATIVE_Y: u32 = 0x8518;

pub const TEXTURE_CUBE_MAP_POSITIVE_Z: u32 = 0x8519;

pub const TEXTURE_CUBE_MAP_NEGATIVE_Z: u32 = 0x851A;

pub const MAX_CUBE_MAP_TEXTURE_SIZE: u32 = 0x851C;

pub const TEXTURE0: u32 = 0x84C0;

pub const TEXTURE1: u32 = 0x84C1;

pub const TEXTURE2: u32 = 0x84C2;

pub const TEXTURE3: u32 = 0x84C3;

pub const TEXTURE4: u32 = 0x84C4;

pub const TEXTURE5: u32 = 0x84C5;

pub const TEXTURE6: u32 = 0x84C6;

pub const TEXTURE7: u32 = 0x84C7;

pub const TEXTURE8: u32 = 0x84C8;

pub const TEXTURE9: u32 = 0x84C9;

pub const TEXTURE10: u32 = 0x84CA;

pub const TEXTURE11: u32 = 0x84CB;

pub const TEXTURE12: u32 = 0x84CC;

pub const TEXTURE13: u32 = 0x84CD;

pub const TEXTURE14: u32 = 0x84CE;

pub const TEXTURE15: u32 = 0x84CF;

pub const TEXTURE16: u32 = 0x84D0;

pub const TEXTURE17: u32 = 0x84D1;

pub const TEXTURE18: u32 = 0x84D2;

pub const TEXTURE19: u32 = 0x84D3;

pub const TEXTURE20: u32 = 0x84D4;

pub const TEXTURE21: u32 = 0x84D5;

pub const TEXTURE22: u32 = 0x84D6;

pub const TEXTURE23: u32 = 0x84D7;

pub const TEXTURE24: u32 = 0x84D8;

pub const TEXTURE25: u32 = 0x84D9;

pub const TEXTURE26: u32 = 0x84DA;

pub const TEXTURE27: u32 = 0x84DB;

pub const TEXTURE28: u32 = 0x84DC;

pub const TEXTURE29: u32 = 0x84DD;

/* Getting GL parameter information */

/* Buffers */

pub const TEXTURE30: u32 = 0x84DE;

pub const TEXTURE31: u32 = 0x84DF;

pub const ACTIVE_TEXTURE: u32 = 0x84E0;

pub const REPEAT: u32 = 0x2901;

pub const CLAMP_TO_EDGE: u32 = 0x812F;

pub const MIRRORED_REPEAT: u32 = 0x8370;

pub const FLOAT_VEC2: u32 = 0x8B50;

/* Buffers */

/* Vertex attributes */

pub const FLOAT_VEC3: u32 = 0x8B51;

pub const FLOAT_VEC4: u32 = 0x8B52;

pub const INT_VEC2: u32 = 0x8B53;

pub const INT_VEC3: u32 = 0x8B54;

pub const INT_VEC4: u32 = 0x8B55;

pub const BOOL: u32 = 0x8B56;

pub const BOOL_VEC2: u32 = 0x8B57;

pub const BOOL_VEC3: u32 = 0x8B58;

/* Vertex attributes */

/* Culling */

pub const BOOL_VEC4: u32 = 0x8B59;

pub const FLOAT_MAT2: u32 = 0x8B5A;

pub const FLOAT_MAT3: u32 = 0x8B5B;

pub const FLOAT_MAT4: u32 = 0x8B5C;

/* Culling */

/* Enabling and disabling */

pub const SAMPLER_2D: u32 = 0x8B5E;

pub const SAMPLER_CUBE: u32 = 0x8B60;

pub const LOW_FLOAT: u32 = 0x8DF0;

pub const MEDIUM_FLOAT: u32 = 0x8DF1;

pub const HIGH_FLOAT: u32 = 0x8DF2;

pub const LOW_INT: u32 = 0x8DF3;

pub const MEDIUM_INT: u32 = 0x8DF4;

pub const HIGH_INT: u32 = 0x8DF5;

/* Enabling and disabling */

pub const FRAMEBUFFER: u32 = 0x8D40;

pub const RENDERBUFFER: u32 = 0x8D41;

pub const RGBA4: u32 = 0x8056;

pub const RGB5_A1: u32 = 0x8057;

pub const RGB565: u32 = 0x8D62;

pub const DEPTH_COMPONENT16: u32 = 0x81A5;

pub const STENCIL_INDEX8: u32 = 0x8D48;

/* Errors */

/* Front face directions */

pub const DEPTH_STENCIL: u32 = 0x84F9;

pub const RENDERBUFFER_WIDTH: u32 = 0x8D42;

/* Front face directions */

/* Hints */

pub const RENDERBUFFER_HEIGHT: u32 = 0x8D43;

pub const RENDERBUFFER_INTERNAL_FORMAT: u32 = 0x8D44;

pub const RENDERBUFFER_RED_SIZE: u32 = 0x8D50;

pub const RENDERBUFFER_GREEN_SIZE: u32 = 0x8D51;

/* Hints */

/* Data types */

pub const RENDERBUFFER_BLUE_SIZE: u32 = 0x8D52;

pub const RENDERBUFFER_ALPHA_SIZE: u32 = 0x8D53;

pub const RENDERBUFFER_DEPTH_SIZE: u32 = 0x8D54;

pub const RENDERBUFFER_STENCIL_SIZE: u32 = 0x8D55;

pub const FRAMEBUFFER_ATTACHMENT_OBJECT_TYPE: u32 = 0x8CD0;

pub const FRAMEBUFFER_ATTACHMENT_OBJECT_NAME: u32 = 0x8CD1;

pub const FRAMEBUFFER_ATTACHMENT_TEXTURE_LEVEL: u32 = 0x8CD2;

/* Data types */

/* Pixel formats */

pub const FRAMEBUFFER_ATTACHMENT_TEXTURE_CUBE_MAP_FACE: u32 = 0x8CD3;

pub const COLOR_ATTACHMENT0: u32 = 0x8CE0;

pub const DEPTH_ATTACHMENT: u32 = 0x8D00;

pub const STENCIL_ATTACHMENT: u32 = 0x8D20;

pub const DEPTH_STENCIL_ATTACHMENT: u32 = 0x821A;

pub const NONE: u32 = 0;

/* Pixel formats */

/* Pixel types */

pub const FRAMEBUFFER_COMPLETE: u32 = 0x8CD5;

pub const FRAMEBUFFER_INCOMPLETE_ATTACHMENT: u32 = 0x8CD6;

pub const FRAMEBUFFER_INCOMPLETE_MISSING_ATTACHMENT: u32 = 0x8CD7;

/* Pixel types */

/* Shaders */

pub const FRAMEBUFFER_INCOMPLETE_DIMENSIONS: u32 = 0x8CD9;

pub const FRAMEBUFFER_UNSUPPORTED: u32 = 0x8CDD;

pub const FRAMEBUFFER_BINDING: u32 = 0x8CA6;

pub const RENDERBUFFER_BINDING: u32 = 0x8CA7;

pub const MAX_RENDERBUFFER_SIZE: u32 = 0x84E8;

pub const INVALID_FRAMEBUFFER_OPERATION: u32 = 0x0506;

pub const UNPACK_FLIP_Y_WEBGL: u32 = 0x9240;

pub const UNPACK_PREMULTIPLY_ALPHA_WEBGL: u32 = 0x9241;

pub const UNPACK_COLORSPACE_CONVERSION_WEBGL: u32 = 0x9243;
