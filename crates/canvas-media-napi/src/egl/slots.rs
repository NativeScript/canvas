use std::ffi::c_char;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard};

use super::gl::*;

const EGL_FOREVER: u64 = u64::MAX;

/// Fills the framebuffer. `matrix` places the frame's corners in the texture.
pub const VERTEX: &str = "#version 300 es
uniform mat4 matrix;
out vec2 uv;
void main() {
  vec2 corner = vec2(float(gl_VertexID & 1), float(gl_VertexID >> 1)) * 2.;
  uv = (matrix * vec4(corner, 0., 1.)).xy;
  gl_Position = vec4(corner * 2. - 1., 0., 1.);
}\0";
/// Draws an external texture.
pub const FRAGMENT: &str = "#version 300 es
#extension GL_OES_EGL_image_external_essl3 : require
precision mediump float;
uniform samplerExternalOES frame;
in vec2 uv;
out vec4 color;
void main() { color = vec4(texture(frame, uv).rgb, 1.); }\0";

static NEXT_IMAGE: AtomicU64 = AtomicU64::new(1);

/// A frame's texture, which other contexts read through its EGLImage.
#[derive(Clone, Copy)]
pub struct Slot {
  pub texture: u32,
  image: usize,
  image_id: u64,
  pub width: i32,
  pub height: i32,
  readers: u32,
  release: usize,
}

const EMPTY: Slot = Slot { texture: 0, image: 0, image_id: 0, width: 0, height: 0, readers: 0, release: 0 };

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

fn destroy_sync(sync: usize) {
  if let Some(egl) = extensions() {
    unsafe { (egl.destroy_sync)(display(), sync as Ptr) };
  }
}

pub struct Slots<const COUNT: usize>(Mutex<[Slot; COUNT]>);

impl<const COUNT: usize> Default for Slots<COUNT> {
  fn default() -> Self {
    Self(Mutex::new([EMPTY; COUNT]))
  }
}

impl<const COUNT: usize> Slots<COUNT> {
  fn lock(&self) -> MutexGuard<'_, [Slot; COUNT]> {
    self.0.lock().unwrap_or_else(|e| e.into_inner())
  }

  pub fn get(&self, index: usize) -> Slot {
    self.lock()[index]
  }

  /// A slot to draw into, which nobody reads and isn't the latest.
  pub unsafe fn prepare(&self, context: Ptr, latest: Option<usize>, width: i32, height: i32) -> Option<usize> {
    let egl = extensions()?;
    let mut slots = self.lock();
    let index = (0..COUNT).find(|i| Some(*i) != latest && slots[*i].readers == 0)?;
    let slot = &mut slots[index];
    unsafe {
      if slot.release != 0 {
        let sync = std::mem::take(&mut slot.release) as Ptr;
        (egl.wait_sync)(display(), sync, 0, EGL_FOREVER);
        (egl.destroy_sync)(display(), sync);
      }
      if (slot.width, slot.height) != (width, height) {
        slot.delete();
        glGenTextures(1, &mut slot.texture);
        smooth(TEXTURE_2D, slot.texture);
        glTexStorage2D(TEXTURE_2D, 1, RGBA8, width, height);
        let none = [EGL_NONE];
        let name = slot.texture as usize as Ptr;
        slot.image = (egl.create_image)(display(), context, EGL_GL_TEXTURE_2D, name, none.as_ptr()) as usize;
        slot.image_id = NEXT_IMAGE.fetch_add(1, Ordering::Relaxed);
        (slot.width, slot.height) = (width, height);
      }
    }
    Some(index)
  }

  pub unsafe fn share(&self, index: usize) -> Option<Shared> {
    // The reader's context does not wait for this one.
    unsafe { glFinish() };
    let mut slots = self.lock();
    let slot = &mut slots[index];
    if slot.image == 0 {
      return None;
    }
    slot.readers += 1;
    Some(Shared {
      slot: index,
      display: display(),
      image: slot.image as Ptr,
      image_id: slot.image_id,
      width: slot.width as u32,
      height: slot.height as u32,
    })
  }

  pub fn release(&self, slot: usize, sync: usize) {
    let mut slots = self.lock();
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

  pub unsafe fn delete(&self) {
    for slot in self.lock().iter_mut() {
      unsafe { slot.delete() };
    }
  }
}

impl Slot {
  /// `target`: the address and size of memory for the pixels.
  pub unsafe fn read(&self, framebuffer: u32, target: Option<(usize, usize)>) -> Option<Pixels> {
    let size = self.width as usize * self.height as usize * 4;
    let mut data = Vec::new();
    let out = match target {
      Some((address, length)) => (length >= size).then_some(address as Ptr)?,
      None => {
        data = vec![0u8; size];
        data.as_mut_ptr() as Ptr
      }
    };
    unsafe {
      glBindFramebuffer(FRAMEBUFFER, framebuffer);
      glFramebufferTexture2D(FRAMEBUFFER, COLOR_ATTACHMENT0, TEXTURE_2D, self.texture, 0);
      glReadPixels(0, 0, self.width, self.height, RGBA, UNSIGNED_BYTE, out);
    }
    Some(Pixels { width: self.width as u32, height: self.height as u32, data })
  }

  unsafe fn delete(&mut self) {
    unsafe {
      if let Some(egl) = extensions().filter(|_| self.image != 0) {
        (egl.destroy_image)(display(), self.image as Ptr);
      }
      if self.release != 0 {
        destroy_sync(self.release);
      }
      if self.texture != 0 {
        glDeleteTextures(1, &self.texture);
      }
    }
    *self = EMPTY;
  }
}

pub unsafe fn smooth(target: u32, texture: u32) {
  unsafe {
    glBindTexture(target, texture);
    glTexParameteri(target, TEXTURE_MIN_FILTER, LINEAR);
    glTexParameteri(target, TEXTURE_MAG_FILTER, LINEAR);
    glTexParameteri(target, TEXTURE_WRAP_S, CLAMP_TO_EDGE);
    glTexParameteri(target, TEXTURE_WRAP_T, CLAMP_TO_EDGE);
  }
}

pub unsafe fn program(vertex: &str, fragment: &str) -> Option<u32> {
  unsafe {
    let program = glCreateProgram();
    for (kind, source) in [(VERTEX_SHADER, vertex), (FRAGMENT_SHADER, fragment)] {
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
