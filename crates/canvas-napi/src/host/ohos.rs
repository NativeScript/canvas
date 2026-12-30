use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::ffi::c_void;
use std::rc::{Rc, Weak};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};

use canvas_c::webgpu::gpu_canvas_context::{self as webgpu, CanvasGPUCanvasContext};
use canvas_c::{CanvasRenderingContext2D as CCanvasRenderingContext2D, WebGLState};
use canvas_ohos::arkui;
use canvas_core::fit::{surface_transform, CanvasFit};
use canvas_core::gpu::gl::{PresentHook, WindowSurface};
use napi::bindgen_prelude::ObjectFinalize;
use napi::{Env, Error, Result};
use napi_derive::napi;

mod present;

use present::Uploader;

const STARVED_SURFACES: u32 = 3;
/// A surface that ran out of buffers sooner than this many times their count got too few back.
const STARVED_ROUNDS: i32 = 4;

struct Window {
  handle: usize,
  width: i32,
  height: i32,
  surface: Option<WindowSurface>,
  /// Frames of `surface`.
  shown: i32,
  /// Surfaces in a row that got too few buffers back.
  starved: u32,
}

struct Placement {
  fit: CanvasFit,
  scale: (f32, f32),
}

struct Screen {
  window: Mutex<Option<Window>>,
  placement: Mutex<Placement>,
  dropped: AtomicBool,
  /// The same for WebGPU, which has its own surfaces.
  webgpu_starved: AtomicBool,
  on_dropped: OnceLock<Box<dyn Fn() + Send + Sync>>,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
  mutex.lock().unwrap_or_else(|e| e.into_inner())
}

impl Screen {
  fn target(&self, frame: (i32, i32), window: (i32, i32)) -> [i32; 4] {
    let placement = lock(&self.placement);
    let (sx, sy) = placement.scale;
    let t = surface_transform(
      placement.fit,
      (frame.0 as f32, frame.1 as f32),
      placement.scale,
      (window.0 as f32 / sx, window.1 as f32 / sy),
    );
    let left = (t.offset_x * sx).round() as i32;
    let top = (t.offset_y * sy).round() as i32;
    let width = (frame.0 as f32 * t.scale_x * sx).round() as i32;
    let height = (frame.1 as f32 * t.scale_y * sy).round() as i32;
    [left, window.1 - top - height, left + width, window.1 - top]
  }

  fn scaling(&self, buffer: (i32, i32), window: (i32, i32)) -> arkui::Scaling {
    let sx = window.0 as f32 / buffer.0.max(1) as f32;
    let sy = window.1 as f32 / buffer.1.max(1) as f32;
    let cover = |covers| if covers { arkui::Scaling::Crop } else { arkui::Scaling::Fit };
    match lock(&self.placement).fit {
      CanvasFit::None => arkui::Scaling::None,
      CanvasFit::Fill => arkui::Scaling::ToWindow,
      CanvasFit::FitX => cover(sx > sy),
      CanvasFit::FitY => cover(sy > sx),
      CanvasFit::ScaleDown if sx.min(sy) >= 1. => arkui::Scaling::None,
      CanvasFit::ScaleDown => arkui::Scaling::Fit,
    }
  }

  fn show(&self, source: u32, width: i32, height: i32, flipped: bool) {
    let mut window = lock(&self.window);
    let Some(window) = window.as_mut() else {
      return;
    };
    if width <= 0 || height <= 0 || window.width <= 0 || window.height <= 0 {
      return;
    }
    if !window.surface.as_ref().is_some_and(WindowSurface::fits_current) {
      // A window takes one surface at a time.
      window.surface = None;
      window.surface = unsafe { WindowSurface::new(window.handle as *mut c_void) };
      window.shown = 0;
    }
    let Some(surface) = window.surface.as_ref() else {
      return;
    };
    let size = (window.width, window.height);
    let target = self.target((width, height), size);
    if !surface.show(|| unsafe { present::blit(source, (width, height), target, size, flipped) }) {
      window.surface = None;
      if window.shown > 0 && window.shown <= STARVED_ROUNDS * arkui::buffer_count(window.handle as arkui::Window) {
        window.starved += 1;
      }
      self.report_dropped();
      return;
    }
    window.shown = window.shown.saturating_add(1);
    if window.shown > STARVED_ROUNDS * arkui::buffer_count(window.handle as arkui::Window) {
      window.starved = 0;
    }
    self.dropped.store(false, Ordering::Release);
  }

