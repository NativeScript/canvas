//! WEBGL_multi_draw, BPTC / sRGB S3TC, timer queries and clip distances, on the hosts where a
//! headless context can be made: ANGLE (Windows) and Mesa (Linux). iOS and Android run the same
//! checks in the `webgl.extensions` spec suite.
//!
//!     cargo test -p canvas-c --features 2d,webgl,gl[,d3d] --test webgl_game_extensions -- --nocapture
#![cfg(all(any(target_os = "windows", target_os = "linux"), feature = "webgl", feature = "gl"))]

use std::ffi::{CStr, CString};

use canvas_c::WebGLState;

const ARRAY_BUFFER: u32 = 0x8892;
const ELEMENT_ARRAY_BUFFER: u32 = 0x8893;
const STATIC_DRAW: u32 = 0x88E4;
const FLOAT: u32 = 0x1406;
const UNSIGNED_SHORT: u32 = 0x1403;
const TRIANGLES: u32 = 0x0004;
const TRIANGLE_STRIP: u32 = 0x0005;
const COLOR_BUFFER_BIT: u32 = 0x4000;
const RGBA: u32 = 0x1908;
const UNSIGNED_BYTE: u32 = 0x1401;
const TEXTURE_2D: u32 = 0x0DE1;
const TEXTURE_MIN_FILTER: u32 = 0x2801;
const TEXTURE_MAG_FILTER: u32 = 0x2800;
const NEAREST: i32 = 0x2600;
const VERTEX_SHADER: u32 = 0x8B31;
const FRAGMENT_SHADER: u32 = 0x8B30;
const LINK_STATUS: u32 = 0x8B82;
const NO_ERROR: u32 = 0;
const INVALID_VALUE: u32 = 0x0501;
const INVALID_OPERATION: u32 = 0x0502;
const QUERY_RESULT: u32 = 0x8866;
const QUERY_RESULT_AVAILABLE: u32 = 0x8867;
const QUERY_COUNTER_BITS_EXT: u32 = 0x8864;
const TIME_ELAPSED_EXT: u32 = 0x88BF;
const TIMESTAMP_EXT: u32 = 0x8E28;
const GPU_DISJOINT_EXT: u32 = 0x8FBB;
const COMPRESSED_RGBA_BPTC_UNORM_EXT: u32 = 0x8E8C;
const COMPRESSED_RGB_S3TC_DXT1_EXT: u32 = 0x83F0;
const COMPRESSED_SRGB_S3TC_DXT1_EXT: u32 = 0x8C4C;
const COMPRESSED_RGBA_ASTC_4X4_KHR: u32 = 0x93B0;
const VENDOR: u32 = 0x1F00;
const RENDERER: u32 = 0x1F01;
const UNMASKED_VENDOR_WEBGL: u32 = 0x9245;
const UNMASKED_RENDERER_WEBGL: u32 = 0x9246;
const MAX_CLIP_DISTANCES_WEBGL: u32 = 0x0D32;
const MAX_COMBINED_CLIP_AND_CULL_DISTANCES_WEBGL: u32 = 0x82FA;
const CLIP_DISTANCE0_WEBGL: u32 = 0x3000;

const SIZE: i32 = 64;

fn create(version: i32, threaded: bool) -> Option<*mut WebGLState> {
    #[cfg(target_os = "windows")]
    let state = if threaded {
        canvas_c::canvas_native_webgl_create_d3d_threaded(
            SIZE, SIZE, version, true, false, true, false, 0, true, false, false, false, false,
        )
    } else {
        canvas_c::canvas_native_webgl_create_d3d(
            SIZE, SIZE, version, true, false, true, false, 0, true, false, false, false, false,
        )
    };
    #[cfg(target_os = "linux")]
    let state = if threaded {
        canvas_c::canvas_native_webgl_create_no_window_threaded(
            SIZE, SIZE, version, true, false, true, false, 0, true, false, false, false, false,
            false,
        )
    } else {
        canvas_c::canvas_native_webgl_create_no_window(
            SIZE, SIZE, version, true, false, true, false, 0, true, false, false, false, false,
            false,
        )
    };
    if state.is_null() {
        eprintln!("no GL: skipped");
        return None;
    }
    Some(state)
}

