use std::ffi::{c_char, c_void};
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::sync::mpsc::{channel, sync_channel, Receiver, Sender, SyncSender};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread::JoinHandle;

use canvas_ohos::arkui::{self, Scaling};

use super::gl::*;
use super::planes::Planes;

#[repr(C)]
struct FrameListener {
  context: *mut c_void,
  available: unsafe extern "C" fn(*mut c_void),
}

#[link(name = "native_image")]
extern "C" {
  fn OH_NativeImage_Create(texture: u32, target: u32) -> Ptr;
  fn OH_NativeImage_AcquireNativeWindow(image: Ptr) -> Ptr;
  fn OH_NativeImage_AttachContext(image: Ptr, texture: u32) -> i32;
  fn OH_NativeImage_UpdateSurfaceImage(image: Ptr) -> i32;
  fn OH_NativeImage_GetTransformMatrixV2(image: Ptr, matrix: *mut f32) -> i32;
  fn OH_NativeImage_SetOnFrameAvailableListener(image: Ptr, listener: FrameListener) -> i32;
  fn OH_NativeImage_UnsetOnFrameAvailableListener(image: Ptr) -> i32;
  fn OH_NativeImage_Destroy(image: *mut Ptr);
}

const VERTEX: &str = "#version 300 es
uniform mat4 matrix;
out vec2 uv;
void main() {
  vec2 corner = vec2(float(gl_VertexID & 1), float(gl_VertexID >> 1)) * 2.;
  uv = (matrix * vec4(corner, 0., 1.)).xy;
  gl_Position = vec4(corner * 2. - 1., 0., 1.);
}\0";
const FRAGMENT: &str = "#version 300 es
#extension GL_OES_EGL_image_external_essl3 : require
precision mediump float;
uniform samplerExternalOES frame;
in vec2 uv;
out vec4 color;
void main() { color = vec4(texture(frame, uv).rgb, 1.); }\0";

/// One is shown to readers while another is drawn; the third is for a reader that is still busy.
const TEXTURES: usize = 3;

static NEXT_IMAGE: AtomicU64 = AtomicU64::new(1);

#[derive(Default, Clone, Copy)]
struct Slot {
  texture: u32,
  image: usize,
  image_id: u64,
  width: i32,
  height: i32,
  readers: u32,
  release: usize,
}

#[derive(Default)]
pub struct Frames {
  pub id: AtomicU64,
  pub width: AtomicU32,
  pub height: AtomicU32,
  slots: Mutex<[Slot; TEXTURES]>,
}

pub struct Shared {
  pub slot: usize,
  pub display: Ptr,
  pub image: Ptr,
  pub image_id: u64,
  pub width: u32,
  pub height: u32,
}

unsafe impl Send for Shared {}

pub struct Pixels {
  pub width: u32,
  pub height: u32,
  pub data: Vec<u8>,
}

enum Job {
  Frame,
  Window(Option<(usize, i32, i32)>, SyncSender<()>),
  Share(SyncSender<Option<Shared>>),
  Read(Option<(usize, usize)>, SyncSender<Option<Pixels>>),
  Quit,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
  mutex.lock().unwrap_or_else(|e| e.into_inner())
}

pub struct Renderer {
  jobs: Mutex<Sender<Job>>,
  thread: Mutex<Option<JoinHandle<()>>>,
  pub frames: Arc<Frames>,
  window: usize,
}

impl Renderer {
  pub fn new(on_frame: impl Fn(bool) + Send + 'static) -> Option<Self> {
    let (jobs, queue) = channel();
    let (ready, started) = sync_channel(1);
    let frames = Arc::new(Frames::default());
    let sender = jobs.clone();
    let shared = frames.clone();
    let thread = std::thread::Builder::new()
      .name("canvas-media".into())
      .spawn(move || {
        let Some(mut context) = (unsafe { Context::new(shared, sender) }) else {
          let _ = ready.send(0);
          return;
        };
        let _ = ready.send(unsafe { OH_NativeImage_AcquireNativeWindow(context.source) } as usize);
        context.run(queue, on_frame);
      })
      .ok()?;
    let window = started.recv().ok().filter(|window| *window != 0)?;
    Some(Self { jobs: Mutex::new(jobs), thread: Mutex::new(Some(thread)), frames, window })
  }