  fn report_dropped(&self) {
    if !self.dropped.swap(true, Ordering::AcqRel) {
      if let Some(on_dropped) = self.on_dropped.get() {
        on_dropped();
      }
    }
  }
}

#[derive(Clone, Copy)]
enum Context {
  None,
  TwoD(*mut CCanvasRenderingContext2D),
  WebGL(*mut WebGLState),
  WebGPU(*const CanvasGPUCanvasContext),
}

struct View {
  screen: Arc<Screen>,
  buffer: Cell<(u32, u32)>,
  context: Cell<Context>,
  uploader: RefCell<Option<Uploader>>,
  offscreen: Cell<*const canvas_c::offscreen::CanvasOffscreenSurface>,
}

impl View {
  fn hook(&self) -> PresentHook {
    let screen = self.screen.clone();
    Arc::new(move |width, height| screen.show(0, width, height, false))
  }

  fn show_pixels(&self, context: *mut CCanvasRenderingContext2D) {
    if let Some(uploader) = self.uploader.borrow_mut().as_mut() {
      uploader.show(unsafe { &mut *context }, &self.screen);
    }
  }

  fn attach_webgpu(&self, context: *const CanvasGPUCanvasContext) {
    let (width, height) = self.buffer.get();
    let handle = {
      let mut window = lock(&self.screen.window);
      let Some(window) = window.as_mut() else {
        return;
      };
      window.surface = None;
      let buffer = (width as i32, height as i32);
      let scaling = self.screen.scaling(buffer, (window.width, window.height));
      arkui::set_window_buffers(window.handle as arkui::Window, buffer.0, buffer.1, scaling);
      window.handle as *mut c_void
    };
    unsafe { webgpu::canvas_native_webgpu_context_resize(context.cast_mut(), handle, width, height) };
  }

  fn leave_window(&self) {
    if let Context::WebGPU(context) = self.context.get() {
      unsafe { webgpu::canvas_native_webgpu_context_detach_surface(context) };
    }
    lock(&self.screen.window).take();
  }

  fn redraw(&self) {
    match self.context.get() {
      Context::None => canvas_c::offscreen::canvas_native_offscreen_surface_present_again(self.offscreen.get()),
      Context::TwoD(context) if self.uploader.borrow().is_some() => self.show_pixels(context),
      Context::TwoD(context) => canvas_c::canvas_native_context_present_again(unsafe { &*context }),
      Context::WebGL(state) => {
        canvas_c::canvas_native_webgl_present(state);
      }
      Context::WebGPU(context) => self.attach_webgpu(context),
    }
  }
}

static NEXT_VIEW: AtomicU64 = AtomicU64::new(1);

thread_local! {
  static VIEWS: RefCell<HashMap<usize, Weak<View>>> = RefCell::new(HashMap::new());
  static CPU_VIEWS: RefCell<HashMap<usize, Weak<View>>> = RefCell::new(HashMap::new());
}

fn view_of(component: arkui::XComponent) -> Option<Rc<View>> {
  VIEWS.with(|views| views.borrow().get(&(component as usize)).and_then(Weak::upgrade))
}

unsafe extern "C" fn surface_changed(component: arkui::XComponent, handle: arkui::Window) {
  let Some(view) = view_of(component) else {
    return;
  };
  let (width, height) = arkui::window_size(component, handle);
  arkui::set_window_buffers(handle, width, height, arkui::Scaling::ToWindow);
  {
    let mut window = lock(&view.screen.window);
    let surface = window.take().filter(|old| old.handle == handle as usize).and_then(|old| old.surface);
    *window = Some(Window { handle: handle as usize, width, height, surface, shown: 0, starved: 0 });
  }
  view.redraw();
}

