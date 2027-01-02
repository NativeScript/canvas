//! Draws a canvas's latest frame on NUI's render thread, where the view's own GL context is current.

use std::collections::VecDeque;
use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use canvas_core::fit::{surface_transform, CanvasFit};
use parking_lot::Mutex;

use super::Images;

/// A frame in an EGLImage. `fence` is signaled when the GPU has finished drawing it.
pub struct Frame {
  pub image: usize,
  pub fence: usize,
  /// True for 2D frames. WebGL frames start with the bottom row.
  pub top_first: bool,
  /// The frame's alpha doesn't count.
  pub opaque: bool,
  pub used: Option<Used>,
}

/// Tells WebGPU that it can draw into the image again once the frame is dropped.
pub struct Used(pub Arc<AtomicBool>);

impl Drop for Used {
  fn drop(&mut self) {
    self.0.store(false, Ordering::Release);
  }
}

/// A CPU canvas's frame: RGBA, not premultiplied, top row first.
pub struct Pixels {
  pub data: Vec<u8>,
  pub width: i32,
  pub height: i32,
}

/// Where the drawing buffer goes in the view, see `canvas_core::fit`.
#[derive(Clone, Copy, Default)]
pub struct Placement {
  pub fit: CanvasFit,
  pub surface: (f32, f32),
  pub density: (f32, f32),
  pub view: (f32, f32),
}

/// Keeping more frames would only add delay.
const MAX_WAITING: usize = 2;

type Request = unsafe extern "C" fn(*mut c_void);