/// Runs `test` on a direct and a threaded context of each WebGL version.
fn each(test: impl Fn(i32, *mut WebGLState)) {
    for version in [1, 2] {
        for threaded in [false, true] {
            let Some(state) = create(version, threaded) else {
                return;
            };
            test(version, state);
            assert_eq!(
                canvas_c::canvas_native_webgl_get_error(state),
                NO_ERROR,
                "WebGL {version}, threaded: {threaded}"
            );
            canvas_c::canvas_native_webgl_state_destroy(state);
        }
    }
}

fn extension(name: &str, state: *mut WebGLState) -> Option<*mut canvas_c::WebGLExtension> {
    let name = CString::new(name).unwrap();
    let ext = canvas_c::canvas_native_webgl_get_extension(name.as_ptr(), state);
    if canvas_c::canvas_native_webgl_context_extension_is_none(ext) {
        canvas_c::canvas_native_webgl_extension_destroy(ext);
        return None;
    }
    Some(ext)
}

fn supported(state: *mut WebGLState) -> Vec<String> {
    let list = canvas_c::canvas_native_webgl_get_supported_extensions_to_string(state);
    let names = unsafe { CStr::from_ptr(list) }.to_string_lossy().into_owned();
    canvas_c::canvas_native_string_destroy(list as _);
    names.split(',').filter(|n| !n.is_empty()).map(String::from).collect()
}

fn shader(kind: u32, source: &str, state: *mut WebGLState) -> u32 {
    let source = CString::new(source).unwrap();
    let shader = canvas_c::canvas_native_webgl_create_shader(kind, state);
    canvas_c::canvas_native_webgl_shader_source(shader, source.as_ptr(), state);
    canvas_c::canvas_native_webgl_compile_shader(shader, state);
    shader
}

fn program(vertex: &str, fragment: &str, state: *mut WebGLState) -> u32 {
    let program = canvas_c::canvas_native_webgl_create_program(state);
    canvas_c::canvas_native_webgl_attach_shader(program, shader(VERTEX_SHADER, vertex, state), state);
    canvas_c::canvas_native_webgl_attach_shader(
        program,
        shader(FRAGMENT_SHADER, fragment, state),
        state,
    );
    canvas_c::canvas_native_webgl_link_program(program, state);
    let result = canvas_c::canvas_native_webgl_get_program_parameter(program, LINK_STATUS, state);
    assert!(canvas_c::canvas_native_webgl_result_get_bool(result), "link");
    canvas_c::canvas_native_webgl_WebGLResult_destroy(result);
    canvas_c::canvas_native_webgl_use_program(program, state);
    program
}

fn attribute(program: u32, values: &[f32], state: *mut WebGLState) {
    let buffer = canvas_c::canvas_native_webgl_create_buffer(state);
    canvas_c::canvas_native_webgl_bind_buffer(ARRAY_BUFFER, buffer, state);
    canvas_c::canvas_native_webgl_buffer_data_f32(
        ARRAY_BUFFER,
        values.as_ptr(),
        values.len(),
        STATIC_DRAW,
        state,
    );
    let name = CString::new("p").unwrap();
    let location = canvas_c::canvas_native_webgl_get_attrib_location(program, name.as_ptr(), state);
    canvas_c::canvas_native_webgl_enable_vertex_attrib_array(location as u32, state);
    canvas_c::canvas_native_webgl_vertex_attrib_pointer(location as u32, 2, FLOAT, false, 0, 0, state);
}

fn pixel(x: i32, y: i32, state: *mut WebGLState) -> [u8; 4] {
    let mut pixel = [0u8; 4];
    canvas_c::canvas_native_webgl_read_pixels_u8(
        x,
        y,
        1,
        1,
        RGBA,
        UNSIGNED_BYTE,
        pixel.as_mut_ptr(),
        4,
        state,
    );
    pixel
}

/// Two strips, x in [-1, -0.5] and [0.5, 1], after one unused vertex; indexed as triangles too.
fn strips(state: *mut WebGLState) {
    canvas_c::canvas_native_webgl_viewport(0, 0, SIZE, SIZE, state);
    canvas_c::canvas_native_webgl_clear_color(0., 0., 0., 1., state);
    canvas_c::canvas_native_webgl_clear(COLOR_BUFFER_BIT, state);
    let program = program(
        "attribute vec2 p; void main() { gl_Position = vec4(p, 0.0, 1.0); }",
        "precision mediump float; void main() { gl_FragColor = vec4(0.0, 1.0, 0.0, 1.0); }",
        state,
    );
    #[rustfmt::skip]
    attribute(program, &[
        0., 0.,
        -1., -1., -0.5, -1., -1., 1., -0.5, 1.,
        0.5, -1., 1., -1., 0.5, 1., 1., 1.,
    ], state);
    let indices: [u16; 12] = [1, 2, 3, 2, 3, 4, 5, 6, 7, 6, 7, 8];
    let buffer = canvas_c::canvas_native_webgl_create_buffer(state);
    canvas_c::canvas_native_webgl_bind_buffer(ELEMENT_ARRAY_BUFFER, buffer, state);
    canvas_c::canvas_native_webgl_buffer_data_u16(
        ELEMENT_ARRAY_BUFFER,
        indices.as_ptr(),
        indices.len(),
        STATIC_DRAW,
        state,
    );
}

