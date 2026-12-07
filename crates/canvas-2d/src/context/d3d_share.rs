//! The canvas in shared D3D12 textures another D3D device (ANGLE's) reads, ordered by shared
//! fences: the reader waits for `written` before reading, the canvas for `read` before drawing
//! into the texture again. Neither side waits on the CPU.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use skia_safe::gpu::d3d::TextureResourceInfo;
use skia_safe::gpu::{self, DirectContext, FlushInfo, Protected, SurfaceOrigin};
use skia_safe::surfaces::BackendSurfaceAccess;
use skia_safe::{ColorType, Surface};
use windows::core::PCWSTR;
use windows::Win32::Foundation::{CloseHandle, GENERIC_ALL, HANDLE};
use windows::Win32::Graphics::Direct3D12::{
    ID3D12Fence, ID3D12Resource, D3D12_FENCE_FLAG_SHARED, D3D12_HEAP_FLAG_SHARED,
    D3D12_HEAP_PROPERTIES, D3D12_HEAP_TYPE_DEFAULT, D3D12_RESOURCE_DESC,
    D3D12_RESOURCE_DIMENSION_TEXTURE2D, D3D12_RESOURCE_FLAG_ALLOW_RENDER_TARGET,
    D3D12_RESOURCE_STATE_COMMON, D3D12_TEXTURE_LAYOUT_UNKNOWN,
};
use windows::Win32::Graphics::Dxgi::Common::{
    DXGI_FORMAT_R8G8B8A8_UNORM, DXGI_SAMPLE_DESC, DXGI_STANDARD_MULTISAMPLE_QUALITY_PATTERN,
};

use canvas_core::gpu::d3d::D3D12Context;

use crate::context::Context;

/// Textures a canvas keeps; an upload while all are being read gets its own.
fn kept(width: i32, height: i32) -> usize {
    if width as usize * height as usize * 4 <= 1 << 20 {
        3
    } else {
        1
    }
}

/// An NT handle, closed on drop.
pub struct SharedHandle(pub HANDLE);

unsafe impl Send for SharedHandle {}
unsafe impl Sync for SharedHandle {}

impl Drop for SharedHandle {
    fn drop(&mut self) {
        let _ = unsafe { CloseHandle(self.0) };
    }
}

/// A slot's texture and fences, for the reader's device to open.
pub struct D3DShareHandles {
    pub texture: SharedHandle,
    pub written: SharedHandle,
    pub read: SharedHandle,
}

enum Reading {
    /// The canvas may draw into the texture once `read` reaches this.
    Done(Option<u64>),
    InUse,
}

type Reader = Arc<Mutex<Reading>>;

/// The canvas (RGBA8, top row first unless flipped) in a texture another device reads once
/// `written` reaches `written_value`.
pub struct D3DShare {
    pub id: u64,
    pub handles: Arc<D3DShareHandles>,
    pub width: i32,
    pub height: i32,
    pub written_value: u64,
    /// What the reader signals `read` to once its reads are queued.
    pub read_value: u64,
    reader: Reader,
}

impl D3DShare {
    /// Once the reader has queued its signal of `read` to `read_value`.
    pub fn done(self) {
        if let Ok(mut reading) = self.reader.lock() {
            *reading = Reading::Done(Some(self.read_value));
        }
    }
}

impl Drop for D3DShare {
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
    surface: Surface,
    written: ID3D12Fence,
    read: ID3D12Fence,
    handles: Arc<D3DShareHandles>,
    width: i32,
    height: i32,
    writes: u64,
    reads: u64,
    reader: Reader,
}