/// Shared by the UI thread and the render thread.
#[derive(Default)]
pub struct Scene {
  pub placement: Placement,
  /// Frames to draw, one per display refresh. Without this, two frames finished close together would
  /// land in the same refresh, and the next refresh would show an old one.
  waiting: VecDeque<(Frame, &'static Images)>,
  /// The frame on screen.
  shown: Option<(Frame, &'static Images)>,
  /// The frame before it, which the GPU may still be reading.
  previous: Option<(Frame, &'static Images)>,
  pixels: Option<Pixels>,
  view: Option<(Request, usize)>,
  painter: Option<Painter>,
  /// How many new frames were drawn.
  pub drawn: u64,
}

impl Scene {
  pub fn show(&mut self, frame: Frame, images: &'static Images) {
    self.waiting.push_back((frame, images));
    if self.waiting.len() > MAX_WAITING {
      self.skip();
    }
  }

  fn skip(&mut self) {
    if let Some((frame, images)) = self.waiting.pop_front().filter(|(frame, _)| frame.fence != 0) {
      unsafe { (images.destroy_sync)(images.display(), frame.fence as *mut c_void) };
    }
  }

  pub fn show_pixels(&mut self, pixels: Pixels) {
    self.pixels = Some(pixels);
  }

  /// Images the render thread may still read. Don't draw into them.
  pub fn used(&self) -> Vec<usize> {
    self.waiting.iter().chain(&self.shown).chain(&self.previous).map(|(frame, _)| frame.image).collect()
  }

  pub fn set_view(&mut self, request: usize, view: usize) {
    self.view = (request != 0 && view != 0).then(|| (unsafe { std::mem::transmute::<usize, Request>(request) }, view));
  }

  /// Call before the canvas and its images are destroyed.
  pub fn detach(&mut self) {
    self.view = None;
    while !self.waiting.is_empty() {
      self.skip();
    }
    self.shown = None;
    self.previous = None;
  }

  /// Asks NUI to draw the view. NUI may draw right away, so don't hold the lock.
  pub fn redraw(scene: &Mutex<Scene>) {
    let view = scene.lock().view;
    if let Some((request, view)) = view {
      unsafe { request(view as *mut c_void) };
    }
  }

  /// Returns true if more frames are waiting.
  unsafe fn draw(&mut self, matrix: &[f32; 16], size: (f32, f32), clip: [i32; 4]) -> bool {
    for left in LEFT.lock().drain(..) {
      unsafe {
        gl_bindings::DeleteProgram(left.program);
        gl_bindings::DeleteVertexArrays(1, &left.vertices);
        gl_bindings::DeleteTextures(2, left.textures.as_ptr());
      }
    }
    let painter = self.painter.get_or_insert_with(|| unsafe { Painter::new() });
    if let Some((frame, images)) = self.waiting.pop_front() {
      unsafe {
        let fence = frame.fence as *mut c_void;
        if let (Some(wait_sync), false) = (images.wait_sync, fence.is_null()) {
          wait_sync(images.display(), fence, 0);
          (images.destroy_sync)(images.display(), fence);
        }
        painter.import(&frame, images);
      }
      self.previous = self.shown.replace((frame, images));
      self.drawn += 1;
    }
    if let Some(pixels) = self.pixels.take() {
      unsafe { painter.upload(&pixels) };
      self.drawn += 1;
    }
    let Placement { fit, surface, density, view } = self.placement;
    let place = surface_transform(fit, surface, density, view);
    // Converts DIPs from the top left corner to pixels from the view's center, as NUI counts them.
    let to = |value: f32, density: f32, size: f32| value * density.max(1.) - size / 2.;
    let (left, top) = (to(place.offset_x, density.0, size.0), to(place.offset_y, density.1, size.1));
    let (width, height) = (surface.0 * place.scale_x * density.0.max(1.), surface.1 * place.scale_y * density.1.max(1.));
    unsafe { painter.paint(matrix, [left, top, width, height], clip) };
    !self.waiting.is_empty()
  }
}

const VERTEX: &str = "#version 300 es
uniform mat4 matrix;
uniform vec4 rect;
uniform bool flipped;
out vec2 at;
void main() {
  vec2 corner = vec2(gl_VertexID & 1, gl_VertexID >> 1);
  at = flipped ? vec2(corner.x, 1. - corner.y) : corner;
  gl_Position = matrix * vec4(rect.xy + corner * rect.zw, 0., 1.);
}\0";

const FRAGMENT: &str = "#version 300 es
precision mediump float;
uniform sampler2D frame;
uniform bool straight;
uniform bool opaque;
in vec2 at;
out vec4 color;
void main() {
  color = texture(frame, at);
  if (straight) color.rgb *= color.a;
  if (opaque) color.a = 1.;
}\0";

/// GL objects of removed views. All views share one GL context, which is only current while a view
/// draws, so the next view that draws deletes these.
static LEFT: Mutex<Vec<Leftover>> = Mutex::new(Vec::new());

struct Leftover {
  program: u32,
  vertices: u32,
  textures: [u32; 2],
}

impl Drop for Painter {
  fn drop(&mut self) {
    LEFT.lock().push(Leftover { program: self.program, vertices: self.vertices, textures: [self.imported, self.pixels] });
  }
}

struct Painter {
  program: u32,
  vertices: u32,
  matrix: i32,
  rect: i32,
  flipped: i32,
  straight: i32,
  opaque: i32,
  imported: u32,
  pixels: u32,
  current: Option<Shown>,
}

#[derive(Clone, Copy)]
struct Shown {
  texture: u32,
  top_first: bool,
  premultiplied: bool,
  opaque: bool,
}

impl Painter {
  unsafe fn new() -> Self {
    unsafe {
      let program = gl_bindings::CreateProgram();
      for (kind, source) in [(gl_bindings::VERTEX_SHADER, VERTEX), (gl_bindings::FRAGMENT_SHADER, FRAGMENT)] {
        let shader = gl_bindings::CreateShader(kind);
        gl_bindings::ShaderSource(shader, 1, &(source.as_ptr() as *const _), std::ptr::null());
        gl_bindings::CompileShader(shader);
        gl_bindings::AttachShader(program, shader);
        gl_bindings::DeleteShader(shader);
      }
      gl_bindings::LinkProgram(program);
      let mut linked = 0;
      gl_bindings::GetProgramiv(program, gl_bindings::LINK_STATUS, &mut linked);
      if linked == 0 {
        log::error!("canvas: the view's shaders don't link");
      }
      let mut vertices = 0;
      gl_bindings::GenVertexArrays(1, &mut vertices);
      let uniform = |name: &[u8]| gl_bindings::GetUniformLocation(program, name.as_ptr() as *const _);
      Painter {
        program,
        vertices,
        matrix: uniform(b"matrix\0"),
        rect: uniform(b"rect\0"),
        flipped: uniform(b"flipped\0"),
        straight: uniform(b"straight\0"),
        opaque: uniform(b"opaque\0"),
        imported: 0,
        pixels: 0,
        current: None,
      }
    }
  }

  unsafe fn texture() -> u32 {
    let mut texture = 0;
    unsafe {
      gl_bindings::GenTextures(1, &mut texture);
      gl_bindings::BindTexture(gl_bindings::TEXTURE_2D, texture);
      for (name, value) in [
        (gl_bindings::TEXTURE_MIN_FILTER, gl_bindings::LINEAR),
        (gl_bindings::TEXTURE_MAG_FILTER, gl_bindings::LINEAR),
        (gl_bindings::TEXTURE_WRAP_S, gl_bindings::CLAMP_TO_EDGE),
        (gl_bindings::TEXTURE_WRAP_T, gl_bindings::CLAMP_TO_EDGE),
      ] {
        gl_bindings::TexParameteri(gl_bindings::TEXTURE_2D, name, value as i32);
      }
    }
    texture
  }

  unsafe fn import(&mut self, frame: &Frame, images: &Images) {
    unsafe {
      if self.imported == 0 {
        self.imported = Self::texture();
      }
      gl_bindings::BindTexture(gl_bindings::TEXTURE_2D, self.imported);
      (images.target_texture)(gl_bindings::TEXTURE_2D, frame.image as *mut c_void);
    }
    self.current = Some(Shown { texture: self.imported, top_first: frame.top_first, premultiplied: true, opaque: frame.opaque });
  }

  unsafe fn upload(&mut self, pixels: &Pixels) {
    unsafe {
      if self.pixels == 0 {
        self.pixels = Self::texture();
      }
      gl_bindings::BindTexture(gl_bindings::TEXTURE_2D, self.pixels);
      gl_bindings::TexImage2D(
        gl_bindings::TEXTURE_2D,
        0,
        gl_bindings::RGBA as i32,
        pixels.width,
        pixels.height,
        0,
        gl_bindings::RGBA,
        gl_bindings::UNSIGNED_BYTE,
        pixels.data.as_ptr() as *const _,
      );
    }
    self.current = Some(Shown { texture: self.pixels, top_first: true, premultiplied: false, opaque: false });
  }

  unsafe fn paint(&self, matrix: &[f32; 16], rect: [f32; 4], clip: [i32; 4]) {
    let Some(Shown { texture, top_first, premultiplied, opaque }) = self.current else { return };
    unsafe {
      gl_bindings::Enable(gl_bindings::SCISSOR_TEST);
      gl_bindings::Scissor(clip[0], clip[1], clip[2], clip[3]);
      gl_bindings::Disable(gl_bindings::DEPTH_TEST);
      gl_bindings::Disable(gl_bindings::CULL_FACE);
      gl_bindings::Enable(gl_bindings::BLEND);
      gl_bindings::BlendFunc(gl_bindings::ONE, gl_bindings::ONE_MINUS_SRC_ALPHA);
      gl_bindings::UseProgram(self.program);
      gl_bindings::UniformMatrix4fv(self.matrix, 1, gl_bindings::FALSE, matrix.as_ptr());
      gl_bindings::Uniform4fv(self.rect, 1, rect.as_ptr());
      gl_bindings::Uniform1i(self.flipped, !top_first as i32);
      gl_bindings::Uniform1i(self.straight, !premultiplied as i32);
      gl_bindings::Uniform1i(self.opaque, opaque as i32);
      gl_bindings::ActiveTexture(gl_bindings::TEXTURE0);
      gl_bindings::BindTexture(gl_bindings::TEXTURE_2D, texture);
      gl_bindings::BindVertexArray(self.vertices);
      gl_bindings::DrawArrays(gl_bindings::TRIANGLE_STRIP, 0, 4);
    }
  }
}

/// Draws the view. Returns 1 if more frames are waiting. `matrix` is in column-major order, and `clip`
/// is a GL scissor rectangle.
///
/// # Safety
/// `data` is from `NSCCanvas.viewArguments`, `matrix` has 16 numbers and `clip` 4. The view's GL
/// context is current.
pub unsafe extern "C" fn canvas_tizen_render(data: *const c_void, matrix: *const f32, width: f32, height: f32, clip: *const i32) -> i32 {
  let scene = unsafe { &*(data as *const Mutex<Scene>) };
  unsafe { scene.lock().draw(&*(matrix as *const [f32; 16]), (width, height), *(clip as *const [i32; 4])) as i32 }
}

/// Called when the view is removed.
///
/// # Safety
/// `data` is from `NSCCanvas.viewArguments` and must not be used after this.
pub unsafe extern "C" fn canvas_tizen_release(data: *const c_void) {
  let scene = unsafe { Arc::from_raw(data as *const Mutex<Scene>) };
  let mut scene = scene.lock();
  scene.view = None;
  scene.painter = None;
}
