//! Draws the video on NUI's render thread, where the view's own GL context is current.

use std::collections::VecDeque;
use std::ffi::c_void;
use std::sync::{Arc, Mutex};

use super::frames::Frame;
use super::lock;
use crate::egl::gl::*;
use crate::egl::slots::{program, smooth, FRAGMENT};

const SCISSOR_TEST: u32 = 0x0C11;
const DEPTH_TEST: u32 = 0x0B71;
const CULL_FACE: u32 = 0x0B44;
const BLEND: u32 = 0x0BE2;
const TRIANGLE_STRIP: u32 = 5;

functions!("GLESv3", "libGLESv2.so.2", {
  pub fn glDeleteProgram(program: u32);
  pub fn glDeleteVertexArrays(count: i32, arrays: *const u32);
  pub fn glEnable(what: u32);
  pub fn glDisable(what: u32);
  pub fn glScissor(x: i32, y: i32, width: i32, height: i32);
  pub fn glUniform4fv(location: i32, count: i32, value: *const f32);
});

const VERTEX: &str = "#version 300 es
uniform mat4 matrix;
uniform vec4 rect;
out vec2 uv;
void main() {
  uv = vec2(gl_VertexID & 1, gl_VertexID >> 1);
  gl_Position = matrix * vec4(rect.xy + uv * rect.zw, 0., 1.);
}\0";

/// More would only add delay.
const MAX_WAITING: usize = 2;

type Request = unsafe extern "C" fn(*mut c_void);

#[derive(Default)]
pub struct Scene {
  /// One is shown per display refresh, so that two frames decoded close together are both seen.
  waiting: VecDeque<Arc<Frame>>,
  shown: Option<Arc<Frame>>,
  /// The GPU may still be reading it.
  previous: Option<Arc<Frame>>,
  view: Option<(Request, usize)>,
  painter: Option<Painter>,
}

impl Scene {
  pub fn show(&mut self, frame: Arc<Frame>) {
    self.waiting.push_back(frame);
    if self.waiting.len() > MAX_WAITING {
      self.waiting.pop_front();
    }
  }

  pub fn frames(&self) -> impl Iterator<Item = &Arc<Frame>> {
    self.waiting.iter().chain(&self.shown).chain(&self.previous)
  }

  pub fn clear(&mut self) {
    self.waiting.clear();
    self.previous = self.shown.take();
  }

  pub fn set_view(&mut self, request: usize, view: usize) {
    self.view = (request != 0 && view != 0).then(|| (unsafe { std::mem::transmute::<usize, Request>(request) }, view));
  }

  /// For the UI thread. NUI may draw right away, so the lock is not held.
  pub fn redraw(scene: &Mutex<Scene>) {
    let view = lock(scene).view;
    if let Some((request, view)) = view {
      unsafe { request(view as *mut c_void) };
    }
  }

  /// True if more frames wait.
  unsafe fn draw(&mut self, matrix: *const f32, (width, height): (f32, f32), clip: [i32; 4]) -> bool {
    unsafe {
      for painter in lock(&LEFT).drain(..) {
        painter.delete();
      }
      let painter = self.painter.get_or_insert_with(|| {
        let painter = Painter::new();
        if let Some(frame) = &self.shown {
          frame.bind(painter.texture);
        }
        painter
      });
      if let Some(frame) = self.waiting.pop_front() {
        frame.bind(painter.texture);
        self.previous = self.shown.replace(frame);
      }
      if let Some(frame) = &self.shown {
        let scale = (width / frame.width as f32).min(height / frame.height as f32);
        let (width, height) = (frame.width as f32 * scale, frame.height as f32 * scale);
        painter.paint(matrix, [-width / 2., -height / 2., width, height], clip);
      }
    }
    !self.waiting.is_empty()
  }
}

/// Of removed views. All views share a GL context that is only current while one draws, so the next one
/// that draws deletes them.
static LEFT: Mutex<Vec<Painter>> = Mutex::new(Vec::new());

struct Painter {
  program: u32,
  vertices: u32,
  texture: u32,
  matrix: i32,
  rect: i32,
}

impl Painter {
  unsafe fn new() -> Self {
    unsafe {
      let program = program(VERTEX, FRAGMENT).unwrap_or(0);
      let (mut vertices, mut texture) = (0, 0);
      glGenVertexArrays(1, &mut vertices);
      glGenTextures(1, &mut texture);
      smooth(TEXTURE_EXTERNAL, texture);
      let uniform = |name: &std::ffi::CStr| glGetUniformLocation(program, name.as_ptr());
      Self { program, vertices, texture, matrix: uniform(c"matrix"), rect: uniform(c"rect") }
    }
  }

  unsafe fn delete(&self) {
    unsafe {
      glDeleteProgram(self.program);
      glDeleteVertexArrays(1, &self.vertices);
      glDeleteTextures(1, &self.texture);
    }
  }

  unsafe fn paint(&self, matrix: *const f32, rect: [f32; 4], clip: [i32; 4]) {
    unsafe {
      glEnable(SCISSOR_TEST);
      glScissor(clip[0], clip[1], clip[2], clip[3]);
      glDisable(DEPTH_TEST);
      glDisable(CULL_FACE);
      glDisable(BLEND);
      glUseProgram(self.program);
      glUniformMatrix4fv(self.matrix, 1, 0, matrix);
      glUniform4fv(self.rect, 1, rect.as_ptr());
      glActiveTexture(TEXTURE0);
      glBindTexture(TEXTURE_EXTERNAL, self.texture);
      glBindVertexArray(self.vertices);
      glDrawArrays(TRIANGLE_STRIP, 0, 4);
    }
  }
}

pub unsafe extern "C" fn render(data: *const c_void, matrix: *const f32, width: f32, height: f32, clip: *const i32) -> i32 {
  let scene = unsafe { &*(data as *const Mutex<Scene>) };
  unsafe { lock(scene).draw(matrix, (width, height), *(clip as *const [i32; 4])) as i32 }
}

/// Called once, when the view is gone.
pub unsafe extern "C" fn release(data: *const c_void) {
  let scene = unsafe { Arc::from_raw(data as *const Mutex<Scene>) };
  let painter = lock(&scene).painter.take();
  lock(&LEFT).extend(painter);
}
