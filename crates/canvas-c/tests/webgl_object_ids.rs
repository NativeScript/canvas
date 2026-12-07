//! WebGL object ids on ANGLE (Windows).
//!
//!     cargo test -p canvas-c --features 2d,webgl,gl,d3d --test webgl_object_ids
#![cfg(all(target_os = "windows", feature = "webgl", feature = "gl"))]

use std::ffi::CString;

use canvas_c::WebGLState;

const TEXTURE_2D: u32 = 0x0DE1;
const TEXTURE_BINDING_2D: u32 = 0x8069;
const ARRAY_BUFFER: u32 = 0x8892;
const ARRAY_BUFFER_BINDING: u32 = 0x8894;
const CURRENT_PROGRAM: u32 = 0x8B8D;
const FRAMEBUFFER: u32 = 0x8D40;
const FRAMEBUFFER_BINDING: u32 = 0x8CA6;
const COLOR_ATTACHMENT0: u32 = 0x8CE0;
const FRAMEBUFFER_ATTACHMENT_OBJECT_NAME: u32 = 0x8CD1;
const VERTEX_ATTRIB_ARRAY_BUFFER_BINDING: u32 = 0x889F;
const VERTEX_ARRAY_BINDING: u32 = 0x85B5;
const VERTEX_SHADER: u32 = 0x8B31;
const FRAGMENT_SHADER: u32 = 0x8B30;
const LINK_STATUS: u32 = 0x8B82;
const FLOAT: u32 = 0x1406;
const NO_ERROR: u32 = 0;
const INVALID_ENUM: u32 = 0x0500;
const INVALID_VALUE: u32 = 0x0501;
const INVALID_OPERATION: u32 = 0x0502;

fn create(version: i32, threaded: bool) -> Option<*mut WebGLState> {
    let create = if threaded {
        canvas_c::canvas_native_webgl_create_d3d_threaded
    } else {
        canvas_c::canvas_native_webgl_create_d3d
    };
    let state = create(
        16, 16, version, true, false, true, false, 0, true, false, false, false, false,
    );
    if state.is_null() {
        eprintln!("ANGLE unavailable: skipped");
        return None;
    }
    Some(state)
}

/// Runs `test` on a direct and a threaded context.
fn each(version: i32, test: impl Fn(*mut WebGLState)) {
    for threaded in [false, true] {
        let Some(state) = create(version, threaded) else {
            return;
        };
        test(state);
        assert_eq!(
            canvas_c::canvas_native_webgl_get_error(state),
            NO_ERROR,
            "threaded: {threaded}"
        );
        canvas_c::canvas_native_webgl_state_destroy(state);
    }
}

fn parameter(pname: u32, state: *mut WebGLState) -> i32 {
    let result = canvas_c::canvas_native_webgl_get_parameter(pname, state);
    let value = canvas_c::canvas_native_webgl_result_get_i32(result);
    canvas_c::canvas_native_webgl_WebGLResult_destroy(result);
    value
}

fn shader(kind: u32, source: &str, state: *mut WebGLState) -> u32 {
    let source = CString::new(source).unwrap();
    let shader = canvas_c::canvas_native_webgl_create_shader(kind, state);
    canvas_c::canvas_native_webgl_shader_source(shader, source.as_ptr(), state);
    canvas_c::canvas_native_webgl_compile_shader(shader, state);
    shader
}

fn program(state: *mut WebGLState) -> (u32, [u32; 2]) {
    let vertex = shader(
        VERTEX_SHADER,
        "attribute vec4 p; void main() { gl_Position = p; }",
        state,
    );
    let fragment = shader(
        FRAGMENT_SHADER,
        "precision mediump float; void main() { gl_FragColor = vec4(1.0); }",
        state,
    );
    let program = canvas_c::canvas_native_webgl_create_program(state);
    canvas_c::canvas_native_webgl_attach_shader(program, vertex, state);
    canvas_c::canvas_native_webgl_attach_shader(program, fragment, state);
    canvas_c::canvas_native_webgl_link_program(program, state);
    let result = canvas_c::canvas_native_webgl_get_program_parameter(program, LINK_STATUS, state);
    assert!(canvas_c::canvas_native_webgl_result_get_bool(result));
    canvas_c::canvas_native_webgl_WebGLResult_destroy(result);
    (program, [vertex, fragment])
}