unsafe extern "C" fn surface_destroyed(component: arkui::XComponent, _: arkui::Window) {
  if let Some(view) = view_of(component) {
    view.leave_window();
  }
}

unsafe extern "C" fn touched(_: arkui::XComponent, _: arkui::Window) {}

static CALLBACKS: arkui::Callbacks = arkui::Callbacks {
  created: surface_changed,
  changed: surface_changed,
  destroyed: surface_destroyed,
  touch: touched,
};

/// CPU 2D contexts have no present hook.
pub(crate) fn presented(context: *mut c_void) {
  let view = CPU_VIEWS.with(|views| views.borrow().get(&(context as usize)).and_then(Weak::upgrade));
  if let Some(view) = view {
    view.show_pixels(context as *mut CCanvasRenderingContext2D);
  }
}

#[napi(js_name = "NSCCanvas", custom_finalize)]
pub struct NSCCanvas {
  view: Rc<View>,
  component: usize,
  surface_width: u32,
  surface_height: u32,
  scale_x: f32,
  scale_y: f32,
  view_width: f32,
  view_height: f32,
  fit: CanvasFit,
  threaded_2d: bool,
  threaded_webgl: bool,
}

type OffscreenListener<'a> = napi::bindgen_prelude::Function<
  'a,
  napi::bindgen_prelude::FnArgs<(u32, u32, u32)>,
  napi::threadsafe_function::UnknownReturnValue,
>;

type DroppedListener<'a> = napi::bindgen_prelude::Function<'a, (), napi::threadsafe_function::UnknownReturnValue>;

struct OffscreenSink(Box<dyn Fn(u32, u32, u32) + Send + Sync>);

extern "C" fn offscreen_event(
  data: *mut c_void,
  event: canvas_c::offscreen::CanvasOffscreenEvent,
  a: u32,
  b: u32,
) {
  let sink = unsafe { &*(data as *const OffscreenSink) };
  (sink.0)(event as u32, a, b);
}

extern "C" fn offscreen_release(data: *mut c_void) {
  drop(unsafe { Box::from_raw(data as *mut OffscreenSink) });
}

impl ObjectFinalize for NSCCanvas {
  fn finalize(mut self, _: Env) -> Result<()> {
    self.detach_offscreen_surface();
    VIEWS.with(|views| views.borrow_mut().remove(&self.component));
    match self.view.context.replace(Context::None) {
      Context::None => {}
      Context::TwoD(context) => {
        CPU_VIEWS.with(|views| views.borrow_mut().remove(&(context as usize)));
        canvas_c::canvas_native_context_release(context)
      }
      Context::WebGL(state) => canvas_c::canvas_native_webgl_state_destroy(state),
      Context::WebGPU(context) => unsafe {
        webgpu::canvas_native_webgpu_context_detach_surface(context);
        webgpu::canvas_native_webgpu_context_release(context)
      },
    }
    lock(&self.view.screen.window).take();
    Ok(())
  }
}

impl NSCCanvas {
  fn density(&self) -> f32 {
    self.scale_x.max(1.)
  }
}

fn pointer_from(address: f64) -> *mut c_void {
  address as usize as *mut c_void
}

#[napi]
impl NSCCanvas {
  #[napi(constructor)]
  pub fn new() -> Self {
    Self {
      view: Rc::new(View {
        screen: Arc::new(Screen {
          window: Mutex::new(None),
          placement: Mutex::new(Placement { fit: CanvasFit::default(), scale: (1., 1.) }),
          dropped: AtomicBool::new(false),
          webgpu_starved: AtomicBool::new(false),
          on_dropped: OnceLock::new(),
        }),
        buffer: Cell::new((300, 150)),
        context: Cell::new(Context::None),
        uploader: RefCell::new(None),
        offscreen: Cell::new(std::ptr::null()),
      }),
      component: 0,
      surface_width: 300,
      surface_height: 150,
      scale_x: 1.,
      scale_y: 1.,
      view_width: 0.,
      view_height: 0.,
      fit: CanvasFit::default(),
      threaded_2d: false,
      threaded_webgl: false,
    }
  }

