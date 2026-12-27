#![allow(clippy::missing_safety_doc)]

use std::ffi::CString;
use std::ptr;
use std::sync::atomic::{AtomicI32, Ordering};

use napi::bindgen_prelude::Object;
use napi::sys::{self, napi_callback_info, napi_env, napi_value};
use napi::{Env, JsValue, Result};

extern crate canvasdraco;

mod generated;

pub mod rt {
  use super::*;
  pub use std::ffi::{c_char, c_void};

  pub type Callback = unsafe extern "C" fn(napi_env, napi_callback_info) -> napi_value;

  #[repr(C)]
  pub struct Bytes {
    data: *mut c_void,
    size: usize,
  }

  #[repr(C)]
  struct Buffer {
    data: *mut c_void,
    size: usize,
    count: u32,
    item_size: i32,
    stride: i32,
  }

  unsafe extern "C" {
    static canvas_draco_pending: AtomicI32;
    fn canvas_draco_take_error() -> *const c_char;
    fn canvas_draco_dec_enums(count: *mut u32) -> *const i32;
    fn canvas_draco_enc_enums(count: *mut u32) -> *const i32;
    fn canvas_draco_decode_geometry(data: *const Bytes, attributes: *const i32, count: u32, done: unsafe extern "C" fn(*mut c_void, *mut c_void), user: *mut c_void);
    fn canvas_draco_geometry_error(geometry: *const c_void) -> *const c_char;
    fn canvas_draco_geometry_take(geometry: *mut c_void, index: u32) -> Buffer;
    fn canvas_draco_geometry_free(geometry: *mut c_void);
    fn canvas_draco_buffer_free(data: *mut c_void);
  }

  pub unsafe fn args<const N: usize>(env: napi_env, info: napi_callback_info) -> [napi_value; N] {
    unsafe {
      let mut argc = N;
      let mut argv = [ptr::null_mut(); N];
      sys::napi_get_cb_info(env, info, &mut argc, argv.as_mut_ptr(), ptr::null_mut(), ptr::null_mut());
      if argc < N {
        let u = undefined(env);
        for slot in argv.iter_mut().skip(argc) {
          *slot = u;
        }
      }
      argv
    }
  }

  pub unsafe fn num(env: napi_env, v: napi_value) -> f64 {
    unsafe {
      let mut d = 0.0;
      if sys::napi_get_value_double(env, v, &mut d) == sys::Status::napi_ok {
        return d;
      }
      let mut n = ptr::null_mut();
      if sys::napi_coerce_to_number(env, v, &mut n) != sys::Status::napi_ok {
        return f64::NAN;
      }
      sys::napi_get_value_double(env, n, &mut d);
      d
    }
  }

  pub unsafe fn handle(env: napi_env, v: napi_value) -> u32 {
    unsafe {
      let mut h = 0;
      sys::napi_get_value_uint32(env, v, &mut h);
      h
    }
  }

  /// Converts like wasm: ToInt32 for anything but a boolean.
  pub unsafe fn flag(env: napi_env, v: napi_value) -> bool {
    unsafe {
      let mut b = false;
      if sys::napi_get_value_bool(env, v, &mut b) == sys::Status::napi_ok {
        return b;
      }
      let d = num(env, v);
      d.is_finite() && d.trunc().rem_euclid(4294967296.0) != 0.0
    }
  }

  pub unsafe fn string(env: napi_env, v: napi_value) -> CString {
    unsafe {
      let mut s = ptr::null_mut();
      if sys::napi_coerce_to_string(env, v, &mut s) != sys::Status::napi_ok {
        return CString::default();
      }
      let mut len = 0;
      sys::napi_get_value_string_utf8(env, s, ptr::null_mut(), 0, &mut len);
      let mut buf = vec![0u8; len + 1];
      sys::napi_get_value_string_utf8(env, s, buf.as_mut_ptr().cast(), len + 1, &mut len);
      buf.truncate(len);
      buf.split(|&b| b == 0).next().map(|s| CString::new(s).unwrap()).unwrap_or_default()
    }
  }