  pub fn decoder_window(&self) -> *mut c_void {
    self.window as *mut c_void
  }

  fn ask<T>(&self, job: impl FnOnce(SyncSender<T>) -> Job) -> Option<T> {
    let (reply, answer) = sync_channel(1);
    lock(&self.jobs).send(job(reply)).ok()?;
    answer.recv().ok()
  }

  pub fn set_window(&self, window: Option<(usize, i32, i32)>) {
    self.ask(|reply| Job::Window(window, reply));
  }

  pub fn share(&self) -> Option<Shared> {
    self.ask(Job::Share).flatten()
  }

  pub fn release(&self, slot: usize, sync: usize) {
    let mut slots = lock(&self.frames.slots);
    let slot = &mut slots[slot];
    slot.readers = slot.readers.saturating_sub(1);
    if sync != 0 {
      let old = std::mem::replace(&mut slot.release, sync);
      drop(slots);
      if let Some(egl) = extensions().filter(|_| old != 0) {
        unsafe { (egl.wait_sync)(display(), old as Ptr, 0, EGL_FOREVER) };
        destroy_sync(old);
      }
    }
  }

  pub fn read(&self) -> Option<Pixels> {
    self.ask(|reply| Job::Read(None, reply)).flatten()
  }

  pub fn read_into(&self, out: &mut [u8]) -> bool {
    let target = (out.as_mut_ptr() as usize, out.len());
    self.ask(|reply| Job::Read(Some(target), reply)).flatten().is_some()
  }
}

impl Drop for Renderer {
  fn drop(&mut self) {
    let _ = lock(&self.jobs).send(Job::Quit);
    if let Some(thread) = lock(&self.thread).take() {
      let _ = thread.join();
    }
  }
}

unsafe extern "C" fn frame_available(context: *mut c_void) {
  let _ = lock(unsafe { &*(context as *const Mutex<Sender<Job>>) }).send(Job::Frame);
}

struct Extensions {
  create_image: unsafe extern "C" fn(Ptr, Ptr, u32, Ptr, *const i32) -> Ptr,
  destroy_image: unsafe extern "C" fn(Ptr, Ptr) -> u32,
  wait_sync: unsafe extern "C" fn(Ptr, Ptr, i32, u64) -> i32,
  destroy_sync: unsafe extern "C" fn(Ptr, Ptr) -> u32,
}

fn extensions() -> Option<&'static Extensions> {
  static LOADED: std::sync::OnceLock<Option<Extensions>> = std::sync::OnceLock::new();
  fn load<T>(name: &std::ffi::CStr) -> Option<T> {
    let address = unsafe { eglGetProcAddress(name.as_ptr()) };
    (!address.is_null()).then(|| unsafe { std::mem::transmute_copy(&address) })
  }
  LOADED
    .get_or_init(|| {
      Some(Extensions {
        create_image: load(c"eglCreateImageKHR")?,
        destroy_image: load(c"eglDestroyImageKHR")?,
        wait_sync: load(c"eglClientWaitSyncKHR")?,
        destroy_sync: load(c"eglDestroySyncKHR")?,
      })
    })
    .as_ref()
}

fn display() -> Ptr {
  unsafe { eglGetDisplay(std::ptr::null_mut()) }
}

fn destroy_sync(sync: usize) {
  if let Some(egl) = extensions() {
    unsafe { (egl.destroy_sync)(display(), sync as Ptr) };
  }
}

struct Window {
  surface: Ptr,
  width: i32,
  height: i32,
}

struct Context {
  display: Ptr,
  config: Ptr,
  context: Ptr,
  pbuffer: Ptr,
  window: Option<Window>,
  source: Ptr,
  listener: *mut Mutex<Sender<Job>>,
  texture: u32,
  framebuffer: u32,
  program: u32,
  matrix: i32,
  planes: Option<Planes>,
  frames: Arc<Frames>,
  latest: Option<usize>,
}

