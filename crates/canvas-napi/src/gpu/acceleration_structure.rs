use std::sync::Arc;

use canvas_c::webgpu::gpu_acceleration_structure::{
  CanvasAccelerationStructureUpdateMode, CanvasBlasBuildEntry, CanvasBlasTriangleGeometry,
  CanvasBlasTriangleGeometrySize, CanvasCreateBlasDescriptor, CanvasCreateTlasDescriptor,
  CanvasGPUBlas, CanvasGPUTlas, CanvasTlasInstance,
};
use canvas_c::webgpu::gpu_device::CanvasGPUDevice;
use canvas_c::webgpu::enums::{CanvasIndexFormat, CanvasOptionalIndexFormat, CanvasVertexFormat};
use napi::bindgen_prelude::Unknown;
use napi::Result;
use napi_derive::napi;

use crate::gpu::buffer::g_p_u_buffer;
use crate::gpu::parse::{
  array, array_field, c_str, class, downcast, field, is_nullish, is_object, label, number, string,
  take_string, type_error,
};
use crate::gpu::pipeline::vertex_format;
use crate::module::JsBytes;

#[napi(js_name = "GPUBlas")]
pub struct g_p_u_blas {
  pub(crate) blas: Arc<CanvasGPUBlas>,
}

#[napi]
impl g_p_u_blas {
  #[napi(getter)]
  pub fn get_label(&self) -> String {
    unsafe {
      take_string(
        canvas_c::webgpu::gpu_acceleration_structure::canvas_native_webgpu_blas_get_label(
          Arc::as_ptr(&self.blas),
        ),
      )
    }
    .unwrap_or_default()
  }

  #[napi]
  pub fn destroy(&self) {
    unsafe {
      canvas_c::webgpu::gpu_acceleration_structure::canvas_native_webgpu_blas_destroy(Arc::as_ptr(
        &self.blas,
      ))
    }
  }
}

#[napi(js_name = "GPUTlas")]
pub struct g_p_u_tlas {
  pub(crate) tlas: Arc<CanvasGPUTlas>,
}

fn element<T: Copy>(values: Option<&[T]>, i: usize, fallback: T) -> T {
  values.and_then(|v| v.get(i).copied()).unwrap_or(fallback)
}

fn optional_bytes<'a>(value: Option<Unknown<'a>>) -> Option<JsBytes<'a>> {
  value.filter(|v| !is_nullish(v)).and_then(|v| JsBytes::from_unknown(&v))
}

fn typed<T: Copy>(bytes: &Option<JsBytes>) -> Option<Vec<T>> {
  let bytes = bytes.as_ref()?.as_slice();
  let count = bytes.len() / std::mem::size_of::<T>();
  Some(
    (0..count)
      .map(|i| unsafe { std::ptr::read_unaligned(bytes.as_ptr().cast::<T>().add(i)) })
      .collect(),
  )
}

#[napi]
impl g_p_u_tlas {
  #[napi(getter)]
  pub fn get_label(&self) -> String {
    unsafe {
      take_string(
        canvas_c::webgpu::gpu_acceleration_structure::canvas_native_webgpu_tlas_get_label(
          Arc::as_ptr(&self.tlas),
        ),
      )
    }
    .unwrap_or_default()
  }

  #[napi(getter)]
  pub fn get_max_instances(&self) -> u32 {
    unsafe {
      canvas_c::webgpu::gpu_acceleration_structure::canvas_native_webgpu_tlas_get_max_instances(
        Arc::as_ptr(&self.tlas),
      )
    }
  }

