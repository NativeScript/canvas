//! `CanvasModule.NSCCanvas` on Samsung TVs: the native side of a canvas view, NUI's
//! `DirectRenderingGLView`, which the NativeScript runtime makes as `NativeScript.NativeGLView`.
//!
//! Contexts are GLES on NUI's EGL display and render into pbuffers on the UI thread. At frame end
//! the pbuffer is blitted into a texture of an EGLImage, and NUI's render thread draws that image
//! with a context of its own. WebGPU draws into such textures directly, on a thread of its own. A CPU
//! 2D canvas (`willReadFrequently`) passes its pixels instead.
//!
//! The drawing buffer is sized in physical pixels (300x150 until set, as on the web); the view
//! places it with the `fit` mode (`canvas_core::fit`) at its scale factor.

use std::cell::RefCell;
use std::collections::HashMap;
use std::ffi::c_void;
use std::rc::{Rc, Weak};
use std::sync::{Arc, OnceLock};

use canvas_c::webgpu::gpu_canvas_context::{self as webgpu, CanvasGPUCanvasContext};
use canvas_c::webgpu::linux_frames::{canvas_native_webgpu_context_set_linux_sink, LinuxGpuFrame};
use canvas_c::{CanvasRenderingContext2D as CCanvasRenderingContext2D, WebGLState};
use canvas_core::fit::{surface_transform, CanvasFit};
use napi::bindgen_prelude::ObjectFinalize;
use napi::{Env, Error, Result};
use napi_derive::napi;
use parking_lot::Mutex;

#[path = "tizen/render.rs"]
mod render;

use render::{Frame, Pixels, Placement, Scene, Used};

const EGL_GL_TEXTURE_2D_KHR: u32 = 0x30B1;
const EGL_GL_TEXTURE_LEVEL_KHR: i32 = 0x30BC;
const EGL_IMAGE_PRESERVED_KHR: i32 = 0x30D2;
const EGL_NONE: i32 = 0x3038;
const EGL_EXTENSIONS: i32 = 0x3055;

type CreateImage =
  unsafe extern "C" fn(*mut c_void, *mut c_void, u32, *mut c_void, *const i32) -> *mut c_void;
type DestroyImage = unsafe extern "C" fn(*mut c_void, *mut c_void) -> u32;
type ImageTargetTexture = unsafe extern "C" fn(u32, *mut c_void);
type QueryString = unsafe extern "C" fn(*mut c_void, i32) -> *const std::ffi::c_char;

type CreateSync = unsafe extern "C" fn(*mut c_void, u32, *const i32) -> *mut c_void;
type WaitSync = unsafe extern "C" fn(*mut c_void, *mut c_void, i32) -> i32;
type DestroySync = unsafe extern "C" fn(*mut c_void, *mut c_void) -> u32;

const EGL_SYNC_FENCE_KHR: u32 = 0x30F9;

#[derive(Clone, Copy)]
struct Images {
  display: usize,
  create: CreateImage,
  destroy: DestroyImage,
  target_texture: ImageTargetTexture,
  create_sync: CreateSync,
  /// Missing on the emulator.
  wait_sync: Option<WaitSync>,
  destroy_sync: DestroySync,
}

impl Images {
  fn display(&self) -> *mut c_void {
    self.display as *mut c_void
  }
}

static IMAGES: OnceLock<Option<Images>> = OnceLock::new();

thread_local! {
  /// Presenters by the canvas-c context they show.
  static PRESENTERS: RefCell<HashMap<usize, Weak<Presenter>>> = RefCell::new(HashMap::new());
}

fn proc_address<T>(name: &str) -> Option<T> {
  let address = canvas_core::gpu::gl::get_proc_address(name);
  (!address.is_null()).then(|| unsafe { std::mem::transmute_copy::<*const c_void, T>(&address) })
}