/// Whether the left strip, the gap and the right strip were drawn.
fn hits(state: *mut WebGLState) -> [bool; 3] {
    [8, 32, 56].map(|x| pixel(x, 32, state)[1] > 128)
}

#[test]
fn supported_extensions_are_webgl_names_getextension_returns() {
    each(|version, state| {
        let list = supported(state);
        println!("WebGL {version}: {}", list.join(" "));
        for name in &list {
            assert!(!name.starts_with("GL_"), "{name}");
            let ext = extension(name, state).unwrap_or_else(|| panic!("{name} listed but not returned"));
            canvas_c::canvas_native_webgl_extension_destroy(ext);
        }
        assert!(list.iter().any(|n| n == "WEBGL_multi_draw"), "WEBGL_multi_draw");
        let wrong = if version == 1 { "EXT_disjoint_timer_query_webgl2" } else { "EXT_disjoint_timer_query" };
        assert!(!list.iter().any(|n| n == wrong), "{wrong} on WebGL {version}");
    });
}

#[test]
fn multi_draw_draws_each_range() {
    each(|version, state| {
        let ext = extension("WEBGL_multi_draw", state).expect("WEBGL_multi_draw");
        let draw = canvas_c::canvas_native_webgl_context_extension_to_webgl_multi_draw(ext);

        strips(state);
        let (firsts, counts) = ([99, 1, 5], [99, 4, 4]);
        canvas_c::canvas_native_webgl_multi_draw_arrays(
            TRIANGLE_STRIP, firsts.as_ptr(), 3, 1, counts.as_ptr(), 3, 1, 2, draw,
        );
        assert_eq!(hits(state), [true, false, true], "arrays, WebGL {version}");

        strips(state);
        let (counts, offsets) = ([6, 6], [0, 12]);
        canvas_c::canvas_native_webgl_multi_draw_elements(
            TRIANGLES, counts.as_ptr(), 2, 0, UNSIGNED_SHORT, offsets.as_ptr(), 2, 0, 1, draw,
        );
        assert_eq!(hits(state), [true, false, false], "elements, drawcount 1");

        strips(state);
        let (firsts, counts, instances) = ([1, 5], [4, 4], [1, 0]);
        canvas_c::canvas_native_webgl_multi_draw_arrays_instanced(
            TRIANGLE_STRIP,
            firsts.as_ptr(),
            2,
            0,
            counts.as_ptr(),
            2,
            0,
            instances.as_ptr(),
            2,
            0,
            2,
            draw,
        );
        assert_eq!(hits(state), [true, false, false], "arrays instanced");

        strips(state);
        let (counts, offsets, instances) = ([6, 6], [0, 12], [0, 3]);
        canvas_c::canvas_native_webgl_multi_draw_elements_instanced(
            TRIANGLES,
            counts.as_ptr(),
            2,
            0,
            UNSIGNED_SHORT,
            offsets.as_ptr(),
            2,
            0,
            instances.as_ptr(),
            2,
            0,
            2,
            draw,
        );
        assert_eq!(hits(state), [false, false, true], "elements instanced");
        assert_eq!(canvas_c::canvas_native_webgl_get_error(state), NO_ERROR);

        strips(state);
        canvas_c::canvas_native_webgl_multi_draw_arrays(
            TRIANGLE_STRIP, firsts.as_ptr(), 2, 1, counts.as_ptr(), 2, 0, 2, draw,
        );
        assert_eq!(canvas_c::canvas_native_webgl_get_error(state), INVALID_OPERATION);
        canvas_c::canvas_native_webgl_multi_draw_arrays(
            TRIANGLE_STRIP, firsts.as_ptr(), 2, 0, counts.as_ptr(), 2, 0, -1, draw,
        );
        assert_eq!(canvas_c::canvas_native_webgl_get_error(state), INVALID_VALUE);
        assert_eq!(hits(state), [false, false, false], "rejected draws");

        canvas_c::canvas_native_webgl_WEBGL_multi_draw_destroy(draw);
    });
}