#[test]
fn ids_are_handed_out_in_order_and_are_never_zero() {
    each(2, |state| {
        let texture = canvas_c::canvas_native_webgl_create_texture(state);
        let buffer = canvas_c::canvas_native_webgl_create_buffer(state);
        let query = canvas_c::canvas_native_webgl2_create_query(state);
        assert_ne!(texture, 0);
        assert_eq!(buffer, texture + 1);
        assert_eq!(query, buffer + 1);
        canvas_c::canvas_native_webgl_delete_texture(texture, state);
        canvas_c::canvas_native_webgl_delete_buffer(buffer, state);
        canvas_c::canvas_native_webgl2_delete_query_with_query(query, state);
    });
}

#[test]
fn a_texture_binds_reads_back_and_deletes_by_id() {
    each(1, |state| {
        let texture = canvas_c::canvas_native_webgl_create_texture(state);
        // Bound before a threaded context has made it.
        canvas_c::canvas_native_webgl_bind_texture(TEXTURE_2D, texture, state);
        assert_eq!(parameter(TEXTURE_BINDING_2D, state), texture as i32);
        assert!(canvas_c::canvas_native_webgl_is_texture(texture, state));

        canvas_c::canvas_native_webgl_delete_texture(texture, state);
        assert!(!canvas_c::canvas_native_webgl_is_texture(texture, state));
        assert_eq!(parameter(TEXTURE_BINDING_2D, state), 0);
        canvas_c::canvas_native_webgl_delete_texture(texture, state);
        assert_eq!(canvas_c::canvas_native_webgl_get_error(state), NO_ERROR);

        canvas_c::canvas_native_webgl_bind_texture(TEXTURE_2D, texture, state);
        assert_eq!(
            canvas_c::canvas_native_webgl_get_error(state),
            INVALID_OPERATION
        );
        assert!(!canvas_c::canvas_native_webgl_is_texture(
            texture + 100,
            state
        ));
    });
}

#[test]
fn programs_and_shaders_read_back_by_id() {
    each(1, |state| {
        let (program, shaders) = program(state);
        let attached = canvas_c::canvas_native_webgl_get_attached_shaders(program, state);
        let mut ids = unsafe {
            std::slice::from_raw_parts(
                canvas_c::canvas_native_u32_buffer_get_bytes(attached),
                canvas_c::canvas_native_u32_buffer_get_length(attached),
            )
        }
        .to_vec();
        canvas_c::canvas_native_u32_buffer_release(attached);
        ids.sort();
        assert_eq!(ids, shaders);

        canvas_c::canvas_native_webgl_use_program(program, state);
        assert_eq!(parameter(CURRENT_PROGRAM, state), program as i32);
        // Deleted while in use: the id is gone, the program stays current.
        canvas_c::canvas_native_webgl_delete_program(program, state);
        assert!(!canvas_c::canvas_native_webgl_is_program(program, state));
        assert_eq!(parameter(CURRENT_PROGRAM, state), program as i32);
        canvas_c::canvas_native_webgl_use_program(program, state);
        assert_eq!(
            canvas_c::canvas_native_webgl_get_error(state),
            INVALID_VALUE
        );

        canvas_c::canvas_native_webgl_use_program(0, state);
        assert_eq!(parameter(CURRENT_PROGRAM, state), 0);
        for shader in shaders {
            canvas_c::canvas_native_webgl_delete_shader(shader, state);
        }
    });
}

#[test]
fn a_bad_shader_type_makes_nothing() {
    each(1, |state| {
        assert_eq!(
            canvas_c::canvas_native_webgl_create_shader(TEXTURE_2D, state),
            0
        );
        assert_eq!(canvas_c::canvas_native_webgl_get_error(state), INVALID_ENUM);
    });
}

