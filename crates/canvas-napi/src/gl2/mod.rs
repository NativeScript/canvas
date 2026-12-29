pub mod webgl_query;
pub mod webgl_sampler;
pub mod webgl_sync;
pub mod webgl_transform_feedback;
pub mod webgl_vertex_array_object;

use napi::*;
use napi_derive::napi;
use std::ops::Deref;

use crate::gl::*;
use crate::module::JsBytes;

use crate::gl2::webgl_query::WebGLQuery;
use crate::gl2::webgl_sampler::WebGLSampler;
use crate::gl2::webgl_sync::WebGLSync;
use crate::gl2::webgl_transform_feedback::WebGLTransformFeedback;
use crate::gl2::webgl_vertex_array_object::WebGLVertexArrayObject;
use napi::bindgen_prelude::Either8;
use napi::{Either, Env};

use crate::impl_webgl_context;

#[napi(custom_finalize)]
pub struct web_g_l_2_rendering_context {
  pub(crate) state: *mut WebGLState,
  pub(crate) invalidate_state: u32,
  pub(crate) frame: std::rc::Rc<crate::frame::FrameSlot>,
  pub(crate) continuous_render: std::cell::Cell<bool>,
  pub(crate) checked: crate::fast::Checked,
  pub(crate) recorder: crate::recorder::Recorder,
}

impl web_g_l_2_rendering_context {
  pub(crate) fn from_raw(state: *mut WebGLState) -> Self {
    Self {
      state,
      invalidate_state: 0,
      frame: crate::frame::FrameSlot::new(state as *mut std::ffi::c_void, crate::gl::present_webgl),
      continuous_render: std::cell::Cell::new(false),
      checked: Default::default(),
      recorder: Default::default(),
    }
  }
}

/// `CanvasModule.createWebGL2Context`: as `createWebGLContext`, for WebGL 2.
#[napi(js_name = "createWebGL2Context")]
pub fn create_web_g_l_2_context(
  options: napi::bindgen_prelude::Unknown,
  target: napi::bindgen_prelude::Unknown,
  height: Option<f64>,
) -> Option<web_g_l_2_rendering_context> {
  let state = crate::gl::resolve_webgl_state(2, &options, &target, height)?;
  Some(web_g_l_2_rendering_context::from_raw(state))
}

impl_webgl_context!(web_g_l_2_rendering_context);

impl ObjectFinalize for web_g_l_2_rendering_context {
  fn finalize(self, env: Env) -> napi::Result<()> {
    self.recorder.release(env.raw(), self.state);
    canvas_c::canvas_native_webgl_state_destroy(self.state);
    Ok(())
  }
}

#[napi]
impl web_g_l_2_rendering_context {
  #[napi(factory)]
  pub fn offscreen(
    Idl(width): Idl<i32>,
    Idl(height): Idl<i32>,
    Idl(alpha): Idl<bool>,
    Idl(antialias): Idl<bool>,
    Idl(depth): Idl<bool>,
    Idl(fail_if_major_performance_caveat): Idl<bool>,
    Idl(power_preference): Idl<i32>,
    Idl(premultiplied_alpha): Idl<bool>,
    Idl(preserve_drawing_buffer): Idl<bool>,
    Idl(stencil): Idl<bool>,
    Idl(desynchronized): Idl<bool>,
    Idl(xr_compatible): Idl<bool>,
    Idl(is_canvas): Idl<bool>,
  ) -> Result<Self> {
    let ret = canvas_c::canvas_native_webgl_create_no_window(
      width,
      height,
      2,
      alpha,
      antialias,
      depth,
      fail_if_major_performance_caveat,
      power_preference,
      premultiplied_alpha,
      preserve_drawing_buffer,
      stencil,
      desynchronized,
      xr_compatible,
      is_canvas,
    );

    if ret.is_null() {
      return Err(napi::Error::from_reason("Invalid parameter"));
    }

    Ok(web_g_l_2_rendering_context::from_raw(ret))
  }

  /* Transform feedback */

  #[napi]
  pub fn begin_query(&self, Idl(target): Idl<u32>, query: ClassInstance<WebGLQuery>) {
    canvas_c::canvas_native_webgl2_begin_query(target, query.0, self.state);
  }

  #[napi]
  pub fn begin_transform_feedback(&self, Idl(primitive_mode): Idl<u32>) {
    canvas_c::canvas_native_webgl2_begin_transform_feedback(primitive_mode, self.state);
  }

  #[napi]
  pub fn bind_buffer_base(&self, Idl(target): Idl<u32>, Idl(index): Idl<u32>, buffer: crate::gl::GLObject<WebGLBuffer>) {
    canvas_c::canvas_native_webgl2_bind_buffer_base(target, index, buffer.name(|b| b.0), self.state);
  }

  #[napi]
  pub fn bind_buffer_range(
    &self,
    Idl(target): Idl<u32>,
    Idl(index): Idl<u32>,
    buffer: crate::gl::GLObject<WebGLBuffer>,
    Idl(offset): Idl<i64>,
    Idl(size): Idl<i64>,
  ) {
    canvas_c::canvas_native_webgl2_bind_buffer_range(
      target,
      index,
      buffer.name(|b| b.0),
      offset as isize,
      size as isize,
      self.state,
    );
  }

  #[napi]
  pub fn bind_sampler(&self, Idl(unit): Idl<u32>, sampler: crate::gl::GLObject<WebGLSampler>) {
    canvas_c::canvas_native_webgl2_bind_sampler(unit, sampler.name(|s| s.0), self.state);
  }

  #[napi]
  pub fn bind_transform_feedback(&self, Idl(target): Idl<u32>, transform_feedback: crate::gl::GLObject<WebGLTransformFeedback>) {
    canvas_c::canvas_native_webgl2_bind_transform_feedback(
      target,
      transform_feedback.name(|t| t.0),
      self.state,
    );
  }

  #[napi]
  pub fn bind_vertex_array(&self, vertex_array: crate::gl::GLObject<WebGLVertexArrayObject>) {
    canvas_c::canvas_native_webgl2_bind_vertex_array(vertex_array.name(|v| v.0), self.state);
  }

  #[napi]
  pub fn blit_framebuffer(
    &self,
    Idl(src_x0): Idl<i32>,
    Idl(src_y0): Idl<i32>,
    Idl(src_x1): Idl<i32>,
    Idl(src_y1): Idl<i32>,
    Idl(dst_x0): Idl<i32>,
    Idl(dst_y0): Idl<i32>,
    Idl(dst_x1): Idl<i32>,
    Idl(dst_y1): Idl<i32>,
    Idl(mask): Idl<u32>,
    Idl(filter): Idl<u32>,
  ) {
    canvas_c::canvas_native_webgl2_blit_framebuffer(
      src_x0, src_y0, src_x1, src_y1, dst_x0, dst_y0, dst_x1, dst_y1, mask, filter, self.state,
    );
  }

  #[napi]
  pub fn clear_bufferfi(&self, Idl(buffer): Idl<u32>, Idl(drawbuffer): Idl<i32>, Idl(depth): Idl<f64>, Idl(stencil): Idl<i32>) {
    canvas_c::canvas_native_webgl2_clear_bufferfi(
      buffer,
      drawbuffer,
      depth as f32,
      stencil,
      self.state,
    );
  }