/// The EGL display NUI renders on. It belongs to the app's Wayland connection, which is open before
/// the first view is drawn.
fn nui_display() -> Option<*mut c_void> {
  type Get = unsafe extern "C" fn(*mut c_void) -> *mut c_void;
  unsafe {
    let ecore = libloading::Library::new("libecore_wl2.so.1").ok()?;
    let egl = libloading::Library::new("libEGL.so.1").ok()?;
    let connection = ecore.get::<Get>(b"ecore_wl2_connected_display_get\0").ok()?(std::ptr::null_mut());
    if connection.is_null() {
      return None;
    }
    let wayland = ecore.get::<Get>(b"ecore_wl2_display_get\0").ok()?(connection);
    canvas_c::webgpu::gpu::set_wayland_display(wayland);
    let display = egl.get::<Get>(b"eglGetDisplay\0").ok()?(wayland);
    // NUI needs both, so never unload them.
    std::mem::forget((ecore, egl));
    (!wayland.is_null() && !display.is_null()).then_some(display)
  }
}

fn load_images() -> Option<Images> {
  let display = nui_display()?;
  if !canvas_core::gpu::gl::set_host_display(display) || canvas_core::gpu::gl::init_egl_display() != display {
    return None;
  }
  let query: QueryString = proc_address("eglQueryString")?;
  let extensions = unsafe { query(display, EGL_EXTENSIONS) };
  if extensions.is_null() {
    return None;
  }
  let extensions = unsafe { std::ffi::CStr::from_ptr(extensions) }.to_string_lossy();
  let has = |name: &str| extensions.split(' ').any(|e| e == name);
  if !["EGL_KHR_image_base", "EGL_KHR_gl_texture_2D_image", "EGL_KHR_fence_sync"].into_iter().all(has) {
    return None;
  }
  Some(Images {
    display: display as usize,
    create: proc_address("eglCreateImageKHR")?,
    destroy: proc_address("eglDestroyImageKHR")?,
    target_texture: proc_address("glEGLImageTargetTexture2DOES")?,
    create_sync: proc_address("eglCreateSyncKHR")?,
    wait_sync: if has("EGL_KHR_wait_sync") { proc_address("eglWaitSyncKHR") } else { None },
    destroy_sync: proc_address("eglDestroySyncKHR")?,
  })
}

fn images() -> Option<&'static Images> {
  IMAGES.get_or_init(load_images).as_ref()
}

/// Sets up EGL on NUI's display. Must run before any context is created.
pub fn init() {
  if images().is_none() {
    log::error!("canvas: NUI's EGL display is not available, canvases won't be shown");
  }
}

/// A texture shared with NUI's render thread, and the framebuffer that fills it.
struct Slot {
  texture: u32,
  framebuffer: u32,
  width: i32,
  height: i32,
  format: u32,
  /// The texture's EGLImage.
  image: usize,
}

/// A texture Skia draws 2D frames into. Skia switches between a few of them.
struct Picture {
  texture: u32,
  /// The texture's EGLImage.
  image: usize,
  /// Keeps Skia from drawing into the texture while it's on screen.
  frame: Option<canvas_2d::context::Image>,
}

/// One on screen, one waiting for the next frame, and one to draw into.
const MAX_SLOTS: usize = 3;

/// Presenting changes GL bindings that Skia and WebGL keep track of. This puts them back.
struct SavedBindings {
  read: i32,
  draw: i32,
  texture: i32,
  scissor: bool,
}

impl SavedBindings {
  unsafe fn save() -> Self {
    let mut saved = SavedBindings {
      read: 0,
      draw: 0,
      texture: 0,
      scissor: false,
    };
    unsafe {
      gl_bindings::GetIntegerv(gl_bindings::READ_FRAMEBUFFER_BINDING, &mut saved.read);
      gl_bindings::GetIntegerv(gl_bindings::DRAW_FRAMEBUFFER_BINDING, &mut saved.draw);
      gl_bindings::GetIntegerv(gl_bindings::TEXTURE_BINDING_2D, &mut saved.texture);
      saved.scissor = gl_bindings::IsEnabled(gl_bindings::SCISSOR_TEST) != 0;
    }
    saved
  }

  unsafe fn restore(&self) {
    unsafe {
      gl_bindings::BindFramebuffer(gl_bindings::READ_FRAMEBUFFER, self.read as u32);
      gl_bindings::BindFramebuffer(gl_bindings::DRAW_FRAMEBUFFER, self.draw as u32);
      gl_bindings::BindTexture(gl_bindings::TEXTURE_2D, self.texture as u32);
      if self.scissor {
        gl_bindings::Enable(gl_bindings::SCISSOR_TEST);
      }
    }
  }
}

