//! Node-API binding for @nativescript/canvas-jolt. Every entry point is flat (numbers, booleans,
//! strings), so raw sys calls do the work; napi-rs only registers the module.
#![allow(clippy::missing_safety_doc)]

use std::cell::RefCell;
use std::ffi::CString;
use std::ptr;
use std::sync::atomic::{AtomicI32, Ordering};

use napi::sys::{self, napi_callback_info, napi_env, napi_ref, napi_value};
use napi::bindgen_prelude::Object;
use napi::{Env, JsValue, Result};

extern crate canvasjolt;

mod generated;

pub mod rt {
  use super::*;
  pub use std::ffi::c_char;

  pub type Callback = unsafe extern "C" fn(napi_env, napi_callback_info) -> napi_value;

  pub type Dispatch = unsafe extern "C" fn(u32, f64, u32, *const f64, u32) -> f64;

  unsafe extern "C" {
    pub static canvas_jolt_pending: AtomicI32;
    pub fn canvas_jolt_take_error(message: *mut *const c_char) -> i32;
    pub fn canvas_jolt_raise_js();
    pub fn canvas_jolt_set_dispatch(f: Option<Dispatch>);
    pub fn canvas_jolt_decode_ptr(ptr: f64) -> *mut std::ffi::c_void;
    pub fn canvas_jolt_malloc(size: f64) -> f64;
    pub fn canvas_jolt_free(ptr: f64);
    pub fn canvas_jolt_write_body_matrices(
      system: f64,
      ids: *const u32,
      count: u32,
      out: *mut f32,
      scales: *const f32,
      scale_size: u32,
    ) -> u32;
    pub fn canvas_jolt_enum_count() -> u32;
    pub fn canvas_jolt_enum_values() -> *const i32;
  }

  /// The callback's first `N` arguments, `undefined` where the caller passed fewer.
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

  /// ToNumber, as wasm applies to its numeric parameters.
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

