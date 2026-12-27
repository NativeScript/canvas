//! WebGL calls recorded into one buffer and run with one native call, so a frame of small calls
//! crosses the JS boundary once per batch instead of once per call.
//!
//! The buffer is 32-bit words: an opcode, then its arguments (integers as is, floats as their
//! bits, booleans as 0/1, objects as their ids, 0 for null). The array forms carry their fixed
//! arguments, then the value count, then the values. Each opcode does what the call it records
//! does, in one post to the context for the whole batch.

use canvas_core::ffi::ptr_into_slice;
use canvas_webgl::prelude::WebGLState as Inner;
use canvas_webgl::webgl::*;
use canvas_webgl::webgl2::*;

use super::WebGLState;
use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::sync::atomic::{AtomicUsize, Ordering};

const UNIFORM1F: u32 = 1;
const UNIFORM2F: u32 = 2;
const UNIFORM3F: u32 = 3;
const UNIFORM4F: u32 = 4;
const UNIFORM1I: u32 = 5;
const UNIFORM2I: u32 = 6;
const UNIFORM3I: u32 = 7;
const UNIFORM4I: u32 = 8;
const UNIFORM1FV: u32 = 9;
const UNIFORM2FV: u32 = 10;
const UNIFORM3FV: u32 = 11;
const UNIFORM4FV: u32 = 12;
const UNIFORM1IV: u32 = 13;
const UNIFORM2IV: u32 = 14;
const UNIFORM3IV: u32 = 15;
const UNIFORM4IV: u32 = 16;
const UNIFORM_MATRIX2FV: u32 = 17;
const UNIFORM_MATRIX3FV: u32 = 18;
const UNIFORM_MATRIX4FV: u32 = 19;
const VIEWPORT: u32 = 20;
const SCISSOR: u32 = 21;
const CLEAR: u32 = 22;
const CLEAR_COLOR: u32 = 23;
const CLEAR_DEPTH: u32 = 24;
const CLEAR_STENCIL: u32 = 25;
const ENABLE: u32 = 26;
const DISABLE: u32 = 27;
const ACTIVE_TEXTURE: u32 = 28;
const ENABLE_VERTEX_ATTRIB_ARRAY: u32 = 29;
const DISABLE_VERTEX_ATTRIB_ARRAY: u32 = 30;
const VERTEX_ATTRIB_POINTER: u32 = 31;
const BIND_BUFFER: u32 = 32;
const BIND_TEXTURE: u32 = 33;
const BIND_FRAMEBUFFER: u32 = 34;
const BIND_RENDERBUFFER: u32 = 35;
const USE_PROGRAM: u32 = 36;
const DEPTH_FUNC: u32 = 37;
const DEPTH_MASK: u32 = 38;
const DEPTH_RANGE: u32 = 39;
const COLOR_MASK: u32 = 40;
const BLEND_COLOR: u32 = 41;
const BLEND_FUNC: u32 = 42;
const BLEND_FUNC_SEPARATE: u32 = 43;
const BLEND_EQUATION: u32 = 44;
const BLEND_EQUATION_SEPARATE: u32 = 45;
const CULL_FACE: u32 = 46;
const FRONT_FACE: u32 = 47;
const HINT: u32 = 48;
const LINE_WIDTH: u32 = 49;
const POLYGON_OFFSET: u32 = 50;
const SAMPLE_COVERAGE: u32 = 51;
const STENCIL_FUNC: u32 = 52;
const STENCIL_FUNC_SEPARATE: u32 = 53;
const STENCIL_MASK: u32 = 54;
const STENCIL_MASK_SEPARATE: u32 = 55;
const STENCIL_OP: u32 = 56;
const STENCIL_OP_SEPARATE: u32 = 57;
const VERTEX_ATTRIB1F: u32 = 58;
const VERTEX_ATTRIB2F: u32 = 59;
const VERTEX_ATTRIB3F: u32 = 60;
const VERTEX_ATTRIB4F: u32 = 61;
const DRAW_ARRAYS: u32 = 62;
const DRAW_ELEMENTS: u32 = 63;
// WebGL 2
const BIND_VERTEX_ARRAY: u32 = 64;
const DRAW_ARRAYS_INSTANCED: u32 = 65;
const DRAW_ELEMENTS_INSTANCED: u32 = 66;
const DRAW_RANGE_ELEMENTS: u32 = 67;
const VERTEX_ATTRIB_DIVISOR: u32 = 68;
const VERTEX_ATTRIB_I_POINTER: u32 = 69;
const VERTEX_ATTRIB_I4I: u32 = 70;
const VERTEX_ATTRIB_I4UI: u32 = 71;
const UNIFORM1UI: u32 = 72;
const UNIFORM2UI: u32 = 73;
const UNIFORM3UI: u32 = 74;
const UNIFORM4UI: u32 = 75;
const UNIFORM1UIV: u32 = 76;
const UNIFORM2UIV: u32 = 77;
const UNIFORM3UIV: u32 = 78;
const UNIFORM4UIV: u32 = 79;
const UNIFORM_MATRIX2X3FV: u32 = 80;
const UNIFORM_MATRIX2X4FV: u32 = 81;
const UNIFORM_MATRIX3X2FV: u32 = 82;
const UNIFORM_MATRIX3X4FV: u32 = 83;
const UNIFORM_MATRIX4X2FV: u32 = 84;
const UNIFORM_MATRIX4X3FV: u32 = 85;
const BIND_BUFFER_BASE: u32 = 86;
const BIND_BUFFER_RANGE: u32 = 87;
const BIND_SAMPLER: u32 = 88;
const DRAW_BUFFERS: u32 = 89;
const READ_BUFFER: u32 = 90;
const CLEAR_BUFFERFV: u32 = 91;
const CLEAR_BUFFERIV: u32 = 92;
const CLEAR_BUFFERUIV: u32 = 93;
const CLEAR_BUFFERFI: u32 = 94;

