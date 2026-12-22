use std::any::Any;
use std::cell::RefCell;
use std::rc::Rc;

pub use canvas_rapier_wasm_bindgen_macro::wasm_bindgen;

pub mod prelude {
  pub use crate::{wasm_bindgen, JsValue};
}

/// An exported raw object on its way to JS. Like wasm-bindgen, handing it to JS moves it: the
/// first `take` wins, whatever else still holds the value.
pub struct NativeCell(RefCell<Option<Box<dyn Any>>>);

impl NativeCell {
  pub fn take(&self) -> Option<Box<dyn Any>> {
    self.0.borrow_mut().take()
  }
}

/// A value crossing to or from JS. `Native` holds an exported raw object (as `JsValue::from(raw)`
/// does in wasm-bindgen); `Host` is an opaque handle to a JS object owned by the binding.
#[derive(Clone, Default)]
pub enum JsValue {
  #[default]
  Undefined,
  Null,
  Bool(bool),
  Number(f64),
  Native(Rc<NativeCell>),
  Host(Rc<dyn Any>),
}

impl JsValue {
  pub const NULL: JsValue = JsValue::Null;
  pub const UNDEFINED: JsValue = JsValue::Undefined;

  pub fn null() -> Self {
    JsValue::Null
  }

  pub fn undefined() -> Self {
    JsValue::Undefined
  }

  pub fn from_bool(value: bool) -> Self {
    JsValue::Bool(value)
  }

  pub fn from_f64(value: f64) -> Self {
    JsValue::Number(value)
  }

  pub fn native<T: 'static>(value: T) -> Self {
    JsValue::Native(Rc::new(NativeCell(RefCell::new(Some(Box::new(value))))))
  }

  pub fn as_bool(&self) -> Option<bool> {
    match self {
      JsValue::Bool(value) => Some(*value),
      _ => None,
    }
  }

  pub fn as_f64(&self) -> Option<f64> {
    match self {
      JsValue::Number(value) => Some(*value),
      _ => None,
    }
  }

  pub fn is_null(&self) -> bool {
    matches!(self, JsValue::Null)
  }

  pub fn is_undefined(&self) -> bool {
    matches!(self, JsValue::Undefined)
  }
}

macro_rules! number_from {
  ($($t:ty),*) => {
    $(impl From<$t> for JsValue {
      fn from(value: $t) -> Self {
        JsValue::Number(value as f64)
      }
    })*
  };
}

number_from!(f64, f32, u8, u16, u32, i8, i16, i32, usize, isize, u64, i64);

impl From<bool> for JsValue {
  fn from(value: bool) -> Self {
    JsValue::Bool(value)
  }
}

impl<T: Into<JsValue>> From<Option<T>> for JsValue {
  fn from(value: Option<T>) -> Self {
    value.map(Into::into).unwrap_or(JsValue::Undefined)
  }
}
