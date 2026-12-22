use std::ops::Deref;
use std::rc::Rc;

pub use wasm_bindgen::JsValue;

macro_rules! typed_array {
  ($name:ident, $t:ty) => {
    /// A typed array: either a view of JS memory, valid for the call it was passed to, or an owned
    /// buffer the binding copies into a new JS array.
    pub struct $name {
      ptr: *mut $t,
      len: usize,
      _owned: Option<Box<[$t]>>,
    }

    impl $name {
      pub fn new_with_length(len: u32) -> Self {
        Self::owned(vec![<$t>::default(); len as usize].into_boxed_slice())
      }

      fn owned(mut data: Box<[$t]>) -> Self {
        Self { ptr: data.as_mut_ptr(), len: data.len(), _owned: Some(data) }
      }

      /// # Safety
      /// `ptr` must stay valid for `len` elements while this array is used.
      pub unsafe fn view(ptr: *mut $t, len: usize) -> Self {
        Self { ptr, len, _owned: None }
      }

      pub fn length(&self) -> u32 {
        self.len as u32
      }

      pub fn as_slice(&self) -> &[$t] {
        if self.len == 0 {
          &[]
        } else {
          unsafe { std::slice::from_raw_parts(self.ptr, self.len) }
        }
      }

      /// Out-of-range writes are dropped, as on a JS typed array.
      pub fn set_index(&self, index: u32, value: $t) {
        if (index as usize) < self.len {
          unsafe { *self.ptr.add(index as usize) = value }
        }
      }

      pub fn get_index(&self, index: u32) -> $t {
        self.as_slice().get(index as usize).copied().unwrap_or_default()
      }

      pub fn copy_from(&self, src: &[$t]) {
        assert_eq!(src.len(), self.len, "copy_from: source and destination lengths differ");
        if self.len != 0 {
          unsafe { std::ptr::copy_nonoverlapping(src.as_ptr(), self.ptr, self.len) }
        }
      }

      pub fn to_vec(&self) -> Vec<$t> {
        self.as_slice().to_vec()
      }
    }

    impl From<&[$t]> for $name {
      fn from(src: &[$t]) -> Self {
        Self::owned(src.to_vec().into_boxed_slice())
      }
    }
  };
}

typed_array!(Float32Array, f32);
typed_array!(Uint8Array, u8);

pub type Callback = dyn Fn(&JsValue, &[JsValue]) -> Result<JsValue, JsValue>;

/// A JS function the binding wrapped for the duration of a call; anything but a function is
/// `Function::default()`, for which `is_function()` is false.
#[derive(Clone, Default)]
pub struct Function(Option<Rc<Callback>>, Option<[JsValue; 2]>);

impl Function {
  pub fn new(f: impl Fn(&JsValue, &[JsValue]) -> Result<JsValue, JsValue> + 'static) -> Self {
    Function(Some(Rc::new(f)), None)
  }

  pub fn is_function(&self) -> bool {
    self.0.is_some()
  }

  pub fn call(&self, this: &JsValue, args: &[JsValue]) -> Result<JsValue, JsValue> {
    let Some(f) = &self.0 else { return Err(JsValue::Undefined) };
    match (&self.1, args) {
      (None, _) => f(this, args),
      (Some(b), [x, y]) => f(this, &[b[0].clone(), b[1].clone(), x.clone(), y.clone()]),
      (Some(b), _) => f(this, &[&b[..], args].concat()),
    }
  }

  pub fn call0(&self, this: &JsValue) -> Result<JsValue, JsValue> {
    self.call(this, &[])
  }

  pub fn call1(&self, this: &JsValue, a: &JsValue) -> Result<JsValue, JsValue> {
    self.call(this, &[a.clone()])
  }

  pub fn call2(&self, this: &JsValue, a: &JsValue, b: &JsValue) -> Result<JsValue, JsValue> {
    self.call(this, &[a.clone(), b.clone()])
  }

  pub fn call3(&self, this: &JsValue, a: &JsValue, b: &JsValue, c: &JsValue) -> Result<JsValue, JsValue> {
    self.call(this, &[a.clone(), b.clone(), c.clone()])
  }

  /// Leading arguments are bound; the `this` passed to `call` replaces `_this`, as the raw layer
  /// always calls with the same object it bound.
  pub fn bind2(&self, _this: &JsValue, a: &JsValue, b: &JsValue) -> Function {
    assert!(self.1.is_none(), "bind2 on a bound function");
    Function(self.0.clone(), Some([a.clone(), b.clone()]))
  }
}

/// A JS object handle (`JsValue::Host`), used as `this` for hook callbacks.
#[derive(Clone, Default)]
pub struct Object(JsValue);

impl Object {
  pub fn from_value(value: JsValue) -> Self {
    Object(value)
  }
}

impl Deref for Object {
  type Target = JsValue;

  fn deref(&self) -> &JsValue {
    &self.0
  }
}
