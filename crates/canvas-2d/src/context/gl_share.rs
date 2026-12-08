//! The canvas in textures another GL context on the display reads through EGLImages.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use canvas_core::gpu::gl::{GlFence, SharedImage};
use skia_safe::{gpu, ColorType, Surface};

use crate::context::Context;

/// Images a canvas keeps; an upload while all are being read gets its own.
fn kept(width: i32, height: i32) -> usize {
    if width as usize * height as usize * 4 <= 1 << 20 {
        3
    } else {
        1
    }
}

enum Reading {
    /// The canvas may draw into the image once the reader's fence has passed.
    Done(Option<GlFence>),
    InUse,
}

type Reader = Arc<Mutex<Reading>>;

/// The canvas in an image another context can read once it has waited for `written`.
pub struct GlShare {
    pub id: u64,
    pub image: Arc<SharedImage>,
    pub width: i32,
    pub height: i32,
    pub written: GlFence,
    reader: Reader,
}

impl GlShare {
    /// With the reader's context current, once it has queued its reads of the image: the canvas
    /// waits for them before drawing into it again.
    pub fn done(self) {
        let fence = GlFence::insert();
        if let Ok(mut reading) = self.reader.lock() {
            *reading = Reading::Done(Some(fence));
        }
    }
}

impl Drop for GlShare {
    fn drop(&mut self) {
        // Dropped unread.
        if let Ok(mut reading) = self.reader.lock() {
            if matches!(*reading, Reading::InUse) {
                *reading = Reading::Done(None);
            }
        }
    }
}

struct Slot {
    id: u64,
    texture: u32,
    surface: Surface,
    image: Arc<SharedImage>,
    width: i32,
    height: i32,
    reader: Reader,
}

impl Slot {
    /// The context current; resets `ctx`.
    fn new(ctx: &mut gpu::DirectContext, width: i32, height: i32) -> Option<Self> {
        static NEXT_ID: AtomicU64 = AtomicU64::new(1);
        let mut texture = 0;
        unsafe {
            let mut bound = 0;
            gl_bindings::GetIntegerv(gl_bindings::TEXTURE_BINDING_2D, &mut bound);
            gl_bindings::GenTextures(1, &mut texture);
            gl_bindings::BindTexture(gl_bindings::TEXTURE_2D, texture);
            gl_bindings::TexParameteri(
                gl_bindings::TEXTURE_2D,
                gl_bindings::TEXTURE_MIN_FILTER,
                gl_bindings::NEAREST as i32,
            );
            gl_bindings::TexParameteri(
                gl_bindings::TEXTURE_2D,
                gl_bindings::TEXTURE_MAG_FILTER,
                gl_bindings::NEAREST as i32,
            );
            gl_bindings::TexImage2D(
                gl_bindings::TEXTURE_2D,
                0,
                // Unsized: valid on GLES 2 as well as 3.
                gl_bindings::RGBA as i32,
                width,
                height,
                0,
                gl_bindings::RGBA,
                gl_bindings::UNSIGNED_BYTE,
                std::ptr::null(),
            );
            gl_bindings::BindTexture(gl_bindings::TEXTURE_2D, bound as u32);
        }
        ctx.reset(None);
        let image = SharedImage::new(texture);
        let info = gpu::gl::TextureInfo {
            target: gl_bindings::TEXTURE_2D,
            id: texture,
            format: gl_bindings::RGBA8,
            protected: gpu::Protected::No,
        };
        let backend = unsafe {
            gpu::backend_textures::make_gl((width, height), gpu::Mipmapped::No, info, "")
        };
        let surface = gpu::surfaces::wrap_backend_texture(
            ctx,
            &backend,
            gpu::SurfaceOrigin::TopLeft,
            None,
            ColorType::RGBA8888,
            None,
            None,
        );
        match (image, surface) {
            (Some(image), Some(surface)) => Some(Self {
                id: NEXT_ID.fetch_add(1, Ordering::Relaxed),
                texture,
                surface,
                image: Arc::new(image),
                width,
                height,
                reader: Arc::new(Mutex::new(Reading::Done(None))),
            }),
            _ => {
                unsafe { gl_bindings::DeleteTextures(1, &texture) };
                None
            }
        }
    }