/// Words each opcode takes after itself, given what follows it; `None` for an unknown opcode or
/// one cut short.
fn size(op: u32, rest: &[u32]) -> Option<usize> {
    // The array forms: their fixed arguments, then the count.
    let counted = |fixed: usize| {
        rest.get(fixed)
            .and_then(|&n| (n as usize).checked_add(fixed + 1))
    };
    let size = match op {
        CLEAR
        | CLEAR_DEPTH
        | CLEAR_STENCIL
        | ENABLE
        | DISABLE
        | ACTIVE_TEXTURE
        | ENABLE_VERTEX_ATTRIB_ARRAY
        | DISABLE_VERTEX_ATTRIB_ARRAY
        | USE_PROGRAM
        | DEPTH_FUNC
        | DEPTH_MASK
        | BLEND_EQUATION
        | CULL_FACE
        | FRONT_FACE
        | LINE_WIDTH
        | STENCIL_MASK
        | BIND_VERTEX_ARRAY
        | READ_BUFFER => Some(1),
        UNIFORM1F
        | UNIFORM1I
        | UNIFORM1UI
        | BIND_BUFFER
        | BIND_TEXTURE
        | BIND_FRAMEBUFFER
        | BIND_RENDERBUFFER
        | DEPTH_RANGE
        | BLEND_FUNC
        | BLEND_EQUATION_SEPARATE
        | HINT
        | POLYGON_OFFSET
        | SAMPLE_COVERAGE
        | STENCIL_MASK_SEPARATE
        | VERTEX_ATTRIB1F
        | VERTEX_ATTRIB_DIVISOR
        | BIND_SAMPLER => Some(2),
        UNIFORM2F | UNIFORM2I | UNIFORM2UI | STENCIL_FUNC | STENCIL_OP | VERTEX_ATTRIB2F
        | DRAW_ARRAYS | BIND_BUFFER_BASE => Some(3),
        UNIFORM3F
        | UNIFORM3I
        | UNIFORM3UI
        | VIEWPORT
        | SCISSOR
        | CLEAR_COLOR
        | COLOR_MASK
        | BLEND_COLOR
        | BLEND_FUNC_SEPARATE
        | STENCIL_FUNC_SEPARATE
        | STENCIL_OP_SEPARATE
        | VERTEX_ATTRIB3F
        | DRAW_ELEMENTS
        | DRAW_ARRAYS_INSTANCED
        | CLEAR_BUFFERFI => Some(4),
        UNIFORM4F
        | UNIFORM4I
        | UNIFORM4UI
        | VERTEX_ATTRIB4F
        | DRAW_ELEMENTS_INSTANCED
        | VERTEX_ATTRIB_I_POINTER
        | VERTEX_ATTRIB_I4I
        | VERTEX_ATTRIB_I4UI
        | BIND_BUFFER_RANGE => Some(5),
        VERTEX_ATTRIB_POINTER | DRAW_RANGE_ELEMENTS => Some(6),
        UNIFORM1FV..=UNIFORM4IV | UNIFORM1UIV..=UNIFORM4UIV => counted(1),
        UNIFORM_MATRIX2FV..=UNIFORM_MATRIX4FV | UNIFORM_MATRIX2X3FV..=UNIFORM_MATRIX4X3FV => {
            counted(2)
        }
        DRAW_BUFFERS => counted(0),
        CLEAR_BUFFERFV..=CLEAR_BUFFERUIV => counted(2),
        _ => None,
    }?;
    (size <= rest.len()).then_some(size)
}

