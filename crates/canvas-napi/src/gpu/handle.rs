use std::cell::{Cell, RefCell};
use std::sync::Arc;

use napi::{Env, Result};

/// The GPU memory the JavaScript engine counts for a wrapper. Otherwise it only sees a small object,
/// and may keep unused textures until memory runs out.
#[derive(Debug, Default)]
pub(crate) struct GpuMemory(Cell<i64>);

impl GpuMemory {
  /// Call with 0 once the memory is freed.
  pub(crate) fn report(&self, env: &Env, bytes: u64) -> Result<()> {
    let bytes = bytes.min(i64::MAX as u64) as i64;
    let change = bytes - self.0.replace(bytes);
    if change != 0 {
      env.adjust_external_memory(change)?;
    }
    Ok(())
  }
}

/// A canvas-c object an early `destroy()` / `__releaseHandle()` can let go of before the wrapper
/// is collected (the V8 bindings' `ArcHandle::reset`): encoders, passes, command buffers and
/// views `packages/canvas` releases as soon as they are consumed. Once released, the wrapper's
/// methods see a null pointer, which canvas-c treats as a no-op.
pub(crate) struct Handle<T>(RefCell<Option<Arc<T>>>);

impl<T> Handle<T> {
  pub(crate) fn new(value: Arc<T>) -> Self {
    Self(RefCell::new(Some(value)))
  }

  /// Takes over a pointer canvas-c returned from `Arc::into_raw`; `None` for null.
  pub(crate) unsafe fn from_raw(value: *const T) -> Option<Self> {
    (!value.is_null()).then(|| Self::new(unsafe { Arc::from_raw(value) }))
  }

  /// The canvas-c pointer, null once released.
  pub(crate) fn ptr(&self) -> *const T {
    self
      .0
      .borrow()
      .as_ref()
      .map_or(std::ptr::null(), Arc::as_ptr)
  }

  pub(crate) fn release(&self) {
    let value = self.0.borrow_mut().take();
    drop(value);
  }
}