  #[napi]
  pub fn clear_bufferfv(
    &self,
    Idl(buffer): Idl<u32>,
    Idl(drawbuffer): Idl<i32>,
    values: Either<Seq<f64>, Float32Array>,
  ) {
    match values {
      Either::A(array) => {
        let array = array.into_iter().map(|v| v as f32).collect::<Vec<_>>();
        canvas_c::canvas_native_webgl2_clear_bufferfv(
          buffer,
          drawbuffer,
          array.as_ptr(),
          array.len(),
          self.state,
        )
      }
      Either::B(value) => canvas_c::canvas_native_webgl2_clear_bufferfv(
        buffer,
        drawbuffer,
        value.as_ptr(),
        value.len(),
        self.state,
      ),
    }
  }

  #[napi]
  pub fn clear_bufferiv(&self, Idl(buffer): Idl<u32>, Idl(drawbuffer): Idl<i32>, values: Either<Seq<i32>, Int32Array>) {
    match values {
      Either::A(array) => canvas_c::canvas_native_webgl2_clear_bufferiv(
        buffer,
        drawbuffer,
        array.as_ptr(),
        array.len(),
        self.state,
      ),
      Either::B(value) => canvas_c::canvas_native_webgl2_clear_bufferiv(
        buffer,
        drawbuffer,
        value.as_ptr(),
        value.len(),
        self.state,
      ),
    }
  }

  #[napi]
  pub fn clear_bufferuiv(
    &self,
    Idl(buffer): Idl<u32>,
    Idl(drawbuffer): Idl<i32>,
    values: Either<Seq<u32>, Uint32Array>,
  ) {
    match values {
      Either::A(array) => canvas_c::canvas_native_webgl2_clear_bufferuiv(
        buffer,
        drawbuffer,
        array.as_ptr(),
        array.len(),
        self.state,
      ),
      Either::B(value) => canvas_c::canvas_native_webgl2_clear_bufferuiv(
        buffer,
        drawbuffer,
        value.as_ptr(),
        value.len(),
        self.state,
      ),
    }
  }

  #[napi]
  pub fn client_wait_sync(&self, sync: &WebGLSync, Idl(flags): Idl<u32>, Idl(timeout): Idl<i64>) -> u32 {
    canvas_c::canvas_native_webgl2_client_wait_sync(sync.0, flags, timeout as isize, self.state)
  }

  #[napi]
  pub fn compressed_tex_image_3_d(
    &self,
    Idl(target): Idl<u32>,
    Idl(level): Idl<i32>,
    Idl(internalformat): Idl<u32>,
    Idl(width): Idl<i32>,
    Idl(height): Idl<i32>,
    Idl(depth): Idl<i32>,
    Idl(border): Idl<i32>,
    image_size_or_src_data: Either<i32, JsBytes>,
    src_offset: Option<i64>,
    src_length_override: Option<i64>,
  ) {
    match image_size_or_src_data {
      Either::A(size) => canvas_c::canvas_native_webgl2_compressed_tex_image3d_none(
        target,
        level,
        internalformat,
        width,
        height,
        depth,
        border,
        size,
        src_offset.unwrap_or_default() as usize,
        self.state,
      ),
      Either::B(buffer) => canvas_c::canvas_native_webgl2_compressed_tex_image3d(
        target,
        level,
        internalformat,
        width,
        height,
        depth,
        border,
        buffer.as_slice().as_ptr(),
        buffer.as_slice().len(),
        src_offset.unwrap_or_default() as usize * buffer.element_size(),
        src_length_override.unwrap_or_default() as usize * buffer.element_size(),
        self.state,
      ),
    }
  }

  #[napi]
  pub fn compressed_tex_sub_image_3_d(
    &self,
    Idl(target): Idl<u32>,
    Idl(level): Idl<i32>,
    Idl(xoffset): Idl<i32>,
    Idl(yoffset): Idl<i32>,
    Idl(zoffset): Idl<i32>,
    Idl(width): Idl<i32>,
    Idl(height): Idl<i32>,
    Idl(depth): Idl<i32>,
    Idl(format): Idl<u32>,
    image_size_or_src_data: Either<i32, JsBytes>,
    src_offset: Option<i64>,
    src_length_override: Option<i64>,
  ) {
    match image_size_or_src_data {
      Either::A(size) => canvas_c::canvas_native_webgl2_compressed_tex_sub_image3d_none(
        target,
        level,
        xoffset,
        yoffset,
        zoffset,
        width,
        height,
        depth,
        format,
        size,
        src_offset.unwrap_or_default() as usize,
        self.state,
      ),
      Either::B(buffer) => canvas_c::canvas_native_webgl2_compressed_tex_sub_image3d(
        target,
        level,
        xoffset,
        yoffset,
        zoffset,
        width,
        height,
        depth,
        format,
        buffer.as_slice().as_ptr(),
        buffer.as_slice().len(),
        src_offset.unwrap_or_default() as usize * buffer.element_size(),
        src_length_override.unwrap_or_default() as usize * buffer.element_size(),
        self.state,
      ),
    }
  }

  /* Transform feedback */

  /* Framebuffers and renderbuffers */

  #[napi]
  pub fn copy_buffer_sub_data(
    &self,
    Idl(read_target): Idl<u32>,
    Idl(write_target): Idl<u32>,
    Idl(read_offset): Idl<i64>,
    Idl(write_offset): Idl<i64>,
    Idl(size): Idl<i64>,
  ) {
    canvas_c::canvas_native_webgl2_copy_buffer_sub_data(
      read_target,
      write_target,
      read_offset as isize,
      write_offset as isize,
      size as isize,
      self.state,
    )
  }

  #[napi]
  pub fn copy_tex_sub_image_3_d(
    &self,
    Idl(target): Idl<u32>,
    Idl(level): Idl<i32>,
    Idl(xoffset): Idl<i32>,
    Idl(yoffset): Idl<i32>,
    Idl(zoffset): Idl<i32>,
    Idl(x): Idl<i32>,
    Idl(y): Idl<i32>,
    Idl(width): Idl<i32>,
    Idl(height): Idl<i32>,
  ) {
    canvas_c::canvas_native_webgl2_copy_tex_sub_image3d(
      target, level, xoffset, yoffset, zoffset, x, y, width, height, self.state,
    );
  }

  #[napi]
  pub fn create_query(&self) -> Option<WebGLQuery> {
    let id = canvas_c::canvas_native_webgl2_create_query(self.state);
    (id != 0).then_some(WebGLQuery(id))
  }

  #[napi]
  pub fn create_sampler(&self) -> Option<WebGLSampler> {
    let id = canvas_c::canvas_native_webgl2_create_sampler(self.state);
    (id != 0).then_some(WebGLSampler(id))
  }

  #[napi]
  pub fn create_transform_feedback(&self) -> Option<WebGLTransformFeedback> {
    let id = canvas_c::canvas_native_webgl2_create_transform_feedback(self.state);
    (id != 0).then_some(WebGLTransformFeedback(id))
  }

  #[napi]
  pub fn create_vertex_array(&self) -> Option<WebGLVertexArrayObject> {
    let id = canvas_c::canvas_native_webgl2_create_vertex_array(self.state);
    (id != 0).then(|| WebGLVertexArrayObject::new(id))
  }

  #[napi]
  pub fn delete_query(&self, query: ClassInstance<WebGLQuery>) {
    canvas_c::canvas_native_webgl2_delete_query_with_query(query.0, self.state);
  }

  #[napi]
  pub fn delete_sampler(&self, sampler: &WebGLSampler) {
    canvas_c::canvas_native_webgl2_delete_sampler_with_sampler(sampler.0, self.state);
  }

  #[napi]
  pub fn delete_sync(&self, sync: &WebGLSync) {
    canvas_c::canvas_native_webgl2_delete_sync_with_sync(sync.0, self.state);
  }

  #[napi]
  pub fn delete_transform_feedback(
    &self,
    transform_feedback: ClassInstance<WebGLTransformFeedback>,
  ) {
    canvas_c::canvas_native_webgl2_delete_transform_feedback(transform_feedback.0, self.state);
  }