    fn is_free(&self) -> bool {
        self.reader
            .lock()
            .is_ok_and(|reading| matches!(*reading, Reading::Done(_)))
    }

    /// The context current. A reader still holding the image keeps its memory.
    fn delete(self) {
        drop(self.surface);
        unsafe { gl_bindings::DeleteTextures(1, &self.texture) };
    }
}

#[derive(Default)]
pub(crate) struct GlShares {
    slots: Vec<Slot>,
}

impl GlShares {
    /// The context current.
    pub(crate) fn release(&mut self) -> bool {
        if self.slots.is_empty() {
            return false;
        }
        for slot in self.slots.drain(..) {
            slot.delete();
        }
        true
    }
}

impl Context {
    /// The context current.
    pub(crate) fn release_gl_shares(&mut self) {
        if self.gl_shares.slots.is_empty() {
            return;
        }
        self.gl_shares.release();
        if let Some(ctx) = self.direct_context.as_mut() {
            ctx.reset(None);
        }
    }

    /// The canvas, top row first (bottom row first with `flip_y`) and premultiplied unless
    /// `premultiplied` is false, for another context on this EGL display to read.
    pub fn share_gl(&mut self, flip_y: bool, premultiplied: bool) -> Option<GlShare> {
        let unpremultiply = if premultiplied {
            None
        } else {
            Some(super::surface_gl::unpremultiply()?)
        };
        if !self.gl_context.as_ref()?.make_current() {
            return None;
        }
        self.flush();
        let (width, height) = (self.surface.width(), self.surface.height());

        let slots = &mut self.gl_shares.slots;
        let before = slots.len();
        let mut i = 0;
        while i < slots.len() {
            if (slots[i].width, slots[i].height) != (width, height) && slots[i].is_free() {
                slots.remove(i).delete();
            } else {
                i += 1;
            }
        }
        if slots.len() != before {
            if let Some(ctx) = self.direct_context.as_mut() {
                ctx.reset(None);
            }
        }
        let index = match slots
            .iter()
            .position(|slot| (slot.width, slot.height) == (width, height) && slot.is_free())
        {
            Some(index) => index,
            None => {
                let slot = Slot::new(self.direct_context.as_mut()?, width, height)?;
                slots.push(slot);
                slots.len() - 1
            }
        };

        let slot = &mut slots[index];
        let fence = match slot
            .reader
            .lock()
            .map(|mut reading| std::mem::replace(&mut *reading, Reading::InUse))
        {
            Ok(Reading::Done(fence)) => fence,
            _ => None,
        };
        if let Some(fence) = fence {
            fence.wait();
        }
        let canvas = slot.surface.canvas();
        canvas.save();
        if flip_y {
            canvas.translate((0., height as f32));
            canvas.scale((1., -1.));
        }
        let mut paint = skia_safe::Paint::default();
        paint.set_blend_mode(skia_safe::BlendMode::Src);
        paint.set_color_filter(unpremultiply);
        self.surface.draw(
            canvas,
            (0., 0.),
            skia_safe::SamplingOptions::default(),
            Some(&paint),
        );
        canvas.restore();
        if let Some(ctx) = self.direct_context.as_mut() {
            ctx.flush_and_submit_surface(&mut slot.surface, None);
        }
        let share = GlShare {
            id: slot.id,
            image: Arc::clone(&slot.image),
            width,
            height,
            written: GlFence::insert(),
            reader: Arc::clone(&slot.reader),
        };
        if slots.len() > kept(width, height) {
            slots.remove(index).delete();
            if let Some(ctx) = self.direct_context.as_mut() {
                ctx.reset(None);
            }
        }
        Some(share)
    }
}