impl Slot {
    fn new(
        device: &D3D12Context,
        ctx: &mut DirectContext,
        width: i32,
        height: i32,
    ) -> Option<Self> {
        static NEXT_ID: AtomicU64 = AtomicU64::new(1);
        let d3d = device.device();
        let desc = D3D12_RESOURCE_DESC {
            Dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D,
            Alignment: 0,
            Width: width as u64,
            Height: height as u32,
            DepthOrArraySize: 1,
            MipLevels: 1,
            Format: DXGI_FORMAT_R8G8B8A8_UNORM,
            SampleDesc: DXGI_SAMPLE_DESC {
                Count: 1,
                Quality: 0,
            },
            Layout: D3D12_TEXTURE_LAYOUT_UNKNOWN,
            Flags: D3D12_RESOURCE_FLAG_ALLOW_RENDER_TARGET,
        };
        let heap = D3D12_HEAP_PROPERTIES {
            Type: D3D12_HEAP_TYPE_DEFAULT,
            ..Default::default()
        };
        let mut resource: Option<ID3D12Resource> = None;
        unsafe {
            d3d.CreateCommittedResource(
                &heap,
                D3D12_HEAP_FLAG_SHARED,
                &desc,
                D3D12_RESOURCE_STATE_COMMON,
                None,
                &mut resource,
            )
        }
        .ok()?;
        let resource = resource?;
        let written: ID3D12Fence = unsafe { d3d.CreateFence(0, D3D12_FENCE_FLAG_SHARED) }.ok()?;
        let read: ID3D12Fence = unsafe { d3d.CreateFence(0, D3D12_FENCE_FLAG_SHARED) }.ok()?;
        let handles = unsafe {
            D3DShareHandles {
                texture: SharedHandle(
                    d3d.CreateSharedHandle(&resource, None, GENERIC_ALL.0, PCWSTR::null())
                        .ok()?,
                ),
                written: SharedHandle(
                    d3d.CreateSharedHandle(&written, None, GENERIC_ALL.0, PCWSTR::null())
                        .ok()?,
                ),
                read: SharedHandle(
                    d3d.CreateSharedHandle(&read, None, GENERIC_ALL.0, PCWSTR::null())
                        .ok()?,
                ),
            }
        };
        let texture = gpu::backend_textures::make_d3d(
            (width, height),
            &TextureResourceInfo {
                resource,
                alloc: None,
                resource_state: D3D12_RESOURCE_STATE_COMMON,
                format: DXGI_FORMAT_R8G8B8A8_UNORM,
                sample_count: 1,
                level_count: 1,
                sample_quality_pattern: DXGI_STANDARD_MULTISAMPLE_QUALITY_PATTERN,
                protected: Protected::No,
            },
            "canvas share",
        );
        let surface = gpu::surfaces::wrap_backend_texture(
            ctx,
            &texture,
            SurfaceOrigin::TopLeft,
            None,
            ColorType::RGBA8888,
            None,
            None,
        )?;
        Some(Self {
            id: NEXT_ID.fetch_add(1, Ordering::Relaxed),
            surface,
            written,
            read,
            handles: Arc::new(handles),
            width,
            height,
            writes: 0,
            reads: 0,
            reader: Arc::new(Mutex::new(Reading::Done(None))),
        })
    }

    fn is_free(&self) -> bool {
        self.reader
            .lock()
            .is_ok_and(|reading| matches!(*reading, Reading::Done(_)))
    }
}

#[derive(Default)]
pub(crate) struct D3DShares {
    slots: Vec<Slot>,
}

impl Context {
    /// The canvas, top row first (bottom row first with `flip_y`) and premultiplied unless
    /// `premultiplied` is false, in a texture shared with the device whose adapter is
    /// `adapter_luid`. `None` on another adapter.
    pub fn share_d3d(
        &mut self,
        flip_y: bool,
        premultiplied: bool,
        adapter_luid: u64,
    ) -> Option<D3DShare> {
        if self.d3d_lost() {
            return None;
        }
        let device = self.d3d_device()?;
        if device.adapter_luid() != adapter_luid {
            return None;
        }
        let unpremultiply = if premultiplied {
            None
        } else {
            Some(super::surface_gl::unpremultiply()?)
        };
        let (width, height) = (self.surface.width(), self.surface.height());
        let mut direct_context = self.direct_context.clone()?;
        let target = self.d3d.as_mut()?;

        let slots = &mut target.shares.slots;
        slots.retain(|slot| (slot.width, slot.height) == (width, height) || !slot.is_free());
        let index = match slots
            .iter()
            .position(|slot| (slot.width, slot.height) == (width, height) && slot.is_free())
        {
            Some(index) => index,
            None => {
                slots.push(Slot::new(&device, &mut direct_context, width, height)?);
                slots.len() - 1
            }
        };

        let slot = &mut slots[index];
        let read = match slot
            .reader
            .lock()
            .map(|mut reading| std::mem::replace(&mut *reading, Reading::InUse))
        {
            Ok(Reading::Done(read)) => read,
            _ => None,
        };
        let release = |slot: &Slot| {
            if let Ok(mut reading) = slot.reader.lock() {
                *reading = Reading::Done(read);
            }
        };
        // Queued before Skia submits the drawing below, so that drawing waits for the reader.
        if let Some(value) = read {
            if unsafe { device.queue().Wait(&slot.read, value) }.is_err() {
                release(slot);
                return None;
            }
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
        // Back in COMMON, as the other device expects it. One submit for the canvas's pending
        // drawing and the copy.
        direct_context.flush_surface_with_access(
            &mut slot.surface,
            BackendSurfaceAccess::Present,
            &FlushInfo::default(),
        );
        direct_context.flush_and_submit();
        slot.writes += 1;
        slot.reads += 1;
        if unsafe { device.queue().Signal(&slot.written, slot.writes) }.is_err() {
            release(slot);
            return None;
        }
        let share = D3DShare {
            id: slot.id,
            handles: Arc::clone(&slot.handles),
            width,
            height,
            written_value: slot.writes,
            read_value: slot.reads,
            reader: Arc::clone(&slot.reader),
        };
        if slots.len() > kept(width, height) {
            slots.remove(index);
        }
        Some(share)
    }
}