fn c_string(value: *const std::ffi::c_char) -> String {
    let text = unsafe { CStr::from_ptr(value) }.to_string_lossy().into_owned();
    canvas_c::canvas_native_string_destroy(value as _);
    text
}

#[test]
fn multi_draw_shaders_read_gl_draw_id() {
    each(|version, state| {
        let ext = extension("WEBGL_multi_draw", state).expect("WEBGL_multi_draw");
        let draw = canvas_c::canvas_native_webgl_context_extension_to_webgl_multi_draw(ext);
        strips(state);

        let (header, attribute_kw, varying_out, varying_in, color) = if version == 2 {
            ("#version 300 es\n", "in", "out", "in", "out vec4 color;\n")
        } else {
            ("", "attribute", "varying", "varying", "")
        };
        let vertex = format!(
            "{header}#extension GL_ANGLE_multi_draw : require\n{attribute_kw} vec2 p;\n{varying_out} float id;\nvoid main() {{ id = float(gl_DrawID); gl_Position = vec4(p, 0.0, 1.0); }}\n"
        );
        let fragment = format!(
            "{header}precision mediump float;\n{color}{varying_in} float id;\nvoid main() {{ {} = vec4(1.0 - id, id, 0.0, 1.0); }}\n",
            if version == 2 { "color" } else { "gl_FragColor" }
        );
        let vs = shader(VERTEX_SHADER, &vertex, state);
        assert_eq!(
            c_string(canvas_c::canvas_native_webgl_get_shader_source(vs, state)),
            vertex,
            "getShaderSource, WebGL {version}"
        );
        let info_log = c_string(canvas_c::canvas_native_webgl_get_shader_info_log(vs, state));
        let program = canvas_c::canvas_native_webgl_create_program(state);
        canvas_c::canvas_native_webgl_attach_shader(program, vs, state);
        canvas_c::canvas_native_webgl_attach_shader(
            program,
            shader(FRAGMENT_SHADER, &fragment, state),
            state,
        );
        canvas_c::canvas_native_webgl_link_program(program, state);
        let result = canvas_c::canvas_native_webgl_get_program_parameter(program, LINK_STATUS, state);
        assert!(
            canvas_c::canvas_native_webgl_result_get_bool(result),
            "link, WebGL {version}: {info_log}"
        );
        canvas_c::canvas_native_webgl_WebGLResult_destroy(result);
        canvas_c::canvas_native_webgl_use_program(program, state);
        attribute(program, &[
            0., 0.,
            -1., -1., -0.5, -1., -1., 1., -0.5, 1.,
            0.5, -1., 1., -1., 0.5, 1., 1., 1.,
        ], state);

        let (firsts, counts) = ([1, 5], [4, 4]);
        canvas_c::canvas_native_webgl_multi_draw_arrays(
            TRIANGLE_STRIP, firsts.as_ptr(), 2, 0, counts.as_ptr(), 2, 0, 2, draw,
        );
        assert_eq!(pixel(8, 32, state), [255, 0, 0, 255], "draw 0, WebGL {version}");
        assert_eq!(pixel(56, 32, state), [0, 255, 0, 255], "draw 1, WebGL {version}");

        canvas_c::canvas_native_webgl_draw_arrays(TRIANGLE_STRIP, 5, 4, state);
        assert_eq!(pixel(56, 32, state), [255, 0, 0, 255], "plain draw, WebGL {version}");

        canvas_c::canvas_native_webgl_WEBGL_multi_draw_destroy(draw);
    });
}