impl Context {
  unsafe fn new(frames: Arc<Frames>, jobs: Sender<Job>) -> Option<Self> {
    unsafe {
      let display = display();
      if eglInitialize(display, std::ptr::null_mut(), std::ptr::null_mut()) == 0 {
        return None;
      }
      let wanted = [
        EGL_RENDERABLE_TYPE, EGL_OPENGL_ES3_BIT,
        EGL_SURFACE_TYPE, EGL_WINDOW_AND_PBUFFER,
        EGL_RED_SIZE, 8, EGL_GREEN_SIZE, 8, EGL_BLUE_SIZE, 8, EGL_ALPHA_SIZE, 8,
        EGL_NONE,
      ];
      let (mut config, mut count) = (std::ptr::null_mut(), 0);
      if eglChooseConfig(display, wanted.as_ptr(), &mut config, 1, &mut count) == 0 || count == 0 {
        return None;
      }
      let version = [EGL_CONTEXT_CLIENT_VERSION, 3, EGL_NONE];
      let context = eglCreateContext(display, config, std::ptr::null_mut(), version.as_ptr());
      if context.is_null() {
        return None;
      }
      let size = [EGL_WIDTH, 1, EGL_HEIGHT, 1, EGL_NONE];
      let pbuffer = eglCreatePbufferSurface(display, config, size.as_ptr());
      eglMakeCurrent(display, pbuffer, pbuffer, context);

      let program = program(FRAGMENT)?;
      let (mut array, mut texture, mut framebuffer) = (0, 0, 0);
      glGenVertexArrays(1, &mut array);
      glBindVertexArray(array);
      glGenFramebuffers(1, &mut framebuffer);
      glGenTextures(1, &mut texture);
      smooth(TEXTURE_EXTERNAL, texture);
      let source = OH_NativeImage_Create(texture, TEXTURE_EXTERNAL);
      if source.is_null() {
        return None;
      }
      OH_NativeImage_AttachContext(source, texture);
      let listener = Box::into_raw(Box::new(Mutex::new(jobs)));
      OH_NativeImage_SetOnFrameAvailableListener(
        source,
        FrameListener { context: listener as *mut c_void, available: frame_available },
      );
      Some(Self {
        display,
        config,
        context,
        pbuffer,
        window: None,
        source,
        listener,
        texture,
        framebuffer,
        program,
        matrix: glGetUniformLocation(program, c"matrix".as_ptr()),
        planes: None,
        frames,
        latest: None,
      })
    }
  }

  fn run(&mut self, queue: Receiver<Job>, on_frame: impl Fn(bool)) {
    while let Ok(job) = queue.recv() {
      match job {
        Job::Frame => {
          if let Some(resized) = unsafe { self.take_frame() } {
            on_frame(resized);
            unsafe { self.show() };
          }
        }
        Job::Window(window, reply) => {
          unsafe {
            self.set_window(window);
            self.show();
          }
          let _ = reply.send(());
        }
        Job::Share(reply) => {
          let _ = reply.send(unsafe { self.share() });
        }
        Job::Read(target, reply) => {
          let _ = reply.send(unsafe { self.read(target) });
        }
        Job::Quit => break,
      }
    }
  }

  unsafe fn take_frame(&mut self) -> Option<bool> {
    unsafe {
      let sampled = self.planes.is_none() && OH_NativeImage_UpdateSurfaceImage(self.source) == 0;
      if !sampled && self.planes.is_none() {
        self.planes = Planes::new();
      }
      let width = self.frames.width.load(Ordering::Acquire) as i32;
      let height = self.frames.height.load(Ordering::Acquire) as i32;
      if width <= 0 || height <= 0 {
        return None;
      }
      let old = self.latest.map(|index| lock(&self.frames.slots)[index]);
      let index = self.prepare_slot(width, height)?;
      let texture = lock(&self.frames.slots)[index].texture;
      glBindFramebuffer(FRAMEBUFFER, self.framebuffer);
      glFramebufferTexture2D(FRAMEBUFFER, COLOR_ATTACHMENT0, TEXTURE_2D, texture, 0);
      glViewport(0, 0, width, height);
      if let Some(planes) = &self.planes {
        if !planes.draw(self.source, width, height) {
          return None;
        }
      } else {
        self.draw();
      }
      glFlush();
      self.latest = Some(index);
      self.frames.id.fetch_add(1, Ordering::AcqRel);
      Some(old.is_none_or(|old| (old.width, old.height) != (width, height)))
    }
  }