  #[napi]
  pub fn delete_vertex_array(&self, vertex_array: &WebGLVertexArrayObject) {
    canvas_c::canvas_native_webgl2_delete_vertex_array_with_vertex_array(
      vertex_array.0,
      self.state,
    );
  }

  #[napi]
  pub fn draw_arrays_instanced(&mut self, Idl(mode): Idl<u32>, Idl(first): Idl<i32>, Idl(count): Idl<i32>, Idl(instance_count): Idl<i32>) {
    canvas_c::canvas_native_webgl2_draw_arrays_instanced(
      mode,
      first,
      count,
      instance_count,
      self.state,
    );

    self.update_invalidate_state();
  }

  #[napi]
  pub fn draw_buffers(&self, buffers: Vec<u32>) {
    canvas_c::canvas_native_webgl2_draw_buffers(buffers.as_ptr(), buffers.len(), self.state)
  }

  #[napi(
    ts_args_type = "mode: number, count: number, type: number, offset: number, instanceCount: number"
  )]
  pub fn draw_elements_instanced(
    &mut self,
    Idl(mode): Idl<u32>,
    Idl(count): Idl<i32>,
    Idl(type_): Idl<u32>,
    Idl(offset): Idl<i64>,
    Idl(instance_count): Idl<i32>,
  ) {
    canvas_c::canvas_native_webgl2_draw_elements_instanced(
      mode,
      count,
      type_,
      offset as isize,
      instance_count,
      self.state,
    );

    self.update_invalidate_state();
  }

  #[napi(
    ts_args_type = "mode: number, start: number,end: number, count: number, type: number, offset: number"
  )]
  pub fn draw_range_elements(
    &mut self,
    Idl(mode): Idl<u32>,
    Idl(start): Idl<u32>,
    Idl(end): Idl<u32>,
    Idl(count): Idl<i32>,
    Idl(type_): Idl<u32>,
    Idl(offset): Idl<i64>,
  ) {
    canvas_c::canvas_native_webgl2_draw_range_elements(
      mode,
      start,
      end,
      count,
      type_,
      offset as isize,
      self.state,
    );

    self.update_invalidate_state();
  }

  #[napi]
  pub fn end_query(&self, Idl(target): Idl<u32>) {
    canvas_c::canvas_native_webgl2_end_query(target, self.state);
  }

  #[napi]
  pub fn end_transform_feedback(&self) {
    canvas_c::canvas_native_webgl2_end_transform_feedback(self.state);
  }

  #[napi]
  pub fn fence_sync(&self, Idl(condition): Idl<u32>, Idl(flags): Idl<u32>) -> Option<WebGLSync> {
    let sync = canvas_c::canvas_native_webgl2_fence_sync(condition, flags, self.state);
    (!sync.is_null()).then_some(WebGLSync(sync))
  }

  #[napi]
  pub fn framebuffer_texture_layer(
    &self,
    Idl(target): Idl<u32>,
    Idl(attachment): Idl<u32>,
    texture: crate::gl::GLObject<WebGLTexture>,
    Idl(level): Idl<i32>,
    Idl(layer): Idl<i32>,
  ) {
    canvas_c::canvas_native_webgl2_framebuffer_texture_layer(
      target, attachment, texture.name(|t| t.0), level, layer, self.state,
    )
  }

  /* Framebuffers and renderbuffers */

  /* Uniforms */

  #[napi]
  pub fn get_active_uniform_block_name(
    &self,
    program: ClassInstance<WebGLProgram>,
    Idl(uniform_block_index): Idl<u32>,
  ) -> Option<String> {
    let state = unsafe { &mut *self.state };

    state.call_sync(|state| {
      Some(
        canvas_webgl::webgl2::canvas_native_webgl2_get_active_uniform_block_name(
          program.0,
          uniform_block_index,
          state,
        ),
      )
    })
  }

  #[napi]
  pub fn get_active_uniform_block_parameter<'env>(
    &self,
    env: &'env Env,
    program: ClassInstance<WebGLProgram>,
    Idl(uniform_block_index): Idl<u32>,
    Idl(pname): Idl<u32>,
  ) -> Result<Unknown<'env>> {
    if canvas_c::canvas_native_webgl_get_is_context_lost(self.state) {
      return Null.to_js(env);
    }
    let result = canvas_c::canvas_native_webgl2_get_active_uniform_block_parameter(
      program.0,
      uniform_block_index,
      pname,
      self.state,
    );

    match pname {
      gl_bindings::UNIFORM_BLOCK_BINDING
      | gl_bindings::UNIFORM_BLOCK_DATA_SIZE
      | gl_bindings::UNIFORM_BLOCK_ACTIVE_UNIFORMS => {
        let ret = canvas_c::canvas_native_webgl_result_get_i32(result);
        canvas_c::canvas_native_webgl_WebGLResult_destroy(result);
        (ret).to_js(env)
      }
      gl_bindings::UNIFORM_BLOCK_ACTIVE_UNIFORM_INDICES => unsafe {
        let ret = canvas_c::canvas_native_webgl_result_into_u32_array(result);

        if ret.is_null() {
          return Null.to_js(env);
        }

        let ret = *Box::from_raw(ret);
        let mut ret = ret.into_vec();

        Uint32Array::new(ret).to_js(env)
      },
      gl_bindings::UNIFORM_BLOCK_REFERENCED_BY_VERTEX_SHADER
      | gl_bindings::UNIFORM_BLOCK_REFERENCED_BY_FRAGMENT_SHADER => {
        let ret = canvas_c::canvas_native_webgl_result_get_bool(result);
        canvas_c::canvas_native_webgl_WebGLResult_destroy(result);
        (ret).to_js(env)
      }
      _ => {
        canvas_c::canvas_native_webgl_WebGLResult_destroy(result);
        Null.to_js(env)
      }
    }
  }

  #[napi]
  pub fn get_active_uniforms<'env>(
    &self,
    env: &'env Env,
    program: ClassInstance<WebGLProgram>,
    uniform_indices: Vec<u32>,
    Idl(pname): Idl<u32>,
  ) -> Result<Unknown<'env>> {
    if canvas_c::canvas_native_webgl_get_is_context_lost(self.state) {
      return Null.to_js(env);
    }
    let result = canvas_c::canvas_native_webgl2_get_active_uniforms(
      program.0,
      uniform_indices.as_ptr(),
      uniform_indices.len(),
      pname,
      self.state,
    );

    match pname {
      gl_bindings::UNIFORM_TYPE | gl_bindings::UNIFORM_SIZE => unsafe {
        let ret = canvas_c::canvas_native_webgl_result_into_u32_array(result);

        if ret.is_null() {
          return Null.to_js(env);
        }

        let ret = *Box::from_raw(ret);
        let mut ret = ret.into_vec();

        Uint32Array::new(ret).to_js(env)
      },
      gl_bindings::UNIFORM_BLOCK_INDEX
      | gl_bindings::UNIFORM_OFFSET
      | gl_bindings::UNIFORM_ARRAY_STRIDE
      | gl_bindings::UNIFORM_MATRIX_STRIDE => unsafe {
        let ret = canvas_c::canvas_native_webgl_result_into_i32_array(result);

        if ret.is_null() {
          return Null.to_js(env);
        }

        let ret = *Box::from_raw(ret);
        let mut ret = ret.into_vec();

        Int32Array::new(ret).to_js(env)
      },
      gl_bindings::UNIFORM_IS_ROW_MAJOR => {
        let ret = canvas_c::canvas_native_webgl_result_into_bool_array(result);

        if ret.is_null() {
          return Null.to_js(env);
        }

        let ret = unsafe { *Box::from_raw(ret) };
        let mut ret = ret.into_vec();
        ret.to_js(env)
      }
      _ => {
        canvas_c::canvas_native_webgl_WebGLResult_destroy(result);
        Null.to_js(env)
      }
    }
  }

  #[napi]
  pub fn get_buffer_sub_data(
    &self,
    Idl(target): Idl<u32>,
    Idl(src_byte_offset): Idl<i64>,
    mut dst_data: Buffer,
    dst_offset: Option<i64>,
    length: Option<i64>,
  ) {
    canvas_c::canvas_native_webgl2_get_buffer_sub_data(
      target,
      src_byte_offset as isize,
      dst_data.as_mut_ptr(),
      dst_data.len(),
      dst_offset.unwrap_or_default() as usize,
      length.unwrap_or_default() as usize,
      self.state,
    )
  }

  #[napi]
  pub fn get_frag_data_location(
    &self,
    program: ClassInstance<WebGLProgram>,
    name: String,
  ) -> i32 {
    // -1 for a name that is not an output, as WebGL 2 specifies.
    let state = unsafe { &mut *self.state };
    state.call_sync_or(-1, |state| {
      canvas_webgl::webgl2::canvas_native_webgl2_get_frag_data_location(
        program.0,
        name.as_str(),
        state,
      )
    })
  }

  #[napi]
  pub fn get_indexed_parameter<'env>(&self, env: &'env Env, Idl(target): Idl<u32>, Idl(index): Idl<u32>) -> Result<Unknown<'env>> {
    let state = unsafe { &mut *self.state };
    let Some(ret) = state.call_sync(|state| {
      Some(canvas_webgl::webgl2::canvas_native_webgl2_get_indexed_parameter(target, index, state))
    }) else {
      return Null.to_js(env);
    };

    if ret.get_is_buffer() {
      WebGLBuffer::new(ret.get_buffer_value() as u32)
        .to_js(env)
    } else {
      (ret.get_value() as i64).to_js(env)
    }
  }

  #[napi]
  pub fn get_internalformat_parameter<'env>(
    &self,
    env: &'env Env,
    Idl(target): Idl<u32>,
    Idl(internalformat): Idl<u32>,
    Idl(pname): Idl<u32>,
  ) -> Result<Unknown<'env>> {
    if canvas_c::canvas_native_webgl_get_is_context_lost(self.state) {
      return Null.to_js(env);
    }
    match internalformat {
      gl_bindings::RGB
      | gl_bindings::RGBA
      | gl_bindings::R8UI
      | gl_bindings::R8I
      | gl_bindings::R16UI
      | gl_bindings::R16I
      | gl_bindings::R32UI
      | gl_bindings::R32I
      | gl_bindings::RG8UI
      | gl_bindings::RG8I
      | gl_bindings::RG16UI
      | gl_bindings::RG16I
      | gl_bindings::RG32UI
      | gl_bindings::RG32I
      | gl_bindings::RGBA8UI
      | gl_bindings::RGBA8I
      | gl_bindings::RGB10_A2UI
      | gl_bindings::RGBA16UI
      | gl_bindings::RGBA16I
      | gl_bindings::RGBA32UI
      | gl_bindings::RGBA32I => {
        return Int32Array::new(vec![]).to_js(env)
      }

      gl_bindings::R8
      | gl_bindings::RG8
      | gl_bindings::RGB565
      | gl_bindings::RGBA8
      | gl_bindings::SRGB8_ALPHA8
      | gl_bindings::RGB5_A1
      | gl_bindings::RGBA4
      | gl_bindings::RGB10_A2
      | gl_bindings::DEPTH_COMPONENT16
      | gl_bindings::DEPTH_COMPONENT24
      | gl_bindings::DEPTH_COMPONENT32F
      | gl_bindings::DEPTH24_STENCIL8
      | gl_bindings::DEPTH32F_STENCIL8
      | gl_bindings::STENCIL_INDEX8 => {}
      gl_bindings::R16F
      | gl_bindings::RG16F
      | gl_bindings::R32F
      | gl_bindings::RG32F
      | gl_bindings::RGBA32F
      | gl_bindings::R11F_G11F_B10F => {}

      _ => return Null.to_js(env),
    }

    let result = canvas_c::canvas_native_webgl2_get_internalformat_parameter(
      target,
      internalformat,
      pname,
      self.state,
    );

    if pname == gl_bindings::SAMPLES {
      let ret = canvas_c::canvas_native_webgl_result_into_i32_array(result);

      if ret.is_null() {
        return Null.to_js(env);
      }

      let ret = unsafe { *Box::from_raw(ret) };
      let mut ret = ret.into_vec();

      return Int32Array::new(ret).to_js(env);
    }

    canvas_c::canvas_native_webgl_WebGLResult_destroy(result);

    Null.to_js(env)
  }

  #[napi]
  pub fn get_query_parameter<'env>(
    &self,
    env: &'env Env,
    query: ClassInstance<WebGLQuery>,
    Idl(pname): Idl<u32>,
  ) -> Result<Unknown<'env>> {
    if canvas_c::canvas_native_webgl_get_is_context_lost(self.state) {
      return Null.to_js(env);
    }
    let result = canvas_c::canvas_native_webgl2_get_query_parameter(query.0, pname, self.state);

    match pname {
      gl_bindings::QUERY_RESULT => {
        let ret = canvas_c::canvas_native_webgl_result_get_f64(result);

        canvas_c::canvas_native_webgl_WebGLResult_destroy(result);

        (ret).to_js(env)
      }
      gl_bindings::QUERY_RESULT_AVAILABLE => {
        let ret = canvas_c::canvas_native_webgl_result_get_bool(result);

        canvas_c::canvas_native_webgl_WebGLResult_destroy(result);

        (ret).to_js(env)
      }
      _ => Null.to_js(env),
    }
  }

  #[napi]
  pub fn get_parameter<'env>(&self, env: &'env Env, Idl(pname): Idl<u32>) -> Result<Unknown<'env>> {
    if canvas_c::canvas_native_webgl_get_is_context_lost(self.state) {
      return Null.to_js(env);
    }
    let result = canvas_c::canvas_native_webgl2_get_parameter(pname, self.state);
    match pname {
      gl_bindings::COPY_READ_BUFFER_BINDING | gl_bindings::COPY_WRITE_BUFFER_BINDING => {
        let ret = canvas_c::canvas_native_webgl_result_get_i32(result);
        canvas_c::canvas_native_webgl_WebGLResult_destroy(result);
        WebGLBuffer::new(ret as u32)
          .to_js(env)
      }
      gl_bindings::DRAW_FRAMEBUFFER_BINDING => {
        let ret = canvas_c::canvas_native_webgl_result_get_i32(result);
        canvas_c::canvas_native_webgl_WebGLResult_destroy(result);
        web_g_l_framebuffer { buffer: ret as u32 }
          .to_js(env)
      }
      // WebGL 2 pnames: the WebGL 1 table get_parameter_inner uses returns null for them.
      gl_bindings::MAX_3D_TEXTURE_SIZE
      | 0x0D32 // MAX_CLIP_DISTANCES_WEBGL
      | 0x82F9 // MAX_CULL_DISTANCES_WEBGL
      | 0x82FA // MAX_COMBINED_CLIP_AND_CULL_DISTANCES_WEBGL
      | gl_bindings::MAX_ARRAY_TEXTURE_LAYERS
      | gl_bindings::MAX_COLOR_ATTACHMENTS
      | gl_bindings::MAX_COMBINED_UNIFORM_BLOCKS
      | gl_bindings::MAX_DRAW_BUFFERS
      | gl_bindings::MAX_ELEMENTS_INDICES
      | gl_bindings::MAX_ELEMENTS_VERTICES
      | gl_bindings::MAX_FRAGMENT_INPUT_COMPONENTS
      | gl_bindings::MAX_FRAGMENT_UNIFORM_BLOCKS
      | gl_bindings::MAX_FRAGMENT_UNIFORM_COMPONENTS
      | gl_bindings::MAX_PROGRAM_TEXEL_OFFSET
      | gl_bindings::MAX_SAMPLES
      | gl_bindings::MAX_TRANSFORM_FEEDBACK_INTERLEAVED_COMPONENTS
      | gl_bindings::MAX_TRANSFORM_FEEDBACK_SEPARATE_ATTRIBS
      | gl_bindings::MAX_TRANSFORM_FEEDBACK_SEPARATE_COMPONENTS
      | gl_bindings::MAX_UNIFORM_BUFFER_BINDINGS
      | gl_bindings::MAX_VARYING_COMPONENTS
      | gl_bindings::MAX_VERTEX_OUTPUT_COMPONENTS
      | gl_bindings::MAX_VERTEX_UNIFORM_BLOCKS
      | gl_bindings::MAX_VERTEX_UNIFORM_COMPONENTS
      | gl_bindings::MIN_PROGRAM_TEXEL_OFFSET
      | gl_bindings::PACK_ROW_LENGTH
      | gl_bindings::PACK_SKIP_PIXELS
      | gl_bindings::PACK_SKIP_ROWS
      | gl_bindings::READ_BUFFER
      | gl_bindings::UNIFORM_BUFFER_OFFSET_ALIGNMENT
      | gl_bindings::UNPACK_IMAGE_HEIGHT
      | gl_bindings::UNPACK_ROW_LENGTH
      | gl_bindings::UNPACK_SKIP_IMAGES
      | gl_bindings::UNPACK_SKIP_PIXELS
      | gl_bindings::UNPACK_SKIP_ROWS => {
        let ret = canvas_c::canvas_native_webgl_result_get_i32(result);
        canvas_c::canvas_native_webgl_WebGLResult_destroy(result);
        ret.to_js(env)
      }
      0x9247 // MAX_CLIENT_WAIT_TIMEOUT_WEBGL
      | gl_bindings::MAX_COMBINED_FRAGMENT_UNIFORM_COMPONENTS
      | gl_bindings::MAX_COMBINED_VERTEX_UNIFORM_COMPONENTS
      | gl_bindings::MAX_ELEMENT_INDEX
      | gl_bindings::MAX_SERVER_WAIT_TIMEOUT
      | gl_bindings::MAX_TEXTURE_LOD_BIAS
      | gl_bindings::MAX_UNIFORM_BLOCK_SIZE => {
        let ret = canvas_c::canvas_native_webgl_result_get_f32(result);
        canvas_c::canvas_native_webgl_WebGLResult_destroy(result);
        (ret as f64).to_js(env)
      }
      gl_bindings::RASTERIZER_DISCARD
      | gl_bindings::TRANSFORM_FEEDBACK_ACTIVE
      | gl_bindings::TRANSFORM_FEEDBACK_PAUSED => {
        let ret = canvas_c::canvas_native_webgl_result_get_bool(result);
        canvas_c::canvas_native_webgl_WebGLResult_destroy(result);
        ret.to_js(env)
      }
      _ => {
        // get_parameter_inner reads the value itself.
        canvas_c::canvas_native_webgl_WebGLResult_destroy(result);
        get_parameter_inner(self.state, env, pname)
      }
    }
  }

  #[napi]
  pub fn get_query<'env>(&self, env: &'env Env, Idl(target): Idl<u32>, Idl(pname): Idl<u32>) -> Result<Unknown<'env>> {
    if canvas_c::canvas_native_webgl_get_is_context_lost(self.state) {
      return Null.to_js(env);
    }
    let result = canvas_c::canvas_native_webgl2_get_query(target, pname, self.state);
    if pname == gl_bindings::CURRENT_QUERY {
      let ret = canvas_c::canvas_native_webgl_result_get_i32(result);
      canvas_c::canvas_native_webgl_WebGLResult_destroy(result);
      return WebGLQuery(ret as u32)
        .to_js(env);
    }
    // QUERY_COUNTER_BITS_EXT
    if pname == 0x8864 {
      let ret = canvas_c::canvas_native_webgl_result_get_i32(result);
      canvas_c::canvas_native_webgl_WebGLResult_destroy(result);
      return ret.to_js(env);
    }

    canvas_c::canvas_native_webgl_WebGLResult_destroy(result);
    Null.to_js(env)
  }

  #[napi]
  pub fn get_sampler_parameter<'env>(
    &self,
    env: &'env Env,
    sampler: &WebGLSampler,
    Idl(pname): Idl<u32>,
  ) -> Result<Unknown<'env>> {
    if canvas_c::canvas_native_webgl_get_is_context_lost(self.state) {
      return Null.to_js(env);
    }
    let result = canvas_c::canvas_native_webgl2_get_sampler_parameter(sampler.0, pname, self.state);
    match pname {
      gl_bindings::TEXTURE_MAX_LOD | gl_bindings::TEXTURE_MIN_LOD => {
        let ret = canvas_c::canvas_native_webgl_result_get_f32(result);
        canvas_c::canvas_native_webgl_WebGLResult_destroy(result);
        (ret as f64).to_js(env)
      }
      gl_bindings::TEXTURE_COMPARE_FUNC
      | gl_bindings::TEXTURE_COMPARE_MODE
      | gl_bindings::TEXTURE_MAG_FILTER
      | gl_bindings::TEXTURE_MIN_FILTER
      | gl_bindings::TEXTURE_WRAP_R
      | gl_bindings::TEXTURE_WRAP_S
      | gl_bindings::TEXTURE_WRAP_T => {
        let ret = canvas_c::canvas_native_webgl_result_get_i32(result);
        canvas_c::canvas_native_webgl_WebGLResult_destroy(result);
        (ret).to_js(env)
      }
      _ => Null.to_js(env),
    }
  }

  #[napi]
  pub fn get_sync_parameter<'env>(&self, env: &'env Env, sync: &WebGLSync, Idl(pname): Idl<u32>) -> Result<Unknown<'env>> {
    if canvas_c::canvas_native_webgl_get_is_context_lost(self.state) {
      return Null.to_js(env);
    }
    let result = canvas_c::canvas_native_webgl2_get_sync_parameter(sync.0, pname, self.state);
    match pname {
      gl_bindings::OBJECT_TYPE
      | gl_bindings::SYNC_STATUS
      | gl_bindings::SYNC_CONDITION
      | gl_bindings::SYNC_FLAGS => {
        let ret = canvas_c::canvas_native_webgl_result_get_i32(result);
        canvas_c::canvas_native_webgl_WebGLResult_destroy(result);
        (ret).to_js(env)
      }
      _ => Null.to_js(env),
    }
  }

  #[napi]
  pub fn get_transform_feedback_varying(
    &self,
    program: ClassInstance<WebGLProgram>,
    Idl(index): Idl<u32>,
  ) -> Option<web_g_l_active_info> {
    let result =
      canvas_c::canvas_native_webgl2_get_transform_feedback_varying(program.0, index, self.state);
    if result.is_null() {
      return None;
    }
    if canvas_c::canvas_native_webgl_active_info_get_is_empty(result) {
      canvas_c::canvas_native_webgl_active_info_destroy(result);
      return None;
    }
    Some(web_g_l_active_info(result))
  }

  #[napi]
  pub fn get_uniform_block_index(
    &self,
    program: ClassInstance<WebGLProgram>,
    uniform_block_name: String,
  ) -> u32 {
    let state = unsafe { &mut *self.state };
    state.call_sync_or(gl_bindings::INVALID_INDEX, |state| {
      canvas_webgl::webgl2::canvas_native_webgl2_get_uniform_block_index(
        program.0,
        uniform_block_name.as_str(),
        state,
      )
    })
  }

  #[napi]
  pub fn get_uniform_indices(
    &self,
    program: &WebGLProgram,
    uniform_names: Vec<String>,
  ) -> Option<Vec<u32>> {
    let state = unsafe { &mut *self.state };
    state.call_sync(|state| {
      Some(
        canvas_webgl::webgl2::canvas_native_webgl2_get_uniform_indices(
          program.0,
          uniform_names.deref(),
          state,
        ),
      )
    })
  }

  #[napi]
  pub fn invalidate_framebuffer(&self, Idl(target): Idl<u32>, attachments: Vec<u32>) {
    let state = unsafe { &mut *self.state };
    state.call_sync(|state| {
      canvas_webgl::webgl2::canvas_native_webgl2_invalidate_framebuffer(
        target,
        attachments.as_slice(),
        state,
      )
    })
  }

  #[napi]
  pub fn invalidate_sub_framebuffer(
    &self,
    Idl(target): Idl<u32>,
    attachments: Vec<u32>,
    Idl(x): Idl<i32>,
    Idl(y): Idl<i32>,
    Idl(width): Idl<i32>,
    Idl(height): Idl<i32>,
  ) {
    let state = unsafe { &mut *self.state };
    state.call_sync(|state| {
      canvas_webgl::webgl2::canvas_native_webgl2_invalidate_sub_framebuffer(
        target,
        attachments.as_slice(),
        x,
        y,
        width,
        height,
        state,
      )
    })
  }

  #[napi]
  pub fn is_query(&self, query: &WebGLQuery) -> bool {
    canvas_c::canvas_native_webgl2_is_query(query.0, self.state)
  }

  #[napi]
  pub fn is_sampler(&self, sampler: ClassInstance<WebGLSampler>) -> bool {
    canvas_c::canvas_native_webgl2_is_sampler(sampler.0, self.state)
  }

  #[napi]
  pub fn is_sync(&self, sync: &WebGLSync) -> bool {
    canvas_c::canvas_native_webgl2_is_sync(sync.0, self.state)
  }

  #[napi]
  pub fn is_transform_feedback(&self, transform_feedback: &WebGLTransformFeedback) -> bool {
    canvas_c::canvas_native_webgl2_is_transform_feedback(transform_feedback.0, self.state)
  }

  #[napi]
  pub fn is_vertex_array(&self, vertex_array: crate::gl::GLObject<WebGLVertexArrayObject>) -> bool {
    canvas_c::canvas_native_webgl2_is_vertex_array(vertex_array.name(|v| v.0), self.state)
  }

  #[napi]
  pub fn pause_transform_feedback(&self) {
    canvas_c::canvas_native_webgl2_pause_transform_feedback(self.state)
  }

  #[napi]
  pub fn read_buffer(&self, Idl(src): Idl<u32>) {
    canvas_c::canvas_native_webgl2_read_buffer(src, self.state)
  }

  #[napi]
  pub fn renderbuffer_storage_multisample(
    &self,
    Idl(target): Idl<u32>,
    Idl(samples): Idl<i32>,
    Idl(internal_format): Idl<u32>,
    Idl(width): Idl<i32>,
    Idl(height): Idl<i32>,
  ) {
    canvas_c::canvas_native_webgl2_renderbuffer_storage_multisample(
      target,
      samples,
      internal_format,
      width,
      height,
      self.state,
    )
  }

  #[napi]
  pub fn resume_transform_feedback(&self) {
    canvas_c::canvas_native_webgl2_resume_transform_feedback(self.state)
  }

  #[napi]
  pub fn sampler_parameterf(&self, sampler: ClassInstance<WebGLSampler>, Idl(pname): Idl<u32>, Idl(param): Idl<f64>) {
    canvas_c::canvas_native_webgl2_sampler_parameterf(sampler.0, pname, param as f32, self.state)
  }

  /* Uniforms */

  /* Sync objects */

  #[napi]
  pub fn sampler_parameteri(&self, sampler: ClassInstance<WebGLSampler>, Idl(pname): Idl<u32>, Idl(param): Idl<i32>) {
    canvas_c::canvas_native_webgl2_sampler_parameteri(sampler.0, pname, param, self.state)
  }

  #[napi]
  pub fn tex_image_3_d(
    &self,
    Idl(target): Idl<u32>,
    Idl(level): Idl<i32>,
    Idl(internalformat): Idl<i32>,
    Idl(width): Idl<i32>,
    Idl(height): Idl<i32>,
    Idl(depth): Idl<i32>,
    Idl(border): Idl<i32>,
    Idl(format): Idl<u32>,
    Idl(type_): Idl<u32>,
    offset_or_source_or_src_data: Option<Either8<
      i64,
      Buffer,
      &crate::c2d::CanvasRenderingContext2D,
      &web_g_l_rendering_context,
      &web_g_l_2_rendering_context,
      &crate::image_bitmap::ImageBitmap,
      &crate::image_asset::ImageAsset,
      &crate::gpu::context::g_p_u_canvas_context,
    >>,
    src_offset: Option<i64>,
  ) {
    let Some(offset_or_source_or_src_data) = offset_or_source_or_src_data else {
      // null passed — allocate storage without initialising pixel data
      canvas_c::canvas_native_webgl2_tex_image3d_none(
        target,
        level,
        internalformat,
        width,
        height,
        depth,
        border,
        format,
        type_,
        0,
        self.state,
      );
      return;
    };
    match offset_or_source_or_src_data {
      Either8::A(offset) => canvas_c::canvas_native_webgl2_tex_image3d_none(
        target,
        level,
        internalformat,
        width,
        height,
        depth,
        border,
        format,
        type_,
        offset as usize,
        self.state,
      ),
      Either8::B(buffer) => canvas_c::canvas_native_webgl2_tex_image3d_offset(
        target,
        level,
        internalformat,
        width,
        height,
        depth,
        border,
        format,
        type_,
        buffer.as_ptr(),
        buffer.len(),
        src_offset.unwrap_or_default() as usize,
        self.state,
      ),
      Either8::C(c2d) => {
        c2d.flush_pending();
        canvas_c::canvas_native_webgl2_tex_image3d_canvas2d(
          target,
          level,
          internalformat,
          width,
          height,
          depth,
          border,
          format,
          type_,
          c2d.context,
          self.state,
        )
      }
      Either8::D(gl) => canvas_c::canvas_native_webgl2_tex_image3d_webgl(
        target,
        level,
        internalformat,
        width,
        height,
        depth,
        border,
        format,
        type_,
        gl.state,
        self.state,
      ),
      Either8::E(gl2) => canvas_c::canvas_native_webgl2_tex_image3d_webgl(
        target,
        level,
        internalformat,
        width,
        height,
        depth,
        border,
        format,
        type_,
        gl2.state,
        self.state,
      ),
      Either8::F(bitmap) => canvas_c::canvas_native_webgl2_tex_image3d_asset(
        target, level, internalformat, width, height, depth, border, format, type_, &bitmap.asset,
        self.state,
      ),
      Either8::G(asset) => canvas_c::canvas_native_webgl2_tex_image3d_asset(
        target, level, internalformat, width, height, depth, border, format, type_, &asset.asset,
        self.state,
      ),
      Either8::H(gpu) => {
        if let Some(snapshot) = crate::image_asset::snapshot_webgpu(gpu.context) {
          canvas_c::canvas_native_webgl2_tex_image3d_asset(
            target, level, internalformat, width, height, depth, border, format, type_, &snapshot,
            self.state,
          )
        }
      }
    }
  }

  #[napi]
  pub fn tex_storage_2_d(
    &self,
    Idl(target): Idl<u32>,
    Idl(levels): Idl<i32>,
    Idl(internalformat): Idl<u32>,
    Idl(width): Idl<i32>,
    Idl(height): Idl<i32>,
  ) {
    canvas_c::canvas_native_webgl2_tex_storage2d(
      target,
      levels,
      internalformat,
      width,
      height,
      self.state,
    )
  }

  #[napi]
  pub fn tex_storage_3_d(
    &self,
    Idl(target): Idl<u32>,
    Idl(levels): Idl<i32>,
    Idl(internalformat): Idl<u32>,
    Idl(width): Idl<i32>,
    Idl(height): Idl<i32>,
    Idl(depth): Idl<i32>,
  ) {
    canvas_c::canvas_native_webgl2_tex_storage3d(
      target,
      levels,
      internalformat,
      width,
      height,
      depth,
      self.state,
    )
  }

  #[napi]
  pub fn tex_sub_image_3_d(
    &self,
    Idl(target): Idl<u32>,
    Idl(level): Idl<i32>,
    Idl(xoffset): Idl<i32>,
    Idl(yoffset): Idl<i32>,
    Idl(zoffset): Idl<i32>,
    Idl(width): Idl<i32>,
    Idl(height): Idl<i32>,
    Idl(depth): Idl<i32>,
    Idl(format): Idl<u32>,
    Idl(type_): Idl<u32>,
    src_data: Either8<
      i64,
      Buffer,
      &crate::c2d::CanvasRenderingContext2D,
      &web_g_l_rendering_context,
      &web_g_l_2_rendering_context,
      &crate::image_bitmap::ImageBitmap,
      &crate::image_asset::ImageAsset,
      &crate::gpu::context::g_p_u_canvas_context,
    >,
    src_offset: Option<u32>,
  ) {
    match src_data {
      Either8::A(offset) => canvas_c::canvas_native_webgl2_tex_sub_image3d_none(
        target,
        level,
        xoffset,
        yoffset,
        zoffset,
        width,
        height,
        depth,
        format,
        type_,
        offset as usize,
        self.state,
      ),
      Either8::B(buffer) => canvas_c::canvas_native_webgl2_tex_sub_image3d_offset(
        target,
        level,
        xoffset,
        yoffset,
        zoffset,
        width,
        height,
        depth,
        format,
        type_,
        buffer.as_ptr(),
        buffer.len(),
        src_offset.unwrap_or_default() as usize,
        self.state,
      ),
      Either8::C(c2d) => {
        c2d.flush_pending();
        canvas_c::canvas_native_webgl2_tex_sub_image3d_canvas2d(
          target,
          level,
          xoffset,
          yoffset,
          zoffset,
          width,
          height,
          depth,
          format,
          type_,
          c2d.context,
          self.state,
        )
      }
      Either8::D(gl) => canvas_c::canvas_native_webgl2_tex_sub_image3d_webgl(
        target, level, xoffset, yoffset, zoffset, width, height, depth, format, type_, gl.state,
        self.state,
      ),
      Either8::E(gl2) => canvas_c::canvas_native_webgl2_tex_sub_image3d_webgl(
        target, level, xoffset, yoffset, zoffset, width, height, depth, format, type_, gl2.state,
        self.state,
      ),
      Either8::F(bitmap) => canvas_c::canvas_native_webgl2_tex_sub_image3d_asset(
        target, level, xoffset, yoffset, zoffset, width, height, depth, format, type_, &bitmap.asset,
        self.state,
      ),
      Either8::G(asset) => canvas_c::canvas_native_webgl2_tex_sub_image3d_asset(
        target, level, xoffset, yoffset, zoffset, width, height, depth, format, type_, &asset.asset,
        self.state,
      ),
      Either8::H(gpu) => {
        if let Some(snapshot) = crate::image_asset::snapshot_webgpu(gpu.context) {
          canvas_c::canvas_native_webgl2_tex_sub_image3d_asset(
            target, level, xoffset, yoffset, zoffset, width, height, depth, format, type_, &snapshot,
            self.state,
          )
        }
      }
    }
  }

  #[napi]
  pub fn transform_feedback_varyings(
    &self,
    program: &WebGLProgram,
    varyings: Vec<String>,
    Idl(buffer_mode): Idl<u32>,
  ) {
    let state = unsafe { &mut *self.state };
    state.call_sync(|state| {
      canvas_webgl::webgl2::canvas_native_webgl2_transform_feedback_varyings(
        program.0,
        varyings.deref(),
        buffer_mode,
        state,
      )
    })
  }

  #[napi(js_name = "uniform1ui")]
  pub fn uniform1ui(&self, location: Option<ClassInstance<WebGLUniformLocation>>, Idl(v0): Idl<u32>) {
    let Some(location) = location else { return };
    canvas_c::canvas_native_webgl2_uniform1ui(location.0, v0, self.state)
  }

  #[napi(js_name = "uniform1uiv")]
  pub fn uniform1uiv(&self, location: Option<ClassInstance<WebGLUniformLocation>>, data: Either<Seq<u32>, Uint32Array>) {
    let Some(location) = location else { return };
    match data {
      Either::A(array) => canvas_c::canvas_native_webgl2_uniform1uiv(
        location.0,
        array.as_ptr(),
        array.len(),
        self.state,
      ),
      Either::B(buffer) => canvas_c::canvas_native_webgl2_uniform1uiv(
        location.0,
        buffer.as_ptr(),
        buffer.len(),
        self.state,
      ),
    }
  }

  #[napi(js_name = "uniform2ui")]
  pub fn uniform2ui(&self, location: Option<ClassInstance<WebGLUniformLocation>>, Idl(v0): Idl<u32>, Idl(v1): Idl<u32>) {
    let Some(location) = location else { return };
    canvas_c::canvas_native_webgl2_uniform2ui(location.0, v0, v1, self.state)
  }

  #[napi(js_name = "uniform2uiv")]
  pub fn uniform2uiv(&self, location: Option<ClassInstance<WebGLUniformLocation>>, data: Either<Seq<u32>, Uint32Array>) {
    let Some(location) = location else { return };
    match data {
      Either::A(array) => canvas_c::canvas_native_webgl2_uniform2uiv(
        location.0,
        array.as_ptr(),
        array.len(),
        self.state,
      ),
      Either::B(buffer) => canvas_c::canvas_native_webgl2_uniform2uiv(
        location.0,
        buffer.as_ptr(),
        buffer.len(),
        self.state,
      ),
    }
  }

  /* Sync objects */

  /* Miscellaneous constants */

  #[napi(js_name = "uniform3ui")]
  pub fn uniform3ui(&self, location: Option<ClassInstance<WebGLUniformLocation>>, Idl(v0): Idl<u32>, Idl(v1): Idl<u32>, Idl(v2): Idl<u32>) {
    let Some(location) = location else { return };
    canvas_c::canvas_native_webgl2_uniform3ui(location.0, v0, v1, v2, self.state)
  }

  #[napi(js_name = "uniform3uiv")]
  pub fn uniform3uiv(&self, location: Option<ClassInstance<WebGLUniformLocation>>, data: Either<Seq<u32>, Uint32Array>) {
    let Some(location) = location else { return };
    match data {
      Either::A(array) => canvas_c::canvas_native_webgl2_uniform3uiv(
        location.0,
        array.as_ptr(),
        array.len(),
        self.state,
      ),
      Either::B(buffer) => canvas_c::canvas_native_webgl2_uniform3uiv(
        location.0,
        buffer.as_ptr(),
        buffer.len(),
        self.state,
      ),
    }
  }

  #[napi(js_name = "uniform4ui")]
  pub fn uniform4ui(&self, location: Option<ClassInstance<WebGLUniformLocation>>, Idl(v0): Idl<u32>, Idl(v1): Idl<u32>, Idl(v2): Idl<u32>, Idl(v3): Idl<u32>) {
    let Some(location) = location else { return };
    canvas_c::canvas_native_webgl2_uniform4ui(location.0, v0, v1, v2, v3, self.state)
  }

  #[napi(js_name = "uniform4uiv")]
  pub fn uniform4uiv(&self, location: Option<ClassInstance<WebGLUniformLocation>>, data: Either<Seq<u32>, Uint32Array>) {
    let Some(location) = location else { return };
    match data {
      Either::A(array) => canvas_c::canvas_native_webgl2_uniform4uiv(
        location.0,
        array.as_ptr(),
        array.len(),
        self.state,
      ),
      Either::B(buffer) => canvas_c::canvas_native_webgl2_uniform4uiv(
        location.0,
        buffer.as_ptr(),
        buffer.len(),
        self.state,
      ),
    }
  }

  #[napi]
  pub fn uniform_block_binding(
    &self,
    program: &WebGLProgram,
    Idl(uniform_block_index): Idl<u32>,
    Idl(uniform_block_binding): Idl<u32>,
  ) {
    canvas_c::canvas_native_webgl2_uniform_block_binding(
      program.0,
      uniform_block_index,
      uniform_block_binding,
      self.state,
    )
  }

  #[napi(js_name = "uniformMatrix2x3fv")]
  pub fn uniform_matrix2x3fv(
    &self,
    location: Option<ClassInstance<WebGLUniformLocation>>,
    Idl(transpose): Idl<bool>,
    data: Float32Array,
  ) {
    let Some(location) = location else { return };
    canvas_c::canvas_native_webgl2_uniform_matrix2x3fv(
      location.0,
      transpose,
      data.as_ptr(),
      data.len(),
      self.state,
    )
  }

  #[napi(js_name = "uniformMatrix2x4fv")]
  pub fn uniform_matrix2x4fv(
    &self,
    location: Option<ClassInstance<WebGLUniformLocation>>,
    Idl(transpose): Idl<bool>,
    data: Float32Array,
  ) {
    let Some(location) = location else { return };
    canvas_c::canvas_native_webgl2_uniform_matrix2x4fv(
      location.0,
      transpose,
      data.as_ptr(),
      data.len(),
      self.state,
    )
  }

  #[napi(js_name = "uniformMatrix3x2fv")]
  pub fn uniform_matrix3x2fv(
    &self,
    location: Option<ClassInstance<WebGLUniformLocation>>,
    Idl(transpose): Idl<bool>,
    data: Float32Array,
  ) {
    let Some(location) = location else { return };
    canvas_c::canvas_native_webgl2_uniform_matrix3x2fv(
      location.0,
      transpose,
      data.as_ptr(),
      data.len(),
      self.state,
    )
  }

  #[napi(js_name = "uniformMatrix3x4fv")]
  pub fn uniform_matrix3x4fv(
    &self,
    location: Option<ClassInstance<WebGLUniformLocation>>,
    Idl(transpose): Idl<bool>,
    data: Float32Array,
  ) {
    let Some(location) = location else { return };
    canvas_c::canvas_native_webgl2_uniform_matrix3x4fv(
      location.0,
      transpose,
      data.as_ptr(),
      data.len(),
      self.state,
    )
  }

  #[napi(js_name = "uniformMatrix4x2fv")]
  pub fn uniform_matrix4x2fv(
    &self,
    location: Option<ClassInstance<WebGLUniformLocation>>,
    Idl(transpose): Idl<bool>,
    data: Float32Array,
  ) {
    let Some(location) = location else { return };
    canvas_c::canvas_native_webgl2_uniform_matrix4x2fv(
      location.0,
      transpose,
      data.as_ptr(),
      data.len(),
      self.state,
    )
  }

  #[napi(js_name = "uniformMatrix4x3fv")]
  pub fn uniform_matrix4x3fv(
    &self,
    location: Option<ClassInstance<WebGLUniformLocation>>,
    Idl(transpose): Idl<bool>,
    data: Float32Array,
  ) {
    let Some(location) = location else { return };
    canvas_c::canvas_native_webgl2_uniform_matrix4x3fv(
      location.0,
      transpose,
      data.as_ptr(),
      data.len(),
      self.state,
    )
  }

  #[napi(js_name = "vertexAttribIPointer", ts_args_type = "index: number, size: number, type: number, stride: number, offset: number")]
  pub fn vertex_attrib_i_pointer(&self, Idl(index): Idl<u32>, Idl(size): Idl<i32>, Idl(type_): Idl<u32>, Idl(stride): Idl<i32>, Idl(offset): Idl<i64>) {
    canvas_c::canvas_native_webgl2_vertex_attrib_i_pointer(index, size, type_, stride, offset as isize, self.state)
  }

  #[napi]
  pub fn vertex_attrib_divisor(&self, Idl(index): Idl<u32>, Idl(divisor): Idl<u32>) {
    canvas_c::canvas_native_webgl2_vertex_attrib_divisor(index, divisor, self.state)
  }

  #[napi(js_name = "vertexAttribI4i")]
  pub fn vertex_attrib_i4i(&self, Idl(index): Idl<u32>, Idl(v0): Idl<i32>, Idl(v1): Idl<i32>, Idl(v2): Idl<i32>, Idl(v3): Idl<i32>) {
    canvas_c::canvas_native_webgl2_vertex_attrib_i4i(index, v0, v1, v2, v3, self.state)
  }

  #[napi(js_name = "vertexAttribI4ui")]
  pub fn vertex_attrib_i4ui(&self, Idl(index): Idl<u32>, Idl(v0): Idl<u32>, Idl(v1): Idl<u32>, Idl(v2): Idl<u32>, Idl(v3): Idl<u32>) {
    canvas_c::canvas_native_webgl2_vertex_attrib_i4ui(index, v0, v1, v2, v3, self.state)
  }

  #[napi(js_name = "vertexAttribI4iv")]
  pub fn vertex_attrib_i4iv(&self, Idl(index): Idl<u32>, value: Either<Seq<i32>, Int32Array>) {
    match value {
      Either::A(array) => canvas_c::canvas_native_webgl2_vertex_attrib_i4iv(
        index,
        array.as_ptr(),
        array.len(),
        self.state,
      ),
      Either::B(buffer) => canvas_c::canvas_native_webgl2_vertex_attrib_i4iv(
        index,
        buffer.as_ptr(),
        buffer.len(),
        self.state,
      ),
    }
  }

  #[napi(js_name = "vertexAttribI4uiv")]
  pub fn vertex_attrib_i4uiv(&self, Idl(index): Idl<u32>, value: Either<Seq<u32>, Uint32Array>) {
    match value {
      Either::A(array) => canvas_c::canvas_native_webgl2_vertex_attrib_i4uiv(
        index,
        array.as_ptr(),
        array.len(),
        self.state,
      ),
      Either::B(buffer) => canvas_c::canvas_native_webgl2_vertex_attrib_i4uiv(
        index,
        buffer.as_ptr(),
        buffer.len(),
        self.state,
      ),
    }
  }

  /* Miscellaneous constants */
}