  /// A boolean parameter: booleans as is, anything else through ToInt32 like wasm.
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
      CString::new(buf).unwrap_or_default()
    }
  }

  pub unsafe fn undefined(env: napi_env) -> napi_value {
    unsafe {
      let mut v = ptr::null_mut();
      sys::napi_get_undefined(env, &mut v);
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

  /// Returns `value`, or throws the error the call left on this thread.
  #[inline]
  pub unsafe fn done(env: napi_env, value: napi_value) -> napi_value {
    unsafe {
      if canvas_jolt_pending.load(Ordering::Relaxed) == 0 {
        return value;
      }
      throw_pending(env);
      value
    }
  }

  #[cold]
  unsafe fn throw_pending(env: napi_env) {
    unsafe {
      let mut message = ptr::null();
      match canvas_jolt_take_error(&mut message) {
        1 => {
          sys::napi_throw_error(env, ptr::null(), message);
        }
        2 => {
          if let Some(exception) = PENDING.with(|p| p.borrow_mut().take()) {
            let mut boxed = ptr::null_mut();
            sys::napi_get_reference_value(env, exception, &mut boxed);
            sys::napi_delete_reference(env, exception);
            let mut value = ptr::null_mut();
            sys::napi_get_element(env, boxed, 0, &mut value);
            sys::napi_throw(env, value);
          }
        }
        _ => {}
      }
    }
  }

  thread_local! {
    static DISPATCHER: RefCell<Option<(napi_env, napi_ref)>> = const { RefCell::new(None) };
    static PENDING: RefCell<Option<napi_ref>> = const { RefCell::new(None) };
  }

  /// Calls the glue's dispatcher, which finds the JS object and runs its method.
  unsafe extern "C" fn dispatch(impl_: u32, self_: f64, method: u32, args: *const f64, argc: u32) -> f64 {
    unsafe {
      let Some((env, func)) = DISPATCHER.with(|d| *d.borrow()) else {
        return 0.0;
      };
      let mut scope = ptr::null_mut();
      sys::napi_open_handle_scope(env, &mut scope);
      let mut f = ptr::null_mut();
      sys::napi_get_reference_value(env, func, &mut f);
      let mut argv = Vec::with_capacity(3 + argc as usize);
      argv.push(number(env, impl_ as f64));
      argv.push(number(env, self_));
      argv.push(number(env, method as f64));
      for i in 0..argc as usize {
        argv.push(number(env, *args.add(i)));
      }
      let mut result = ptr::null_mut();
      let status = sys::napi_call_function(env, undefined(env), f, argv.len(), argv.as_ptr(), &mut result);
      let mut out = 0.0;
      if status == sys::Status::napi_ok {
        out = num(env, result);
      }
      let mut threw = false;
      sys::napi_is_exception_pending(env, &mut threw);
      if threw {
        let mut exception = ptr::null_mut();
        sys::napi_get_and_clear_last_exception(env, &mut exception);
        // References to primitives need Node-API 10; the glue throws strings, like emscripten.
        let boxed = object(env);
        sys::napi_set_element(env, boxed, 0, exception);
        let mut r = ptr::null_mut();
        sys::napi_create_reference(env, boxed, 1, &mut r);
        PENDING.with(|p| {
          if let Some(old) = p.borrow_mut().replace(r) {
            sys::napi_delete_reference(env, old);
          }
        });
        canvas_jolt_raise_js();
        out = 0.0;
      }
      sys::napi_close_handle_scope(env, scope);
      out
    }
  }

  pub unsafe extern "C" fn set_dispatcher(env: napi_env, info: napi_callback_info) -> napi_value {
    unsafe {
      let a = args::<1>(env, info);
      let mut r = ptr::null_mut();
      sys::napi_create_reference(env, a[0], 1, &mut r);
      DISPATCHER.with(|d| {
        if let Some((old_env, old)) = d.borrow_mut().replace((env, r)) {
          sys::napi_delete_reference(old_env, old);
        }
      });
      canvas_jolt_set_dispatch(Some(dispatch));
      undefined(env)
    }
  }

  pub unsafe extern "C" fn enum_values(env: napi_env, _info: napi_callback_info) -> napi_value {
    unsafe {
      let count = canvas_jolt_enum_count();
      let values = canvas_jolt_enum_values();
      let mut array = ptr::null_mut();
      sys::napi_create_array_with_length(env, count as usize, &mut array);
      for i in 0..count {
        sys::napi_set_element(env, array, i, number(env, *values.add(i as usize) as f64));
      }
      array
    }
  }

  pub unsafe extern "C" fn utf8_to_string(env: napi_env, info: napi_callback_info) -> napi_value {
    unsafe {
      let a = args::<2>(env, info);
      let p = canvas_jolt_decode_ptr(num(env, a[0])) as *const c_char;
      let max = num(env, a[1]);
      if p.is_null() {
        return cstring(env, ptr::null());
      }
      let mut v = ptr::null_mut();
      if max.is_finite() && max >= 0.0 {
        let max = max as usize;
        let len = (0..max).take_while(|&i| *p.add(i) != 0).count();
        sys::napi_create_string_utf8(env, p, len as isize, &mut v);
      } else {
        sys::napi_create_string_utf8(env, p, -1, &mut v);
      }
      v
    }
  }

  pub unsafe extern "C" fn malloc(env: napi_env, info: napi_callback_info) -> napi_value {
    unsafe {
      let a = args::<1>(env, info);
      number(env, canvas_jolt_malloc(num(env, a[0])))
    }
  }

  pub unsafe extern "C" fn free(env: napi_env, info: napi_callback_info) -> napi_value {
    unsafe {
      let a = args::<1>(env, info);
      canvas_jolt_free(num(env, a[0]));
      undefined(env)
    }
  }

  unsafe extern "C" fn no_finalize(_env: napi_env, _data: *mut std::ffi::c_void, _hint: *mut std::ffi::c_void) {}

  pub unsafe extern "C" fn memory_view(env: napi_env, info: napi_callback_info) -> napi_value {
    unsafe {
      let a = args::<2>(env, info);
      let p = canvas_jolt_decode_ptr(num(env, a[0]));
      let len = num(env, a[1]);
      let len = if len.is_finite() && len > 0.0 { len as usize } else { 0 };
      let mut v = ptr::null_mut();
      if p.is_null() || len == 0 {
        sys::napi_create_arraybuffer(env, 0, ptr::null_mut(), &mut v);
      } else {
        sys::napi_create_external_arraybuffer(env, p, len, Some(no_finalize), ptr::null_mut(), &mut v);
      }
      v
    }
  }

  /// The elements of a typed array of type `kind`, null and 0 for anything else.
  unsafe fn elements<T>(env: napi_env, v: napi_value, kind: i32) -> (*mut T, usize) {
    unsafe {
      let mut is_array = false;
      sys::napi_is_typedarray(env, v, &mut is_array);
      let (mut found, mut length, mut data) = (0, 0, ptr::null_mut());
      if is_array {
        sys::napi_get_typedarray_info(env, v, &mut found, &mut length, &mut data, ptr::null_mut(), ptr::null_mut());
      }
      if is_array && found == kind { (data.cast(), length) } else { (ptr::null_mut(), 0) }
    }
  }

  pub unsafe extern "C" fn write_body_matrices(env: napi_env, info: napi_callback_info) -> napi_value {
    unsafe {
      let a = args::<4>(env, info);
      let system = num(env, a[0]);
      let (ids, count) = elements::<u32>(env, a[1], sys::TypedarrayType::uint32_array);
      let (out, size) = elements::<f32>(env, a[2], sys::TypedarrayType::float32_array);
      let (scales, scale_count) = elements::<f32>(env, a[3], sys::TypedarrayType::float32_array);
      if size / 16 < count || (!scales.is_null() && scale_count != count && scale_count / 3 < count) {
        sys::napi_throw_range_error(env, ptr::null(), c"writeBodyMatrices: an array is too small for the bodies".as_ptr());
        return undefined(env);
      }
      let scale_size = if scale_count == count { 1 } else { 3 };
      let changed = canvas_jolt_write_body_matrices(system, ids, count as u32, out, scales, scale_size);
      done(env, number(env, changed as f64))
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

pub(crate) unsafe fn object(env: napi_env) -> napi_value {
  unsafe {
    let mut o = ptr::null_mut();
    sys::napi_create_object(env, &mut o);
    o
  }
}

/// `exports[Interface][member_n]` for every entry point, plus `exports.__runtime`; like the V8
/// bindings, also `globalThis.CanvasJoltModule` unless one is already installed.
#[napi_derive::napi(module_exports)]
pub fn install_global(exports: Object, env: Env) -> Result<()> {
  let raw_env = env.raw();
  unsafe {
    let exports_raw = exports.raw();
    let groups: Vec<napi_value> = generated::GROUPS.iter().map(|_| object(raw_env)).collect();
    for (group, name, cb) in generated::ENTRIES {
      function(raw_env, groups[*group as usize], name, *cb);
    }
    for (name, g) in generated::GROUPS.iter().zip(&groups) {
      let key = CString::new(*name).unwrap();
      sys::napi_set_named_property(raw_env, exports_raw, key.as_ptr(), *g);
    }
    let runtime = object(raw_env);
    function(raw_env, runtime, "setDispatcher", rt::set_dispatcher);
    function(raw_env, runtime, "enumValues", rt::enum_values);
    function(raw_env, runtime, "UTF8ToString", rt::utf8_to_string);
    function(raw_env, runtime, "malloc", rt::malloc);
    function(raw_env, runtime, "free", rt::free);
    function(raw_env, runtime, "memoryView", rt::memory_view);
    function(raw_env, runtime, "writeBodyMatrices", rt::write_body_matrices);
    sys::napi_set_named_property(raw_env, exports_raw, c"__runtime".as_ptr(), runtime);
    let mut global = ptr::null_mut();
    sys::napi_get_global(raw_env, &mut global);
    let mut has = false;
    sys::napi_has_named_property(raw_env, global, c"CanvasJoltModule".as_ptr(), &mut has);
    if !has {
      sys::napi_set_named_property(raw_env, global, c"CanvasJoltModule".as_ptr(), exports_raw);
    }
  }
  Ok(())
}
