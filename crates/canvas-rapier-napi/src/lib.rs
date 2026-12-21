//! The rapier.js raw classes over Node-API, through the same C ABI the V8 bindings use.
use std::cell::Cell;
use std::ffi::{c_char, c_void, CString};
use std::ptr;

use canvasrapier::{canvas_rapier_take_panic, CanvasRapierFunction, CanvasRapierValue};
use napi::bindgen_prelude::*;
use napi::{sys, JsValue};

#[cfg_attr(feature = "dim2", path = "generated2d.rs")]
#[cfg_attr(feature = "dim3", path = "generated3d.rs")]
mod generated;

/// A panic in the last C ABI call becomes the JS error wasm would have thrown.
pub(crate) fn check() -> Result<()> {
  let message = canvas_rapier_take_panic();
  if message.is_null() {
    return Ok(());
  }
  let text = unsafe { CString::from_raw(message) }.to_string_lossy().into_owned();
  Err(Error::from_reason(text))
}

pub(crate) unsafe fn take_string(s: *mut c_char) -> String {
  if s.is_null() {
    return String::new();
  }
  CString::from_raw(s).to_string_lossy().into_owned()
}

macro_rules! take_vec {
  ($name:ident, $t:ty, $array:ident) => {
    pub(crate) unsafe fn $name(v: *mut c_void) -> $array {
      $array::new(*Box::from_raw(v as *mut Vec<$t>))
    }
  };
}

take_vec!(take_vec_f32, f32, Float32Array);
take_vec!(take_vec_u32, u32, Uint32Array);
take_vec!(take_vec_i32, i32, Int32Array);
take_vec!(take_vec_u8, u8, Uint8Array);

pub(crate) trait Elem: Copy {
  const KIND: sys::napi_typedarray_type;
  fn from_f64(v: f64) -> Self;
}

macro_rules! elem {
  ($t:ty, $kind:ident) => {
    impl Elem for $t {
      const KIND: sys::napi_typedarray_type = sys::TypedarrayType::$kind;
      fn from_f64(v: f64) -> Self {
        v as $t
      }
    }
  };
}

elem!(f32, float32_array);
elem!(u32, uint32_array);
elem!(i32, int32_array);
elem!(u8, uint8_array);

fn raw(v: Unknown) -> (sys::napi_env, sys::napi_value) {
  let v = v.value();
  (v.env, v.value)
}

unsafe fn typed_array_info(env: sys::napi_env, value: sys::napi_value) -> Option<(sys::napi_typedarray_type, *mut c_void, usize)> {
  let mut is = false;
  if sys::napi_is_typedarray(env, value, &mut is) != sys::Status::napi_ok || !is {
    return None;
  }
  let mut kind = 0;
  let mut len = 0;
  let mut data = ptr::null_mut();
  sys::napi_get_typedarray_info(env, value, &mut kind, &mut len, &mut data, ptr::null_mut(), ptr::null_mut());
  Some((kind, data, len))
}

/// The typed array's own memory, which the raw layer reads and writes in place (scratch buffers).
pub(crate) fn typed_array<T: Elem>(v: Unknown) -> Result<(*mut T, usize)> {
  let (env, value) = raw(v);
  match unsafe { typed_array_info(env, value) } {
    Some((kind, data, len)) if kind == T::KIND => Ok((data as *mut T, len)),
    _ => Err(Error::new(Status::InvalidArg, "expected a typed array of the matching type")),
  }
}

/// A copied `Vec<T>` argument: wasm-bindgen accepts the matching typed array or any array of numbers.
pub(crate) fn read_vec<T: Elem>(v: Unknown) -> Result<Vec<T>> {
  let (env, value) = raw(v);
  unsafe {
    if let Some((kind, data, len)) = typed_array_info(env, value) {
      if kind == T::KIND {
        return Ok(canvasrapier_slice(data as *const T, len).to_vec());
      }
    }
    let mut len = 0;
    if sys::napi_get_array_length(env, value, &mut len) != sys::Status::napi_ok {
      return Err(Error::new(Status::InvalidArg, "expected an array of numbers"));
    }
    let mut out = Vec::with_capacity(len as usize);
    for i in 0..len {
      let mut item = ptr::null_mut();
      let mut n = 0.0;
      sys::napi_get_element(env, value, i, &mut item);
      sys::napi_get_value_double(env, item, &mut n);
      out.push(T::from_f64(n));
    }
    Ok(out)
  }
}

