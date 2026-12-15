//! Dirty tracking and frame-end flushing for rendering contexts.
//!
//! On iOS/Android each context owns a display-link callback (`canvas_native_raf_*`) that flushes
//! it when dirty. Desktop hosts have no such thing per context: draw calls mark the context dirty,
//! the first mark queues it on this thread's pending list and asks the host for a frame, and the
//! host's frame-end hook calls [`flush_all`]. A context that is never drawn to costs nothing per
//! frame.

use std::cell::{Cell, RefCell};
use std::ffi::{c_void, CStr};
use std::rc::{Rc, Weak};

use napi::sys;
use napi::JsValue;

/// Per-context frame state. The owning wrapper holds the `Rc`; dropping it removes the context
/// from any pending flush.
pub struct FrameSlot {
  dirty: Cell<bool>,
  paused: Cell<bool>,
  retrying: Cell<bool>,
  target: *mut c_void,
  flush: unsafe fn(*mut c_void),
}

impl FrameSlot {
  /// `target` is the (stable, heap-allocated) canvas-c context `flush` renders.
  pub fn new(target: *mut c_void, flush: unsafe fn(*mut c_void)) -> Rc<FrameSlot> {
    Rc::new(FrameSlot {
      dirty: Cell::new(false),
      paused: Cell::new(false),
      retrying: Cell::new(false),
      target,
      flush,
    })
  }

  pub fn is_dirty(&self) -> bool {
    self.dirty.get()
  }

  /// `__stopRaf` / `__startRaf`: a paused context stays dirty but is not flushed.
  pub fn set_paused(self: &Rc<Self>, paused: bool) {
    self.paused.set(paused);
    if !paused && self.dirty.get() {
      enqueue(self);
    }
  }

  /// Renders now if dirty (e.g. before a readback).
  pub fn flush_now(self: &Rc<Self>) {
    if !self.dirty.replace(false) {
      return;
    }
    take_present_deferred();
    unsafe { (self.flush)(self.target) };
    if take_present_deferred() {
      self.dirty.set(true);
      if !self.retrying.replace(true) {
        RETRY.with(|r| r.borrow_mut().push(Rc::downgrade(self)));
      }
      request_retry();
    }
  }
}

fn take_present_deferred() -> bool {
  #[cfg(target_os = "windows")]
  {
    canvas_core::gpu::dxgi::take_present_deferred()
  }
  #[cfg(not(target_os = "windows"))]
  {
    false
  }
}

thread_local! {
  static PENDING: RefCell<Vec<Weak<FrameSlot>>> = const { RefCell::new(Vec::new()) };
  static RETRY: RefCell<Vec<Weak<FrameSlot>>> = const { RefCell::new(Vec::new()) };
  static SCHEDULER: RefCell<Option<Box<dyn Fn()>>> = const { RefCell::new(None) };
  /// A flush found a context's GPU device lost.
  static LOST: Cell<bool> = const { Cell::new(false) };
  static LOST_LISTENER: Cell<sys::napi_ref> = const { Cell::new(std::ptr::null_mut()) };
}

fn enqueue(slot: &Rc<FrameSlot>) {
  PENDING.with(|p| p.borrow_mut().push(Rc::downgrade(slot)));
  SCHEDULER.with(|s| {
    if let Some(request_frame) = s.borrow().as_ref() {
      request_frame();
    }
  });
}

/// Marks the context dirty; the first mark since the last flush queues it.
#[inline]
pub fn mark_dirty(slot: &Rc<FrameSlot>) {
  if !slot.dirty.replace(true) && !slot.paused.get() {
    enqueue(slot);
  }
}

/// Flushes every queued, still-alive, dirty and unpaused context. Called by the host at the end
/// of a frame (and by `CanvasModule.__flushAll()`).
pub fn flush_all() {
  // Recorded WebGL calls first, so the contexts they draw to are queued below.
  canvas_c::canvas_native_webgl_run_recorded();
  let mut pending = PENDING.with(|p| std::mem::take(&mut *p.borrow_mut()));
  pending.extend(RETRY.with(|r| std::mem::take(&mut *r.borrow_mut())));
  let pending: Vec<_> = pending.iter().filter_map(Weak::upgrade).collect();
  for slot in &pending {
    slot.retrying.set(false);
  }
  for slot in &pending {
    if !slot.paused.get() {
      slot.flush_now();
    }
  }
}

fn request_retry() {
  if let Some(scheduler) = FLUSH_SCHEDULER.with(|m| m.borrow().clone()) {
    scheduler.request_retry();
  }
}