fn draws(op: u32) -> bool {
    matches!(
        op,
        CLEAR
            | DRAW_ARRAYS
            | DRAW_ELEMENTS
            | DRAW_ARRAYS_INSTANCED
            | DRAW_ELEMENTS_INSTANCED
            | DRAW_RANGE_ELEMENTS
            | CLEAR_BUFFERFV
            | CLEAR_BUFFERIV
            | CLEAR_BUFFERUIV
            | CLEAR_BUFFERFI
    )
}

/// How many leading words hold whole, known commands, and whether one of them draws.
fn scan(words: &[u32]) -> (usize, bool) {
    let (mut i, mut drew) = (0, false);
    while i < words.len() {
        let op = words[i];
        let Some(size) = size(op, &words[i + 1..]) else {
            break;
        };
        drew |= draws(op);
        i += 1 + size;
    }
    (i, drew)
}

fn run(state: &mut Inner, words: &[u32]) {
    let mut i = 0;
    while i < words.len() {
        let op = words[i];
        // `scan` has checked every command in `words`.
        let size = size(op, &words[i + 1..]).unwrap_or(usize::MAX);
        let a = &words[i + 1..i + 1 + size];
        let f = |k: usize| f32::from_bits(a[k]);
        let int = |k: usize| a[k] as i32;
        let b = |k: usize| a[k] != 0;
        let floats = |from: usize| unsafe {
            std::slice::from_raw_parts(a[from..].as_ptr() as *const f32, size - from)
        };
        let ints = |from: usize| unsafe {
            std::slice::from_raw_parts(a[from..].as_ptr() as *const i32, size - from)
        };
        let uints = |from: usize| &a[from..];
        match op {
            UNIFORM1F => canvas_native_webgl_uniform1f(int(0), f(1), state),
            UNIFORM2F => canvas_native_webgl_uniform2f(int(0), f(1), f(2), state),
            UNIFORM3F => canvas_native_webgl_uniform3f(int(0), f(1), f(2), f(3), state),
            UNIFORM4F => canvas_native_webgl_uniform4f(int(0), f(1), f(2), f(3), f(4), state),
            UNIFORM1I => canvas_native_webgl_uniform1i(int(0), int(1), state),
            UNIFORM2I => canvas_native_webgl_uniform2i(int(0), int(1), int(2), state),
            UNIFORM3I => canvas_native_webgl_uniform3i(int(0), int(1), int(2), int(3), state),
            UNIFORM4I => {
                canvas_native_webgl_uniform4i(int(0), int(1), int(2), int(3), int(4), state)
            }
            UNIFORM1FV => canvas_native_webgl_uniform1fv(int(0), floats(2), state),
            UNIFORM2FV => canvas_native_webgl_uniform2fv(int(0), floats(2), state),
            UNIFORM3FV => canvas_native_webgl_uniform3fv(int(0), floats(2), state),
            UNIFORM4FV => canvas_native_webgl_uniform4fv(int(0), floats(2), state),
            UNIFORM1IV => canvas_native_webgl_uniform1iv(int(0), ints(2), state),
            UNIFORM2IV => canvas_native_webgl_uniform2iv(int(0), ints(2), state),
            UNIFORM3IV => canvas_native_webgl_uniform3iv(int(0), ints(2), state),
            UNIFORM4IV => canvas_native_webgl_uniform4iv(int(0), ints(2), state),
            UNIFORM_MATRIX2FV => {
                canvas_native_webgl_uniform_matrix2fv(int(0), b(1), floats(3), state)
            }
            UNIFORM_MATRIX3FV => {
                canvas_native_webgl_uniform_matrix3fv(int(0), b(1), floats(3), state)
            }
            UNIFORM_MATRIX4FV => {
                canvas_native_webgl_uniform_matrix4fv(int(0), b(1), floats(3), state)
            }
            VIEWPORT => canvas_native_webgl_viewport(int(0), int(1), int(2), int(3), state),
            SCISSOR => canvas_native_webgl_scissor(int(0), int(1), int(2), int(3), state),
            CLEAR => canvas_native_webgl_clear(a[0], state),
            CLEAR_COLOR => canvas_native_webgl_clear_color(f(0), f(1), f(2), f(3), state),
            CLEAR_DEPTH => canvas_native_webgl_clear_depth(f(0), state),
            CLEAR_STENCIL => canvas_native_webgl_clear_stencil(int(0), state),
            ENABLE => canvas_native_webgl_enable(a[0], state),
            DISABLE => canvas_native_webgl_disable(a[0], state),
            ACTIVE_TEXTURE => canvas_native_webgl_active_texture(a[0], state),
            ENABLE_VERTEX_ATTRIB_ARRAY => {
                canvas_native_webgl_enable_vertex_attrib_array(a[0], state)
            }
            DISABLE_VERTEX_ATTRIB_ARRAY => {
                canvas_native_webgl_disable_vertex_attrib_array(a[0], state)
            }
            VERTEX_ATTRIB_POINTER => canvas_native_webgl_vertex_attrib_pointer(
                a[0],
                int(1),
                a[2],
                b(3),
                int(4),
                a[5] as isize,
                state,
            ),
            BIND_BUFFER => canvas_native_webgl_bind_buffer(a[0], a[1], state),
            BIND_TEXTURE => canvas_native_webgl_bind_texture(a[0], a[1], state),
            BIND_FRAMEBUFFER => canvas_native_webgl_bind_frame_buffer(a[0], a[1], state),
            BIND_RENDERBUFFER => canvas_native_webgl_bind_render_buffer(a[0], a[1], state),
            USE_PROGRAM => canvas_native_webgl_use_program(a[0], state),
            DEPTH_FUNC => canvas_native_webgl_depth_func(a[0], state),
            DEPTH_MASK => canvas_native_webgl_depth_mask(b(0), state),
            DEPTH_RANGE => canvas_native_webgl_depth_range(f(0), f(1), state),
            COLOR_MASK => canvas_native_webgl_color_mask(b(0), b(1), b(2), b(3), state),
            BLEND_COLOR => canvas_native_webgl_blend_color(f(0), f(1), f(2), f(3), state),
            BLEND_FUNC => canvas_native_webgl_blend_func(a[0], a[1], state),
            BLEND_FUNC_SEPARATE => {
                canvas_native_webgl_blend_func_separate(a[0], a[1], a[2], a[3], state)
            }
            BLEND_EQUATION => canvas_native_webgl_blend_equation(a[0], state),
            BLEND_EQUATION_SEPARATE => {
                canvas_native_webgl_blend_equation_separate(a[0], a[1], state)
            }
            CULL_FACE => canvas_native_webgl_cull_face(a[0], state),
            FRONT_FACE => canvas_native_webgl_front_face(a[0], state),
            HINT => canvas_native_webgl_hint(a[0], a[1], state),
            LINE_WIDTH => canvas_native_webgl_line_width(f(0), state),
            POLYGON_OFFSET => canvas_native_webgl_polygon_offset(f(0), f(1), state),
            SAMPLE_COVERAGE => canvas_native_webgl_sample_coverage(f(0), b(1), state),
            STENCIL_FUNC => canvas_native_webgl_stencil_func(a[0], int(1), a[2], state),
            STENCIL_FUNC_SEPARATE => {
                canvas_native_webgl_stencil_func_separate(a[0], a[1], int(2), a[3], state)
            }
            STENCIL_MASK => canvas_native_webgl_stencil_mask(a[0], state),
            STENCIL_MASK_SEPARATE => canvas_native_webgl_stencil_mask_separate(a[0], a[1], state),
            STENCIL_OP => canvas_native_webgl_stencil_op(a[0], a[1], a[2], state),
            STENCIL_OP_SEPARATE => {
                canvas_native_webgl_stencil_op_separate(a[0], a[1], a[2], a[3], state)
            }
            VERTEX_ATTRIB1F => canvas_native_webgl_vertex_attrib1f(a[0], f(1), state),
            VERTEX_ATTRIB2F => canvas_native_webgl_vertex_attrib2f(a[0], f(1), f(2), state),
            VERTEX_ATTRIB3F => canvas_native_webgl_vertex_attrib3f(a[0], f(1), f(2), f(3), state),
            VERTEX_ATTRIB4F => {
                canvas_native_webgl_vertex_attrib4f(a[0], f(1), f(2), f(3), f(4), state)
            }
            DRAW_ARRAYS => canvas_native_webgl_draw_arrays(a[0], int(1), int(2), state),
            DRAW_ELEMENTS => {
                canvas_native_webgl_draw_elements(a[0], int(1), a[2], a[3] as isize, state)
            }
            BIND_VERTEX_ARRAY => canvas_native_webgl2_bind_vertex_array(a[0], state),
            DRAW_ARRAYS_INSTANCED => {
                canvas_native_webgl2_draw_arrays_instanced(a[0], int(1), int(2), int(3), state)
            }
            DRAW_ELEMENTS_INSTANCED => canvas_native_webgl2_draw_elements_instanced(
                a[0],
                int(1),
                a[2],
                a[3] as isize,
                int(4),
                state,
            ),
            DRAW_RANGE_ELEMENTS => canvas_native_webgl2_draw_range_elements(
                a[0],
                a[1],
                a[2],
                int(3),
                a[4],
                a[5] as isize,
                state,
            ),
            VERTEX_ATTRIB_DIVISOR => canvas_native_webgl2_vertex_attrib_divisor(a[0], a[1], state),
            VERTEX_ATTRIB_I_POINTER => canvas_native_webgl2_vertex_attrib_i_pointer(
                a[0],
                int(1),
                a[2],
                int(3),
                a[4] as isize,
                state,
            ),
            VERTEX_ATTRIB_I4I => {
                canvas_native_webgl2_vertex_attrib_i4i(a[0], int(1), int(2), int(3), int(4), state)
            }
            VERTEX_ATTRIB_I4UI => {
                canvas_native_webgl2_vertex_attrib_i4ui(a[0], a[1], a[2], a[3], a[4], state)
            }
            UNIFORM1UI => canvas_native_webgl2_uniform1ui(int(0), a[1], state),
            UNIFORM2UI => canvas_native_webgl2_uniform2ui(int(0), a[1], a[2], state),
            UNIFORM3UI => canvas_native_webgl2_uniform3ui(int(0), a[1], a[2], a[3], state),
            UNIFORM4UI => canvas_native_webgl2_uniform4ui(int(0), a[1], a[2], a[3], a[4], state),
            UNIFORM1UIV => canvas_native_webgl2_uniform1uiv(int(0), uints(2), state),
            UNIFORM2UIV => canvas_native_webgl2_uniform2uiv(int(0), uints(2), state),
            UNIFORM3UIV => canvas_native_webgl2_uniform3uiv(int(0), uints(2), state),
            UNIFORM4UIV => canvas_native_webgl2_uniform4uiv(int(0), uints(2), state),
            UNIFORM_MATRIX2X3FV => {
                canvas_native_webgl2_uniform_matrix2x3fv(int(0), b(1), floats(3), state)
            }
            UNIFORM_MATRIX2X4FV => {
                canvas_native_webgl2_uniform_matrix2x4fv(int(0), b(1), floats(3), state)
            }
            UNIFORM_MATRIX3X2FV => {
                canvas_native_webgl2_uniform_matrix3x2fv(int(0), b(1), floats(3), state)
            }
            UNIFORM_MATRIX3X4FV => {
                canvas_native_webgl2_uniform_matrix3x4fv(int(0), b(1), floats(3), state)
            }
            UNIFORM_MATRIX4X2FV => {
                canvas_native_webgl2_uniform_matrix4x2fv(int(0), b(1), floats(3), state)
            }
            UNIFORM_MATRIX4X3FV => {
                canvas_native_webgl2_uniform_matrix4x3fv(int(0), b(1), floats(3), state)
            }
            BIND_BUFFER_BASE => canvas_native_webgl2_bind_buffer_base(a[0], a[1], a[2], state),
            BIND_BUFFER_RANGE => canvas_native_webgl2_bind_buffer_range(
                a[0],
                a[1],
                a[2],
                a[3] as isize,
                a[4] as isize,
                state,
            ),
            BIND_SAMPLER => canvas_native_webgl2_bind_sampler(a[0], a[1], state),
            DRAW_BUFFERS => canvas_native_webgl2_draw_buffers(uints(1), state),
            READ_BUFFER => canvas_native_webgl2_read_buffer(a[0], state),
            CLEAR_BUFFERFV => canvas_native_webgl2_clear_bufferfv(a[0], int(1), floats(3), state),
            CLEAR_BUFFERIV => canvas_native_webgl2_clear_bufferiv(a[0], int(1), ints(3), state),
            CLEAR_BUFFERUIV => canvas_native_webgl2_clear_bufferuiv(a[0], int(1), uints(3), state),
            CLEAR_BUFFERFI => {
                canvas_native_webgl2_clear_bufferfi(a[0], int(1), f(2), int(3), state)
            }
            _ => return,
        }
        i += 1 + size;
    }
}

