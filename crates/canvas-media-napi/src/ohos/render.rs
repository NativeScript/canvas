use std::ffi::c_void;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::sync::mpsc::{channel, sync_channel, Receiver, Sender, SyncSender};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread::JoinHandle;

use canvas_ohos::arkui::{self, Scaling};

use crate::egl::gl::*;
use crate::egl::slots::{program, smooth, Pixels, Shared, Slots, FRAGMENT, VERTEX};
use crate::egl::Source;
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

/// One is shown to readers while another is drawn; the third is for a reader that is still busy.
const TEXTURES: usize = 3;

#[derive(Default)]
pub struct Frames {
  pub id: AtomicU64,
  pub width: AtomicU32,
  pub height: AtomicU32,
  slots: Slots<TEXTURES>,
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

  pub fn read_into(&self, out: &mut [u8]) -> bool {
    let target = (out.as_mut_ptr() as usize, out.len());
    self.ask(|reply| Job::Read(Some(target), reply)).flatten().is_some()
  }
}

impl Source for Renderer {
  fn share(&self) -> Option<Shared> {
    self.ask(Job::Share).flatten()
  }

  fn release(&self, slot: usize, sync: usize) {
    self.frames.slots.release(slot, sync);
  }

  fn read(&self) -> Option<Pixels> {
    self.ask(|reply| Job::Read(None, reply)).flatten()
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

      let program = program(VERTEX, FRAGMENT)?;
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
          let _ = reply.send(self.latest.and_then(|index| unsafe { self.frames.slots.share(index) }));
        }
        Job::Read(target, reply) => {
          let _ = reply.send(self.latest.and_then(|index| unsafe { self.frames.slots.get(index).read(self.framebuffer, target) }));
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
      let old = self.latest.map(|index| self.frames.slots.get(index));
      let index = self.frames.slots.prepare(self.context, self.latest, width, height)?;
      let texture = self.frames.slots.get(index).texture;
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
    let slot = self.frames.slots.get(latest);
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
}

impl Drop for Context {
  fn drop(&mut self) {
    unsafe {
      self.set_window(None);
      OH_NativeImage_UnsetOnFrameAvailableListener(self.source);
      OH_NativeImage_Destroy(&mut self.source);
      drop(Box::from_raw(self.listener));
      self.frames.slots.delete();
      glDeleteTextures(1, &self.texture);
      glDeleteFramebuffers(1, &self.framebuffer);
      let none = std::ptr::null_mut();
      eglMakeCurrent(self.display, none, none, none);
      eglDestroySurface(self.display, self.pbuffer);
      eglDestroyContext(self.display, self.context);
    }
  }
}
