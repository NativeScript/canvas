//! WebGL arguments converted the WebIDL way (`null` is 0, `"4"` is 4, `0` is false) where
//! napi-rs's own conversions throw.

use std::ops::Deref;

use napi::bindgen_prelude::{FromNapiValue, TypeName, ValidateNapiValue};
use napi::{sys, Result, ValueType};

use crate::fast::{boolean, int, num, uint};

pub struct Idl<T>(pub T);

macro_rules! idl {
  ($t:ty, $value_type:ident, |$env:ident, $value:ident| $convert:expr) => {
    impl TypeName for Idl<$t> {
      fn type_name() -> &'static str {
        stringify!($t)
      }

      fn value_type() -> ValueType {
        ValueType::$value_type
      }
    }

    impl ValidateNapiValue for Idl<$t> {
      unsafe fn validate(_: sys::napi_env, _: sys::napi_value) -> Result<sys::napi_value> {
        Ok(std::ptr::null_mut())
      }
    }

    impl FromNapiValue for Idl<$t> {
      unsafe fn from_napi_value($env: sys::napi_env, $value: sys::napi_value) -> Result<Self> {
        Ok(Idl(unsafe { $convert }))
      }
    }
  };
}

idl!(u32, Number, |env, value| uint(env, value));
idl!(i32, Number, |env, value| int(env, value));
idl!(f64, Number, |env, value| num(env, value));
idl!(i64, Number, |env, value| {
  let mut out = 0;
  if sys::napi_get_value_int64(env, value, &mut out) == sys::Status::napi_ok {
    out
  } else {
    let value = num(env, value);
    if value.is_finite() { value.trunc() as i64 } else { 0 }
  }
});
idl!(bool, Boolean, |env, value| boolean(env, value));

/// A `sequence<T>` from an array, its elements converted like `Idl<T>`.
pub struct Seq<T>(Vec<T>);

impl<T> Deref for Seq<T> {
  type Target = Vec<T>;

  fn deref(&self) -> &Vec<T> {
    &self.0
  }
}

impl<T> IntoIterator for Seq<T> {
  type Item = T;
  type IntoIter = std::vec::IntoIter<T>;

  fn into_iter(self) -> Self::IntoIter {
    self.0.into_iter()
  }
}

impl<T> TypeName for Seq<T> {
  fn type_name() -> &'static str {
    "Array"
  }

  fn value_type() -> ValueType {
    ValueType::Object
  }
}

impl<T> ValidateNapiValue for Seq<T>
where
  Idl<T>: FromNapiValue,
{
  unsafe fn validate(env: sys::napi_env, value: sys::napi_value) -> Result<sys::napi_value> {
    let mut is_array = false;
    unsafe { sys::napi_is_array(env, value, &mut is_array) };
    if is_array {
      Ok(std::ptr::null_mut())
    } else {
      Err(napi::Error::new(napi::Status::ArrayExpected, "Expected an array"))
    }
  }
}

impl<T> FromNapiValue for Seq<T>
where
  Idl<T>: FromNapiValue,
{
  unsafe fn from_napi_value(env: sys::napi_env, value: sys::napi_value) -> Result<Self> {
    unsafe { Self::validate(env, value)? };
    let mut length = 0u32;
    unsafe { sys::napi_get_array_length(env, value, &mut length) };
    let mut out = Vec::with_capacity(length as usize);
    for index in 0..length {
      let mut element = std::ptr::null_mut();
      unsafe { sys::napi_get_element(env, value, index, &mut element) };
      out.push(unsafe { Idl::<T>::from_napi_value(env, element)? }.0);
    }
    Ok(Seq(out))
  }
}