/// Runs `len` words of commands against `state`; true when one of them drew (a clear or a draw).
/// Stops at the first unknown or cut-short command.
///
/// # Safety
/// `words` points at `len` readable words.
#[no_mangle]
pub unsafe extern "C" fn canvas_native_webgl_run_commands(
    state: *mut WebGLState,
    words: *const u32,
    len: usize,
) -> bool {
    unsafe { run_words(state, words, len) }
}

unsafe fn run_words(state: *const WebGLState, words: *const u32, len: usize) -> bool {
    if state.is_null() || words.is_null() || len == 0 {
        return false;
    }
    // Recorded calls are WebGL calls: none run while the context is lost.
    if unsafe { &*state }.is_api_lost() {
        return false;
    }
    let words = ptr_into_slice(words, len);
    let (valid, drew) = scan(words);
    if valid == 0 {
        return false;
    }
    let state = unsafe { &*state };
    if state.is_threaded() {
        let words = words[..valid].to_vec();
        state.post(move |state| run(state, &words));
    } else {
        state.run_now(|state| run(state, &words[..valid]));
    }
    drew
}

/// A buffer JS records calls into; word 0 is the recorded length.
struct Recorder {
    state: *const WebGLState,
    words: *mut u32,
    capacity: usize,
    drew: unsafe extern "C" fn(*mut c_void),
    data: *mut c_void,
}

