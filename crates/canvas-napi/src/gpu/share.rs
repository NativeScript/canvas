//! `CanvasModule.shareGPUObject` and friends: a device and its objects on several JS threads
//! (`canvas_c::webgpu::share`).

use std::ffi::c_void;
use std::sync::Arc;

use canvas_c::webgpu::gpu_device::CanvasGPUDevice;
use canvas_c::webgpu::share::*;
use napi::bindgen_prelude::{ClassInstance, ToNapiValue, Unknown};
use napi::{Env, Result};
use napi_derive::napi;

use crate::gpu::bind_group::g_p_u_bind_group;
use crate::gpu::bind_group_layout::g_p_u_bind_group_layout;
use crate::gpu::buffer::g_p_u_buffer;
use crate::gpu::command_buffer::g_p_u_command_buffer;
use crate::gpu::compute_pipeline::g_p_u_compute_pipeline;
use crate::gpu::device::g_p_u_device;
use crate::gpu::handle::Handle;
use crate::gpu::parse::downcast;
use crate::gpu::pipeline_layout::g_p_u_pipeline_layout;
use crate::gpu::render_bundle::g_p_u_render_bundle;
use crate::gpu::render_pipeline::g_p_u_render_pipeline;
use crate::gpu::sampler::g_p_u_sampler;
use crate::gpu::shader_module::g_p_u_shader_module;
use crate::gpu::texture::g_p_u_texture;
use crate::module::type_of;

fn shared_object(value: &Unknown) -> Option<(CanvasGPUSharedKind, *const c_void)> {
  macro_rules! arc {
    ($($class:ident.$field:ident => $kind:ident),+ $(,)?) => {
      $(if let Some(object) = downcast::<$class>(value) {
        return Some((CanvasGPUSharedKind::$kind, Arc::as_ptr(&object.$field) as *const c_void));
      })+
    };
  }
  arc! {
    g_p_u_buffer.buffer => Buffer,
    g_p_u_bind_group.group => BindGroup,
    g_p_u_render_pipeline.pipeline => RenderPipeline,
    g_p_u_compute_pipeline.pipeline => ComputePipeline,
    g_p_u_sampler.sampler => Sampler,
    g_p_u_bind_group_layout.layout => BindGroupLayout,
    g_p_u_pipeline_layout.layout => PipelineLayout,
    g_p_u_shader_module.module => ShaderModule,
    g_p_u_render_bundle.render_bundle => RenderBundle,
    g_p_u_device.device => Device,
  }
  if let Some(texture) = downcast::<g_p_u_texture>(value) {
    return Some((
      CanvasGPUSharedKind::Texture,
      texture.texture.ptr() as *const c_void,
    ));
  }
  downcast::<g_p_u_command_buffer>(value).map(|buffer| {
    (
      CanvasGPUSharedKind::CommandBuffer,
      buffer.buffer.ptr() as *const c_void,
    )
  })
}

/// 0 when the object can't be shared.
#[napi(js_name = "shareGPUObject")]
pub fn share_gpu_object(device: ClassInstance<g_p_u_device>, object: Unknown) -> u32 {
  shared_object(&object).map_or(0, |(kind, pointer)| unsafe {
    canvas_native_webgpu_share(Arc::as_ptr(&device.device), kind, pointer)
  })
}

/// The `CanvasGPUSharedKind` a handle stands for, 0 once it is used up.
#[napi(js_name = "sharedGPUObjectKind")]
pub fn shared_gpu_object_kind(handle: u32) -> u32 {
  canvas_native_webgpu_shared_kind(handle) as u32
}

#[napi(js_name = "releaseGPUObject")]
pub fn release_gpu_object(handle: u32) -> bool {
  canvas_native_webgpu_release_shared(handle)
}

#[napi(js_name = "receiveGPUObject")]
pub fn receive_gpu_object<'env>(
  env: &'env Env,
  handle: u32,
  device: Option<Unknown<'env>>,
) -> Result<Option<Unknown<'env>>> {
  let device = device
    .filter(|value| type_of(value) == napi::ValueType::Object)
    .and_then(|value| downcast::<g_p_u_device>(&value));
  let device = device
    .as_ref()
    .map_or(std::ptr::null(), |device| Arc::as_ptr(&device.device));
  let kind = canvas_native_webgpu_shared_kind(handle);
  let object = unsafe { canvas_native_webgpu_receive(device, handle) };
  if object.is_null() {
    return Ok(None);
  }
  macro_rules! wrap {
    ($value:expr) => {{
      let value = $value;
      unsafe { ToNapiValue::to_napi_value(env.raw(), value) }?
    }};
  }
  macro_rules! arc {
    () => {
      unsafe { Arc::from_raw(object as *const _) }
    };
  }
  let value = match kind {
    CanvasGPUSharedKind::None => return Ok(None),
    CanvasGPUSharedKind::Device => {
      let device: Arc<CanvasGPUDevice> = arc!();
      let adapter = device.surface_adapter();
      wrap!(g_p_u_device::new(device, adapter))
    }
    CanvasGPUSharedKind::Buffer => wrap!(g_p_u_buffer::new(arc!(), false)),
    CanvasGPUSharedKind::Texture => wrap!(g_p_u_texture {
      texture: Handle::new(arc!()),
      memory: Default::default()
    }),
    CanvasGPUSharedKind::Sampler => wrap!(g_p_u_sampler { sampler: arc!() }),
    CanvasGPUSharedKind::BindGroupLayout => wrap!(g_p_u_bind_group_layout { layout: arc!() }),
    CanvasGPUSharedKind::BindGroup => wrap!(g_p_u_bind_group {
      group: arc!(),
      checked: Default::default()
    }),
    CanvasGPUSharedKind::PipelineLayout => wrap!(g_p_u_pipeline_layout { layout: arc!() }),
    CanvasGPUSharedKind::ShaderModule => wrap!(g_p_u_shader_module { module: arc!() }),
    CanvasGPUSharedKind::RenderPipeline => wrap!(g_p_u_render_pipeline {
      pipeline: arc!(),
      checked: Default::default()
    }),
    CanvasGPUSharedKind::ComputePipeline => wrap!(g_p_u_compute_pipeline {
      pipeline: arc!(),
      checked: Default::default()
    }),
    CanvasGPUSharedKind::RenderBundle => wrap!(g_p_u_render_bundle {
      render_bundle: arc!()
    }),
    CanvasGPUSharedKind::CommandBuffer => wrap!(g_p_u_command_buffer {
      buffer: Handle::new(arc!())
    }),
  };
  Ok(Some(unsafe {
    Unknown::from_raw_unchecked(env.raw(), value)
  }))
}