/// Shows a context's frames in its view.
struct Presenter {
  scene: Arc<Mutex<Scene>>,
  egl_context: *mut c_void,
  /// Null for WebGL, whose frames are in the default framebuffer.
  two_d: *mut CCanvasRenderingContext2D,
  /// A CPU 2D context has no GL frames to share.
  on_cpu: bool,
  slots: RefCell<Vec<Slot>>,
  pictures: RefCell<Vec<Picture>>,
}

fn current_egl_context() -> *mut c_void {
  type GetCurrentContext = unsafe extern "C" fn() -> *mut c_void;
  thread_local! {
    static GET: Option<GetCurrentContext> = proc_address("eglGetCurrentContext");
  }
  GET.with(|get| get.map_or(std::ptr::null_mut(), |f| unsafe { f() }))
}

/// Signaled when the GPU has done everything the current context asked for, 0 if that's already done.
unsafe fn fence(images: &Images) -> usize {
  unsafe {
    if images.wait_sync.is_none() {
      gl_bindings::Finish();
      return 0;
    }
    (images.create_sync)(images.display(), EGL_SYNC_FENCE_KHR, std::ptr::null()) as usize
  }
}

/// Shows WebGPU's frames in the view. Runs on WebGPU's thread, with its GL context current.
struct GpuPresenter {
  scene: Arc<Mutex<Scene>>,
  images: &'static Images,
  /// EGLImages by the ids of WebGPU's textures.
  shared: Mutex<HashMap<u64, usize>>,
}

impl GpuPresenter {
  fn show(&self, frame: LinuxGpuFrame) {
    let used = Used(frame.busy);
    let mut shared = self.shared.lock();
    for image in frame.forget.iter().filter_map(|id| shared.remove(id)) {
      unsafe { (self.images.destroy)(self.images.display(), image as *mut c_void) };
    }
    let image = *shared.entry(frame.image).or_insert_with(|| unsafe { share_texture(self.images, current_egl_context(), frame.gl_texture) } as usize);
    if image == 0 {
      shared.remove(&frame.image);
      log::error!("canvas: could not share a {}x{} WebGPU frame with NUI", frame.width, frame.height);
      return;
    }
    let fence = unsafe { fence(self.images) };
    unsafe { gl_bindings::Flush() };
    self.scene.lock().show(Frame { image, fence, top_first: true, opaque: frame.opaque, used: Some(used) }, self.images);
    redraw_on_ui_thread(&self.scene);
  }
}

impl Drop for GpuPresenter {
  fn drop(&mut self) {
    for &image in self.shared.get_mut().values() {
      unsafe { (self.images.destroy)(self.images.display(), image as *mut c_void) };
    }
  }
}

/// NUI's views are only for the UI thread, which runs GLib's main loop.
fn redraw_on_ui_thread(scene: &Arc<Mutex<Scene>>) {
  type IdleAdd = unsafe extern "C" fn(i32, unsafe extern "C" fn(*mut c_void) -> i32, *mut c_void, *const c_void) -> u32;
  static IDLE_ADD: OnceLock<Option<IdleAdd>> = OnceLock::new();
  unsafe extern "C" fn redraw(scene: *mut c_void) -> i32 {
    let scene = unsafe { Arc::from_raw(scene as *const Mutex<Scene>) };
    Scene::redraw(&scene);
    0
  }
  let idle_add = IDLE_ADD.get_or_init(|| unsafe {
    let glib = std::mem::ManuallyDrop::new(libloading::Library::new("libglib-2.0.so.0").ok()?);
    glib.get::<IdleAdd>(b"g_idle_add_full\0").ok().map(|f| *f)
  });
  if let Some(idle_add) = idle_add {
    // 0 is the priority NUI's own events have
    unsafe { idle_add(0, redraw, Arc::into_raw(scene.clone()) as *mut c_void, std::ptr::null()) };
  }
}

impl Presenter {
  /// Called right after a frame is rendered, while its context is still current.
  fn present(&self, width: i32, height: i32) {
    if width <= 0 || height <= 0 {
      return;
    }
    if self.on_cpu {
      let mut pixels = vec![0u8; width as usize * height as usize * 4];
      unsafe { &mut *self.two_d }.read_pixels_into(&mut pixels, (0, 0), (width, height));
      self.scene.lock().show_pixels(Pixels { data: pixels, width, height });
    } else if self.egl_context.is_null() || current_egl_context() != self.egl_context {
      return;
    } else if let Some(images) = images() {
      let Some(frame) = self.share(images, width, height) else { return };
      unsafe { gl_bindings::Flush() };
      self.scene.lock().show(frame, images);
    }
    Scene::redraw(&self.scene);
  }