  pub unsafe fn bytes(env: napi_env, v: napi_value) -> Bytes {
    unsafe {
      let mut out = Bytes { data: ptr::null_mut(), size: 0 };
      let (mut kind, mut length, mut view) = (0, 0, false);
      sys::napi_is_typedarray(env, v, &mut view);
      if view {
        sys::napi_get_typedarray_info(env, v, &mut kind, &mut length, &mut out.data, ptr::null_mut(), ptr::null_mut());
        out.size = length
          * match kind {
            sys::TypedarrayType::int8_array | sys::TypedarrayType::uint8_array | sys::TypedarrayType::uint8_clamped_array => 1,
            sys::TypedarrayType::int16_array | sys::TypedarrayType::uint16_array => 2,
            sys::TypedarrayType::float64_array | sys::TypedarrayType::bigint64_array | sys::TypedarrayType::biguint64_array => 8,
            _ => 4,
          };
        return out;
      }
      sys::napi_is_dataview(env, v, &mut view);
      if view {
        sys::napi_get_dataview_info(env, v, &mut out.size, &mut out.data, ptr::null_mut(), ptr::null_mut());
      }
      out
    }
  }

  pub unsafe fn undefined(env: napi_env) -> napi_value {
    unsafe {
      let mut v = ptr::null_mut();
      sys::napi_get_undefined(env, &mut v);
      v
    }
  }

  unsafe fn null(env: napi_env) -> napi_value {
    unsafe {
      let mut v = ptr::null_mut();
      sys::napi_get_null(env, &mut v);
      v
    }
  }

  pub unsafe fn number(env: napi_env, d: f64) -> napi_value {
    unsafe {
      let mut v = ptr::null_mut();
      sys::napi_create_double(env, d, &mut v);
      v
    }
  }

  pub unsafe fn cstring(env: napi_env, s: *const c_char) -> napi_value {
    unsafe {
      let mut v = ptr::null_mut();
      if s.is_null() {
        sys::napi_create_string_utf8(env, c"".as_ptr(), 0, &mut v);
      } else {
        sys::napi_create_string_utf8(env, s, -1, &mut v);
      }
      v
    }
  }

  unsafe fn array(env: napi_env) -> napi_value {
    unsafe {
      let mut v = ptr::null_mut();
      sys::napi_create_array(env, &mut v);
      v
    }
  }

  #[inline]
  pub unsafe fn done(env: napi_env, value: napi_value) -> napi_value {
    unsafe {
      if canvas_draco_pending.load(Ordering::Relaxed) != 0 {
        let message = canvas_draco_take_error();
        if !message.is_null() {
          sys::napi_throw_error(env, ptr::null(), message);
        }
      }
      value
    }
  }

  pub unsafe extern "C" fn enums(env: napi_env, info: napi_callback_info) -> napi_value {
    unsafe {
      let a = args::<1>(env, info);
      let mut count = 0;
      let values = if string(env, a[0]).as_bytes() == b"dec" { canvas_draco_dec_enums(&mut count) } else { canvas_draco_enc_enums(&mut count) };
      let out = array(env);
      for i in 0..count {
        sys::napi_set_element(env, out, i, number(env, *values.add(i as usize) as f64));
      }
      out
    }
  }

  unsafe extern "C" fn free_buffer(_env: napi_env, data: *mut c_void, _hint: *mut c_void) {
    unsafe { canvas_draco_buffer_free(data) }
  }

  unsafe fn array_buffer(env: napi_env, buffer: &Buffer) -> napi_value {
    unsafe {
      let mut v = ptr::null_mut();
      if sys::napi_create_external_arraybuffer(env, buffer.data, buffer.size, Some(free_buffer), ptr::null_mut(), &mut v) != sys::Status::napi_ok {
        let mut data = ptr::null_mut();
        sys::napi_create_arraybuffer(env, buffer.size, &mut data, &mut v);
        if !data.is_null() {
          ptr::copy_nonoverlapping(buffer.data as *const u8, data as *mut u8, buffer.size);
        }
        canvas_draco_buffer_free(buffer.data);
      }
      v
    }
  }

  struct Request {
    function: sys::napi_threadsafe_function,
    attributes: u32,
  }

  struct Decoded {
    geometry: *mut c_void,
    attributes: u32,
  }

  unsafe extern "C" fn decoded(user: *mut c_void, geometry: *mut c_void) {
    unsafe {
      let request = Box::from_raw(user as *mut Request);
      let data = Box::into_raw(Box::new(Decoded { geometry, attributes: request.attributes }));
      if sys::napi_call_threadsafe_function(request.function, data.cast(), sys::ThreadsafeFunctionCallMode::nonblocking) != sys::Status::napi_ok {
        drop(Box::from_raw(data));
        canvas_draco_geometry_free(geometry);
        return;
      }
      sys::napi_release_threadsafe_function(request.function, sys::ThreadsafeFunctionReleaseMode::release);
    }
  }

