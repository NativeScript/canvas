use std::ffi::c_void;
use std::sync::Arc;

use napi::bindgen_prelude::ObjectFinalize;
use napi::{Env, Result};
use napi_derive::napi;

use super::render::Renderer;

/// Same layout as `CanvasLinuxVideoFrame` in canvas-c.
#[repr(C)]
struct VideoFrame {
  size: u32,
  kind: u32,
  width: u32,
  height: u32,
  producer: u64,
  egl_display: *mut c_void,
  egl_image: *mut c_void,
  image_id: u64,
  data: *const u8,
  stride: u32,
  reserved: u32,
  device_uuid: [u8; 16],
  copy_to: *const c_void,
  release_sync: *mut c_void,
  user: *mut c_void,
}

const KIND_GL: u32 = 1;
const KIND_MEMORY: u32 = 2;

struct Held {
  frame: VideoFrame,
  _pixels: Vec<u8>,
  slot: Option<usize>,
  renderer: Arc<Renderer>,
}

#[napi(custom_finalize)]
pub struct NSCVideoFrame {
  held: Option<Box<Held>>,
}

impl ObjectFinalize for NSCVideoFrame {
  fn finalize(mut self, _: Env) -> Result<()> {
    self.close();
    Ok(())
  }
}

#[napi]
impl NSCVideoFrame {
  #[napi(getter)]
  pub fn address(&self) -> f64 {
    self.held.as_ref().map_or(0., |held| &held.frame as *const VideoFrame as usize as f64)
  }

  #[napi(getter)]
  pub fn width(&self) -> u32 {
    self.held.as_ref().map_or(0, |held| held.frame.width)
  }

  #[napi(getter)]
  pub fn height(&self) -> u32 {
    self.held.as_ref().map_or(0, |held| held.frame.height)
  }

  #[napi(getter)]
  pub fn gpu(&self) -> bool {
    self.held.as_ref().is_some_and(|held| held.slot.is_some())
  }

  #[napi]
  pub fn close(&mut self) {
    if let Some(held) = self.held.take() {
      if let Some(slot) = held.slot {
        held.renderer.release(slot, held.frame.release_sync as usize);
      }
    }
  }
}

impl NSCVideoFrame {
  pub(super) fn latest(producer: u64, renderer: &Arc<Renderer>, gpu: bool) -> Option<Self> {
    let mut frame = VideoFrame {
      size: std::mem::size_of::<VideoFrame>() as u32,
      kind: KIND_MEMORY,
      width: 0,
      height: 0,
      producer,
      egl_display: std::ptr::null_mut(),
      egl_image: std::ptr::null_mut(),
      image_id: 0,
      data: std::ptr::null(),
      stride: 0,
      reserved: 0,
      device_uuid: [0; 16],
      copy_to: std::ptr::null(),
      release_sync: std::ptr::null_mut(),
      user: std::ptr::null_mut(),
    };
    let mut pixels = Vec::new();
    let shared = if gpu { renderer.share() } else { None };
    let slot = shared.as_ref().map(|shared| shared.slot);
    if let Some(shared) = shared {
      frame.kind = KIND_GL;
      (frame.width, frame.height) = (shared.width, shared.height);
      frame.egl_display = shared.display;
      frame.egl_image = shared.image;
      frame.image_id = shared.image_id;
    } else {
      let read = renderer.read()?;
      (frame.width, frame.height) = (read.width, read.height);
      frame.stride = read.width * 4;
      pixels = read.data;
      frame.data = pixels.as_ptr();
    }
    let held = Held { frame, _pixels: pixels, slot, renderer: renderer.clone() };
    Some(Self { held: Some(Box::new(held)) })
  }
}