  /// Puts the frame in an EGLImage that isn't drawn into again while it's in use.
  fn share(&self, images: &'static Images, width: i32, height: i32) -> Option<Frame> {
    let finished = || unsafe { fence(images) };
    if let Some((picture, texture)) = unsafe { self.two_d.as_mut() }.and_then(|context| context.get_context_mut().frame_texture()) {
      let image = self.share_picture(images, picture, texture);
      if image.is_none() {
        log::error!("canvas: could not share a {width}x{height} frame with NUI");
      }
      return Some(Frame { image: image?, fence: finished(), top_first: true, opaque: false, used: None });
    }
    let saved = unsafe { SavedBindings::save() };
    let slot = self.free_slot(images, width, height);
    let frame = slot.map(|(framebuffer, index)| unsafe {
      gl_bindings::BindFramebuffer(gl_bindings::READ_FRAMEBUFFER, 0);
      gl_bindings::BindFramebuffer(gl_bindings::DRAW_FRAMEBUFFER, framebuffer);
      gl_bindings::Disable(gl_bindings::SCISSOR_TEST);
      gl_bindings::BlitFramebuffer(0, 0, width, height, 0, 0, width, height, gl_bindings::COLOR_BUFFER_BIT, gl_bindings::NEAREST);
      Frame { image: self.slots.borrow()[index].image, fence: finished(), top_first: false, opaque: false, used: None }
    });
    unsafe { saved.restore() };
    frame
  }

  /// The EGLImage of the texture a 2D frame is in.
  fn share_picture(&self, images: &'static Images, frame: canvas_2d::context::Image, texture: u32) -> Option<usize> {
    let used = self.scene.lock().used();
    let mut pictures = self.pictures.borrow_mut();
    pictures.retain_mut(|picture| {
      if used.contains(&picture.image) {
        return true;
      }
      picture.frame = None;
      let keep = unsafe { gl_bindings::IsTexture(picture.texture) } != 0;
      if !keep {
        unsafe { (images.destroy)(images.display(), picture.image as *mut c_void) };
      }
      keep
    });
    // A texture can only be shared once, so this fails for textures we already know. If it works for
    // a known name, GL has reused the name for a new texture.
    let image = unsafe { share_texture(images, self.egl_context, texture) } as usize;
    let known = pictures.iter().position(|picture| picture.texture == texture);
    match known {
      Some(index) if image == 0 => {
        pictures[index].frame = Some(frame);
        return Some(pictures[index].image);
      }
      Some(index) => {
        let old = pictures.swap_remove(index);
        unsafe { (images.destroy)(images.display(), old.image as *mut c_void) };
      }
      None if image == 0 => return None,
      None => {}
    }
    pictures.push(Picture { texture, image, frame: Some(frame) });
    Some(image)
  }

  /// The framebuffer and index of a slot that isn't on screen or waiting.
  fn free_slot(&self, images: &'static Images, width: i32, height: i32) -> Option<(u32, usize)> {
    let format = unsafe { frame_format() };
    let mut slots = self.slots.borrow_mut();
    let used = self.scene.lock().used();
    slots.retain(|slot| {
      let keep = (slot.width, slot.height, slot.format) == (width, height, format) || used.contains(&slot.image);
      if !keep {
        unsafe { slot.destroy(images) };
      }
      keep
    });
    let free = slots.iter().position(|slot| (slot.width, slot.height, slot.format) == (width, height, format) && !used.contains(&slot.image));
    let index = match free {
      Some(index) => index,
      None if slots.len() < MAX_SLOTS * 2 => {
        slots.push(unsafe { create_slot(images, self.egl_context, width, height, format) }?);
        slots.len() - 1
      }
      None => return None,
    };
    Some((slots[index].framebuffer, index))
  }
}

