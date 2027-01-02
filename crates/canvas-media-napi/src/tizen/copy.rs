//! Copies frames into RGBA textures for canvases, on a thread with a GL context of its own.

use std::sync::mpsc::{channel, sync_channel, Receiver, Sender, SyncSender};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

use super::frames::Frame;
use super::lock;
use crate::egl::gl::*;
use crate::egl::slots::{program, smooth, Pixels, Shared, Slots, FRAGMENT, VERTEX};

/// One to draw into while canvases still use the others.
const TEXTURES: usize = 3;

const MATRIX: [f32; 16] = [1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1.];

enum Job {
  Prepare(Arc<Frame>),
  Share(Arc<Frame>, SyncSender<Option<Shared>>),
  Read(Arc<Frame>, Option<(usize, usize)>, SyncSender<Option<Pixels>>),
  Quit,
}

pub struct Copier {
  jobs: Mutex<Sender<Job>>,
  thread: Option<JoinHandle<()>>,
  slots: Arc<Slots<TEXTURES>>,
}

impl Copier {
  pub fn new() -> Option<Self> {
    let (jobs, queue) = channel();
    let (ready, started) = sync_channel(1);
    let slots = Arc::new(Slots::default());
    let shared = slots.clone();
    let thread = std::thread::Builder::new()
      .name("canvas-media".into())
      .spawn(move || {
        let context = unsafe { Context::new(shared) };
        let _ = ready.send(context.is_some());
        if let Some(context) = context {
          context.run(queue);
        }
      })
      .ok()?;
    started.recv().ok().filter(|ready| *ready)?;
    Some(Self { jobs: Mutex::new(jobs), thread: Some(thread), slots })
  }

  /// Copies a frame before a canvas asks for it.
  pub fn prepare(&self, frame: Arc<Frame>) {
    let _ = lock(&self.jobs).send(Job::Prepare(frame));
  }

  pub fn share(&self, frame: Arc<Frame>) -> Option<Shared> {
    let (reply, answer) = sync_channel(1);
    lock(&self.jobs).send(Job::Share(frame, reply)).ok()?;
    answer.recv().ok().flatten()
  }

  /// `target`: the address and size of memory for the pixels.
  pub fn read(&self, frame: Arc<Frame>, target: Option<(usize, usize)>) -> Option<Pixels> {
    let (reply, answer) = sync_channel(1);
    lock(&self.jobs).send(Job::Read(frame, target, reply)).ok()?;
    answer.recv().ok().flatten()
  }

  pub fn release(&self, slot: usize, sync: usize) {
    self.slots.release(slot, sync);
  }
}

impl Drop for Copier {
  fn drop(&mut self) {
    let _ = lock(&self.jobs).send(Job::Quit);
    if let Some(thread) = self.thread.take() {
      let _ = thread.join();
    }
  }
}

struct Context {
  context: Ptr,
  surface: Ptr,
  texture: u32,
  framebuffer: u32,
  slots: Arc<Slots<TEXTURES>>,
  /// The slot of the frame with this id.
  latest: Option<(usize, u64)>,
}

impl Context {
  unsafe fn new(slots: Arc<Slots<TEXTURES>>) -> Option<Self> {
    unsafe {
      let display = display();
      if display.is_null() || eglInitialize(display, std::ptr::null_mut(), std::ptr::null_mut()) == 0 {
        return None;
      }
      let wanted = [
        EGL_RENDERABLE_TYPE, EGL_OPENGL_ES3_BIT,
        EGL_SURFACE_TYPE, EGL_PBUFFER_BIT,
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
      let surface = eglCreatePbufferSurface(display, config, size.as_ptr());
      let (mut array, mut texture, mut framebuffer) = (0, 0, 0);
      eglMakeCurrent(display, surface, surface, context);
      glGenVertexArrays(1, &mut array);
      glBindVertexArray(array);
      glGenFramebuffers(1, &mut framebuffer);
      glGenTextures(1, &mut texture);
      smooth(TEXTURE_EXTERNAL, texture);
      let made = Self { context, surface, texture, framebuffer, slots, latest: None };
      let program = program(VERTEX, FRAGMENT)?;
      glUseProgram(program);
      glUniformMatrix4fv(glGetUniformLocation(program, c"matrix".as_ptr()), 1, 0, MATRIX.as_ptr());
      Some(made)
    }
  }

  fn run(mut self, queue: Receiver<Job>) {
    while let Ok(job) = queue.recv() {
      match job {
        Job::Prepare(frame) => {
          unsafe { self.copy(&frame) };
        }
        Job::Share(frame, reply) => {
          let _ = reply.send(unsafe { self.copy(&frame).and_then(|index| self.slots.share(index)) });
        }
        Job::Read(frame, target, reply) => {
          let _ = reply.send(unsafe { self.copy(&frame).and_then(|index| self.slots.get(index).read(self.framebuffer, target)) });
        }
        Job::Quit => break,
      }
    }
  }

  unsafe fn copy(&mut self, frame: &Frame) -> Option<usize> {
    if let Some((index, _)) = self.latest.filter(|(_, id)| *id == frame.id) {
      return Some(index);
    }
    unsafe {
      let latest = self.latest.map(|(index, _)| index);
      let index = self.slots.prepare(self.context, latest, frame.width, frame.height)?;
      glBindFramebuffer(FRAMEBUFFER, self.framebuffer);
      glFramebufferTexture2D(FRAMEBUFFER, COLOR_ATTACHMENT0, TEXTURE_2D, self.slots.get(index).texture, 0);
      glViewport(0, 0, frame.width, frame.height);
      frame.bind(self.texture);
      glDrawArrays(TRIANGLES, 0, 3);
      // the decoder gets the surface back after this
      glFinish();
      self.latest = Some((index, frame.id));
      Some(index)
    }
  }
}

impl Drop for Context {
  fn drop(&mut self) {
    let none = std::ptr::null_mut();
    unsafe {
      self.slots.delete();
      eglMakeCurrent(display(), none, none, none);
      eglDestroySurface(display(), self.surface);
      eglDestroyContext(display(), self.context);
    }
  }
}
