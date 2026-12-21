//! Runtime support for the generated C ABI: panics become a message the binding throws, and JS
//! values and callbacks cross as `CanvasRapierValue` / `CanvasRapierFunction`.
use std::any::Any;
use std::cell::{Cell, RefCell};
use std::ffi::{c_char, c_void, CString};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::rc::Rc;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex, Once};

use wasm_bindgen::JsValue;

#[cfg_attr(feature = "dim2", path = "generated2d.rs")]
#[cfg_attr(feature = "dim3", path = "generated3d.rs")]
pub mod generated;

thread_local! {
  static PANIC: RefCell<Option<CString>> = const { RefCell::new(None) };
  static GUARDED: Cell<bool> = const { Cell::new(false) };
  static WORKER: Cell<bool> = const { Cell::new(false) };
}

// Rapier's parallel step calls physics hooks from its worker threads, and JS runs only on the
// calling thread. A step given a JS hook, or any step once setStepThreads(1) is called, runs
// inline: through a one-thread pool whose only worker is the calling thread. Every other step runs
// on the step pool. Both are explicit because a thread that has joined a pool keeps it for any
// rayon work it starts later.
pub(crate) fn step<R>(js: bool, f: impl FnOnce() -> R) -> R {
  thread_local! {
    static CALLER: rayon::ThreadPool = rayon::ThreadPoolBuilder::new()
      .num_threads(1)
      .use_current_thread()
      .build()
      .expect("rayon pool for the calling thread");
  }
  static STEP_POOL: Mutex<Option<(usize, Arc<rayon::ThreadPool>)>> = Mutex::new(None);
  // The caller waits for the job, so what it borrows outlives it.
  struct Job<T>(T);
  unsafe impl<T> Send for Job<T> {}
  impl<T> Job<T> {
    fn into_inner(self) -> T {
      self.0
    }
  }
  let threads = match canvas_rapier::threads::STEP_THREADS.load(Ordering::Relaxed) {
    // Past four threads, work lands on efficiency cores and steps got slower.
    0 => std::thread::available_parallelism().map_or(1, |n| n.get().min(4)),
    n => n as usize,
  };
  let job = Job(f);
  let run = move || Job(job.into_inner()());
  if js || threads == 1 {
    return CALLER.with(|pool| pool.install(run)).into_inner();
  }
  let pool = {
    let mut slot = STEP_POOL.lock().unwrap_or_else(|e| e.into_inner());
    match &*slot {
      Some((n, pool)) if *n == threads => pool.clone(),
      _ => {
        let pool = Arc::new(
          rayon::ThreadPoolBuilder::new()
            .num_threads(threads)
            .thread_name(|i| format!("rapier-{i}"))
            .start_handler(|_| WORKER.set(true))
            .build()
            .expect("rapier step pool"),
        );
        *slot = Some((threads, pool.clone()));
        pool
      }
    }
  };
  pool.install(run).into_inner()
}

/// wasm traps on a rapier.js panic and JS sees a catchable error; natively the panic unwinds to
/// here and the binding throws its message.
pub(crate) fn guard<R>(default: R, f: impl FnOnce() -> R) -> R {
  static QUIET: Once = Once::new();
  QUIET.call_once(|| {
    let hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
      // Step workers only run inside a guarded step, which rethrows their panics.
      if !GUARDED.get() && !WORKER.get() {
        hook(info);
      }
    }));
  });
  let outer = GUARDED.replace(true);
  let result = catch_unwind(AssertUnwindSafe(f));
  GUARDED.set(outer);
  match result {
    Ok(value) => value,
    Err(payload) => {
      let message = payload
        .downcast_ref::<&str>()
        .map(|s| s.to_string())
        .or_else(|| payload.downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "rapier panicked".to_owned());
      PANIC.with(|p| *p.borrow_mut() = Some(CString::new(message.replace('\0', " ")).unwrap_or_default()));
      default
    }
  }
}

pub(crate) unsafe fn slice<'a, T>(ptr: *const T, len: usize) -> &'a [T] {
  if len == 0 || ptr.is_null() {
    &[]
  } else {
    std::slice::from_raw_parts(ptr, len)
  }
}

// Both dimensions can load into one iOS app, so each build exports its own symbol names.
macro_rules! export {
  ($item:item, $($name:tt)+) => {
    #[cfg_attr(feature = "dim2", export_name = concat!("canvas_rapier2d_", $($name)+))]
    #[cfg_attr(feature = "dim3", export_name = concat!("canvas_rapier3d_", $($name)+))]
    $item
  };
}

export!(pub extern "C" fn canvas_rapier_take_panic() -> *mut c_char {
  PANIC.with(|p| p.borrow_mut().take()).map_or(std::ptr::null_mut(), CString::into_raw)
}, "take_panic");

