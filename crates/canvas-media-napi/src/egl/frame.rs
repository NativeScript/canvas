use std::ffi::c_void;
use std::sync::Arc;

use napi::bindgen_prelude::ObjectFinalize;
use napi::{Env, Result};
use napi_derive::napi;

use super::slots::{Pixels, Shared};

/// Where canvases get a video's frames.
pub trait Source: Send + Sync {
  /// The latest frame in a texture, until `release`.
  fn share(&self) -> Option<Shared>;
  /// `sync`: an EGLSync to wait for before drawing into the texture again, or 0.
  fn release(&self, slot: usize, sync: usize);
  fn read(&self) -> Option<Pixels>;
}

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

/// Same layout as `CanvasOwnedVideoFrame` in canvas-c, which calls `release` once, on any thread.
#[repr(C)]
struct OwnedFrame {
  size: u32,
  width: u32,
  height: u32,
  slot: u32,
  egl_display: *mut c_void,
  egl_image: *mut c_void,
  release: unsafe extern "C" fn(*mut OwnedFrame, sync: *mut c_void),
  source: Arc<dyn Source>,
}

unsafe extern "C" fn release_owned(frame: *mut OwnedFrame, sync: *mut c_void) {
  let frame = unsafe { Box::from_raw(frame) };
  frame.source.release(frame.slot as usize, sync as usize);
}

struct Held {
  frame: VideoFrame,
  _pixels: Vec<u8>,
  slot: Option<usize>,
  source: Arc<dyn Source>,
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

  /// Closes this and returns the address of a frame that a canvas has to release, as it may draw
  /// later. 0 for frames in memory.
  #[napi]
  pub fn detach(&mut self) -> f64 {
    let Some(held) = self.held.take_if(|held| held.slot.is_some()) else {
      return 0.;
    };
    let frame = Box::new(OwnedFrame {
      // Of the part canvas-c knows.
      size: std::mem::offset_of!(OwnedFrame, source) as u32,
      width: held.frame.width,
      height: held.frame.height,
      slot: held.slot.unwrap_or_default() as u32,
      egl_display: held.frame.egl_display,
      egl_image: held.frame.egl_image,
      release: release_owned,
      source: held.source,
    });
    Box::into_raw(frame) as usize as f64
  }

  #[napi]
  pub fn close(&mut self) {
    if let Some(held) = self.held.take() {
      if let Some(slot) = held.slot {
        held.source.release(slot, held.frame.release_sync as usize);
      }
    }
  }
}

impl NSCVideoFrame {
  pub fn latest(producer: u64, source: Arc<dyn Source>, gpu: bool) -> Option<Self> {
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
    let shared = if gpu { source.share() } else { None };
    let slot = shared.as_ref().map(|shared| shared.slot);
    if let Some(shared) = shared {
      frame.kind = KIND_GL;
      (frame.width, frame.height) = (shared.width, shared.height);
      frame.egl_display = shared.display;
      frame.egl_image = shared.image;
      frame.image_id = shared.image_id;
    } else {
      let read = source.read()?;
      (frame.width, frame.height) = (read.width, read.height);
      frame.stride = read.width * 4;
      pixels = read.data;
      frame.data = pixels.as_ptr();
    }
    let held = Held { frame, _pixels: pixels, slot, source };
    Some(Self { held: Some(Box::new(held)) })
  }
}