#[test]
fn attachments_and_attribute_buffers_read_back_by_id() {
    each(1, |state| {
        let texture = canvas_c::canvas_native_webgl_create_texture(state);
        let framebuffer = canvas_c::canvas_native_webgl_create_framebuffer(state);
        canvas_c::canvas_native_webgl_bind_texture(TEXTURE_2D, texture, state);
        canvas_c::canvas_native_webgl_bind_frame_buffer(FRAMEBUFFER, framebuffer, state);
        assert_eq!(parameter(FRAMEBUFFER_BINDING, state), framebuffer as i32);
        canvas_c::canvas_native_webgl_framebuffer_texture2d(
            FRAMEBUFFER,
            COLOR_ATTACHMENT0,
            TEXTURE_2D,
            texture,
            0,
            state,
        );
        let attachment = canvas_c::canvas_native_webgl_get_framebuffer_attachment_parameter(
            FRAMEBUFFER,
            COLOR_ATTACHMENT0,
            FRAMEBUFFER_ATTACHMENT_OBJECT_NAME,
            state,
        );
        assert!(
            canvas_c::canvas_native_webgl_framebuffer_attachment_parameter_get_is_texture(
                attachment
            )
        );
        assert_eq!(
            canvas_c::canvas_native_webgl_framebuffer_attachment_parameter_get_value(attachment),
            texture as i32
        );
        canvas_c::canvas_native_webgl_framebuffer_attachment_parameter_destroy(attachment);
        canvas_c::canvas_native_webgl_bind_frame_buffer(FRAMEBUFFER, 0, state);

        let buffer = canvas_c::canvas_native_webgl_create_buffer(state);
        canvas_c::canvas_native_webgl_bind_buffer(ARRAY_BUFFER, buffer, state);
        assert_eq!(parameter(ARRAY_BUFFER_BINDING, state), buffer as i32);
        canvas_c::canvas_native_webgl_vertex_attrib_pointer(0, 2, FLOAT, false, 0, 0, state);
        let result = canvas_c::canvas_native_webgl_get_vertex_attrib(
            0,
            VERTEX_ATTRIB_ARRAY_BUFFER_BINDING,
            state,
        );
        assert_eq!(canvas_c::canvas_native_webgl_result_get_u32(result), buffer);
        canvas_c::canvas_native_webgl_WebGLResult_destroy(result);
    });
}

#[test]
fn vertex_arrays_bind_by_id() {
    each(2, |state| {
        let array = canvas_c::canvas_native_webgl2_create_vertex_array(state);
        canvas_c::canvas_native_webgl2_bind_vertex_array(array, state);
        let result = canvas_c::canvas_native_webgl2_get_parameter(VERTEX_ARRAY_BINDING, state);
        assert_eq!(
            canvas_c::canvas_native_webgl_result_get_i32(result),
            array as i32
        );
        canvas_c::canvas_native_webgl_WebGLResult_destroy(result);
        assert!(canvas_c::canvas_native_webgl2_is_vertex_array(array, state));
        canvas_c::canvas_native_webgl2_bind_vertex_array(0, state);
        canvas_c::canvas_native_webgl2_delete_vertex_array_with_vertex_array(array, state);
        assert!(!canvas_c::canvas_native_webgl2_is_vertex_array(
            array, state
        ));
    });
}

#[test]
fn the_vertex_array_extension_shares_the_ids() {
    each(1, |state| {
        let name = CString::new("OES_vertex_array_object").unwrap();
        let extension = canvas_c::canvas_native_webgl_get_extension(name.as_ptr(), state);
        let extension =
            canvas_c::canvas_native_webgl_context_extension_to_oes_vertex_array_object(extension);
        assert!(!extension.is_null());
        let texture = canvas_c::canvas_native_webgl_create_texture(state);
        let array = canvas_c::canvas_native_webgl_oes_vertex_array_object_create_vertex_array_oes(
            extension,
        );
        assert_eq!(array, texture + 1);
        canvas_c::canvas_native_webgl_oes_vertex_array_object_bind_vertex_array_oes(
            array, extension,
        );
        assert!(
            canvas_c::canvas_native_webgl_oes_vertex_array_object_is_vertex_array_oes(
                array, extension
            )
        );
        canvas_c::canvas_native_webgl_oes_vertex_array_object_bind_vertex_array_oes(0, extension);
        canvas_c::canvas_native_webgl_oes_vertex_array_object_delete_vertex_array_oes(
            array, extension,
        );
        assert!(
            !canvas_c::canvas_native_webgl_oes_vertex_array_object_is_vertex_array_oes(
                array, extension
            )
        );
        canvas_c::canvas_native_webgl_OES_vertex_array_object_destroy(extension);
        canvas_c::canvas_native_webgl_delete_texture(texture, state);
    });
}