export!(pub unsafe extern "C" fn canvas_rapier_string_free(s: *mut c_char) {
  if !s.is_null() {
    drop(CString::from_raw(s));
  }
}, "string_free");

macro_rules! vec_accessors {
  ($t:ty, $data:ident, $len:ident, $free:ident) => {
    export!(pub unsafe extern "C" fn $data(v: *const c_void) -> *const $t {
      (*(v as *const Vec<$t>)).as_ptr()
    }, "vec_", stringify!($t), "_data");

    export!(pub unsafe extern "C" fn $len(v: *const c_void) -> usize {
      (*(v as *const Vec<$t>)).len()
    }, "vec_", stringify!($t), "_len");

    export!(pub unsafe extern "C" fn $free(v: *mut c_void) {
      if !v.is_null() {
        drop(Box::from_raw(v as *mut Vec<$t>));
      }
    }, "vec_", stringify!($t), "_free");
  };
}

vec_accessors!(f32, canvas_rapier_vec_f32_data, canvas_rapier_vec_f32_len, canvas_rapier_vec_f32_free);
vec_accessors!(u32, canvas_rapier_vec_u32_data, canvas_rapier_vec_u32_len, canvas_rapier_vec_u32_free);
vec_accessors!(i32, canvas_rapier_vec_i32_data, canvas_rapier_vec_i32_len, canvas_rapier_vec_i32_free);
vec_accessors!(u8, canvas_rapier_vec_u8_data, canvas_rapier_vec_u8_len, canvas_rapier_vec_u8_free);

#[repr(C)]
#[derive(Clone, Copy)]
pub struct CanvasRapierValue {
  pub kind: u32,
  pub class_id: u32,
  pub number: f64,
  pub ptr: *mut c_void,
}

impl CanvasRapierValue {
  pub(crate) fn undefined() -> Self {
    Self { kind: 0, class_id: 0, number: 0.0, ptr: std::ptr::null_mut() }
  }

  pub(crate) fn native(ptr: *mut c_void, class_id: u32) -> Self {
    Self { kind: 4, class_id, number: 0.0, ptr }
  }
}

pub type CanvasRapierCall =
  unsafe extern "C" fn(*mut c_void, *const CanvasRapierValue, *const CanvasRapierValue, usize, *mut CanvasRapierValue) -> bool;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct CanvasRapierFunction {
  pub ctx: *mut c_void,
  pub call: Option<CanvasRapierCall>,
}

/// A host object handle; valid only for the call that passed it.
struct Host(*mut c_void);

pub(crate) fn value_from_c(value: CanvasRapierValue) -> JsValue {
  match value.kind {
    1 => JsValue::Null,
    2 => JsValue::Bool(value.number != 0.0),
    3 => JsValue::Number(value.number),
    5 => JsValue::Host(Rc::new(Host(value.ptr))),
    _ => JsValue::Undefined,
  }
}

fn value_to_c(value: &JsValue) -> CanvasRapierValue {
  let mut out = CanvasRapierValue::undefined();
  match value {
    JsValue::Undefined => {}
    JsValue::Null => out.kind = 1,
    JsValue::Bool(b) => {
      out.kind = 2;
      out.number = *b as u8 as f64;
    }
    JsValue::Number(n) => {
      out.kind = 3;
      out.number = *n;
    }
    JsValue::Native(cell) => {
      if let Some(native) = cell.take() {
        out = generated::native_into_c(native);
      }
    }
    JsValue::Host(host) => {
      if let Some(host) = (host.as_ref() as &dyn Any).downcast_ref::<Host>() {
        out.kind = 5;
        out.ptr = host.0;
      }
    }
  }
  out
}

/// Wraps a binding callback. It is called synchronously, on the JS thread, during the call that
/// received it: the raw layer never keeps one past that call.
pub(crate) fn function(f: CanvasRapierFunction) -> js_sys::Function {
  let Some(call) = f.call else { return js_sys::Function::default() };
  let ctx = f.ctx;
  js_sys::Function::new(move |this, args| {
    let this = value_to_c(this);
    // Physics hooks call this for every contact pair in a step; keep short argument lists off the heap.
    let mut stack = [CanvasRapierValue::undefined(); 8];
    let heap: Vec<_>;
    let args: &[CanvasRapierValue] = if args.len() <= stack.len() {
      for (slot, arg) in stack.iter_mut().zip(args) {
        *slot = value_to_c(arg);
      }
      &stack[..args.len()]
    } else {
      heap = args.iter().map(value_to_c).collect();
      &heap
    };
    let mut result = CanvasRapierValue::undefined();
    if unsafe { call(ctx, &this, args.as_ptr(), args.len(), &mut result) } {
      Ok(value_from_c(result))
    } else {
      Err(JsValue::Undefined)
    }
  })
}