impl Drop for Presenter {
  /// Deleting a context frees its textures, but not their EGLImages.
  fn drop(&mut self) {
    let Some(images) = images() else { return };
    let slots = self.slots.get_mut().iter().map(|slot| slot.image);
    let pictures = self.pictures.get_mut().iter().map(|picture| picture.image);
    for image in slots.chain(pictures) {
      unsafe { (images.destroy)(images.display(), image as *mut c_void) };
    }
  }
}

impl Slot {
  unsafe fn destroy(&self, images: &Images) {
    unsafe {
      gl_bindings::DeleteFramebuffers(1, &self.framebuffer);
      gl_bindings::DeleteTextures(1, &self.texture);
      (images.destroy)(images.display(), self.image as *mut c_void);
    }
  }
}

/// An EGLImage of a texture, or null.
unsafe fn share_texture(images: &Images, egl_context: *mut c_void, texture: u32) -> *mut c_void {
  let attributes = [EGL_GL_TEXTURE_LEVEL_KHR, 0, EGL_IMAGE_PRESERVED_KHR, 1, EGL_NONE];
  unsafe { (images.create)(images.display(), egl_context, EGL_GL_TEXTURE_2D_KHR, texture as usize as *mut c_void, attributes.as_ptr()) }
}

unsafe fn create_slot(images: &Images, egl_context: *mut c_void, width: i32, height: i32, format: u32) -> Option<Slot> {
  unsafe {
    let (mut texture, mut framebuffer) = (0, 0);
    gl_bindings::GenTextures(1, &mut texture);
    gl_bindings::BindTexture(gl_bindings::TEXTURE_2D, texture);
    gl_bindings::TexStorage2D(gl_bindings::TEXTURE_2D, 1, format, width, height);
    gl_bindings::GenFramebuffers(1, &mut framebuffer);
    gl_bindings::BindFramebuffer(gl_bindings::DRAW_FRAMEBUFFER, framebuffer);
    gl_bindings::FramebufferTexture2D(gl_bindings::DRAW_FRAMEBUFFER, gl_bindings::COLOR_ATTACHMENT0, gl_bindings::TEXTURE_2D, texture, 0);
    let complete = gl_bindings::CheckFramebufferStatus(gl_bindings::DRAW_FRAMEBUFFER) == gl_bindings::FRAMEBUFFER_COMPLETE;
    let image = if complete {
      share_texture(images, egl_context, texture)
    } else {
      std::ptr::null_mut()
    };
    if image.is_null() {
      log::error!("canvas: could not share a {width}x{height} frame with NUI");
      gl_bindings::DeleteFramebuffers(1, &framebuffer);
      gl_bindings::DeleteTextures(1, &texture);
      return None;
    }
    Some(Slot { texture, framebuffer, width, height, format, image: image as usize })
  }
}

/// The format for frame textures. A multisampled framebuffer can only be blitted into its own format,
/// which is RGB8 without alpha. Leaves the default framebuffer bound for reading.
unsafe fn frame_format() -> u32 {
  let mut alpha = 0;
  unsafe {
    gl_bindings::BindFramebuffer(gl_bindings::READ_FRAMEBUFFER, 0);
    gl_bindings::GetFramebufferAttachmentParameteriv(
      gl_bindings::READ_FRAMEBUFFER,
      gl_bindings::BACK,
      gl_bindings::FRAMEBUFFER_ATTACHMENT_ALPHA_SIZE,
      &mut alpha,
    );
  }
  if alpha > 0 {
    gl_bindings::RGBA8
  } else {
    gl_bindings::RGB8
  }
}

/// Called when a context finishes a frame. Shows it if the context belongs to a view.
pub(crate) fn presented(context: *mut c_void) {
  let presenter = PRESENTERS.with(|p| p.borrow().get(&(context as usize)).and_then(Weak::upgrade));
  if let Some(presenter) = presenter {
    let (width, height) = presenter.scene.lock().placement.surface;
    presenter.present(width as i32, height as i32);
  }
}

/// The view's context. As on the web, a view only gets one.
enum Context {
  None,
  TwoD(*mut CCanvasRenderingContext2D),
  WebGL(*mut WebGLState),
  WebGPU(*const CanvasGPUCanvasContext),
}

impl Context {
  fn pointer(&self) -> usize {
    match *self {
      Context::None => 0,
      Context::TwoD(context) => context as usize,
      Context::WebGL(state) => state as usize,
      Context::WebGPU(context) => context as usize,
    }
  }
}