  #[napi]
  pub fn create_node(&mut self, surface: bool, on_dropped: DroppedListener) -> Result<f64> {
    let tsfn = on_dropped.build_threadsafe_function::<()>().weak::<true>().build()?;
    let _ = self.view.screen.on_dropped.set(Box::new(move || {
      tsfn.call((), napi::threadsafe_function::ThreadsafeFunctionCallMode::NonBlocking);
    }));
    let id = NEXT_VIEW.fetch_add(1, Ordering::Relaxed);
    let Some((node, component)) = arkui::create_xcomponent(&format!("ns-canvas-{id}"), surface) else {
      return Ok(0.);
    };
    VIEWS.with(|views| {
      let mut views = views.borrow_mut();
      views.remove(&self.component);
      views.insert(component as usize, Rc::downgrade(&self.view));
    });
    self.view.leave_window();
    self.component = component as usize;
    arkui::register(component, &CALLBACKS);
    Ok(node as usize as f64)
  }

  /// Shows the last frame again if the system had no buffer for it. False if it never returns any.
  #[napi]
  pub fn show_dropped(&self) -> bool {
    let dropped = self.view.screen.dropped.swap(false, Ordering::AcqRel);
    if self.view.screen.webgpu_starved.swap(false, Ordering::AcqRel) {
      return false;
    }
    if dropped {
      self.view.redraw();
    }
    !lock(&self.view.screen.window).as_ref().is_some_and(|window| window.starved >= STARVED_SURFACES)
  }

  #[napi]
  pub fn read_touch(&self, event: f64) -> Vec<f64> {
    arkui::read_touch(pointer_from(event))
  }

  #[napi]
  pub fn read_mouse(&self, event: f64) -> Vec<f64> {
    arkui::read_mouse(pointer_from(event))
  }

  #[napi]
  pub fn read_wheel(&self, event: f64) -> Vec<f64> {
    arkui::read_wheel(pointer_from(event))
  }

  #[napi(getter)]
  pub fn surface_width(&self) -> u32 {
    if !self.view.offscreen.get().is_null() {
      return unsafe {
        canvas_c::offscreen::canvas_native_offscreen_surface_get_width(self.view.offscreen.get())
      };
    }
    self.surface_width
  }

  #[napi(setter)]
  pub fn set_surface_width(&mut self, width: f64) {
    self.set_surface_size(width, self.surface_height as f64);
  }

  #[napi(getter)]
  pub fn surface_height(&self) -> u32 {
    if !self.view.offscreen.get().is_null() {
      return unsafe {
        canvas_c::offscreen::canvas_native_offscreen_surface_get_height(self.view.offscreen.get())
      };
    }
    self.surface_height
  }

  #[napi(setter)]
  pub fn set_surface_height(&mut self, height: f64) {
    self.set_surface_size(self.surface_width as f64, height);
  }

  #[napi(getter)]
  pub fn fit(&self) -> i32 {
    self.fit as i32
  }

  #[napi(setter)]
  pub fn set_fit(&mut self, fit: i32) {
    if let Some(fit) = CanvasFit::from_i32(fit).filter(|fit| *fit != self.fit) {
      self.fit = fit;
      lock(&self.view.screen.placement).fit = fit;
      if lock(&self.view.screen.window).is_some() {
        self.view.redraw();
      }
    }
  }

  #[napi(getter)]
  pub fn drawing_buffer_width(&self) -> u32 {
    self.surface_width()
  }

  #[napi(getter)]
  pub fn drawing_buffer_height(&self) -> u32 {
    self.surface_height()
  }