/// Draws one compressed 4x4 block over the canvas and reads the centre texel.
fn sample(format: u32, block: &[u8], state: *mut WebGLState) -> [u8; 4] {
    canvas_c::canvas_native_webgl_viewport(0, 0, SIZE, SIZE, state);
    let texture = canvas_c::canvas_native_webgl_create_texture(state);
    canvas_c::canvas_native_webgl_bind_texture(TEXTURE_2D, texture, state);
    canvas_c::canvas_native_webgl_tex_parameteri(TEXTURE_2D, TEXTURE_MIN_FILTER, NEAREST, state);
    canvas_c::canvas_native_webgl_tex_parameteri(TEXTURE_2D, TEXTURE_MAG_FILTER, NEAREST, state);
    canvas_c::canvas_native_webgl_compressed_tex_image2d(
        TEXTURE_2D,
        0,
        format,
        4,
        4,
        0,
        block.as_ptr(),
        block.len(),
        state,
    );
    assert_eq!(canvas_c::canvas_native_webgl_get_error(state), NO_ERROR, "upload {format:#x}");
    let program = program(
        "attribute vec2 p; varying vec2 uv; void main() { uv = p * 0.5 + 0.5; gl_Position = vec4(p, 0.0, 1.0); }",
        "precision mediump float; uniform sampler2D t; varying vec2 uv; void main() { gl_FragColor = texture2D(t, uv); }",
        state,
    );
    attribute(program, &[-1., -1., 1., -1., -1., 1., 1., 1.], state);
    canvas_c::canvas_native_webgl_draw_arrays(TRIANGLE_STRIP, 0, 4, state);
    pixel(32, 32, state)
}

fn near(actual: [u8; 4], expected: [u8; 4], tolerance: u8, what: &str) {
    let close = actual.iter().zip(expected).all(|(a, e)| a.abs_diff(e) <= tolerance);
    assert!(close, "{what}: {actual:?}, expected {expected:?}");
}

/// Packs `fields` (value, bits), least significant first.
fn pack(fields: &[(u32, u32)]) -> [u8; 16] {
    let mut block = [0u8; 16];
    let mut bit = 0;
    for &(value, bits) in fields {
        for i in 0..bits {
            if (value >> i) & 1 == 1 {
                block[bit / 8] |= 1 << (bit % 8);
            }
            bit += 1;
        }
    }
    block
}

#[test]
fn bptc_and_srgb_s3tc_decode() {
    each(|version, state| {
        if let Some(ext) = extension("EXT_texture_compression_bptc", state) {
            canvas_c::canvas_native_webgl_extension_destroy(ext);
            // Mode 6, endpoints (127, 0, 63, 127) with p-bit 1, every index 0.
            let block = pack(&[
                (1 << 6, 7),
                (127, 7),
                (127, 7),
                (0, 7),
                (0, 7),
                (63, 7),
                (63, 7),
                (127, 7),
                (127, 7),
                (1, 1),
                (1, 1),
            ]);
            near(sample(COMPRESSED_RGBA_BPTC_UNORM_EXT, &block, state), [255, 1, 127, 255], 2, "BC7");
        } else {
            println!("WebGL {version}: no EXT_texture_compression_bptc");
        }

        if let Some(ext) = extension("WEBGL_compressed_texture_s3tc_srgb", state) {
            canvas_c::canvas_native_webgl_extension_destroy(ext);
            // Red 16 of 31 expands to 132, 59 once decoded from sRGB.
            let red: u16 = 16 << 11;
            let [lo, hi] = red.to_le_bytes();
            let block = [lo, hi, lo, hi, 0, 0, 0, 0];
            near(sample(COMPRESSED_SRGB_S3TC_DXT1_EXT, &block, state), [59, 0, 0, 255], 3, "sRGB DXT1");
            if let Some(ext) = extension("WEBGL_compressed_texture_s3tc", state) {
                canvas_c::canvas_native_webgl_extension_destroy(ext);
                near(sample(COMPRESSED_RGB_S3TC_DXT1_EXT, &block, state), [132, 0, 0, 255], 2, "DXT1");
            }
        } else {
            println!("WebGL {version}: no WEBGL_compressed_texture_s3tc_srgb");
        }
    });
}

#[test]
fn astc_decodes_a_void_extent_block() {
    each(|version, state| {
        let Some(ext) = extension("WEBGL_compressed_texture_astc", state) else {
            println!("WebGL {version}: no WEBGL_compressed_texture_astc");
            return;
        };
        let hdr = canvas_c::canvas_native_webgl_WEBGL_compressed_texture_astc_supports_hdr(ext);
        println!("WebGL {version}: ASTC hdr {hdr}");
        canvas_c::canvas_native_webgl_extension_destroy(ext);
        // A constant-colour block: RGBA as UNORM16 after the void-extent header.
        let block = [
            0xFC, 0xFD, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0x00, 0x00, 0x00, 0x80, 0xFF,
            0xFF,
        ];
        near(sample(COMPRESSED_RGBA_ASTC_4X4_KHR, &block, state), [255, 0, 128, 255], 2, "ASTC");
    });
}

