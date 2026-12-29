use std::ffi::c_void;

use canvas_c::CanvasRenderingContext2D;
use canvas_core::context_attributes::ContextAttributes;
use canvas_core::gpu::gl::GLContext;

use super::Screen;

/// Restores what `blit` changes, so Skia's and WebGL's tracked state stays true.
struct Saved {
  read: i32,
  draw: i32,
  scissor: bool,
  mask: [u8; 4],
}

impl Saved {
  unsafe fn save() -> Self {
    let mut saved = Saved { read: 0, draw: 0, scissor: false, mask: [1; 4] };
    unsafe {
      gl_bindings::GetIntegerv(gl_bindings::READ_FRAMEBUFFER_BINDING, &mut saved.read);
      gl_bindings::GetIntegerv(gl_bindings::DRAW_FRAMEBUFFER_BINDING, &mut saved.draw);
      saved.scissor = gl_bindings::IsEnabled(gl_bindings::SCISSOR_TEST) != 0;
      gl_bindings::GetBooleanv(gl_bindings::COLOR_WRITEMASK, saved.mask.as_mut_ptr());
    }
    saved
  }

  unsafe fn restore(&self) {
    unsafe {
      gl_bindings::BindFramebuffer(gl_bindings::READ_FRAMEBUFFER, self.read as u32);
      gl_bindings::BindFramebuffer(gl_bindings::DRAW_FRAMEBUFFER, self.draw as u32);
      let [r, g, b, a] = self.mask;
      gl_bindings::ColorMask(r, g, b, a);
      if self.scissor {
        gl_bindings::Enable(gl_bindings::SCISSOR_TEST);
      }
    }
  }
}

pub(super) unsafe fn blit(
  source: u32,
  frame: (i32, i32),
  target: [i32; 4],
  window: (i32, i32),
  flipped: bool,
) {
  let [left, bottom, right, top] = target;
  let covers = left <= 0 && bottom <= 0 && right >= window.0 && top >= window.1;
  let same_size = (right - left, top - bottom) == frame;
  let (from, to) = if flipped { (top, bottom) } else { (bottom, top) };
  unsafe {
    let saved = Saved::save();
    gl_bindings::BindFramebuffer(gl_bindings::READ_FRAMEBUFFER, source);
    gl_bindings::BindFramebuffer(gl_bindings::DRAW_FRAMEBUFFER, 0);
    gl_bindings::Disable(gl_bindings::SCISSOR_TEST);
    if !covers {
      gl_bindings::ColorMask(1, 1, 1, 1);
      gl_bindings::ClearBufferfv(gl_bindings::COLOR, 0, [0f32; 4].as_ptr());
    }
    gl_bindings::BlitFramebuffer(
      0,
      0,
      frame.0,
      frame.1,
      left,
      from,
      right,
      to,
      gl_bindings::COLOR_BUFFER_BIT,
      if same_size { gl_bindings::NEAREST } else { gl_bindings::LINEAR },
    );
    saved.restore();
  }
}

#[derive(Default)]
pub(super) struct Uploader {
  gl: Option<GLContext>,
  texture: u32,
  framebuffer: u32,
  size: (i32, i32),
  pixels: Vec<u8>,
}

impl Uploader {
  pub(super) fn show(&mut self, context: &mut CanvasRenderingContext2D, screen: &Screen) {
    let (width, height) = context.get_context().dimensions();
    let (width, height) = (width as i32, height as i32);
    if width <= 0 || height <= 0 {
      return;
    }
    if self.gl.is_none() {
      let mut attributes = ContextAttributes::default();
      attributes.set_alpha(true);
      self.gl = GLContext::create_offscreen_context(&mut attributes, 1, 1);
    }
    let Some(gl) = self.gl.as_ref().filter(|gl| gl.make_current()) else {
      return;
    };
    self.pixels.resize(width as usize * height as usize * 4, 0);
    context.read_pixels_into(&mut self.pixels, (0, 0), (width, height));
    for pixel in self.pixels.chunks_exact_mut(4) {
      let alpha = pixel[3] as u32;
      if alpha != 255 {
        for channel in &mut pixel[..3] {
          *channel = ((*channel as u32 * alpha + 127) / 255) as u8;
        }
      }
    }
    unsafe {
      if self.texture == 0 {
        gl_bindings::GenTextures(1, &mut self.texture);
        gl_bindings::GenFramebuffers(1, &mut self.framebuffer);
      }
      gl_bindings::BindTexture(gl_bindings::TEXTURE_2D, self.texture);
      if self.size != (width, height) {
        self.size = (width, height);
        gl_bindings::TexImage2D(
          gl_bindings::TEXTURE_2D,
          0,
          gl_bindings::RGBA8 as i32,
          width,
          height,
          0,
          gl_bindings::RGBA,
          gl_bindings::UNSIGNED_BYTE,
          std::ptr::null(),
        );
        gl_bindings::BindFramebuffer(gl_bindings::FRAMEBUFFER, self.framebuffer);
        gl_bindings::FramebufferTexture2D(
          gl_bindings::FRAMEBUFFER,
          gl_bindings::COLOR_ATTACHMENT0,
          gl_bindings::TEXTURE_2D,
          self.texture,
          0,
        );
      }
      gl_bindings::TexSubImage2D(
        gl_bindings::TEXTURE_2D,
        0,
        0,
        0,
        width,
        height,
        gl_bindings::RGBA,
        gl_bindings::UNSIGNED_BYTE,
        self.pixels.as_ptr() as *const c_void,
      );
    }
    screen.show(self.framebuffer, width, height, true);
    gl.remove_if_current();
  }
}