  unsafe fn prepare_slot(&mut self, width: i32, height: i32) -> Option<usize> {
    let egl = extensions()?;
    let mut slots = lock(&self.frames.slots);
    let index = (0..TEXTURES).find(|i| Some(*i) != self.latest && slots[*i].readers == 0)?;
    let slot = &mut slots[index];
    unsafe {
      if slot.release != 0 {
        let sync = std::mem::take(&mut slot.release) as Ptr;
        (egl.wait_sync)(self.display, sync, 0, EGL_FOREVER);
        (egl.destroy_sync)(self.display, sync);
      }
      if (slot.width, slot.height) != (width, height) {
        self.delete_slot(slot);
        glGenTextures(1, &mut slot.texture);
        smooth(TEXTURE_2D, slot.texture);
        glTexStorage2D(TEXTURE_2D, 1, RGBA8, width, height);
        let none = [EGL_NONE];
        let name = slot.texture as usize as Ptr;
        slot.image = (egl.create_image)(self.display, self.context, EGL_GL_TEXTURE_2D, name, none.as_ptr()) as usize;
        slot.image_id = NEXT_IMAGE.fetch_add(1, Ordering::Relaxed);
        (slot.width, slot.height) = (width, height);
      }
    }
    Some(index)
  }

  unsafe fn delete_slot(&self, slot: &mut Slot) {
    unsafe {
      if let Some(egl) = extensions().filter(|_| slot.image != 0) {
        (egl.destroy_image)(self.display, slot.image as Ptr);
      }
      if slot.release != 0 {
        destroy_sync(slot.release);
      }
      if slot.texture != 0 {
        glDeleteTextures(1, &slot.texture);
      }
    }
    *slot = Slot::default();
  }

  unsafe fn draw(&self) {
    let mut matrix = [0f32; 16];
    unsafe {
      OH_NativeImage_GetTransformMatrixV2(self.source, matrix.as_mut_ptr());
      // It expects bottom-up rows.
      for i in 0..4 {
        matrix[12 + i] += matrix[4 + i];
        matrix[4 + i] = -matrix[4 + i];
      }
      glUseProgram(self.program);
      glBindTexture(TEXTURE_EXTERNAL, self.texture);
      glUniformMatrix4fv(self.matrix, 1, 0, matrix.as_ptr());
      glDrawArrays(TRIANGLES, 0, 3);
    }
  }

  unsafe fn show(&mut self) {
    let (Some(window), Some(latest)) = (self.window.as_ref(), self.latest) else {
      return;
    };
    let slot = lock(&self.frames.slots)[latest];
    let scale = (window.width as f32 / slot.width as f32).min(window.height as f32 / slot.height as f32);
    let width = (slot.width as f32 * scale).round() as i32;
    let height = (slot.height as f32 * scale).round() as i32;
    let (left, bottom) = ((window.width - width) / 2, (window.height - height) / 2);
    unsafe {
      eglMakeCurrent(self.display, window.surface, window.surface, self.context);
      glBindFramebuffer(READ_FRAMEBUFFER, self.framebuffer);
      glFramebufferTexture2D(READ_FRAMEBUFFER, COLOR_ATTACHMENT0, TEXTURE_2D, slot.texture, 0);
      glBindFramebuffer(DRAW_FRAMEBUFFER, 0);
      glClearColor(0., 0., 0., 0.);
      glClear(COLOR_BUFFER_BIT);
      glBlitFramebuffer(
        0, slot.height, slot.width, 0,
        left, bottom, left + width, bottom + height,
        COLOR_BUFFER_BIT, LINEAR as u32,
      );
      if eglSwapBuffers(self.display, window.surface) == 0 {
        eprintln!("canvas-media: a video frame could not be shown");
      }
      eglMakeCurrent(self.display, self.pbuffer, self.pbuffer, self.context);
    }
  }