  #[napi(getter, js_name = "threaded2D")]
  pub fn threaded_2d(&self) -> bool {
    self.threaded_2d
  }

  #[napi(setter, js_name = "threaded2D")]
  pub fn set_threaded_2d(&mut self, threaded: bool) {
    self.threaded_2d = threaded;
  }

  #[napi(getter, js_name = "threadedWebGL")]
  pub fn threaded_webgl(&self) -> bool {
    self.threaded_webgl
  }

  #[napi(setter, js_name = "threadedWebGL")]
  pub fn set_threaded_webgl(&mut self, threaded: bool) {
    self.threaded_webgl = threaded;
  }

  #[napi(
    js_name = "transferToOffscreenSurface",
    ts_args_type = "listener: (event: number, a: number, b: number) => void"
  )]
  pub fn transfer_to_offscreen_surface(
    &mut self,
    listener: OffscreenListener,
  ) -> Result<Option<crate::offscreen::OffscreenSurface>> {
    if !matches!(self.view.context.get(), Context::None) || !self.view.offscreen.get().is_null() {
      return Ok(None);
    }
    let density = self.density();
    let surface = canvas_c::offscreen::canvas_native_offscreen_surface_create_linux(
      self.surface_width,
      self.surface_height,
      density,
      density * 96.,
      0,
      canvas_c::CanvasColorSpace::Srgb,
      self.view.hook(),
    );
    if surface.is_null() {
      return Ok(None);
    }
    // Weak: a view's events don't keep the env alive.
    let tsfn = listener
      .build_threadsafe_function::<(u32, u32, u32)>()
      .weak::<true>()
      .build_callback(|ctx| Ok(napi::bindgen_prelude::FnArgs::from(ctx.value)))?;
    let sink = Box::new(OffscreenSink(Box::new(move |event, a, b| {
      tsfn.call(
        (event, a, b),
        napi::threadsafe_function::ThreadsafeFunctionCallMode::NonBlocking,
      );
    })));
    unsafe {
      canvas_c::offscreen::canvas_native_offscreen_surface_set_ui_sink(
        surface,
        canvas_c::offscreen::CanvasOffscreenUiSink {
          data: Box::into_raw(sink) as *mut c_void,
          call: Some(offscreen_event),
          release: Some(offscreen_release),
        },
      );
      canvas_c::offscreen::canvas_native_offscreen_surface_reference(surface);
    }
    self.view.offscreen.set(surface);
    Ok(crate::offscreen::OffscreenSurface::from_raw(surface))
  }

  #[napi(js_name = "offscreenToDataURL")]
  pub fn offscreen_to_data_url(&self, format: String, quality: f64) -> Option<String> {
    if self.view.offscreen.get().is_null() {
      return None;
    }
    let format = std::ffi::CString::new(format).ok()?;
    let url = unsafe {
      canvas_c::offscreen::canvas_native_offscreen_surface_to_data_url(
        self.view.offscreen.get(),
        format.as_ptr(),
        (quality * 100.) as u32,
      )
    };
    if url.is_null() {
      return None;
    }
    let string = unsafe { std::ffi::CStr::from_ptr(url) }
      .to_string_lossy()
      .into_owned();
    canvas_c::canvas_native_string_destroy(url);
    Some(string)
  }

  #[napi]
  pub fn detach_offscreen_surface(&mut self) {
    let surface = self.view.offscreen.replace(std::ptr::null());
    if !surface.is_null() {
      unsafe {
        canvas_c::offscreen::canvas_native_offscreen_surface_detach_view(surface);
        canvas_c::offscreen::canvas_native_offscreen_surface_release(surface);
      }
    }
  }

  #[napi(getter)]
  pub fn native_context(&self) -> String {
    match self.view.context.get() {
      Context::None => 0,
      Context::TwoD(context) => context as usize,
      Context::WebGL(state) => state as usize,
      Context::WebGPU(context) => context as usize,
    }
    .to_string()
  }

  #[napi]
  pub fn set_surface_size(&mut self, width: f64, height: f64) {
    // `max` also maps NaN to 1.
    let (width, height) = (width.max(1.) as u32, height.max(1.) as u32);
    if !self.view.offscreen.get().is_null() || (width, height) == (self.surface_width, self.surface_height) {
      return;
    }
    self.surface_width = width;
    self.surface_height = height;
    self.view.buffer.set((width, height));
    match self.view.context.get() {
      Context::None => {}
      Context::TwoD(context) => {
        canvas_c::resize(unsafe { &mut *context }, width as f32, height as f32)
      }
      Context::WebGL(state) => {
        canvas_c::canvas_native_webgl_resize_pbuffer(state, width as i32, height as i32);
      }
      Context::WebGPU(context) => {
        if lock(&self.view.screen.window).is_some() {
          self.view.attach_webgpu(context);
        } else {
          unsafe { webgpu::canvas_native_webgpu_context_resize_offscreen(context, width, height) };
        }
      }
    }
  }

  #[napi]
  pub fn set_view_size(&mut self, width: f64, height: f64) {
    self.view_width = width as f32;
    self.view_height = height as f32;
  }

  #[napi]
  pub fn set_composition_scale(&mut self, scale_x: f64, scale_y: f64) {
    self.scale_x = scale_x as f32;
    self.scale_y = scale_y as f32;
    lock(&self.view.screen.placement).scale = (self.scale_x.max(0.1), self.scale_y.max(0.1));
  }

  /// Where the drawing buffer sits in the view, in DIPs: `[scaleX, scaleY, offsetX, offsetY]`.
  #[napi(getter)]
  pub fn surface_transform(&self) -> Vec<f64> {
    let t = surface_transform(
      self.fit,
      (self.surface_width as f32, self.surface_height as f32),
      (self.scale_x, self.scale_y),
      (self.view_width, self.view_height),
    );
    vec![
      t.scale_x as f64,
      t.scale_y as f64,
      t.offset_x as f64,
      t.offset_y as f64,
    ]
  }

  #[napi(js_name = "create2DContext")]
  pub fn create_2d_context(
    &mut self,
    alpha: bool,
    _antialias: bool,
    _depth: bool,
    _fail_if_major_performance_caveat: bool,
    _power_preference: i32,
    _premultiplied_alpha: bool,
    _preserve_drawing_buffer: bool,
    _stencil: bool,
    _desynchronized: bool,
    _xr_compatible: bool,
    font_color: i32,
    will_read_frequently: bool,
    color_space: Option<i32>,
  ) -> Result<String> {
    match self.view.context.get() {
      Context::TwoD(context) => return Ok((context as usize).to_string()),
      Context::WebGL(_) | Context::WebGPU(_) => {
        return Err(Error::from_reason("The canvas already has a WebGL or WebGPU context"))
      }
      Context::None => {}
    }
    let color_space = match color_space.unwrap_or(0) {
      1 => canvas_c::CanvasColorSpace::P3,
      _ => canvas_c::CanvasColorSpace::Srgb,
    };
    let (width, height) = (self.surface_width as f32, self.surface_height as f32);
    let density = self.density();
    let ppi = density * 96.;
    let mut context = std::ptr::null_mut();
    if self.threaded_2d && !will_read_frequently {
      context = canvas_c::canvas_native_context_create_gl_threaded(
        width, height, density, alpha, font_color, ppi, 0, color_space, self.view.hook(),
      );
    }
    if context.is_null() && !will_read_frequently {
      context = canvas_c::canvas_native_context_create_gl(
        std::ptr::null_mut(), width, height, density, alpha, font_color, ppi, 0, color_space,
      );
      if context.is_null() {
        log::error!("canvas: no GLES context available; the 2D canvas draws on the CPU");
      } else {
        canvas_c::canvas_native_context_set_present_hook(unsafe { &*context }, self.view.hook());
      }
    }
    // willReadFrequently asks for a CPU canvas: readbacks are a copy, not a GPU round trip.
    if context.is_null() {
      context = canvas_c::canvas_native_context_create(
        width, height, density, alpha, font_color, ppi, 0, color_space,
      );
      *self.view.uploader.borrow_mut() = Some(Uploader::default());
      CPU_VIEWS.with(|views| {
        views.borrow_mut().insert(context as usize, Rc::downgrade(&self.view));
      });
    }
    self.view.context.set(Context::TwoD(context));
    Ok((context as usize).to_string())
  }

  #[napi]
  pub fn init_context(
    &mut self,
    context_type: String,
    alpha: bool,
    antialias: bool,
    depth: bool,
    fail_if_major_performance_caveat: bool,
    power_preference: i32,
    premultiplied_alpha: bool,
    preserve_drawing_buffer: bool,
    stencil: bool,
    desynchronized: bool,
    xr_compatible: bool,
    _is_canvas: Option<bool>,
    _color_space: Option<i32>,
  ) -> Result<()> {
    match self.view.context.get() {
      Context::WebGL(_) => return Ok(()),
      Context::TwoD(_) | Context::WebGPU(_) => {
        return Err(Error::from_reason("The canvas already has a 2D or WebGPU context"))
      }
      Context::None => {}
    }
    let version = if context_type.contains("webgl2") { 2 } else { 1 };
    let create = if self.threaded_webgl {
      canvas_c::canvas_native_webgl_create_no_window_threaded
    } else {
      canvas_c::canvas_native_webgl_create_no_window
    };
    let state = create(
      self.surface_width as i32,
      self.surface_height as i32,
      version,
      alpha,
      antialias,
      depth,
      fail_if_major_performance_caveat,
      power_preference.max(0),
      premultiplied_alpha,
      preserve_drawing_buffer,
      stencil,
      desynchronized,
      xr_compatible,
      false,
    );
    if state.is_null() {
      return Err(Error::from_reason(
        "WebGL is unavailable: no GLES context could be created on EGL",
      ));
    }
    canvas_c::canvas_native_webgl_set_present_hook(unsafe { &*state }, self.view.hook());
    self.view.context.set(Context::WebGL(state));
    Ok(())
  }

  #[napi(js_name = "initWebGPUContext")]
  pub fn init_webgpu_context(&mut self, instance: napi::bindgen_prelude::BigInt) -> Result<()> {
    match self.view.context.get() {
      Context::WebGPU(_) => return Ok(()),
      Context::None => {}
      _ => return Err(Error::from_reason("The canvas already has a 2D or WebGL context")),
    }
    let instance = instance.get_u64().1 as usize as *const canvas_c::webgpu::gpu::CanvasWebGPUInstance;
    // The window may come later: frames go offscreen until then.
    let context = unsafe {
      webgpu::canvas_native_webgpu_context_create_offscreen(instance, self.surface_width, self.surface_height)
    };
    if context.is_null() {
      return Err(Error::from_reason("Could not create a WebGPU context"));
    }
    let screen = self.view.screen.clone();
    unsafe { &*context }.on_starved(move || {
      screen.webgpu_starved.store(true, Ordering::Release);
      screen.report_dropped();
    });
    self.view.context.set(Context::WebGPU(context));
    self.view.attach_webgpu(context);
    Ok(())
  }

  #[napi]
  pub fn is_context_lost(&self) -> bool {
    match self.view.context.get() {
      Context::WebGL(state) => canvas_c::canvas_native_webgl_get_is_context_lost(state),
      _ => false,
    }
  }

  #[napi]
  pub fn restore_context(&self) -> bool {
    true
  }

  #[napi]
  pub fn present(&self) {
    match self.view.context.get() {
      Context::None => {}
      Context::TwoD(context) => {
        canvas_c::canvas_native_context_render(context);
        presented(context as *mut c_void);
      }
      Context::WebGL(state) => {
        canvas_c::canvas_native_webgl_present(state);
      }
      Context::WebGPU(_) => {}
    }
  }
}