/// Zero keeps [`run_recorded`] to one load.
static RECORDERS: AtomicUsize = AtomicUsize::new(0);

thread_local! {
    static ATTACHED: RefCell<Vec<Recorder>> = const { RefCell::new(Vec::new()) };
    static RUNNING: Cell<bool> = const { Cell::new(false) };
}

/// Runs this thread's recorded calls first, so they keep their order with every other call.
#[inline]
pub(crate) fn run_recorded() {
    if RECORDERS.load(Ordering::Relaxed) != 0 {
        run_recorded_now();
    }
}

#[inline(never)]
fn run_recorded_now() {
    struct Running;
    impl Drop for Running {
        fn drop(&mut self) {
            RUNNING.set(false);
        }
    }
    // Running a batch calls into its context, which lands here again.
    if RUNNING.replace(true) {
        return;
    }
    let _running = Running;
    let mut i = 0;
    loop {
        let Some((state, words, capacity, drew, data)) = ATTACHED.with(|attached| {
            attached
                .borrow()
                .get(i)
                .map(|r| (r.state, r.words, r.capacity, r.drew, r.data))
        }) else {
            break;
        };
        i += 1;
        let len = unsafe { *words } as usize;
        if len == 0 {
            continue;
        }
        unsafe { *words = 0 };
        let len = len.min(capacity - 1);
        if unsafe { run_words(state, words.add(1), len) } {
            unsafe { drew(data) };
        }
    }
}

