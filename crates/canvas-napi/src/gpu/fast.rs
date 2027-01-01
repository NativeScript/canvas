//! The WebGPU part of `crate::fast`: what a renderer calls for every draw. Each mirrors the napi-rs
//! member it replaces.

use std::ffi::CStr;
use std::ptr;
use std::sync::Arc;

use canvas_c::webgpu::enums::CanvasIndexFormat;
use canvas_c::webgpu::gpu_compute_pass_encoder as compute_pass;
use canvas_c::webgpu::gpu_queue as queue;
use canvas_c::webgpu::gpu_render_bundle_encoder as bundle;
use canvas_c::webgpu::gpu_render_pass_encoder as pass;
use napi::bindgen_prelude::{FromNapiValue, Unknown};
use napi::sys;

use crate::fast::{call_info, illegal_invocation, num, tracked, uint, unwrap, Member};
use crate::gpu::bind_group::g_p_u_bind_group;
use crate::gpu::buffer::g_p_u_buffer;
use crate::gpu::compute_pass_encoder::g_p_u_compute_pass_encoder;
use crate::gpu::compute_pipeline::g_p_u_compute_pipeline;
use crate::gpu::parse::{dynamic_offsets, index_format};
use crate::gpu::queue::g_p_u_queue;
use crate::gpu::render_bundle_encoder::g_p_u_render_bundle_encoder;
use crate::gpu::render_pass_encoder::g_p_u_render_pass_encoder;
use crate::gpu::render_pipeline::g_p_u_render_pipeline;
use crate::module::JsBytes;

const OK: sys::napi_status = sys::Status::napi_ok;

tracked!(
  g_p_u_bind_group => checked,
  g_p_u_buffer => checked,
  g_p_u_compute_pass_encoder => checked,
  g_p_u_compute_pipeline => checked,
  g_p_u_queue => checked,
  g_p_u_render_bundle_encoder => checked,
  g_p_u_render_pass_encoder => checked,
  g_p_u_render_pipeline => checked,
);

type Callback = unsafe extern "C" fn(sys::napi_env, sys::napi_callback_info) -> sys::napi_value;
type Args = [sys::napi_value];

unsafe fn nullish(env: sys::napi_env, value: sys::napi_value) -> bool {
  let mut kind = sys::ValueType::napi_undefined;
  unsafe { sys::napi_typeof(env, value, &mut kind) };
  kind == sys::ValueType::napi_undefined || kind == sys::ValueType::napi_null
}

unsafe fn uint_or(env: sys::napi_env, value: sys::napi_value, default: u32) -> u32 {
  let mut out = 0;
  if unsafe { sys::napi_get_value_uint32(env, value, &mut out) } == OK {
    return out;
  }
  if unsafe { nullish(env, value) } {
    default
  } else {
    unsafe { uint(env, value) }
  }
}

/// A buffer range argument, -1 (canvas-c's default) when absent or negative.
unsafe fn range(env: sys::napi_env, value: sys::napi_value) -> i64 {
  let mut out = 0.;
  if unsafe { sys::napi_get_value_double(env, value, &mut out) } != OK {
    if unsafe { nullish(env, value) } {
      return -1;
    }
    out = unsafe { num(env, value) };
  }
  if out >= 0. {
    out as i64
  } else {
    -1
  }
}

unsafe fn type_error(env: sys::napi_env, message: &CStr) {
  unsafe { sys::napi_throw_type_error(env, ptr::null(), message.as_ptr()) };
}