#[test]
fn debug_renderer_info_unmasks_vendor_and_renderer() {
    each(|_, state| {
        let ext = extension("WEBGL_debug_renderer_info", state).expect("WEBGL_debug_renderer_info");
        canvas_c::canvas_native_webgl_extension_destroy(ext);
        let string = |pname: u32| {
            let result = canvas_c::canvas_native_webgl_get_parameter(pname, state);
            let value = c_string(canvas_c::canvas_native_webgl_result_get_string(result));
            canvas_c::canvas_native_webgl_WebGLResult_destroy(result);
            value
        };
        let (vendor, renderer) = (string(UNMASKED_VENDOR_WEBGL), string(UNMASKED_RENDERER_WEBGL));
        println!("vendor {vendor:?}, renderer {renderer:?}");
        assert!(!renderer.is_empty());
        assert_eq!(vendor, string(VENDOR));
        assert_eq!(renderer, string(RENDERER));
    });
}

#[test]
fn clip_cull_distance_clips_by_gl_clip_distance() {
    each(|version, state| {
        let ext = extension("WEBGL_clip_cull_distance", state);
        if version == 1 {
            assert!(ext.is_none(), "WEBGL_clip_cull_distance on WebGL 1");
            return;
        }
        let Some(ext) = ext else {
            eprintln!("WEBGL_clip_cull_distance unavailable: skipped");
            return;
        };
        canvas_c::canvas_native_webgl_extension_destroy(ext);
        assert!(supported(state).iter().any(|n| n == "WEBGL_clip_cull_distance"));
        let integer = |pname: u32| {
            let result = canvas_c::canvas_native_webgl2_get_parameter(pname, state);
            let value = canvas_c::canvas_native_webgl_result_get_i32(result);
            canvas_c::canvas_native_webgl_WebGLResult_destroy(result);
            value
        };
        assert!(integer(MAX_CLIP_DISTANCES_WEBGL) >= 8, "MAX_CLIP_DISTANCES_WEBGL");
        assert!(integer(MAX_COMBINED_CLIP_AND_CULL_DISTANCES_WEBGL) >= 8);

        canvas_c::canvas_native_webgl_viewport(0, 0, SIZE, SIZE, state);
        canvas_c::canvas_native_webgl_clear_color(0., 0., 0., 1., state);
        canvas_c::canvas_native_webgl_clear(COLOR_BUFFER_BIT, state);
        let vertex = "#version 300 es\n#extension GL_ANGLE_clip_cull_distance : enable\nin vec2 p;\nvoid main() { gl_ClipDistance[0] = p.x; gl_Position = vec4(p, 0.0, 1.0); }\n";
        let program = program(
            vertex,
            "#version 300 es\nprecision mediump float;\nout vec4 color;\nvoid main() { color = vec4(0.0, 1.0, 0.0, 1.0); }\n",
            state,
        );
        attribute(program, &[-1., -1., 1., -1., -1., 1., 1., 1.], state);
        canvas_c::canvas_native_webgl_enable(CLIP_DISTANCE0_WEBGL, state);
        assert!(canvas_c::canvas_native_webgl_is_enabled(CLIP_DISTANCE0_WEBGL, state));
        canvas_c::canvas_native_webgl_draw_arrays(TRIANGLE_STRIP, 0, 4, state);
        assert_eq!(pixel(8, 32, state), [0, 0, 0, 255], "x < 0 is clipped");
        assert_eq!(pixel(56, 32, state), [0, 255, 0, 255], "x > 0 is drawn");
        canvas_c::canvas_native_webgl_disable(CLIP_DISTANCE0_WEBGL, state);
    });
}