  unsafe fn set_window(&mut self, window: Option<(usize, i32, i32)>) {
    unsafe {
      if let Some(old) = self.window.take() {
        eglDestroySurface(self.display, old.surface);
      }
      let Some((handle, width, height)) = window.filter(|(_, width, height)| *width > 0 && *height > 0) else {
        return;
      };
      arkui::set_window_buffers(handle as arkui::Window, width, height, Scaling::ToWindow);
      let surface = eglCreateWindowSurface(self.display, self.config, handle as Ptr, std::ptr::null());
      if !surface.is_null() {
        self.window = Some(Window { surface, width, height });
      }
    }
  }

  unsafe fn share(&mut self) -> Option<Shared> {
    let index = self.latest?;
    // The reader's context does not wait for this one.
    unsafe { glFinish() };
    let mut slots = lock(&self.frames.slots);
    let slot = &mut slots[index];
    if slot.image == 0 {
      return None;
    }
    slot.readers += 1;
    Some(Shared {
      slot: index,
      display: self.display,
      image: slot.image as Ptr,
      image_id: slot.image_id,
      width: slot.width as u32,
      height: slot.height as u32,
    })
  }

  unsafe fn read(&mut self, target: Option<(usize, usize)>) -> Option<Pixels> {
    let slot = lock(&self.frames.slots)[self.latest?];
    let size = slot.width as usize * slot.height as usize * 4;
    let mut data = Vec::new();
    let out = match target {
      Some((address, length)) => (length >= size).then_some(address as Ptr)?,
      None => {
        data = vec![0u8; size];
        data.as_mut_ptr() as Ptr
      }
    };
    unsafe {
      glBindFramebuffer(FRAMEBUFFER, self.framebuffer);
      glFramebufferTexture2D(FRAMEBUFFER, COLOR_ATTACHMENT0, TEXTURE_2D, slot.texture, 0);
      glReadPixels(0, 0, slot.width, slot.height, RGBA, UNSIGNED_BYTE, out);
    }
    Some(Pixels { width: slot.width as u32, height: slot.height as u32, data })
  }
}

impl Drop for Context {
  fn drop(&mut self) {
    unsafe {
      self.set_window(None);
      OH_NativeImage_UnsetOnFrameAvailableListener(self.source);
      OH_NativeImage_Destroy(&mut self.source);
      drop(Box::from_raw(self.listener));
      let mut slots = std::mem::take(&mut *lock(&self.frames.slots));
      for slot in &mut slots {
        self.delete_slot(slot);
      }
      glDeleteTextures(1, &self.texture);
      glDeleteFramebuffers(1, &self.framebuffer);
      let none = std::ptr::null_mut();
      eglMakeCurrent(self.display, none, none, none);
      eglDestroySurface(self.display, self.pbuffer);
      eglDestroyContext(self.display, self.context);
    }
  }
}

pub(super) unsafe fn smooth(target: u32, texture: u32) {
  unsafe {
    glBindTexture(target, texture);
    glTexParameteri(target, TEXTURE_MIN_FILTER, LINEAR);
    glTexParameteri(target, TEXTURE_MAG_FILTER, LINEAR);
    glTexParameteri(target, TEXTURE_WRAP_S, CLAMP_TO_EDGE);
    glTexParameteri(target, TEXTURE_WRAP_T, CLAMP_TO_EDGE);
  }
}

pub(super) unsafe fn program(fragment: &str) -> Option<u32> {
  unsafe {
    let program = glCreateProgram();
    for (kind, source) in [(VERTEX_SHADER, VERTEX), (FRAGMENT_SHADER, fragment)] {
      let shader = glCreateShader(kind);
      let text = source.as_ptr() as *const c_char;
      glShaderSource(shader, 1, &text, std::ptr::null());
      glCompileShader(shader);
      glAttachShader(program, shader);
    }
    glLinkProgram(program);
    let mut linked = 0;
    glGetProgramiv(program, LINK_STATUS, &mut linked);
    (linked != 0).then_some(program)
  }
}