/// `setBindGroup`'s group and dynamic offsets. Read before the encoder's pointer is taken, as an
/// array of offsets can have getters.
unsafe fn bind_group(
  env: sys::napi_env,
  a: &Args,
) -> Option<(
  *const canvas_c::webgpu::gpu_bind_group::CanvasGPUBindGroup,
  Vec<u32>,
)> {
  let offsets = if unsafe { nullish(env, a[2]) } {
    Vec::new()
  } else {
    let number = |value| {
      let mut out = 0.;
      (unsafe { sys::napi_get_value_double(env, value, &mut out) } == OK).then_some(out)
    };
    let data = unsafe { Unknown::from_napi_value(env, a[2]) }.ok()?;
    match dynamic_offsets(Some(&data), number(a[3]), number(a[4])) {
      Ok(offsets) => offsets,
      Err(error) => {
        unsafe { napi::JsError::from(error).throw_into(env) };
        return None;
      }
    }
  };
  let group = unsafe { unwrap::<g_p_u_bind_group>(env, a[1]) }
    .map_or(ptr::null(), |group| Arc::as_ptr(unsafe { &(*group).group }));
  Some((group, offsets))
}

unsafe fn format(env: sys::napi_env, value: sys::napi_value) -> CanvasIndexFormat {
  let mut out = 0;
  if unsafe { sys::napi_get_value_uint32(env, value, &mut out) } == OK {
    return if out == 0 {
      CanvasIndexFormat::Uint16
    } else {
      CanvasIndexFormat::Uint32
    };
  }
  unsafe { Unknown::from_napi_value(env, value) }
    .map_or(CanvasIndexFormat::Uint32, |value| index_format(&value))
}

/// A method on a `$class` with `$n` arguments. `$this()` is its canvas-c pointer: take it after the
/// arguments, as coercing one can run JS that releases the object.
macro_rules! method {
  ($class:ty, $pointer:expr, $n:literal, |$env:ident, $this:ident, $a:ident| $body:expr) => {{
    unsafe extern "C" fn call(
      $env: sys::napi_env,
      info: sys::napi_callback_info,
    ) -> sys::napi_value {
      let (this, $a) = unsafe { call_info::<$n>($env, info) };
      let Some($this) = (unsafe { unwrap::<$class>($env, this) }) else {
        return unsafe { illegal_invocation($env) };
      };
      let $this = || $pointer(unsafe { &*$this });
      #[allow(unused_unsafe)]
      unsafe {
        $body
      }
      ptr::null_mut()
    }
    call as Callback
  }};
}

/// What a render pass and a render bundle encoder share.
macro_rules! draws {
  ($class:ty, $pointer:expr, $set_pipeline:path, $set_bind_group:path, $set_vertex_buffer:path, $set_index_buffer:path, $draw:path, $draw_indexed:path) => {
    [
      Member::Method(
        c"setPipeline",
        method!($class, $pointer, 1, |env, this, a| {
          match unwrap::<g_p_u_render_pipeline>(env, a[0]) {
            Some(pipeline) => $set_pipeline(this(), Arc::as_ptr(&(*pipeline).pipeline)),
            None => type_error(
              env,
              c"Failed to execute 'setPipeline': parameter 1 is not of type 'GPURenderPipeline'.",
            ),
          }
        }),
      ),
      Member::Method(
        c"setBindGroup",
        method!($class, $pointer, 5, |env, this, a| {
          if let Some((group, offsets)) = bind_group(env, &a) {
            let index = uint(env, a[0]);
            $set_bind_group(
              this(),
              index,
              group,
              offsets.as_ptr(),
              offsets.len(),
              0,
              offsets.len(),
            );
          }
        }),
      ),
      Member::Method(
        c"setVertexBuffer",
        method!($class, $pointer, 4, |env, this, a| {
          if let Some(buffer) = unwrap::<g_p_u_buffer>(env, a[1]) {
            let (slot, offset, size) = (uint(env, a[0]), range(env, a[2]), range(env, a[3]));
            $set_vertex_buffer(this(), slot, Arc::as_ptr(&(*buffer).buffer), offset, size);
          }
        }),
      ),
      Member::Method(
        c"setIndexBuffer",
        method!($class, $pointer, 4, |env, this, a| {
          match unwrap::<g_p_u_buffer>(env, a[0]) {
            Some(buffer) => {
              let (format, offset, size) = (format(env, a[1]), range(env, a[2]), range(env, a[3]));
              $set_index_buffer(this(), Arc::as_ptr(&(*buffer).buffer), format, offset, size)
            }
            None => type_error(
              env,
              c"Failed to execute 'setIndexBuffer': parameter 1 is not of type 'GPUBuffer'.",
            ),
          }
        }),
      ),
      Member::Method(
        c"draw",
        method!($class, $pointer, 4, |env, this, a| {
          let (vertices, instances) = (uint(env, a[0]), uint_or(env, a[1], 1));
          let (first_vertex, first_instance) = (uint_or(env, a[2], 0), uint_or(env, a[3], 0));
          $draw(this(), vertices, instances, first_vertex, first_instance)
        }),
      ),
      Member::Method(
        c"drawIndexed",
        method!($class, $pointer, 5, |env, this, a| {
          let (indices, instances, first_index) = (
            uint(env, a[0]),
            uint_or(env, a[1], 1),
            uint_or(env, a[2], 0),
          );
          let (base_vertex, first_instance) = (crate::fast::int(env, a[3]), uint_or(env, a[4], 0));
          $draw_indexed(
            this(),
            indices,
            instances,
            first_index,
            base_vertex,
            first_instance,
          )
        }),
      ),
    ]
  };
}