#[napi(js_name = "NSCCanvas", custom_finalize)]
pub struct NSCCanvas {
  scene: Arc<Mutex<Scene>>,
  surface_width: u32,
  surface_height: u32,
  /// The view's scale factor: physical pixels per DIP.
  scale_x: f32,
  scale_y: f32,
  /// The view's size in DIPs, 0 until laid out.
  view_width: f32,
  view_height: f32,
  fit: CanvasFit,
  context: Context,
  presenter: Option<Rc<Presenter>>,
  /// The graphics memory reported to the JavaScript engine, in bytes.
  reported: i64,
}

impl ObjectFinalize for NSCCanvas {
  fn finalize(self, env: Env) -> Result<()> {
    env.adjust_external_memory(-self.reported)?;
    let key = self.context.pointer();
    PRESENTERS.with(|p| p.borrow_mut().remove(&key));
    self.scene.lock().detach();
    if let Context::TwoD(context) = self.context {
      // The presenter frees textures of this context.
      unsafe { &*context }.make_current();
    }
    drop(self.presenter);
    match self.context {
      Context::None => {}
      Context::TwoD(context) => canvas_c::canvas_native_context_release(context),
      Context::WebGL(state) => canvas_c::canvas_native_webgl_state_destroy(state),
      Context::WebGPU(context) => unsafe {
        canvas_native_webgpu_context_set_linux_sink(context, None);
        webgpu::canvas_native_webgpu_context_release(context)
      },
    }
    Ok(())
  }
}

impl NSCCanvas {
  /// Tells the JavaScript engine how much memory the canvas uses. Otherwise it only sees a small
  /// object, and keeps unused canvases until the TV runs out of memory.
  fn report_memory(&mut self, env: &Env) -> Result<()> {
    let buffers = match self.context {
      Context::None => 0,
      // Surface, stencil and Skia's frames.
      Context::TwoD(_) => 4,
      // Color, depth and stencil, and the slots.
      Context::WebGL(_) => 2 + MAX_SLOTS as i64,
      // Frames and the copy for reading.
      Context::WebGPU(_) => 5,
    };
    let size = buffers * 4 * self.surface_width as i64 * self.surface_height as i64;
    env.adjust_external_memory(size - self.reported)?;
    self.reported = size;
    Ok(())
  }

  fn density(&self) -> f32 {
    self.scale_x.max(1.)
  }

  fn attach(&mut self, context: Context, egl_context: *mut c_void, on_cpu: bool) {
    let key = context.pointer();
    let two_d = match context {
      Context::TwoD(context) => context,
      _ => std::ptr::null_mut(),
    };
    self.context = context;
    let presenter = Rc::new(Presenter { scene: self.scene.clone(), egl_context, two_d, on_cpu, slots: RefCell::default(), pictures: RefCell::default() });
    PRESENTERS.with(|p| p.borrow_mut().insert(key, Rc::downgrade(&presenter)));
    self.presenter = Some(presenter);
  }

  /// Tells the render thread where the drawing buffer sits in the view.
  fn place(&self) {
    self.scene.lock().placement = Placement {
      fit: self.fit,
      surface: (self.surface_width as f32, self.surface_height as f32),
      density: (self.scale_x, self.scale_y),
      view: (self.view_width, self.view_height),
    };
    Scene::redraw(&self.scene);
  }
}

#[napi]
impl NSCCanvas {
  #[napi(constructor)]
  pub fn new() -> Self {
    let canvas = Self {
      scene: Arc::default(),
      surface_width: 300,
      surface_height: 150,
      scale_x: 1.,
      scale_y: 1.,
      view_width: 0.,
      view_height: 0.,
      fit: CanvasFit::default(),
      context: Context::None,
      presenter: None,
      reported: 0,
    };
    canvas.place();
    canvas
  }

  /// The arguments for `new NativeScript.NativeGLView(render, release, data)`, as addresses. The view
  /// must call `release(data)` when it no longer needs `data`.
  #[napi]
  pub fn view_arguments(&self) -> Vec<f64> {
    let data = Arc::into_raw(self.scene.clone()) as usize;
    [render::canvas_tizen_render as usize, render::canvas_tizen_release as *const () as usize, data].map(|address| address as f64).to_vec()
  }

