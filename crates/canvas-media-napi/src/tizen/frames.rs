//! The frames the system decoded. The view draws the decoder's own surfaces, and canvases get copies.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

use super::copy::Copier;
use super::system::{Packets, Surfaces};
use super::view::Scene;
use super::{lock, Emit};
use crate::egl::gl::{self, Ptr};
use crate::egl::slots::{Pixels, Shared};
use crate::egl::Source;

const EGL_NATIVE_SURFACE_TIZEN: u32 = 0x32A1;

type CreateImage = unsafe extern "C" fn(Ptr, Ptr, u32, Ptr, *const i32) -> Ptr;
type DestroyImage = unsafe extern "C" fn(Ptr, Ptr) -> u32;
type TargetTexture = unsafe extern "C" fn(u32, Ptr);

struct Extensions {
  create_image: CreateImage,
  destroy_image: DestroyImage,
  target_texture: TargetTexture,
}

fn extensions() -> Option<&'static Extensions> {
  static LOADED: OnceLock<Option<Extensions>> = OnceLock::new();
  fn load<T>(name: &std::ffi::CStr) -> Option<T> {
    let address = unsafe { gl::eglGetProcAddress(name.as_ptr()) };
    (!address.is_null()).then(|| unsafe { std::mem::transmute_copy(&address) })
  }
  LOADED
    .get_or_init(|| {
      Some(Extensions {
        create_image: load(c"eglCreateImageKHR")?,
        destroy_image: load(c"eglDestroyImageKHR")?,
        target_texture: load(c"glEGLImageTargetTexture2DOES")?,
      })
    })
    .as_ref()
}

struct Packet(Ptr);

unsafe impl Send for Packet {}

impl Drop for Packet {
  fn drop(&mut self) {
    if let Some(packets) = Packets::get() {
      unsafe { (packets.media_packet_destroy)(self.0) };
    }
  }
}

pub struct Frame {
  pub id: u64,
  pub width: i32,
  pub height: i32,
  image: usize,
  /// The decoder draws into the surface again once this is gone.
  packet: Mutex<Option<Packet>>,
}

impl Frame {
  fn new(id: u64, packet: Packet) -> Option<Self> {
    let (packets, surfaces, egl) = (Packets::get()?, Surfaces::get()?, extensions()?);
    let mut surface = std::ptr::null_mut();
    unsafe {
      if (packets.media_packet_get_tbm_surface)(packet.0, &mut surface) != 0 || surface.is_null() {
        return None;
      }
      let (width, height) = ((surfaces.tbm_surface_get_width)(surface), (surfaces.tbm_surface_get_height)(surface));
      let none = [gl::EGL_NONE];
      let image = (egl.create_image)(gl::display(), std::ptr::null_mut(), EGL_NATIVE_SURFACE_TIZEN, surface, none.as_ptr());
      (!image.is_null()).then(|| Self { id, width, height, image: image as usize, packet: Mutex::new(Some(packet)) })
    }
  }

  /// Makes `texture`, an external one, show this frame.
  pub unsafe fn bind(&self, texture: u32) {
    if let Some(egl) = extensions() {
      unsafe {
        gl::glBindTexture(gl::TEXTURE_EXTERNAL, texture);
        (egl.target_texture)(gl::TEXTURE_EXTERNAL, self.image as Ptr);
      }
    }
  }
}

impl Drop for Frame {
  fn drop(&mut self) {
    if let Some(egl) = extensions() {
      unsafe { (egl.destroy_image)(gl::display(), self.image as Ptr) };
    }
  }
}

pub struct Frames {
  id: AtomicU64,
  latest: Mutex<Option<Arc<Frame>>>,
  skipped: Mutex<Option<Packet>>,
  pub scene: Arc<Mutex<Scene>>,
  /// Made when a canvas asks for a frame.
  copier: OnceLock<Option<Copier>>,
  /// A canvas took the latest frame, so it will want the next one too.
  copied: AtomicBool,
  emit: Emit,
}

impl Frames {
  pub fn new(emit: Emit) -> Self {
    Self {
      id: AtomicU64::new(0),
      latest: Mutex::new(None),
      skipped: Mutex::new(None),
      scene: Arc::new(Mutex::new(Scene::default())),
      copier: OnceLock::new(),
      copied: AtomicBool::new(false),
      emit,
    }
  }

  pub fn arrived(&self, packet: Ptr) {
    lock(&self.skipped).take();
    self.show(Packet(packet));
  }

  fn show(&self, packet: Packet) {
    let Some(frame) = Frame::new(self.id.load(Ordering::Acquire) + 1, packet).map(Arc::new) else {
      return;
    };
    let size = (frame.width, frame.height);
    let old = lock(&self.latest).replace(frame.clone());
    self.id.store(frame.id, Ordering::Release);
    lock(&self.scene).show(frame.clone());
    if self.copied.swap(false, Ordering::AcqRel) {
      if let Some(Some(copier)) = self.copier.get() {
        copier.prepare(frame);
      }
    }
    if old.is_none_or(|old| (old.width, old.height) != size) {
      (self.emit)("resize", None);
    }
    (self.emit)("frame", None);
  }

  /// Keeps a frame for `show_skipped` instead of showing it.
  pub fn skip(&self, packet: Ptr) {
    *lock(&self.skipped) = Some(Packet(packet));
  }

  pub fn show_skipped(&self) {
    let skipped = lock(&self.skipped).take();
    if let Some(packet) = skipped {
      self.show(packet);
    }
  }

  /// Gives the decoder its surfaces back. The last frame can still be drawn.
  pub fn give_back(&self) {
    lock(&self.skipped).take();
    let scene = lock(&self.scene);
    for frame in scene.frames().chain(lock(&self.latest).iter()) {
      lock(&frame.packet).take();
    }
  }

  /// Before another source.
  pub fn forget(&self) {
    lock(&self.latest).take();
    lock(&self.scene).clear();
  }

  pub fn id(&self) -> u64 {
    self.id.load(Ordering::Acquire)
  }

  pub fn size(&self) -> (u32, u32) {
    lock(&self.latest).as_ref().map_or((0, 0), |frame| (frame.width as u32, frame.height as u32))
  }

  fn copy(&self) -> Option<(&Copier, Arc<Frame>)> {
    let frame = lock(&self.latest).clone()?;
    self.copied.store(true, Ordering::Release);
    Some((self.copier.get_or_init(Copier::new).as_ref()?, frame))
  }

  pub fn read_into(&self, out: &mut [u8]) -> bool {
    let target = (out.as_mut_ptr() as usize, out.len());
    self.copy().and_then(|(copier, frame)| copier.read(frame, Some(target))).is_some()
  }
}

impl Source for Frames {
  fn share(&self) -> Option<Shared> {
    let (copier, frame) = self.copy()?;
    copier.share(frame)
  }

  fn release(&self, slot: usize, sync: usize) {
    if let Some(Some(copier)) = self.copier.get() {
      copier.release(slot, sync);
    }
  }

  fn read(&self) -> Option<Pixels> {
    let (copier, frame) = self.copy()?;
    copier.read(frame, None)
  }
}