unsafe fn canvasrapier_slice<'a, T>(ptr: *const T, len: usize) -> &'a [T] {
  if len == 0 || ptr.is_null() {
    &[]
  } else {
    std::slice::from_raw_parts(ptr, len)
  }
}

/// Moves every class instance of a JS array into Rust (`Vec<RawShape>` arguments).
pub(crate) fn take_all<T>(v: Unknown, take: fn(&T) -> Result<*mut c_void>) -> Result<Vec<*mut c_void>>
where
  T: 'static + MaybeTypeTag,
  &'static T: ValidateNapiValue,
{
  let (env, value) = raw(v);
  unsafe {
    let mut len = 0;
    check_status!(sys::napi_get_array_length(env, value, &mut len))?;
    let mut out = Vec::with_capacity(len as usize);
    for i in 0..len {
      let mut item = ptr::null_mut();
      check_status!(sys::napi_get_element(env, value, i, &mut item))?;
      <ClassInstance<'static, T> as ValidateNapiValue>::validate(env, item)?;
      let instance = <ClassInstance<'static, T> as FromNapiValue>::from_napi_value(env, item)?;
      out.push(take(&instance)?);
    }
    Ok(out)
  }
}

/// A numeric argument, coerced the way wasm coerces one: `undefined` is NaN, so 0 for integers.
pub struct Num(f64);

impl FromNapiValue for Num {
  unsafe fn from_napi_value(env: sys::napi_env, value: sys::napi_value) -> Result<Self> {
    let mut n = 0.0;
    if sys::napi_get_value_double(env, value, &mut n) == sys::Status::napi_ok {
      return Ok(Num(n));
    }
    let mut number = ptr::null_mut();
    check_status!(sys::napi_coerce_to_number(env, value, &mut number))?;
    check_status!(sys::napi_get_value_double(env, number, &mut n))?;
    Ok(Num(n))
  }
}

impl Num {
  /// ECMAScript ToUint32, which is what wasm's ToInt32 leaves in the 32 bits.
  fn bits(&self) -> u32 {
    let n = self.0;
    if n.is_finite() {
      n.trunc().rem_euclid(4294967296.0) as u32
    } else {
      0
    }
  }

  pub(crate) fn f32(&self) -> f32 {
    self.0 as f32
  }

  pub(crate) fn f64(&self) -> f64 {
    self.0
  }

  pub(crate) fn u32(&self) -> u32 {
    self.bits()
  }

  pub(crate) fn i32(&self) -> i32 {
    self.bits() as i32
  }

  pub(crate) fn usize(&self) -> usize {
    self.bits() as usize
  }

  pub(crate) fn u16(&self) -> u16 {
    self.bits() as u16
  }

  pub(crate) fn u8(&self) -> u8 {
    self.bits() as u8
  }

  pub(crate) fn i8(&self) -> i8 {
    self.bits() as i8
  }

  pub(crate) fn bool(&self) -> bool {
    self.bits() != 0
  }
}

unsafe fn to_c(env: sys::napi_env, value: sys::napi_value) -> CanvasRapierValue {
  let mut out = CanvasRapierValue { kind: 0, class_id: 0, number: 0.0, ptr: ptr::null_mut() };
  let mut ty = 0;
  sys::napi_typeof(env, value, &mut ty);
  match ty {
    sys::ValueType::napi_undefined => {}
    sys::ValueType::napi_null => out.kind = 1,
    sys::ValueType::napi_boolean => {
      let mut b = false;
      sys::napi_get_value_bool(env, value, &mut b);
      out.kind = 2;
      out.number = b as u8 as f64;
    }
    sys::ValueType::napi_number => {
      out.kind = 3;
      sys::napi_get_value_double(env, value, &mut out.number);
    }
    _ => {
      out.kind = 5;
      out.ptr = value as *mut c_void;
    }
  }
  out
}

pub(crate) fn value_to_c(v: Unknown) -> Result<CanvasRapierValue> {
  let (env, value) = raw(v);
  Ok(unsafe { to_c(env, value) })
}