  /// The addresses of the view and of the function that redraws it, called as `request(view)`. Pass
  /// zeros when the view is removed.
  #[napi]
  pub fn set_view(&self, request: f64, view: f64) {
    self.scene.lock().set_view(request as usize, view as usize);
    Scene::redraw(&self.scene);
  }

  /// How many frames NUI has drawn, for tests.
  #[napi(getter)]
  pub fn drawn_frames(&self) -> f64 {
    self.scene.lock().drawn as f64
  }

  #[napi(getter)]
  pub fn surface_width(&self) -> u32 {
    self.surface_width
  }

  #[napi(setter)]
  pub fn set_surface_width(&mut self, env: Env, width: f64) -> Result<()> {
    self.set_surface_size(env, width, self.surface_height as f64)
  }

  #[napi(getter)]
  pub fn surface_height(&self) -> u32 {
    self.surface_height
  }

  #[napi(setter)]
  pub fn set_surface_height(&mut self, env: Env, height: f64) -> Result<()> {
    self.set_surface_size(env, self.surface_width as f64, height)
  }

  /// `CanvasFit` as an int (0 none, 1 fill, 2 fitX, 3 fitY, 4 scaleDown), as on iOS.
  #[napi(getter)]
  pub fn fit(&self) -> i32 {
    self.fit as i32
  }