/// Registers `state`'s recording buffer on this thread.
///
/// # Safety
/// `words` stays valid until [`canvas_native_webgl_detach_commands`].
#[no_mangle]
pub unsafe extern "C" fn canvas_native_webgl_attach_commands(
    state: *mut WebGLState,
    words: *mut u32,
    capacity: usize,
    drew: unsafe extern "C" fn(*mut c_void),
    data: *mut c_void,
) {
    if state.is_null() || words.is_null() || capacity < 2 {
        return;
    }
    canvas_native_webgl_detach_commands(state);
    unsafe { *words = 0 };
    ATTACHED.with(|attached| {
        attached.borrow_mut().push(Recorder {
            state,
            words,
            capacity,
            drew,
            data,
        })
    });
    RECORDERS.fetch_add(1, Ordering::Relaxed);
}

/// Drops anything still recorded.
#[no_mangle]
pub extern "C" fn canvas_native_webgl_detach_commands(state: *mut WebGLState) {
    let removed = ATTACHED
        .try_with(|attached| {
            let mut attached = attached.borrow_mut();
            let before = attached.len();
            attached.retain(|r| r.state != state as *const WebGLState);
            before - attached.len()
        })
        .unwrap_or(0);
    if removed != 0 {
        RECORDERS.fetch_sub(removed, Ordering::Relaxed);
    }
}

#[no_mangle]
pub extern "C" fn canvas_native_webgl_run_recorded() {
    run_recorded();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scan_stops_at_unknown_and_short_commands() {
        let f = 1.0f32.to_bits();
        // uniform4f, drawArrays, then an unknown opcode.
        let words = [UNIFORM4F, 3, f, f, f, f, DRAW_ARRAYS, 4, 0, 3, 999, 1];
        assert_eq!(scan(&words), (10, true));
        // A uniformMatrix4fv whose count runs past the end.
        let words = [ENABLE, 0x0BE2, UNIFORM_MATRIX4FV, 1, 0, 16, f, f];
        assert_eq!(scan(&words), (2, false));
        // A count large enough to overflow.
        let words = [UNIFORM1FV, 1, u32::MAX];
        assert_eq!(scan(&words), (0, false));
        let words = [
            DRAW_BUFFERS,
            2,
            0x8CE0,
            0x8CE1,
            CLEAR_BUFFERFI,
            0x84F9,
            0,
            f,
            0,
        ];
        assert_eq!(scan(&words), (9, true));
    }
}
