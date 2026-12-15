//! WebGL call recording for hosts without the packages/canvas wrapper; see `gl/recorder.js`.

use std::cell::Cell;
use std::ffi::c_void;
use std::ptr;

use napi::sys;

use crate::fast::Gl;

const CAPACITY: usize = 16384;

const OK: sys::napi_status = sys::Status::napi_ok;

pub(crate) struct Recorder {
  buffer: Cell<sys::napi_ref>,
  gl: Cell<Option<Box<Gl>>>,
}

impl Default for Recorder {
  fn default() -> Self {
    Self { buffer: Cell::new(ptr::null_mut()), gl: Cell::new(None) }
  }
}

impl Recorder {
  /// Drops anything still recorded.
  pub(crate) fn release(&self, env: sys::napi_env, state: *mut canvas_c::WebGLState) {
    let buffer = self.buffer.replace(ptr::null_mut());
    if buffer.is_null() {
      return;
    }
    canvas_c::canvas_native_webgl_detach_commands(state);
    unsafe { sys::napi_delete_reference(env, buffer) };
    self.gl.set(None);
  }
}

unsafe extern "C" fn drew(data: *mut c_void) {
  unsafe { (*(data as *const Gl)).drew() }
}

/// A V8 `ArrayBuffer`, as Electron allows no external ones.
pub(crate) unsafe fn attach(env: sys::napi_env, gl: Gl) -> sys::napi_value {
  let recorder = unsafe { &*gl.recorder };
  let mut buffer = ptr::null_mut();
  unsafe {
    let existing = recorder.buffer.get();
    if !existing.is_null() {
      if sys::napi_get_reference_value(env, existing, &mut buffer) != OK {
        return ptr::null_mut();
      }
    } else {
      let mut data = ptr::null_mut();
      if sys::napi_create_arraybuffer(env, CAPACITY * 4, &mut data, &mut buffer) != OK {
        return ptr::null_mut();
      }
      let mut reference = ptr::null_mut();
      if sys::napi_create_reference(env, buffer, 1, &mut reference) != OK {
        return ptr::null_mut();
      }
      recorder.buffer.set(reference);
      let boxed = Box::new(gl);
      let target = &*boxed as *const Gl as *mut c_void;
      recorder.gl.set(Some(boxed));
      canvas_c::canvas_native_webgl_attach_commands(gl.state, data.cast(), CAPACITY, drew, target);
    }
    let mut words = ptr::null_mut();
    if sys::napi_create_typedarray(env, sys::TypedarrayType::uint32_array, CAPACITY, buffer, 0, &mut words) != OK {
      return ptr::null_mut();
    }
    words
  }
}

unsafe extern "C" fn run_recorded(_: sys::napi_env, _: sys::napi_callback_info) -> sys::napi_value {
  canvas_c::canvas_native_webgl_run_recorded();
  ptr::null_mut()
}

/// `CanvasModule.flushWebGLCommands()`: runs this thread's recorded WebGL calls now, for hosts that
/// hand a context to other native code within the task. A no-op when nothing is recorded.
#[napi_derive::napi(js_name = "flushWebGLCommands")]
pub fn flush_web_gl_commands() {
  canvas_c::canvas_native_webgl_run_recorded();
}

/// Opt out with `CANVAS_NAPI_RECORD=0`.
pub(crate) fn install(env: sys::napi_env, exports: sys::napi_value) -> napi::Result<()> {
  if std::env::var("CANVAS_NAPI_RECORD").is_ok_and(|v| v == "0") {
    return Ok(());
  }
  const SOURCE: &str = include_str!("gl/recorder.js");
  unsafe {
    let (mut source, mut script, mut run, mut global, mut result) =
      (ptr::null_mut(), ptr::null_mut(), ptr::null_mut(), ptr::null_mut(), ptr::null_mut());
    napi::check_status!(sys::napi_create_string_utf8(env, SOURCE.as_ptr().cast(), SOURCE.len() as isize, &mut source))?;
    napi::check_status!(sys::napi_run_script(env, source, &mut script))?;
    napi::check_status!(sys::napi_create_function(env, c"runRecorded".as_ptr(), -1, Some(run_recorded), ptr::null_mut(), &mut run))?;
    napi::check_status!(sys::napi_get_global(env, &mut global))?;
    let args = [exports, run];
    napi::check_status!(sys::napi_call_function(env, global, script, args.len(), args.as_ptr(), &mut result))
  }
}