  #[napi(setter)]
  pub fn set_fit(&mut self, fit: i32) {
    if let Some(fit) = CanvasFit::from_i32(fit) {
      self.fit = fit;
      self.place();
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

  /// The context's pointer as a decimal string (0 without one), as the iOS view's `nativeContext`.
  #[napi(getter)]
  pub fn native_context(&self) -> String {
    self.context.pointer().to_string()
  }

  /// The drawing buffer size in physical pixels; resizes (and clears) an existing context.
  #[napi]
  pub fn set_surface_size(&mut self, env: Env, width: f64, height: f64) -> Result<()> {
    // `max` also maps NaN to 1.
    let (width, height) = (width.max(1.) as u32, height.max(1.) as u32);
    if (width, height) == (self.surface_width, self.surface_height) {
      return Ok(());
    }
    self.surface_width = width;
    self.surface_height = height;
    self.place();
    match self.context {
      Context::None => {}
      Context::TwoD(context) => {
        canvas_c::resize(unsafe { &mut *context }, width as f32, height as f32)
      }
      Context::WebGL(state) => {
        canvas_c::canvas_native_webgl_resize_pbuffer(state, width as i32, height as i32);
      }
      Context::WebGPU(context) => unsafe { webgpu::canvas_native_webgpu_context_resize_offscreen(context, width, height) },
    }
    self.report_memory(&env)
  }

  /// The view's laid-out size in DIPs.
  #[napi]
  pub fn set_view_size(&mut self, width: f64, height: f64) {
    self.view_width = width as f32;
    self.view_height = height as f32;
    self.place();
  }

  /// The view's scale factor (physical pixels per DIP).
  #[napi]
  pub fn set_composition_scale(&mut self, scale_x: f64, scale_y: f64) {
    self.scale_x = scale_x as f32;
    self.scale_y = scale_y as f32;
    self.place();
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

  /// Creates (once) the 2D context and returns its pointer as a decimal string, like the iOS view.
  /// Arguments mirror `NSCCanvas.create2DContext` on iOS; alpha, fontColor and colorSpace apply.
  #[napi(js_name = "create2DContext")]
  pub fn create_2d_context(
    &mut self,
    env: Env,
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
    match self.context {
      Context::TwoD(context) => return Ok((context as usize).to_string()),
      Context::WebGL(_) | Context::WebGPU(_) => {
        return Err(Error::from_reason(
          "The canvas already has a WebGL or WebGPU context",
        ))
      }
      Context::None => {}
    }
    let color_space = match color_space.unwrap_or(0) {
      1 => canvas_c::CanvasColorSpace::P3,
      _ => canvas_c::CanvasColorSpace::Srgb,
    };
    let (width, height) = (self.surface_width as f32, self.surface_height as f32);
    let density = self.density();
    // willReadFrequently asks for a CPU canvas: readbacks are a copy, not a GPU round trip.
    let mut context = if will_read_frequently {
      std::ptr::null_mut()
    } else {
      canvas_c::canvas_native_context_create_gl(
        std::ptr::null_mut(),
        width,
        height,
        density,
        alpha,
        font_color,
        density * 96.,
        0,
        color_space,
      )
    };
    let on_cpu = context.is_null();
    if on_cpu {
      if !will_read_frequently {
        log::error!("canvas: no GLES context available; the 2D canvas draws on the CPU");
      }
      context = canvas_c::canvas_native_context_create(
        width,
        height,
        density,
        alpha,
        font_color,
        density * 96.,
        0,
        color_space,
      );
    }
    let egl_context = canvas_c::canvas_native_context_get_egl_context(context);
    self.attach(Context::TwoD(context), egl_context, on_cpu);
    self.report_memory(&env)?;
    Ok((context as usize).to_string())
  }

  /// Creates (once) the WebGL (`type` "webgl"/"experimental-webgl") or WebGL 2 context;
  /// `nativeContext` then holds its pointer. Arguments mirror the iOS view's `initContext`.
  #[napi]
  pub fn init_context(
    &mut self,
    env: Env,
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
    match self.context {
      Context::WebGL(_) => return Ok(()),
      Context::TwoD(_) | Context::WebGPU(_) => {
        return Err(Error::from_reason(
          "The canvas already has a 2D or WebGPU context",
        ))
      }
      Context::None => {}
    }
    let version = if context_type.contains("webgl2") {
      2
    } else {
      1
    };
    let state = canvas_c::canvas_native_webgl_create_no_window(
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
    let egl_context = canvas_c::canvas_native_webgl_get_egl_context(state);
    self.attach(Context::WebGL(state), egl_context, false);
    self.report_memory(&env)
  }

  /// Creates (once) the WebGPU context on the `GPU` instance `instance` (its `__getPointer()`);
  /// `nativeContext` then holds its pointer.
  #[napi(js_name = "initWebGPUContext")]
  pub fn init_webgpu_context(&mut self, env: Env, instance: napi::bindgen_prelude::BigInt) -> Result<()> {
    match self.context {
      Context::WebGPU(_) => return Ok(()),
      Context::TwoD(_) | Context::WebGL(_) => {
        return Err(Error::from_reason("The canvas already has a 2D or WebGL context"))
      }
      Context::None => {}
    }
    let instance = instance.get_u64().1 as usize as *const canvas_c::webgpu::gpu::CanvasWebGPUInstance;
    let images = images().ok_or_else(|| Error::from_reason("WebGPU is unavailable without NUI's EGL display"))?;
    if instance.is_null() {
      return Err(Error::from_reason("Invalid GPU instance"));
    }
    let context = unsafe { webgpu::canvas_native_webgpu_context_create_offscreen(instance, self.surface_width, self.surface_height) };
    if context.is_null() {
      return Err(Error::from_reason("Could not create a WebGPU context"));
    }
    let presenter = GpuPresenter { scene: self.scene.clone(), images, shared: Mutex::default() };
    canvas_native_webgpu_context_set_linux_sink(context, Some(Arc::new(move |frame| presenter.show(frame))));
    self.context = Context::WebGPU(context);
    self.report_memory(&env)
  }

  /// Whether the driver dropped the WebGL context.
  #[napi]
  pub fn is_context_lost(&self) -> bool {
    match self.context {
      Context::WebGL(state) => canvas_c::canvas_native_webgl_get_is_context_lost(state),
      _ => false,
    }
  }

  #[napi]
  pub fn restore_context(&self) -> bool {
    true
  }

  /// Renders pending drawing and shows it now.
  #[napi]
  pub fn present(&self) {
    match self.context {
      Context::None => {}
      Context::TwoD(context) => canvas_c::canvas_native_context_render(context),
      Context::WebGL(state) => {
        canvas_c::canvas_native_webgl_present(state);
      }
      // WebGPU presents through its context (presentSurface).
      Context::WebGPU(_) => {}
    }
    if let Some(presenter) = self.presenter.as_ref() {
      presenter.present(self.surface_width as i32, self.surface_height as i32);
    }
  }
}

/// `ImageSource` has no texture on Tizen; images reach canvas as files or pixels.
pub(crate) fn texture_pixels(_: usize) -> Option<(u32, u32, Vec<u8>)> {
  None
}

pub(crate) fn texture_from_pixels(_: u32, _: u32, _: Vec<u8>) -> usize {
  0
}