/// A context found its GPU device lost while flushing. The listener
/// (`__setContextLostListener`) hears about it once the flush is done.
pub fn report_lost() {
  LOST.with(|lost| lost.set(true));
}

/// Calls the context-lost listener if the flush reported a loss.
fn dispatch_lost(env: sys::napi_env) {
  if !LOST.with(|lost| lost.replace(false)) {
    return;
  }
  let listener = LOST_LISTENER.with(|l| l.get());
  if listener.is_null() {
    return;
  }
  unsafe {
    let (mut function, mut global, mut result) = (std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut());
    if sys::napi_get_reference_value(env, listener, &mut function) == sys::Status::napi_ok
      && !function.is_null()
      && sys::napi_get_global(env, &mut global) == sys::Status::napi_ok
    {
      // A throwing listener leaves its exception pending for the caller's JS.
      sys::napi_call_function(env, global, function, 0, std::ptr::null(), &mut result);
    }
  }
}

/// `CanvasModule.__setContextLostListener(listener | null)`: `listener()` runs after a flush in
/// which a context found its GPU device lost (driver reset or update, GPU removed); packages/canvas
/// then asks its canvases which are lost (`NSCCanvas.isContextLost`).
#[napi_derive::napi(js_name = "__setContextLostListener", ts_args_type = "listener: (() => void) | null")]
pub fn set_context_lost_listener(env: napi::Env, listener: napi::bindgen_prelude::Unknown) -> napi::Result<()> {
  let env = env.raw();
  unsafe {
    let old = LOST_LISTENER.with(|l| l.replace(std::ptr::null_mut()));
    if !old.is_null() {
      sys::napi_delete_reference(env, old);
    }
    let mut kind = 0;
    napi::check_status!(sys::napi_typeof(env, listener.raw(), &mut kind))?;
    if kind == sys::ValueType::napi_function {
      let mut reference = std::ptr::null_mut();
      napi::check_status!(sys::napi_create_reference(env, listener.raw(), 1, &mut reference))?;
      LOST_LISTENER.with(|l| l.set(reference));
    }
  }
  Ok(())
}

/// How the host is asked for a frame when a context becomes dirty. Hosts without one leave it
/// unset and flush explicitly.
pub fn set_scheduler(request_frame: Option<Box<dyn Fn()>>) {
  SCHEDULER.with(|s| *s.borrow_mut() = request_frame);
}

/// `CanvasModule.__flushAll()`: flush every dirty context now (tests, and hosts without frame hooks).
#[napi_derive::napi(js_name = "__flushAll")]
pub fn flush_all_js(env: napi::Env) {
  flush_all();
  dispatch_lost(env.raw());
}

/// The default scheduler: the first context dirtied in a task queues one flush, so the task
/// presents once, after all of its drawing. Without requestAnimationFrame (Node) the flush is a
/// `setImmediate`: a microtask runs at every `await`, presenting after nearly every call. Hosts
/// with rAF may run timers only once a frame, so they keep the microtask.
struct FlushScheduler {
  env: sys::napi_env,
  schedule: sys::napi_ref,
  flush: sys::napi_ref,
  queued: Cell<bool>,
  retry: sys::napi_ref,
  retry_queued: Cell<bool>,
}

thread_local! {
  static FLUSH_SCHEDULER: RefCell<Option<Rc<FlushScheduler>>> = const { RefCell::new(None) };
}

unsafe extern "C" fn scheduled_flush(env: sys::napi_env, _: sys::napi_callback_info) -> sys::napi_value {
  if let Some(scheduler) = FLUSH_SCHEDULER.with(|m| m.borrow().clone()) {
    scheduler.queued.set(false);
  }
  flush_all();
  dispatch_lost(env);
  let mut undefined = std::ptr::null_mut();
  unsafe { sys::napi_get_undefined(env, &mut undefined) };
  undefined
}

unsafe extern "C" fn retry_flush(env: sys::napi_env, _: sys::napi_callback_info) -> sys::napi_value {
  if let Some(scheduler) = FLUSH_SCHEDULER.with(|m| m.borrow().clone()) {
    scheduler.retry_queued.set(false);
    if RETRY.with(|r| !r.borrow().is_empty()) {
      scheduler.request();
    }
  }
  let mut undefined = std::ptr::null_mut();
  unsafe { sys::napi_get_undefined(env, &mut undefined) };
  undefined
}