  unsafe extern "C" fn deliver(env: napi_env, callback: napi_value, _context: *mut c_void, data: *mut c_void) {
    unsafe {
      let Decoded { geometry, attributes } = *Box::from_raw(data as *mut Decoded);
      if !env.is_null() {
        let error = canvas_draco_geometry_error(geometry);
        let (buffers, info) = (array(env), array(env));
        if error.is_null() {
          for i in 0..=attributes {
            let buffer = canvas_draco_geometry_take(geometry, i);
            let value = if buffer.data.is_null() { null(env) } else { array_buffer(env, &buffer) };
            sys::napi_set_element(env, buffers, i, value);
            for (k, n) in [buffer.count as f64, buffer.item_size as f64, buffer.stride as f64].into_iter().enumerate() {
              sys::napi_set_element(env, info, i * 3 + k as u32, number(env, n));
            }
          }
        }
        let argv = [if error.is_null() { null(env) } else { cstring(env, error) }, buffers, info];
        sys::napi_call_function(env, undefined(env), callback, argv.len(), argv.as_ptr(), ptr::null_mut());
      }
      canvas_draco_geometry_free(geometry);
    }
  }

  pub unsafe extern "C" fn decode_geometry(env: napi_env, info: napi_callback_info) -> napi_value {
    unsafe {
      let a = args::<3>(env, info);
      let data = bytes(env, a[0]);
      let spec = bytes(env, a[1]);
      let attributes = (spec.size / 12) as u32;
      let mut function = ptr::null_mut();
      let status = sys::napi_create_threadsafe_function(
        env,
        a[2],
        ptr::null_mut(),
        cstring(env, c"canvasDracoDecode".as_ptr()),
        0,
        1,
        ptr::null_mut(),
        None,
        ptr::null_mut(),
        Some(deliver),
        &mut function,
      );
      if status != sys::Status::napi_ok {
        sys::napi_throw_error(env, ptr::null(), c"decodeGeometry expects a callback".as_ptr());
        return undefined(env);
      }
      let request = Box::into_raw(Box::new(Request { function, attributes }));
      canvas_draco_decode_geometry(&data, spec.data.cast(), attributes, decoded, request.cast());
      undefined(env)
    }
  }
}

unsafe fn function(env: napi_env, object: napi_value, name: &str, cb: rt::Callback) {
  unsafe {
    let mut f = ptr::null_mut();
    sys::napi_create_function(env, name.as_ptr().cast(), name.len() as isize, Some(cb), ptr::null_mut(), &mut f);
    let key = CString::new(name).unwrap();
    sys::napi_set_named_property(env, object, key.as_ptr(), f);
  }
}

unsafe fn object(env: napi_env) -> napi_value {
  unsafe {
    let mut o = ptr::null_mut();
    sys::napi_create_object(env, &mut o);
    o
  }
}

#[napi_derive::napi(module_exports)]
pub fn install_global(exports: Object, env: Env) -> Result<()> {
  let env = env.raw();
  unsafe {
    let exports = exports.raw();
    let groups: Vec<napi_value> = generated::GROUPS.iter().map(|_| object(env)).collect();
    for (group, name, cb) in generated::ENTRIES {
      function(env, groups[*group as usize], name, *cb);
    }
    for (name, group) in generated::GROUPS.iter().zip(&groups) {
      let key = CString::new(*name).unwrap();
      sys::napi_set_named_property(env, exports, key.as_ptr(), *group);
    }
    let runtime = object(env);
    function(env, runtime, "enums", rt::enums);
    function(env, runtime, "decodeGeometry", rt::decode_geometry);
    sys::napi_set_named_property(env, exports, c"__runtime".as_ptr(), runtime);
    let mut global = ptr::null_mut();
    sys::napi_get_global(env, &mut global);
    let mut has = false;
    sys::napi_has_named_property(env, global, c"CanvasDracoModule".as_ptr(), &mut has);
    if !has {
      sys::napi_set_named_property(env, global, c"CanvasDracoModule".as_ptr(), exports);
    }
  }
  Ok(())
}