fn wait(available: impl Fn() -> bool) {
    for _ in 0..200 {
        if available() {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    panic!("query result never became available");
}

fn parameter_f64(pname: u32, state: *mut WebGLState) -> f64 {
    let result = canvas_c::canvas_native_webgl_get_parameter(pname, state);
    let value = canvas_c::canvas_native_webgl_result_get_f64(result);
    canvas_c::canvas_native_webgl_WebGLResult_destroy(result);
    value
}

#[test]
fn timer_queries_time_a_draw() {
    each(|version, state| {
        if version == 1 {
            let Some(ext) = extension("EXT_disjoint_timer_query", state) else {
                println!("WebGL 1: no EXT_disjoint_timer_query");
                return;
            };
            let timer = canvas_c::canvas_native_webgl_context_extension_to_ext_disjoint_timer_query(ext);
            let bits = canvas_c::canvas_native_webgl_ext_disjoint_timer_query_get_query_ext(
                TIME_ELAPSED_EXT,
                QUERY_COUNTER_BITS_EXT,
                timer,
            );
            assert!(bits > 0, "TIME_ELAPSED_EXT counter bits");
            let query = canvas_c::canvas_native_webgl_ext_disjoint_timer_query_create_query_ext(timer);
            canvas_c::canvas_native_webgl_ext_disjoint_timer_query_begin_query_ext(TIME_ELAPSED_EXT, query, timer);
            strips(state);
            canvas_c::canvas_native_webgl_draw_arrays(TRIANGLE_STRIP, 1, 4, state);
            canvas_c::canvas_native_webgl_ext_disjoint_timer_query_end_query_ext(TIME_ELAPSED_EXT, timer);
            canvas_c::canvas_native_webgl_flush(state);
            let read = |pname| {
                let result = canvas_c::canvas_native_webgl_ext_disjoint_timer_query_get_query_object_ext(query, pname, timer);
                let value = (
                    canvas_c::canvas_native_webgl_result_get_bool(result),
                    canvas_c::canvas_native_webgl_result_get_f64(result),
                );
                canvas_c::canvas_native_webgl_WebGLResult_destroy(result);
                value
            };
            wait(|| read(QUERY_RESULT_AVAILABLE).0);
            let elapsed = read(QUERY_RESULT).1;
            println!("WebGL 1: elapsed {elapsed} ns, timestamp bits {}", canvas_c::canvas_native_webgl_ext_disjoint_timer_query_get_query_ext(TIMESTAMP_EXT, QUERY_COUNTER_BITS_EXT, timer));
            assert!((0.0..1e10).contains(&elapsed), "elapsed {elapsed}");
            canvas_c::canvas_native_webgl_ext_disjoint_timer_query_delete_query_ext(query, timer);
            canvas_c::canvas_native_webgl_EXT_disjoint_timer_query_destroy(timer);
        } else {
            let Some(ext) = extension("EXT_disjoint_timer_query_webgl2", state) else {
                println!("WebGL 2: no EXT_disjoint_timer_query_webgl2");
                return;
            };
            let timer = canvas_c::canvas_native_webgl_context_extension_to_ext_disjoint_timer_query_webgl2(ext);
            let result = canvas_c::canvas_native_webgl2_get_query(TIME_ELAPSED_EXT, QUERY_COUNTER_BITS_EXT, state);
            let bits = canvas_c::canvas_native_webgl_result_get_i32(result);
            canvas_c::canvas_native_webgl_WebGLResult_destroy(result);
            assert!(bits > 0, "TIME_ELAPSED_EXT counter bits");

            let query = canvas_c::canvas_native_webgl2_create_query(state);
            canvas_c::canvas_native_webgl2_begin_query(TIME_ELAPSED_EXT, query, state);
            strips(state);
            canvas_c::canvas_native_webgl_draw_arrays(TRIANGLE_STRIP, 1, 4, state);
            canvas_c::canvas_native_webgl2_end_query(TIME_ELAPSED_EXT, state);
            canvas_c::canvas_native_webgl_flush(state);
            let read = |pname| {
                let result = canvas_c::canvas_native_webgl2_get_query_parameter(query, pname, state);
                let value = (
                    canvas_c::canvas_native_webgl_result_get_bool(result),
                    canvas_c::canvas_native_webgl_result_get_f64(result),
                );
                canvas_c::canvas_native_webgl_WebGLResult_destroy(result);
                value
            };
            wait(|| read(QUERY_RESULT_AVAILABLE).0);
            let elapsed = read(QUERY_RESULT).1;
            assert!((0.0..1e10).contains(&elapsed), "elapsed {elapsed}");

            let result = canvas_c::canvas_native_webgl2_get_query(TIMESTAMP_EXT, QUERY_COUNTER_BITS_EXT, state);
            let stamp_bits = canvas_c::canvas_native_webgl_result_get_i32(result);
            canvas_c::canvas_native_webgl_WebGLResult_destroy(result);
            println!("WebGL 2: elapsed {elapsed} ns, timestamp bits {stamp_bits}");
            if stamp_bits > 0 {
                let stamp = canvas_c::canvas_native_webgl2_create_query(state);
                canvas_c::canvas_native_webgl_ext_disjoint_timer_query_webgl2_query_counter_ext(stamp, TIMESTAMP_EXT, timer);
                canvas_c::canvas_native_webgl_flush(state);
                let read = |pname| {
                    let result = canvas_c::canvas_native_webgl2_get_query_parameter(stamp, pname, state);
                    let value = (
                        canvas_c::canvas_native_webgl_result_get_bool(result),
                        canvas_c::canvas_native_webgl_result_get_f64(result),
                    );
                    canvas_c::canvas_native_webgl_WebGLResult_destroy(result);
                    value
                };
                wait(|| read(QUERY_RESULT_AVAILABLE).0);
                let at = read(QUERY_RESULT).1;
                assert!(at > 0.0, "timestamp {at}");
                assert!(parameter_f64(TIMESTAMP_EXT, state) > 0.0, "getParameter(TIMESTAMP_EXT)");
                println!("WebGL 2: timestamp {at}");
            }
            let result = canvas_c::canvas_native_webgl_get_parameter(GPU_DISJOINT_EXT, state);
            assert_eq!(
                canvas_c::canvas_native_webgl_result_get_type(result) as u32,
                canvas_c::WebGLResultType::Boolean as u32
            );
            canvas_c::canvas_native_webgl_WebGLResult_destroy(result);
            canvas_c::canvas_native_webgl_EXT_disjoint_timer_query_webgl2_destroy(timer);
        }
    });
}

/// `cargo test ... --test webgl_game_extensions -- --ignored --nocapture multi_draw_bench`
#[test]
#[ignore]
fn multi_draw_bench() {
    const DRAWS: usize = 1000;
    const FRAMES: usize = 200;
    for threaded in [false, true] {
        let Some(state) = create(2, threaded) else {
            return;
        };
        let ext = extension("WEBGL_multi_draw", state).expect("WEBGL_multi_draw");
        let draw = canvas_c::canvas_native_webgl_context_extension_to_webgl_multi_draw(ext);
        let firsts = vec![1; DRAWS];
        let counts = vec![4; DRAWS];
        let time = |label: &str, frame: &dyn Fn()| {
            frame();
            canvas_c::canvas_native_webgl_finish(state);
            let start = std::time::Instant::now();
            for _ in 0..FRAMES {
                frame();
            }
            canvas_c::canvas_native_webgl_finish(state);
            let per_frame = start.elapsed().as_secs_f64() * 1e3 / FRAMES as f64;
            println!("threaded={threaded} {label}: {per_frame:.3} ms per {DRAWS} draws");
        };

        strips(state);
        time("drawArrays loop", &|| {
            for _ in 0..DRAWS {
                canvas_c::canvas_native_webgl_draw_arrays(TRIANGLE_STRIP, 1, 4, state);
            }
        });
        let multi = || {
            canvas_c::canvas_native_webgl_multi_draw_arrays(
                TRIANGLE_STRIP,
                firsts.as_ptr(),
                DRAWS,
                0,
                counts.as_ptr(),
                DRAWS,
                0,
                DRAWS as i32,
                draw,
            );
        };
        time("multiDrawArrays", &multi);

        let vertex = "#extension GL_ANGLE_multi_draw : require\nattribute vec2 p;\nvarying float id;\nvoid main() { id = float(gl_DrawID); gl_Position = vec4(p, 0.0, 1.0); }\n";
        let vs = shader(VERTEX_SHADER, vertex, state);
        let fs = shader(
            FRAGMENT_SHADER,
            "precision mediump float;\nvarying float id;\nvoid main() { gl_FragColor = vec4(id, 1.0, 0.0, 1.0); }\n",
            state,
        );
        let program = canvas_c::canvas_native_webgl_create_program(state);
        canvas_c::canvas_native_webgl_attach_shader(program, vs, state);
        canvas_c::canvas_native_webgl_attach_shader(program, fs, state);
        canvas_c::canvas_native_webgl_link_program(program, state);
        let result = canvas_c::canvas_native_webgl_get_program_parameter(program, LINK_STATUS, state);
        let linked = canvas_c::canvas_native_webgl_result_get_bool(result);
        canvas_c::canvas_native_webgl_WebGLResult_destroy(result);
        if linked {
            canvas_c::canvas_native_webgl_use_program(program, state);
            time("multiDrawArrays, gl_DrawID shader", &multi);
        } else {
            println!("threaded={threaded} gl_DrawID shader does not link");
        }

        canvas_c::canvas_native_webgl_WEBGL_multi_draw_destroy(draw);
        canvas_c::canvas_native_webgl_state_destroy(state);
    }
}