unsafe fn global_function(env: sys::napi_env, global: sys::napi_value, name: &CStr) -> Option<sys::napi_value> {
  let (mut function, mut kind) = (std::ptr::null_mut(), 0);
  unsafe {
    (sys::napi_get_named_property(env, global, name.as_ptr(), &mut function) == sys::Status::napi_ok
      && sys::napi_typeof(env, function, &mut kind) == sys::Status::napi_ok
      && kind == sys::ValueType::napi_function)
      .then_some(function)
  }
}

unsafe fn call_global(env: sys::napi_env, global: sys::napi_value, name: &CStr, arg: sys::napi_value) -> bool {
  let mut result = std::ptr::null_mut();
  unsafe {
    global_function(env, global, name)
      .is_some_and(|function| sys::napi_call_function(env, global, function, 1, &arg, &mut result) == sys::Status::napi_ok)
  }
}

impl FlushScheduler {
  fn request_retry(&self) {
    if self.retry_queued.replace(true) {
      return;
    }
    unsafe {
      let (mut retry, mut global) = (std::ptr::null_mut(), std::ptr::null_mut());
      let ok = sys::napi_get_reference_value(self.env, self.retry, &mut retry) == sys::Status::napi_ok
        && sys::napi_get_global(self.env, &mut global) == sys::Status::napi_ok
        && (call_global(self.env, global, c"requestAnimationFrame", retry)
          || call_global(self.env, global, c"setTimeout", retry));
      if !ok {
        self.retry_queued.set(false);
      }
    }
  }

  fn request(&self) {
    if self.queued.replace(true) {
      return;
    }
    unsafe {
      let (mut schedule, mut flush, mut global, mut result) =
        (std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut());
      let ok = sys::napi_get_reference_value(self.env, self.schedule, &mut schedule) == sys::Status::napi_ok
        && sys::napi_get_reference_value(self.env, self.flush, &mut flush) == sys::Status::napi_ok
        && sys::napi_get_global(self.env, &mut global) == sys::Status::napi_ok
        && sys::napi_call_function(self.env, global, schedule, 1, &flush, &mut result) == sys::Status::napi_ok;
      if !ok {
        // Nothing will flush; let the next dirty context try again.
        self.queued.set(false);
      }
    }
  }
}

unsafe extern "C" fn scheduler_teardown(_: *mut c_void) {
  FLUSH_SCHEDULER.with(|m| m.borrow_mut().take());
  set_scheduler(None);
  // The env is going away with its references.
  LOST_LISTENER.with(|l| l.set(std::ptr::null_mut()));
}

/// Installs the flush scheduler for `env`'s thread (no-op without `setImmediate` or `queueMicrotask`).
pub fn install_flush_scheduler(env: sys::napi_env) -> napi::Result<()> {
  unsafe {
    let (mut global, mut flush) = (std::ptr::null_mut(), std::ptr::null_mut());
    napi::check_status!(sys::napi_get_global(env, &mut global))?;
    let has_frames = global_function(env, global, c"requestAnimationFrame").is_some();
    let immediate = if has_frames { None } else { global_function(env, global, c"setImmediate") };
    let Some(schedule) = immediate.or_else(|| global_function(env, global, c"queueMicrotask")) else {
      return Ok(());
    };
    napi::check_status!(sys::napi_create_function(
      env,
      c"__canvasFlush".as_ptr(),
      -1, // NAPI_AUTO_LENGTH: the name is NUL-terminated
      Some(scheduled_flush),
      std::ptr::null_mut(),
      &mut flush,
    ))?;
    let mut retry = std::ptr::null_mut();
    napi::check_status!(sys::napi_create_function(
      env,
      c"__canvasRetry".as_ptr(),
      -1,
      Some(retry_flush),
      std::ptr::null_mut(),
      &mut retry,
    ))?;
    let (mut schedule_ref, mut flush_ref, mut retry_ref) = (std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut());
    napi::check_status!(sys::napi_create_reference(env, schedule, 1, &mut schedule_ref))?;
    napi::check_status!(sys::napi_create_reference(env, flush, 1, &mut flush_ref))?;
    napi::check_status!(sys::napi_create_reference(env, retry, 1, &mut retry_ref))?;
    napi::check_status!(sys::napi_add_env_cleanup_hook(env, Some(scheduler_teardown), std::ptr::null_mut()))?;

    let scheduler = Rc::new(FlushScheduler {
      env,
      schedule: schedule_ref,
      flush: flush_ref,
      queued: Cell::new(false),
      retry: retry_ref,
      retry_queued: Cell::new(false),
    });
    FLUSH_SCHEDULER.with(|m| *m.borrow_mut() = Some(scheduler.clone()));
    set_scheduler(Some(Box::new(move || scheduler.request())));
  }
  Ok(())
}