  #[napi(
    ts_args_type = "start: number, blas: GPUBlas | Array<GPUBlas | null> | null, transforms: Float32Array, customData?: Uint32Array | null, mask?: Uint8Array | null, flags?: Uint8Array | null"
  )]
  pub fn set_instances(
    &self,
    start: u32,
    blas: Unknown,
    transforms: Unknown,
    custom_data: Option<Unknown>,
    mask: Option<Unknown>,
    flags: Option<Unknown>,
  ) -> Result<bool> {
    let transforms = typed::<f32>(&JsBytes::from_unknown(&transforms))
      .ok_or_else(|| type_error("transforms is not a Float32Array"))?;
    let count = transforms.len() / 12;

    let custom_data = typed::<u32>(&optional_bytes(custom_data));
    let mask = typed::<u8>(&optional_bytes(mask));
    let flags = typed::<u8>(&optional_bytes(flags));

    let single = downcast::<g_p_u_blas>(&blas).map(|b| Arc::as_ptr(&b.blas));
    let per_instance: Vec<*const CanvasGPUBlas> = match single {
      Some(_) => Vec::new(),
      None => array(&blas)
        .unwrap_or_default()
        .iter()
        .map(|item| downcast::<g_p_u_blas>(item).map_or(std::ptr::null(), |b| Arc::as_ptr(&b.blas)))
        .collect(),
    };

    let instances: Vec<CanvasTlasInstance> = (0..count)
      .map(|i| {
        let mut transform = [0f32; 12];
        transform.copy_from_slice(&transforms[i * 12..i * 12 + 12]);
        CanvasTlasInstance {
          blas: single.unwrap_or_else(|| element(Some(&per_instance), i, std::ptr::null())),
          transform,
          custom_data: element(custom_data.as_deref(), i, 0),
          mask: element(mask.as_deref(), i, 0xff),
          flags: element(flags.as_deref(), i, 0),
        }
      })
      .collect();

    Ok(unsafe {
      canvas_c::webgpu::gpu_acceleration_structure::canvas_native_webgpu_tlas_set_instances(
        Arc::as_ptr(&self.tlas),
        start,
        instances.as_ptr(),
        instances.len(),
      )
    })
  }

  #[napi]
  pub fn clear_instances(&self, start: u32, count: u32) {
    unsafe {
      canvas_c::webgpu::gpu_acceleration_structure::canvas_native_webgpu_tlas_clear_instances(
        Arc::as_ptr(&self.tlas),
        start,
        count,
      )
    }
  }

  #[napi]
  pub fn destroy(&self) {
    unsafe {
      canvas_c::webgpu::gpu_acceleration_structure::canvas_native_webgpu_tlas_destroy(Arc::as_ptr(
        &self.tlas,
      ))
    }
  }
}

fn update_mode(value: Option<String>) -> CanvasAccelerationStructureUpdateMode {
  match value.as_deref() {
    Some("prefer-update") => CanvasAccelerationStructureUpdateMode::PreferUpdate,
    _ => CanvasAccelerationStructureUpdateMode::Build,
  }
}

fn flag_bits(object: &Unknown, name: &std::ffi::CStr) -> u32 {
  number(object, name).map_or(0, |n| n.max(0.) as u32)
}

pub(crate) fn create_blas(device: *const CanvasGPUDevice, descriptor: &Unknown) -> Result<g_p_u_blas> {
  if !is_object(descriptor) {
    return Err(type_error("createBlas needs a descriptor"));
  }
  let sizes: Vec<CanvasBlasTriangleGeometrySize> = array_field(descriptor, c"geometries")
    .unwrap_or_default()
    .iter()
    .filter(|g| is_object(g))
    .map(|geometry| CanvasBlasTriangleGeometrySize {
      vertex_format: vertex_format(field(geometry, c"vertexFormat"))
        .unwrap_or(CanvasVertexFormat::Float32x3),
      vertex_count: number(geometry, c"vertexCount").map_or(0, |n| n.max(0.) as u32),
      index_format: match string(geometry, c"indexFormat").as_deref() {
        Some("uint16") => CanvasOptionalIndexFormat::Some(CanvasIndexFormat::Uint16),
        Some("uint32") => CanvasOptionalIndexFormat::Some(CanvasIndexFormat::Uint32),
        _ => CanvasOptionalIndexFormat::None,
      },
      index_count: number(geometry, c"indexCount").map_or(0, |n| n.max(0.) as u32),
      flags: flag_bits(geometry, c"flags"),
    })
    .collect();
  let label = label(descriptor);
  let desc = CanvasCreateBlasDescriptor {
    label: c_str(&label),
    flags: flag_bits(descriptor, c"flags"),
    update_mode: update_mode(string(descriptor, c"updateMode")),
    geometries: sizes.as_ptr(),
    geometries_size: sizes.len(),
  };
  let blas = unsafe {
    canvas_c::webgpu::gpu_acceleration_structure::canvas_native_webgpu_device_create_blas(
      device, &desc,
    )
  };
  if blas.is_null() {
    return Err(type_error("createBlas failed"));
  }
  Ok(g_p_u_blas {
    blas: unsafe { Arc::from_raw(blas) },
  })
}