unsafe fn from_c(env: sys::napi_env, value: &CanvasRapierValue) -> Result<sys::napi_value> {
  let mut out = ptr::null_mut();
  match value.kind {
    1 => check_status!(sys::napi_get_null(env, &mut out))?,
    2 => check_status!(sys::napi_get_boolean(env, value.number != 0.0, &mut out))?,
    3 => check_status!(sys::napi_create_double(env, value.number, &mut out))?,
    4 => return generated::native_to_napi(env, value.class_id, value.ptr),
    5 => out = value.ptr as sys::napi_value,
    _ => check_status!(sys::napi_get_undefined(env, &mut out))?,
  }
  Ok(out)
}

/// A JS callback lent to one C ABI call. The raw layer calls it synchronously and never keeps it.
pub(crate) struct CallCtx {
  env: sys::napi_env,
  func: sys::napi_value,
  callable: bool,
  threw: Cell<bool>,
}

impl CallCtx {
  pub(crate) fn new(f: Unknown) -> Self {
    let callable = matches!(f.get_type(), Ok(ValueType::Function));
    let (env, func) = raw(f);
    Self { env, func, callable, threw: Cell::new(false) }
  }

  pub(crate) fn function(&self) -> CanvasRapierFunction {
    CanvasRapierFunction {
      ctx: self as *const Self as *mut c_void,
      call: if self.callable { Some(trampoline) } else { None },
    }
  }

  /// A JS exception from the callback wins over the panic it caused in the raw layer.
  pub(crate) fn finish(&self) -> Result<()> {
    if self.threw.get() {
      let panic = canvas_rapier_take_panic();
      if !panic.is_null() {
        drop(unsafe { CString::from_raw(panic) });
      }
      return Err(Error::new(Status::PendingException, "callback threw"));
    }
    Ok(())
  }
}

unsafe extern "C" fn trampoline(
  ctx: *mut c_void,
  this: *const CanvasRapierValue,
  args: *const CanvasRapierValue,
  argc: usize,
  result: *mut CanvasRapierValue,
) -> bool {
  let ctx = &*(ctx as *const CallCtx);
  if ctx.threw.get() {
    for a in canvasrapier_slice(args, argc).iter().chain([&*this]) {
      if a.kind == 4 {
        generated::native_free(a.class_id, a.ptr);
      }
    }
    return false;
  }
  let env = ctx.env;
  let call = || -> Result<sys::napi_value> {
    let this = from_c(env, &*this)?;
    let args = canvasrapier_slice(args, argc);
    let mut stack = [ptr::null_mut(); 8];
    let heap: Vec<_>;
    let argv: &[sys::napi_value] = if args.len() <= stack.len() {
      for (slot, arg) in stack.iter_mut().zip(args) {
        *slot = from_c(env, arg)?;
      }
      &stack[..args.len()]
    } else {
      heap = args.iter().map(|a| from_c(env, a)).collect::<Result<Vec<_>>>()?;
      &heap
    };
    let mut out = ptr::null_mut();
    check_status!(sys::napi_call_function(env, this, ctx.func, argv.len(), argv.as_ptr(), &mut out))?;
    Ok(out)
  };
  match call() {
    Ok(out) => {
      *result = to_c(env, out);
      true
    }
    Err(e) => {
      let mut pending = false;
      sys::napi_is_exception_pending(env, &mut pending);
      if !pending {
        let msg = CString::new(e.reason.replace('\0', " ")).unwrap_or_default();
        sys::napi_throw_error(env, ptr::null(), msg.as_ptr());
      }
      ctx.threw.set(true);
      false
    }
  }
}

#[cfg(feature = "dim2")]
const GLOBAL: &str = "CanvasRapier2DModule";
#[cfg(feature = "dim3")]
const GLOBAL: &str = "CanvasRapier3DModule";

/// Like the V8 bindings' install: `globalThis.CanvasRapier3DModule` (or `2D`) `= exports` unless
/// one is already installed.
#[napi_derive::napi(module_exports)]
pub fn install_global(exports: Object, env: Env) -> Result<()> {
  let mut global = env.get_global()?;
  if !global.has_named_property(GLOBAL)? {
    global.set_named_property(GLOBAL, exports)?;
  }
  Ok(())
}