const RENDER: &[Member] = &draws!(
  g_p_u_render_pass_encoder,
  |this: &g_p_u_render_pass_encoder| this.encoder.ptr(),
  pass::canvas_native_webgpu_render_pass_encoder_set_pipeline,
  pass::canvas_native_webgpu_render_pass_encoder_set_bind_group,
  pass::canvas_native_webgpu_render_pass_encoder_set_vertex_buffer,
  pass::canvas_native_webgpu_render_pass_encoder_set_index_buffer,
  pass::canvas_native_webgpu_render_pass_encoder_draw,
  pass::canvas_native_webgpu_render_pass_encoder_draw_indexed
);

const RENDER_ONLY: &[Member] = &[
  Member::Method(
    c"setViewport",
    method!(
      g_p_u_render_pass_encoder,
      |this: &g_p_u_render_pass_encoder| this.encoder.ptr(),
      6,
      |env, this, a| {
        let [x, y, width, height, min, max] = a.map(|value| num(env, value) as f32);
        pass::canvas_native_webgpu_render_pass_encoder_set_viewport(
          this(),
          x,
          y,
          width,
          height,
          min,
          max,
        )
      }
    ),
  ),
  Member::Method(
    c"end",
    method!(
      g_p_u_render_pass_encoder,
      |this: &g_p_u_render_pass_encoder| this.encoder.ptr(),
      0,
      |_env, this, _a| { pass::canvas_native_webgpu_render_pass_encoder_end(this()) }
    ),
  ),
  Member::Method(
    c"destroy",
    method!(
      g_p_u_render_pass_encoder,
      |this: &g_p_u_render_pass_encoder| this.encoder.release(),
      0,
      |_env, this, _a| this()
    ),
  ),
];

const BUNDLE: &[Member] = &draws!(
  g_p_u_render_bundle_encoder,
  |this: &g_p_u_render_bundle_encoder| Arc::as_ptr(&this.encoder),
  bundle::canvas_native_webgpu_render_bundle_encoder_set_pipeline,
  bundle::canvas_native_webgpu_render_bundle_encoder_set_bind_group,
  bundle::canvas_native_webgpu_render_bundle_encoder_set_vertex_buffer,
  bundle::canvas_native_webgpu_render_bundle_encoder_set_index_buffer,
  bundle::canvas_native_webgpu_render_bundle_encoder_draw,
  bundle::canvas_native_webgpu_render_bundle_encoder_draw_indexed
);