pub(crate) fn create_tlas(device: *const CanvasGPUDevice, descriptor: &Unknown) -> Result<g_p_u_tlas> {
  if !is_object(descriptor) {
    return Err(type_error("createTlas needs a descriptor"));
  }
  let label = label(descriptor);
  let desc = CanvasCreateTlasDescriptor {
    label: c_str(&label),
    max_instances: number(descriptor, c"maxInstances").map_or(0, |n| n.max(0.) as u32),
    flags: flag_bits(descriptor, c"flags"),
    update_mode: update_mode(string(descriptor, c"updateMode")),
  };
  let tlas = unsafe {
    canvas_c::webgpu::gpu_acceleration_structure::canvas_native_webgpu_device_create_tlas(
      device, &desc,
    )
  };
  if tlas.is_null() {
    return Err(type_error("createTlas failed"));
  }
  Ok(g_p_u_tlas {
    tlas: unsafe { Arc::from_raw(tlas) },
  })
}

fn buffer_ptr(object: &Unknown, name: &std::ffi::CStr) -> *const canvas_c::webgpu::gpu_buffer::CanvasGPUBuffer {
  class::<g_p_u_buffer>(object, name).map_or(std::ptr::null(), |b| Arc::as_ptr(&b.buffer))
}

pub(crate) fn build_acceleration_structures(
  encoder: *const canvas_c::webgpu::gpu_command_encoder::CanvasGPUCommandEncoder,
  blas_entries: Option<Unknown>,
  tlases: Option<Unknown>,
) {
  let entries = blas_entries.as_ref().and_then(array).unwrap_or_default();
  let mut geometries: Vec<Vec<CanvasBlasTriangleGeometry>> = Vec::with_capacity(entries.len());
  let mut blases: Vec<*const CanvasGPUBlas> = Vec::with_capacity(entries.len());
  for entry in entries.iter().filter(|e| is_object(e)) {
    blases.push(class::<g_p_u_blas>(entry, c"blas").map_or(std::ptr::null(), |b| Arc::as_ptr(&b.blas)));
    geometries.push(
      array_field(entry, c"geometries")
        .unwrap_or_default()
        .iter()
        .filter(|g| is_object(g))
        .map(|g| CanvasBlasTriangleGeometry {
          vertex_buffer: buffer_ptr(g, c"vertexBuffer"),
          first_vertex: number(g, c"firstVertex").map_or(0, |n| n.max(0.) as u32),
          vertex_stride: number(g, c"vertexStride").map_or(12, |n| n.max(0.) as u64),
          index_buffer: buffer_ptr(g, c"indexBuffer"),
          first_index: number(g, c"firstIndex").map_or(0, |n| n.max(0.) as u32),
          transform_buffer: buffer_ptr(g, c"transformBuffer"),
          transform_buffer_offset: number(g, c"transformBufferOffset").map_or(0, |n| n.max(0.) as u64),
        })
        .collect(),
    );
  }
  let build_entries: Vec<CanvasBlasBuildEntry> = blases
    .iter()
    .zip(&geometries)
    .map(|(blas, geometries)| CanvasBlasBuildEntry {
      blas: *blas,
      geometries: geometries.as_ptr(),
      geometries_size: geometries.len(),
    })
    .collect();
  let tlases: Vec<*const CanvasGPUTlas> = tlases
    .as_ref()
    .and_then(array)
    .unwrap_or_default()
    .iter()
    .map(|t| downcast::<g_p_u_tlas>(t).map_or(std::ptr::null(), |t| Arc::as_ptr(&t.tlas)))
    .collect();
  unsafe {
    canvas_c::webgpu::gpu_acceleration_structure::canvas_native_webgpu_command_encoder_build_acceleration_structures(
      encoder,
      build_entries.as_ptr(),
      build_entries.len(),
      tlases.as_ptr(),
      tlases.len(),
    )
  }
}