const COMPUTE: &[Member] = &[
  Member::Method(
    c"setPipeline",
    method!(
      g_p_u_compute_pass_encoder,
      |this: &g_p_u_compute_pass_encoder| this.encoder.ptr(),
      1,
      |env, this, a| {
        match unwrap::<g_p_u_compute_pipeline>(env, a[0]) {
          Some(pipeline) => compute_pass::canvas_native_webgpu_compute_pass_encoder_set_pipeline(
            this(),
            Arc::as_ptr(&(*pipeline).pipeline),
          ),
          None => type_error(
            env,
            c"Failed to execute 'setPipeline': parameter 1 is not of type 'GPUComputePipeline'.",
          ),
        }
      }
    ),
  ),
  Member::Method(
    c"setBindGroup",
    method!(
      g_p_u_compute_pass_encoder,
      |this: &g_p_u_compute_pass_encoder| this.encoder.ptr(),
      5,
      |env, this, a| {
        if let Some((group, offsets)) = bind_group(env, &a) {
          let index = uint(env, a[0]);
          compute_pass::canvas_native_webgpu_compute_pass_encoder_set_bind_group(
            this(),
            index,
            group,
            offsets.as_ptr(),
            offsets.len(),
            0,
            offsets.len(),
          );
        }
      }
    ),
  ),
  Member::Method(
    c"dispatchWorkgroups",
    method!(
      g_p_u_compute_pass_encoder,
      |this: &g_p_u_compute_pass_encoder| this.encoder.ptr(),
      3,
      |env, this, a| {
        let (x, y, z) = (
          uint(env, a[0]),
          uint_or(env, a[1], 1),
          uint_or(env, a[2], 1),
        );
        compute_pass::canvas_native_webgpu_compute_pass_encoder_dispatch_workgroups(this(), x, y, z)
      }
    ),
  ),
];

/// `writeBuffer(buffer, bufferOffset, data, dataOffset?, size?)`, in bytes.
const QUEUE: &[Member] = &[Member::Method(
  c"writeBuffer",
  method!(
    g_p_u_queue,
    |this: &g_p_u_queue| Arc::as_ptr(&this.queue),
    5,
    |env, this, a| {
      let Some(buffer) = unwrap::<g_p_u_buffer>(env, a[0]) else {
        type_error(
          env,
          c"Failed to execute 'writeBuffer' on 'GPUQueue': parameter 1 is not of type 'GPUBuffer'.",
        );
        return ptr::null_mut();
      };
      let (offset, start, size) = (
        range(env, a[1]).max(0) as u64,
        range(env, a[3]).max(0) as usize,
        range(env, a[4]),
      );
      // After the offsets: coercing one can run JS that detaches the data.
      let Ok(data) = JsBytes::from_napi_value(env, a[2]) else {
        type_error(env, c"Failed to execute 'writeBuffer' on 'GPUQueue': parameter 3 is not an ArrayBuffer or a view.");
        return ptr::null_mut();
      };
      let bytes = data.as_slice();
      let size = if size >= 0 {
        size as usize
      } else {
        bytes.len().saturating_sub(start)
      };
      if start.checked_add(size).is_none_or(|end| end > bytes.len()) {
        sys::napi_throw_error(
          env,
          ptr::null(),
          c"Failed to execute 'writeBuffer' on 'GPUQueue': the range is outside the data".as_ptr(),
        );
      } else if size > 0 {
        queue::canvas_native_webgpu_queue_write_buffer_size(
          this(),
          Arc::as_ptr(&(*buffer).buffer),
          offset,
          bytes.as_ptr(),
          bytes.len(),
          start,
          size,
        );
      }
    }
  ),
)];

pub(crate) const MEMBERS: &[(&CStr, &[Member])] = &[
  (c"GPURenderPassEncoder", RENDER),
  (c"GPURenderPassEncoder", RENDER_ONLY),
  (c"GPURenderBundleEncoder", BUNDLE),
  (c"GPUComputePassEncoder", COMPUTE),
  (c"GPUQueue", QUEUE),
];
