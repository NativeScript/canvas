#[macro_export]
macro_rules! impl_webgl_context {
  ($struct_name:ident) => {
    use crate::webgl_context_imports;
    webgl_context_imports!();

    const UNPACK_FLIP_Y_WEBGL: u32 = 37440;
    const UNPACK_PREMULTIPLY_ALPHA_WEBGL: u32 = 37441;
    const UNPACK_COLOR_SPACE_CONVERSION_WEBGL: u32 = 37443;

    #[napi]
    impl $struct_name {

    pub fn update_invalidate_state(&mut self) {
        let state = self.invalidate_state();
        self.invalidate_state = state | InvalidateState::Pending as u32;
        // The host presents dirty contexts at the end of the frame (crate::frame).
        crate::frame::mark_dirty(&self.frame);
    }

    pub fn invalidate_state(&self) -> u32 {
        self.invalidate_state
    }

    pub fn set_invalidate_state(&mut self, state: u32) {
        self.invalidate_state = state;
    }


      #[napi]
      pub fn render_immediate(&self) {
        canvas_c::canvas_native_webgl_make_current_and_swap_buffers(self.state);
      }

          #[napi]
          pub fn render(&mut self) {
    let state = self.invalidate_state & InvalidateState::Pending as u32;
    if (state == InvalidateState::Pending as u32) {
      self.invalidate_state = InvalidateState::Invalidating as u32;
      canvas_c::canvas_native_webgl_make_current_and_swap_buffers(self.state);
      self.invalidate_state = InvalidateState::None as u32;
    }
  }


      /// Resizes and clears the drawing buffer of a context made without a view (`gl.canvas`).
      #[napi(js_name = "__resize")]
      pub fn resize(&self, width: i32, height: i32) {
        canvas_c::canvas_native_webgl_resize_offscreen(self.state, width, height);
      }

      #[napi(getter)]
      pub fn get_drawing_buffer_width(&self) -> i32 {
        canvas_c::canvas_native_webgl_state_get_drawing_buffer_width(self.state)
      }

      #[napi(getter)]
      pub fn get_drawing_buffer_height(&self) -> i32 {
        canvas_c::canvas_native_webgl_state_get_drawing_buffer_height(self.state)
      }

      #[napi]
      pub fn active_texture(&self, Idl(texture): Idl<u32>) {
        canvas_c::canvas_native_webgl_active_texture(texture, self.state);
      }

      #[napi]
      pub fn attach_shader(
        &self,
        program: ClassInstance<WebGLProgram>,
        shader: ClassInstance<WebGLShader>,
      ) {
        canvas_c::canvas_native_webgl_attach_shader(program.0, shader.0, self.state);
      }

      #[napi]
      pub fn bind_attrib_location(
        &self,
        program: ClassInstance<WebGLProgram>,
        Idl(index): Idl<u32>,
        name: JsString,
      ) -> Result<()> {
        let name = name.into_utf8()?;
        let name = name.as_str()?;
        let state = unsafe { &mut *self.state };
        unsafe {
          state.call_sync(|state| canvas_webgl::webgl::canvas_native_webgl_bind_attrib_location(
            program.0,
            index,
            name,
            state,
          ))
        }
        Ok(())
      }

      #[napi]
      pub fn bind_buffer(&self, Idl(target): Idl<u32>, buffer: crate::gl::GLObject<WebGLBuffer>) {
        canvas_c::canvas_native_webgl_bind_buffer(target, buffer.name(|b| b.0), self.state);
      }

      #[napi]
      pub fn bind_framebuffer(&self, Idl(target): Idl<u32>, framebuffer: crate::gl::GLObject<web_g_l_framebuffer>) {
       canvas_c::canvas_native_webgl_bind_frame_buffer(target, framebuffer.name(|f| f.buffer), self.state);
      }

      #[napi]
      pub fn bind_renderbuffer(&self, Idl(target): Idl<u32>, renderbuffer: crate::gl::GLObject<WebGLRenderbuffer>) {
        canvas_c::canvas_native_webgl_bind_render_buffer(target, renderbuffer.name(|r| r.0), self.state);
      }

      #[napi]
      pub fn bind_texture(&self, Idl(target): Idl<u32>, texture: crate::gl::GLObject<WebGLTexture>) {
        canvas_c::canvas_native_webgl_bind_texture(target, texture.name(|t| t.0), self.state);
      }

      #[napi]
      pub fn blend_color(&self, Idl(red): Idl<f64>, Idl(green): Idl<f64>, Idl(blue): Idl<f64>, Idl(alpha): Idl<f64>) {
        canvas_c::canvas_native_webgl_blend_color(
          red as f32,
          green as f32,
          blue as f32,
          alpha as f32,
          self.state,
        );
      }

      #[napi]
      pub fn blend_equation_separate(&self, Idl(mode_r_g_b): Idl<u32>, Idl(mode_alpha): Idl<u32>) {
        canvas_c::canvas_native_webgl_blend_equation_separate(mode_r_g_b, mode_alpha, self.state)
      }

      #[napi]
      pub fn blend_equation(&self, Idl(mode): Idl<u32>) {
        canvas_c::canvas_native_webgl_blend_equation(mode, self.state)
      }

      #[napi]
      pub fn blend_func_separate(
        &self,
        src_r_g_b: Option<u32>,
        dst_r_g_b: Option<u32>,
        src_alpha: Option<u32>,
        dst_alpha: Option<u32>,
      ) {
        let src_r_g_b = src_r_g_b.unwrap_or(1);
        let dst_r_g_b = dst_r_g_b.unwrap_or(0);
        let src_alpha = src_alpha.unwrap_or(1);
        let dst_alpha = dst_alpha.unwrap_or(0);
        canvas_c::canvas_native_webgl_blend_func_separate(
          src_r_g_b, dst_r_g_b, src_alpha, dst_alpha, self.state,
        );
      }

      #[napi]
      pub fn blend_func(&self, sfactor: Option<u32>, dfactor: Option<u32>) {
        let sfactor = sfactor.unwrap_or(1);
        let dfactor = dfactor.unwrap_or(0);
        canvas_c::canvas_native_webgl_blend_func(sfactor, dfactor, self.state);
      }

       #[napi]
  pub fn buffer_data(
    &self,
    Idl(target): Idl<u32>,
    size_or_src_data: Option<Either<i64, crate::module::JsBytes>>,
    usage: Option<u32>,
  ) {
    match (size_or_src_data, usage) {
      (Some(Either::A(size)), Some(usage)) => {
        canvas_c::canvas_native_webgl_buffer_data_none(target, size as isize, usage, self.state);
      }
      // bufferData(target, usage): an empty buffer.
      (Some(Either::A(usage)), None) => {
        canvas_c::canvas_native_webgl_buffer_data_none(target, 0, usage as u32, self.state);
      }
      // Any ArrayBuffer or view (Float32Array vertices, Uint16Array indices, ...), read in place.
      (Some(Either::B(src_data)), Some(usage)) => {
        let src_data = src_data.as_slice();
        canvas_c::canvas_native_webgl_buffer_data(target, src_data.as_ptr(), src_data.len(), usage, self.state);
      }
      (None, Some(usage)) => {
        canvas_c::canvas_native_webgl_buffer_data_none(target, 0, usage, self.state);
      }
      _ => {}
    }
  }


      #[napi]
      pub fn buffer_sub_data(&self, Idl(target): Idl<u32>, Idl(offset): Idl<i64>, src_data: crate::module::JsBytes) {
        let src_data = src_data.as_slice();
        canvas_c::canvas_native_webgl_buffer_sub_data(
          target,
          offset as isize,
          src_data.as_ptr(),
          src_data.len(),
          self.state,
        )
      }


       #[napi]
    pub fn check_framebuffer_status(&self, Idl(target): Idl<u32>) -> u32 {
        canvas_c::canvas_native_webgl_check_frame_buffer_status(target, self.state)
    }

    #[napi]
    pub fn clear_color(&self,
                       Idl(red): Idl<f64>,
                       Idl(green): Idl<f64>,
                       Idl(blue): Idl<f64>,
                       Idl(alpha): Idl<f64>) {
        canvas_c::canvas_native_webgl_clear_color(red as f32, green as f32, blue as f32, alpha as f32, self.state);
    }

    #[napi]
    pub fn clear_depth(&self, Idl(depth): Idl<f64>) {
        canvas_c::canvas_native_webgl_clear_depth(depth as f32, self.state);
    }

    #[napi]
    pub fn clear_stencil(&self, Idl(stencil): Idl<i32>) {
        canvas_c::canvas_native_webgl_clear_stencil(stencil, self.state);
    }

    #[napi]
    pub fn clear(&mut self, Idl(mask): Idl<u32>) {
        canvas_c::canvas_native_webgl_clear(mask, self.state);
              self.update_invalidate_state();
    }

    #[napi]
    pub fn color_mask(&self, Idl(red): Idl<bool>, Idl(green): Idl<bool>, Idl(blue): Idl<bool>, Idl(alpha): Idl<bool>) {
        canvas_c::canvas_native_webgl_color_mask(red, green, blue, alpha, self.state);
    }


    #[napi]
    pub fn commit(&self) {
        canvas_c::canvas_native_webgl_commit(self.state);
    }

    #[napi]
    pub fn compile_shader(&self, shader: ClassInstance<WebGLShader>) {
        canvas_c::canvas_native_webgl_compile_shader(shader.0, self.state);
    }

    #[napi]
    pub fn compressed_tex_image_2_d(&self, Idl(target): Idl<u32>, Idl(level): Idl<i32>, Idl(internalformat): Idl<u32>, Idl(width): Idl<i64>, Idl(height): Idl<i64>, Idl(border): Idl<i32>, pixels: crate::module::JsBytes) {
        let pixels = pixels.as_slice();
        canvas_c::canvas_native_webgl_compressed_tex_image2d(
            target, level, internalformat, width as i32, height as i32, border, pixels.as_ptr(), pixels.len(), self.state,
        )
    }

    #[napi]
    pub fn compressed_tex_sub_image_2_d(&self, Idl(target): Idl<u32>, Idl(level): Idl<i32>, Idl(xoffset): Idl<i64>, Idl(yoffset): Idl<i64>, Idl(width): Idl<f64>, Idl(height): Idl<f64>, Idl(format): Idl<u32>, pixels: crate::module::JsBytes) {
        let pixels = pixels.as_slice();
        canvas_c::canvas_native_webgl_compressed_tex_sub_image2d(
            target, level, xoffset as i32, yoffset as i32, width as i32, height as i32, format, pixels.as_ptr(), pixels.len(), self.state,
        )
    }

    #[napi]
    pub fn copy_tex_image_2_d(&self, Idl(target): Idl<u32>, Idl(level): Idl<i32>, Idl(internalformat): Idl<u32>, Idl(x): Idl<i64>, Idl(y): Idl<i64>, Idl(width): Idl<i64>, Idl(height): Idl<i64>, Idl(border): Idl<i32>) {
        canvas_c::canvas_native_webgl_copy_tex_image2d(
            target, level, internalformat, x as i32, y as i32, width as i32, height as i32, border, self.state,
        )
    }

    #[napi]
    pub fn copy_tex_sub_image_2_d(&self, Idl(target): Idl<u32>, Idl(level): Idl<i32>, Idl(xoffset): Idl<i64>, Idl(yoffset): Idl<i64>, Idl(x): Idl<i64>, Idl(y): Idl<i64>, Idl(width): Idl<i64>, Idl(height): Idl<i64>) {
        canvas_c::canvas_native_webgl_copy_tex_sub_image2d(
            target, level, xoffset as i32, yoffset as i32, x as i32, y as i32, width as i32, height as i32, self.state,
        )
    }

    #[napi]
    pub fn create_buffer(&self) -> Option<WebGLBuffer> {
        let id = canvas_c::canvas_native_webgl_create_buffer(self.state);
        (id != 0).then(|| WebGLBuffer::new(id))
    }

    #[napi]
    pub fn create_framebuffer(&self) -> Option<web_g_l_framebuffer> {
        let buffer = canvas_c::canvas_native_webgl_create_framebuffer(self.state);
        (buffer != 0).then_some(web_g_l_framebuffer { buffer })
    }

    #[napi]
    pub fn create_program(&self) -> Option<WebGLProgram> {
        let id = canvas_c::canvas_native_webgl_create_program(self.state);
        (id != 0).then(|| WebGLProgram::new(id))
    }
    #[napi]

    pub fn create_renderbuffer(&self) -> Option<WebGLRenderbuffer> {
        let id = canvas_c::canvas_native_webgl_create_renderbuffer(self.state);
        (id != 0).then(|| WebGLRenderbuffer(id))
    }

    #[napi(ts_args_type = "type: number")]
    pub fn create_shader(&self, Idl(type_): Idl<u32>) -> Option<WebGLShader> {
        let id = canvas_c::canvas_native_webgl_create_shader(type_, self.state);
        (id != 0).then_some(WebGLShader(id))
    }

    #[napi]
    pub fn create_texture(&self) -> Option<WebGLTexture> {
        let id = canvas_c::canvas_native_webgl_create_texture(self.state);
        (id != 0).then(|| WebGLTexture::new(id))
    }

    #[napi]
    pub fn cull_face(&self, Idl(mode): Idl<u32>) {
        canvas_c::canvas_native_webgl_cull_face(mode, self.state)
    }


    #[napi]
    pub fn delete_buffer(&self, buffer: &WebGLBuffer) {
        canvas_c::canvas_native_webgl_delete_buffer(buffer.0, self.state)
    }

    #[napi]
    pub fn delete_framebuffer(&self, frame_buffer: &web_g_l_framebuffer) {
        canvas_c::canvas_native_webgl_delete_framebuffer(frame_buffer.buffer, self.state)
    }

    #[napi]
    pub fn delete_program(&self, program: &WebGLProgram) {
        canvas_c::canvas_native_webgl_delete_program(program.0, self.state)
    }

    #[napi]
    pub fn delete_renderbuffer(&self, render_buffer: &WebGLRenderbuffer) {
        canvas_c::canvas_native_webgl_delete_renderbuffer(render_buffer.0, self.state)
    }

    #[napi]
    pub fn delete_shader(&self, shader: &WebGLShader) {
        canvas_c::canvas_native_webgl_delete_shader(shader.0, self.state)
    }

    #[napi]
    pub fn delete_texture(&self, texture: &WebGLTexture) {
        canvas_c::canvas_native_webgl_delete_texture(texture.0, self.state)
    }

    #[napi]
    pub fn depth_func(&self, Idl(func): Idl<u32>) {
        canvas_c::canvas_native_webgl_depth_func(func, self.state);
    }

    #[napi]
    pub fn depth_mask(&self, Idl(flag): Idl<bool>) {
        canvas_c::canvas_native_webgl_depth_mask(flag, self.state);
    }

    #[napi]
    pub fn depth_range(&self, Idl(z_near): Idl<f64>, Idl(z_far): Idl<f64>) {
        canvas_c::canvas_native_webgl_depth_range(z_near as f32, z_far as f32, self.state)
    }

    #[napi]
    pub fn detach_shader(&self, program: ClassInstance<WebGLProgram>, shader: ClassInstance<WebGLShader>) {
        canvas_c::canvas_native_webgl_detach_shader(program.0, shader.0, self.state)
    }

    #[napi]
    pub fn disable_vertex_attrib_array(&self, Idl(index): Idl<u32>) {
        canvas_c::canvas_native_webgl_disable_vertex_attrib_array(index, self.state);
    }

    #[napi]
    pub fn disable(&self, Idl(cap): Idl<u32>) {
        canvas_c::canvas_native_webgl_disable(cap, self.state);
    }

    #[napi]
    pub fn draw_arrays(&mut self, Idl(mode): Idl<u32>, Idl(first): Idl<i32>, Idl(count): Idl<i32>) {
        canvas_c::canvas_native_webgl_draw_arrays(mode, first, count, self.state);
               self.update_invalidate_state();
    }

    #[napi(ts_args_type = "mode: number, count: number, type: number, offset: number")]
    pub fn draw_elements(&mut self, Idl(mode): Idl<u32>, Idl(count): Idl<i32>, Idl(type_): Idl<u32>, Idl(offset): Idl<i64>) {
        canvas_c::canvas_native_webgl_draw_elements(mode, count, type_, offset as isize, self.state);
                 self.update_invalidate_state();
    }

    #[napi]
    pub fn enable_vertex_attrib_array(&self, Idl(index): Idl<u32>) {
        canvas_c::canvas_native_webgl_enable_vertex_attrib_array(index, self.state);
    }

    #[napi]
    pub fn enable(&self, Idl(cap): Idl<u32>) {
        canvas_c::canvas_native_webgl_enable(cap, self.state);
    }

    #[napi]
    pub fn finish(&self) {
        canvas_c::canvas_native_webgl_finish(self.state);
    }

    #[napi]
    pub fn flush(&self) {
        canvas_c::canvas_native_webgl_flush(self.state);
    }

    #[napi]
    pub fn framebuffer_renderbuffer(&self, Idl(target): Idl<u32>, Idl(attachment): Idl<u32>, Idl(renderbuffertarget): Idl<u32>, renderbuffer: crate::gl::GLObject<WebGLRenderbuffer>) {
        canvas_c::canvas_native_webgl_framebuffer_renderbuffer(target, attachment, renderbuffertarget, renderbuffer.name(|r| r.0), self.state)
    }

    #[napi]
    pub fn framebuffer_texture_2_d(&self, Idl(target): Idl<u32>, Idl(attachment): Idl<u32>, Idl(textarget): Idl<u32>, texture: crate::gl::GLObject<WebGLTexture>, Idl(level): Idl<i32>) {
        canvas_c::canvas_native_webgl_framebuffer_texture2d(
            target, attachment, textarget, texture.name(|t| t.0), level, self.state,
        )
    }

    #[napi]
    pub fn front_face(&self, Idl(mode): Idl<u32>) {
        canvas_c::canvas_native_webgl_front_face(mode, self.state)
    }

    #[napi]
    pub fn generate_mipmap(&self, Idl(target): Idl<u32>) {
        canvas_c::canvas_native_webgl_generate_mipmap(target, self.state);
    }


    #[napi]
    pub fn get_active_attrib(&self, program: ClassInstance<WebGLProgram>, Idl(index): Idl<u32>) -> Option<web_g_l_active_info> {
        let info = canvas_c::canvas_native_webgl_get_active_attrib(program.0, index, self.state);
        (!info.is_null()).then_some(web_g_l_active_info(info))
    }

    #[napi]
    pub fn get_active_uniform(&self, program: ClassInstance<WebGLProgram>, Idl(index): Idl<u32>) -> Option<web_g_l_active_info> {
        let info = canvas_c::canvas_native_webgl_get_active_uniform(program.0, index, self.state);
        (!info.is_null()).then_some(web_g_l_active_info(info))
    }

    #[napi]
    pub fn get_attached_shaders(&self, program: ClassInstance<WebGLProgram>) -> Option<Vec<WebGLShader>> {
        let state = unsafe { &mut *self.state };
        let shaders = state.call_sync(|state| Some(canvas_webgl::webgl::canvas_native_webgl_get_attached_shaders(program.0, state)))?;
        Some(shaders.into_iter().map(WebGLShader).collect())
    }

    #[napi]
    pub fn get_attrib_location(&self, program: ClassInstance<WebGLProgram>, name: JsString) -> Result<i32> {
        let name = name.into_utf8()?;
        let name = name.as_str()?;
        let state = unsafe { &mut *self.state };
        Ok(state.attrib_location(program.0, name))
    }

    #[napi]
    pub fn get_buffer_parameter(&self, Idl(target): Idl<u32>, Idl(pname): Idl<u32>) -> Option<i32> {
        if canvas_c::canvas_native_webgl_get_is_context_lost(self.state) {
            return None;
        }
        Some(canvas_c::canvas_native_webgl_get_buffer_parameter(target, pname, self.state))
    }

    #[napi]
    pub fn get_context_attributes(&self) -> Option<context_attributes::ContextAttributes> {
        let attributes = canvas_c::canvas_native_webgl_get_context_attributes(self.state);
        if attributes.is_null() {
            return None;
        }
        let ret = context_attributes::ContextAttributes::from_c(attributes);
        canvas_c::canvas_native_context_attributes_destroy(attributes);
        Some(ret)
    }

    #[napi]
    pub fn get_error(&self) -> u32 {
        canvas_c::canvas_native_webgl_get_error(self.state)
    }

    #[napi]
    pub fn get_extension<'env>(&self, env: &'env Env, name: JsString) -> Result<Unknown<'env>> {
        let name = name.into_utf8()?;
        let name = name.as_str()?;

        let state = unsafe { &mut *self.state };

        let ext = state.call_sync(|state| canvas_webgl::webgl::canvas_native_webgl_get_extension(
            name.as_ref(),
            state,
        ));


        match ext {
            None => {
                Null.to_js(env)
            }
            Some(ext) => {
                let ext = Box::into_raw(Box::new(WebGLExtension::new(Some(ext), state)));

                match name {
                    "ANGLE_instanced_arrays" => {
                        let ret = canvas_c::canvas_native_webgl_context_extension_to_angle_instanced_arrays(ext);
                        ANGLE_instanced_arrays(ret)
                            .to_js(env)
                    }
                    "EXT_blend_minmax" => {
                        if ext.is_null() {
                            return Null.to_js(env);
                        }
                        canvas_c::canvas_native_webgl_extension_destroy(ext);
                        EXT_blend_minmax
                            .to_js(env)
                    }
                    "EXT_color_buffer_half_float" => {
                        canvas_c::canvas_native_webgl_extension_destroy(ext);
                        EXT_color_buffer_half_float
                            .to_js(env)
                    }
                    "EXT_disjoint_timer_query" => {
                        let ext = canvas_c::canvas_native_webgl_context_extension_to_ext_disjoint_timer_query(ext);
                        EXT_disjoint_timer_query(ext)
                            .to_js(env)
                    }
                    "EXT_disjoint_timer_query_webgl2" => {
                        let ext = canvas_c::canvas_native_webgl_context_extension_to_ext_disjoint_timer_query_webgl2(ext);
                        EXT_disjoint_timer_query_webgl2(ext)
                            .to_js(env)
                    }
                    "WEBGL_compressed_texture_astc" => {
                        let hdr = canvas_c::canvas_native_webgl_WEBGL_compressed_texture_astc_supports_hdr(ext);
                        canvas_c::canvas_native_webgl_extension_destroy(ext);
                        WEBGL_compressed_texture_astc { hdr }
                            .to_js(env)
                    }
                    "WEBGL_debug_renderer_info" => {
                        canvas_c::canvas_native_webgl_extension_destroy(ext);
                        WEBGL_debug_renderer_info
                            .to_js(env)
                    }
                    "WEBGL_clip_cull_distance" => {
                        canvas_c::canvas_native_webgl_extension_destroy(ext);
                        WEBGL_clip_cull_distance
                            .to_js(env)
                    }
                    "EXT_texture_compression_bptc" => {
                        canvas_c::canvas_native_webgl_extension_destroy(ext);
                        EXT_texture_compression_bptc
                            .to_js(env)
                    }
                    "WEBGL_compressed_texture_s3tc_srgb" => {
                        canvas_c::canvas_native_webgl_extension_destroy(ext);
                        WEBGL_compressed_texture_s3tc_srgb
                            .to_js(env)
                    }
                    "WEBGL_multi_draw" => {
                        let ext = canvas_c::canvas_native_webgl_context_extension_to_webgl_multi_draw(ext);
                        WEBGL_multi_draw(ext)
                            .to_js(env)
                    }
                    "EXT_sRGB" => {
                        canvas_c::canvas_native_webgl_extension_destroy(ext);
                        EXT_sRGB
                            .to_js(env)
                    }
                    "EXT_shader_texture_lod" => {
                        canvas_c::canvas_native_webgl_extension_destroy(ext);
                        EXT_shader_texture_lod
                            .to_js(env)
                    }
                    "EXT_texture_filter_anisotropic" => {
                        canvas_c::canvas_native_webgl_extension_destroy(ext);
                        EXT_texture_filter_anisotropic
                            .to_js(env)
                    }
                    "KHR_parallel_shader_compile" => {
                        canvas_c::canvas_native_webgl_extension_destroy(ext);
                        KHR_parallel_shader_compile
                            .to_js(env)
                    }
                    "OES_element_index_uint" => {
                        canvas_c::canvas_native_webgl_extension_destroy(ext);
                        OES_element_index_uint
                            .to_js(env)
                    }
                    "OES_standard_derivatives" => {
                        canvas_c::canvas_native_webgl_extension_destroy(ext);
                        OES_standard_derivatives
                            .to_js(env)
                    }
                    "OES_texture_float" => {
                        canvas_c::canvas_native_webgl_extension_destroy(ext);
                        OES_texture_float
                            .to_js(env)
                    }
                    "OES_texture_float_linear" => {
                        canvas_c::canvas_native_webgl_extension_destroy(ext);
                        OES_texture_float_linear
                            .to_js(env)
                    }
                    "OES_texture_half_float" => {
                        canvas_c::canvas_native_webgl_extension_destroy(ext);
                        OES_texture_half_float
                            .to_js(env)
                    }
                    "OES_texture_half_float_linear" => {
                        canvas_c::canvas_native_webgl_extension_destroy(ext);
                        OES_texture_half_float_linear
                            .to_js(env)
                    }
                    "OES_vertex_array_object" => {
                        let ext = canvas_c::canvas_native_webgl_context_extension_to_oes_vertex_array_object(ext);
                        OES_vertex_array_object(ext)
                            .to_js(env)
                    }
                    "WEBGL_color_buffer_float" => {
                        canvas_c::canvas_native_webgl_extension_destroy(ext);
                        WEBGL_color_buffer_float
                            .to_js(env)
                    }
                    "EXT_color_buffer_float" => {
                        canvas_c::canvas_native_webgl_extension_destroy(ext);
                        EXT_color_buffer_float
                            .to_js(env)
                    }
                    "WEBGL_compressed_texture_atc" => {
                        canvas_c::canvas_native_webgl_extension_destroy(ext);
                        WEBGL_compressed_texture_atc
                            .to_js(env)
                    }
                    "WEBGL_compressed_texture_etc" => {
                        canvas_c::canvas_native_webgl_extension_destroy(ext);
                        WEBGL_compressed_texture_etc
                            .to_js(env)
                    }
                    "WEBGL_compressed_texture_etc1" => {
                        canvas_c::canvas_native_webgl_extension_destroy(ext);
                        WEBGL_compressed_texture_etc1
                            .to_js(env)
                    }
                    "WEBGL_compressed_texture_pvrtc" => {
                        canvas_c::canvas_native_webgl_extension_destroy(ext);
                        WEBGL_compressed_texture_pvrtc
                            .to_js(env)
                    }
                    "WEBGL_compressed_texture_s3tc" => {
                        canvas_c::canvas_native_webgl_extension_destroy(ext);
                        WEBGL_compressed_texture_s3tc
                            .to_js(env)
                    }
                    "WEBGL_lose_context" => {
                        let ext = canvas_c::canvas_native_webgl_context_extension_to_lose_context(ext);
                        w_e_b_g_l_lose_context(ext)
                            .to_js(env)
                    }
                    "WEBGL_depth_texture" => {
                        canvas_c::canvas_native_webgl_extension_destroy(ext);
                        WEBGL_depth_texture
                            .to_js(env)
                    }
                    "WEBGL_draw_buffers" => {
                        let ext = canvas_c::canvas_native_webgl_context_extension_to_draw_buffers(ext);
                        WEBGL_draw_buffers(ext)
                            .to_js(env)
                    }
                    "OES_fbo_render_mipmap" => {
                        canvas_c::canvas_native_webgl_extension_destroy(ext);

                        OES_fbo_render_mipmap.to_js(env)
                    }
                    _ => Null.to_js(env),
                }
            }
        }
    }

    #[napi]
    pub fn get_framebuffer_attachment_parameter<'env>(&self, env: &'env Env, Idl(target): Idl<u32>, Idl(attachment): Idl<u32>, Idl(pname): Idl<u32>) -> Result<Unknown<'env>> {
        if canvas_c::canvas_native_webgl_get_is_context_lost(self.state) {
            return Null.to_js(env);
        }
        let state = unsafe { &mut *self.state };
        let Some(ret) = state.call_sync(|state| Some(canvas_webgl::webgl::canvas_native_webgl_get_framebuffer_attachment_parameter(
            target,
            attachment,
            pname,
            state,
        ))) else {
            return Null.to_js(env);
        };


        if ret.get_is_renderbuffer() {
            return WebGLRenderbuffer(ret.get_value() as _)
                .to_js(env);
        } else if ret.get_is_texture() {
            return WebGLTexture::new(ret.get_value() as _)
                .to_js(env)
        }

        (ret.get_value() as i32).to_js(env)
    }


    #[napi]
    pub fn get_program_info_log(&self, program: ClassInstance<WebGLProgram>) -> Option<String> {
        let state = unsafe { &mut *self.state };
        state.call_sync(|state| Some(canvas_webgl::webgl::canvas_native_webgl_get_program_info_log(program.0, state)))
    }

    #[napi]
    pub fn get_program_parameter<'env>(&self, env: &'env Env, program: ClassInstance<WebGLProgram>, Idl(pname): Idl<u32>) -> Result<Unknown<'env>> {
        if canvas_c::canvas_native_webgl_get_is_context_lost(self.state) {
            return Null.to_js(env);
        }
        let result = canvas_c::canvas_native_webgl_get_program_parameter(program.0, pname, self.state);
        if canvas_c::canvas_native_webgl_result_get_is_none(result) {
            // todo
            canvas_c::canvas_native_webgl_WebGLResult_destroy(result);
            return Null.to_js(env);
        }


        match pname {
            gl_bindings::DELETE_STATUS |
            gl_bindings::LINK_STATUS |
            gl_bindings::VALIDATE_STATUS |
            canvas_webgl::webgl::COMPLETION_STATUS_KHR => {
                let ret = canvas_c::canvas_native_webgl_result_get_bool(result);
                canvas_c::canvas_native_webgl_WebGLResult_destroy(result);
                (ret).to_js(env)
            }
            _ => {
                let ret = canvas_c::canvas_native_webgl_result_get_i32(result);
                canvas_c::canvas_native_webgl_WebGLResult_destroy(result);
                (ret).to_js(env)
            }
        }
    }


    #[napi]
    pub fn get_renderbuffer_parameter(&self, Idl(target): Idl<u32>, Idl(pname): Idl<u32>) -> Option<i32> {
        if canvas_c::canvas_native_webgl_get_is_context_lost(self.state) {
            return None;
        }
        Some(canvas_c::canvas_native_webgl_get_renderbuffer_parameter(target, pname, self.state))
    }

    #[napi]
    pub fn get_shader_info_log(&self, shader: ClassInstance<WebGLShader>) -> Option<String> {
        let state = unsafe { &mut *self.state };
        state.call_sync(|state| Some(canvas_webgl::webgl::canvas_native_webgl_get_shader_info_log(shader.0, state)))
    }

    #[napi]
    pub fn get_shader_parameter<'env>(&self, env: &'env Env, shader: ClassInstance<WebGLShader>, Idl(pname): Idl<u32>) -> Result<Unknown<'env>> {
        if canvas_c::canvas_native_webgl_get_is_context_lost(self.state) {
            return Null.to_js(env);
        }
        let result = canvas_c::canvas_native_webgl_get_shader_parameter(shader.0, pname, self.state);
        if canvas_c::canvas_native_webgl_result_get_is_none(result) {
            canvas_c::canvas_native_webgl_WebGLResult_destroy(result);
            return Null.to_js(env);
        }
        match pname {
            gl_bindings::DELETE_STATUS | gl_bindings::COMPILE_STATUS | canvas_webgl::webgl::COMPLETION_STATUS_KHR => {
                let ret = canvas_c::canvas_native_webgl_result_get_bool(result);
                canvas_c::canvas_native_webgl_WebGLResult_destroy(result);
                (ret).to_js(env)
            }
            _ => {
                let ret = canvas_c::canvas_native_webgl_result_get_i32(result);
                canvas_c::canvas_native_webgl_WebGLResult_destroy(result);
                (ret).to_js(env)
            }
        }
    }

    #[napi]
    pub fn get_shader_precision_format(&self, Idl(shader_type): Idl<u32>, Idl(precision_type): Idl<u32>) -> Option<web_g_l_shader_precision_format> {
        let precision = canvas_c::canvas_native_webgl_get_shader_precision_format(shader_type, precision_type, self.state);
        (!precision.is_null()).then_some(web_g_l_shader_precision_format(precision))
    }

    #[napi]
    pub fn get_shader_source(&self, shader: ClassInstance<WebGLShader>) -> Option<String> {
        let state = unsafe { &mut *self.state };
        state.call_sync(|state| Some(canvas_webgl::webgl::canvas_native_webgl_get_shader_source(shader.0, state)))
    }

    #[napi]
    pub fn get_supported_extensions(&self) -> Option<Vec<String>> {
        let state = unsafe { &mut *self.state };
        state.call_sync(|state| Some(canvas_webgl::webgl::canvas_native_webgl_get_supported_extensions(state)))
    }

    #[napi]
    pub fn get_tex_parameter(&self, Idl(target): Idl<u32>, Idl(pname): Idl<u32>) -> Option<i32> {
        if canvas_c::canvas_native_webgl_get_is_context_lost(self.state) {
            return None;
        }
        Some(canvas_c::canvas_native_webgl_get_tex_parameter(target, pname, self.state))
    }

    #[napi]
    pub fn get_uniform_location<'env>(&self, env: &'env Env, program: ClassInstance<WebGLProgram>, name: String) -> Result<Unknown<'env>> {
        let state = unsafe { &mut *self.state };
        let location = state.uniform_location(program.0, name.as_str());

        if location == -1 {
            return Null.to_js(env);
        }

        webgl_uniform_location::WebGLUniformLocation::new(location)
            .to_js(env)
    }

    #[napi]
    pub fn get_uniform<'env>(&self, env: &'env Env, program: ClassInstance<WebGLProgram>, location: ClassInstance<WebGLUniformLocation>) -> Result<Unknown<'env>> {
        if canvas_c::canvas_native_webgl_get_is_context_lost(self.state) {
            return Null.to_js(env);
        }
        let result = canvas_c::canvas_native_webgl_get_uniform(program.0, location.0, self.state);
        let type_ = canvas_c::canvas_native_webgl_result_get_type(result);
        // The into_* accessors take the result over (and free it).
        let consumed = matches!(type_, WebGLResultType::I32Array | WebGLResultType::U32Array | WebGLResultType::F32Array);
        let uniform = match type_ {
            WebGLResultType::Boolean => {
                let ret = canvas_c::canvas_native_webgl_result_get_bool(result);
                (ret).to_js(env)
            }
            WebGLResultType::I32Array => unsafe {
                let ret = canvas_c::canvas_native_webgl_result_into_i32_array(result);


                if ret.is_null() {
                    return Null.to_js(env);
                }

                let ret = *Box::from_raw(ret);
                let mut ret = ret.into_vec();

                Int32Array::new(ret).to_js(env)
            }
            WebGLResultType::U32Array => unsafe {
                let ret = canvas_c::canvas_native_webgl_result_into_u32_array(result);


                if ret.is_null() {
                    return Null.to_js(env);
                }

                let ret = *Box::from_raw(ret);
                let mut ret = ret.into_vec();

                Uint32Array::new(ret).to_js(env)
            }
            WebGLResultType::F32Array => unsafe {
                let ret = canvas_c::canvas_native_webgl_result_into_f32_array(result);


                if ret.is_null() {
                    return Null.to_js(env);
                }

                let ret = *Box::from_raw(ret);
                let mut ret = ret.into_vec();

                Float32Array::new(ret).to_js(env)
            }
            WebGLResultType::BooleanArray => {
                let ret = canvas_c::canvas_native_webgl_result_get_bool_array(result);
                let len = canvas_c::canvas_native_u8_buffer_get_length(ret);
                let buf = canvas_c::canvas_native_u8_buffer_get_bytes(ret);
                let buf = unsafe { std::slice::from_raw_parts(buf, len) };
                buf.iter().map(|v| *v == 1).collect::<Vec<bool>>().to_js(env)
            }
            WebGLResultType::U32 => {
                let ret = canvas_c::canvas_native_webgl_result_get_u32(result);
                (ret).to_js(env)
            }
            WebGLResultType::I32 => {
                let ret = canvas_c::canvas_native_webgl_result_get_i32(result);
                (ret).to_js(env)
            }
            WebGLResultType::F32 => {
                let ret = canvas_c::canvas_native_webgl_result_get_f32(result);
                (ret as f64).to_js(env)
            }
            WebGLResultType::String => unsafe {
                let ret = canvas_c::canvas_native_webgl_result_get_string(result);
                if ret.is_null() {
                    return Err(Error::from_status(Status::GenericFailure));
                }
                let ret = CString::from_raw(ret as _);
                match ret.into_string() {
                    Ok(s) => s.to_js(env),
                    Err(_) => Err(Error::from_status(Status::GenericFailure)),
                }
            }
            WebGLResultType::None => {
                Null.to_js(env)
            }
            WebGLResultType::F64 => {
                canvas_c::canvas_native_webgl_result_get_f64(result).to_js(env)
            }
        };

        if !consumed {
            canvas_c::canvas_native_webgl_WebGLResult_destroy(result);
        }

        uniform
    }

    #[napi]
    pub fn get_vertex_attrib_offset(&self, Idl(index): Idl<u32>, Idl(pname): Idl<u32>) -> i64 {
        canvas_c::canvas_native_webgl_get_vertex_attrib_offset(index, pname, self.state) as i64
    }

    #[napi]
    pub fn get_vertex_attrib<'env>(&self, env: &'env Env, Idl(index): Idl<u32>, Idl(pname): Idl<u32>) -> Result<Unknown<'env>> {
        if canvas_c::canvas_native_webgl_get_is_context_lost(self.state) {
            return Null.to_js(env);
        }
        let result = canvas_c::canvas_native_webgl_get_vertex_attrib(index, pname, self.state);

        match pname {
            gl_bindings::CURRENT_VERTEX_ATTRIB => unsafe {
                let ret = canvas_c::canvas_native_webgl_result_get_f32_array(result);
                if ret.is_null() {
                    return Null.to_js(env);
                }

                let ret = *Box::from_raw(ret);
                let mut ret = ret.into_vec();

                Float32Array::new(ret).to_js(env)
            }
            gl_bindings::VERTEX_ATTRIB_ARRAY_ENABLED | gl_bindings::VERTEX_ATTRIB_ARRAY_NORMALIZED => {
                let ret = canvas_c::canvas_native_webgl_result_get_bool(result);
                (ret).to_js(env)
            }
            _ => {
                let ret = canvas_c::canvas_native_webgl_result_get_i32(result);
                (ret).to_js(env)
            }
        }
    }

    #[napi]
    pub fn hint(&self, Idl(target): Idl<u32>, Idl(mode): Idl<u32>) {
        canvas_c::canvas_native_webgl_hint(target, mode, self.state);
    }


    #[napi]
    pub fn is_buffer(&self, buffer: ClassInstance<WebGLBuffer>) -> bool {
        canvas_c::canvas_native_webgl_is_buffer(buffer.0, self.state)
    }

    #[napi]
    pub fn is_context_lost(&self) -> bool {
        canvas_c::canvas_native_webgl_get_is_context_lost(self.state)
    }

    #[napi]
    pub fn is_enabled(&self, Idl(cap): Idl<u32>) -> bool {
        canvas_c::canvas_native_webgl_is_enabled(cap, self.state)
    }

    #[napi]
    pub fn is_framebuffer(&self, framebuffer: crate::gl::GLObject<web_g_l_framebuffer>) -> bool {
        canvas_c::canvas_native_webgl_is_framebuffer(framebuffer.name(|f| f.buffer), self.state)
    }

    #[napi]
    pub fn is_program(&self, program: ClassInstance<WebGLProgram>) -> bool {
        canvas_c::canvas_native_webgl_is_program(program.0, self.state)
    }

    #[napi]
    pub fn is_renderbuffer(&self, renderbuffer: ClassInstance<WebGLRenderbuffer>) -> bool {
        canvas_c::canvas_native_webgl_is_renderbuffer(renderbuffer.0, self.state)
    }

    #[napi]
    pub fn is_shader(&self, shader: ClassInstance<WebGLShader>) -> bool {
        canvas_c::canvas_native_webgl_is_shader(shader.0, self.state)
    }

    #[napi]
    pub fn is_texture(&self, texture: ClassInstance<WebGLTexture>) -> bool {
        canvas_c::canvas_native_webgl_is_texture(texture.0, self.state)
    }

    #[napi]
    pub fn line_width(&self, Idl(width): Idl<f64>) {
        canvas_c::canvas_native_webgl_line_width(width as f32, self.state);
    }

    #[napi]
    pub fn link_program(&self, program: ClassInstance<WebGLProgram>) {
        canvas_c::canvas_native_webgl_link_program(program.0, self.state)
    }

    #[napi]
    pub fn pixel_storei(&self, Idl(pname): Idl<u32>, param: Either<bool, i32>) {
        match param {
            Either::A(param) => {
                let param = if param { 1 } else { 0 };
                match pname {
                    UNPACK_FLIP_Y_WEBGL | UNPACK_PREMULTIPLY_ALPHA_WEBGL => {
                        canvas_c::canvas_native_webgl_pixel_storei(pname, param, self.state)
                    }
                    _ => {}
                }
            }
            Either::B(param) => {
                match pname {
                    UNPACK_COLOR_SPACE_CONVERSION_WEBGL => {
                        canvas_c::canvas_native_webgl_pixel_storei(pname, 0x9244, self.state)
                    }
                    _ => {
                        canvas_c::canvas_native_webgl_pixel_storei(pname, param, self.state)
                    }
                }
            }
        }
    }


    #[napi]
    pub fn polygon_offset(&self, Idl(factor): Idl<f64>, Idl(units): Idl<f64>) {
        canvas_c::canvas_native_webgl_polygon_offset(factor as f32, units as f32, self.state)
    }

    #[napi(
        ts_args_type = "x: number, y: number, width: number, height: number, format: number, type: number, pixels: ArrayBuffer | ArrayBufferView"
    )]
    pub fn read_pixels(&self, Idl(x): Idl<i32>, Idl(y): Idl<i32>, Idl(width): Idl<i32>, Idl(height): Idl<i32>, Idl(format): Idl<u32>, Idl(type_): Idl<u32>, mut pixels: Buffer) {
        // todo
        canvas_c::canvas_native_webgl_read_pixels_u8(
            x, y, width, height, format, type_, pixels.as_mut_ptr(), pixels.len(), self.state,
        )
    }

    #[napi]
    pub fn renderbuffer_storage(&self, Idl(target): Idl<u32>, Idl(internal_format): Idl<u32>, Idl(width): Idl<i32>, Idl(height): Idl<i32>) {
        let mut internal_format = internal_format;
        if (internal_format == gl_bindings::DEPTH_STENCIL) {
            // DEPTH24_STENCIL8 = 35056
            // DEPTH24_STENCIL8_OES = 0x88F0
            internal_format = 0x88f0;
        }
        canvas_c::canvas_native_webgl_renderbuffer_storage(target, internal_format, width, height, self.state)
    }

    #[napi]
    pub fn sample_coverage(&self, Idl(value): Idl<f64>, Idl(invert): Idl<bool>) {
        canvas_c::canvas_native_webgl_sample_coverage(value as f32, invert, self.state);
    }

    #[napi]
    pub fn scissor(&self, Idl(x): Idl<i32>, Idl(y): Idl<i32>, Idl(width): Idl<i32>, Idl(height): Idl<i32>) {
        canvas_c::canvas_native_webgl_scissor(x, y, width, height, self.state)
    }

    #[napi]
    pub fn shader_source(&self, shader: ClassInstance<WebGLShader>, source: String) {
        let state = unsafe { &mut *self.state };
        let mut source = source;
        // macOS runs WebGL on desktop OpenGL, which needs a desktop GLSL version; EGL/GLES
        // backends (ANGLE on Windows) take the WebGL source as is.
        #[cfg(target_os = "macos")]
        if(source.contains("#version 300 es")){
              source =  source.replace("#version 300 es", "#version 330 core");
        }else if(!source.contains("#version")){
            match state.get_version(){
                1 => {
                    source = format!("#version 120\n{}", source);
                }
                2 => {
                    source = format!("#version 330 core\n{}", source);
                }
                _ =>{}
            }
        }

        state.call_sync(|state| canvas_webgl::webgl::canvas_native_webgl_shader_source(shader.0, source.as_str(), state));
    }

    #[napi(ts_args_type = "face:number, func: number, ref: number, mask: number")]
    pub fn stencil_func_separate(&self, Idl(face): Idl<u32>, Idl(func): Idl<u32>, Idl(ref_): Idl<i32>, Idl(mask): Idl<u32>) {
        canvas_c::canvas_native_webgl_stencil_func_separate(face, func, ref_, mask, self.state)
    }

    #[napi(ts_args_type = "func: number, ref: number, mask: number")]
    pub fn stencil_func(&self, Idl(func): Idl<u32>, Idl(ref_): Idl<i32>, Idl(mask): Idl<u32>) {
        canvas_c::canvas_native_webgl_stencil_func(func, ref_, mask, self.state)
    }

    #[napi]
    pub fn stencil_mask_separate(&self, Idl(face): Idl<u32>, Idl(mask): Idl<u32>) {
        canvas_c::canvas_native_webgl_stencil_mask_separate(face, mask, self.state);
    }

    #[napi]
    pub fn stencil_mask(&self, Idl(mask): Idl<u32>) {
        canvas_c::canvas_native_webgl_stencil_mask(mask, self.state);
    }

    #[napi]
    pub fn stencil_op_separate(&self, Idl(face): Idl<u32>, Idl(fail): Idl<u32>, Idl(zfail): Idl<u32>, Idl(zpass): Idl<u32>) {
        canvas_c::canvas_native_webgl_stencil_op_separate(face, fail, zfail, zpass, self.state);
    }

    #[napi]
    pub fn stencil_op(&self, Idl(fail): Idl<u32>, Idl(zfail): Idl<u32>, Idl(zpass): Idl<u32>) {
        canvas_c::canvas_native_webgl_stencil_op(fail, zfail, zpass, self.state);
    }

    /// `texImage2D(target, level, internalformat, width, height, border, format, type, pixels | offset)`
    /// or `texImage2D(target, level, internalformat, format, type, source)`. Pixels may be any
    /// ArrayBuffer or view (read in place); sources are the native image/canvas objects.
    #[napi]
    pub fn tex_image_2_d(
        &self,
        Idl(target): Idl<i32>,
        Idl(level): Idl<i32>,
        Idl(internalformat): Idl<i32>,
        Idl(width_or_format): Idl<i32>,
        Idl(height_or_type): Idl<i32>,
        border_or_pixels: Either9<
            i32,
            &crate::image_bitmap::ImageBitmap,
            &crate::image_asset::ImageAsset,
            &crate::c2d::CanvasRenderingContext2D,
            &crate::gl::web_g_l_rendering_context,
            &crate::gl2::web_g_l_2_rendering_context,
            &crate::c2d::image_data::ImageData,
            HTMLImageSource,
            HTMLCanvasSource,
        >,
        format: Option<i32>,
        type_: Option<i32>,
        pixels: Option<Either<crate::module::JsBytes, i64>>,
        offset: Option<i64>,
    ) -> Result<()> {
        let _ = offset;
        let (format_or_width, type_or_height) = (width_or_format, height_or_type);
        match border_or_pixels {
            Either9::A(border) => match (format, type_, pixels) {
                (Some(format), Some(type_), Some(Either::A(bytes))) => {
                    let bytes = bytes.as_slice();
                    canvas_c::canvas_native_webgl_tex_image2d(
                        target, level, internalformat, width_or_format, height_or_type, border, format, type_,
                        bytes.as_ptr(), bytes.len(), self.state,
                    )
                }
                (Some(format), Some(type_), Some(Either::B(offset))) => {
                    canvas_c::canvas_native_webgl2_tex_image2d_offset(
                        target, level, internalformat, width_or_format as u32, height_or_type as u32, border, format,
                        type_, offset as u64, self.state,
                    )
                }
                (Some(format), Some(type_), None) => canvas_c::canvas_native_webgl_tex_image2d_none(
                    target, level, internalformat, width_or_format, height_or_type, border, format, type_, self.state,
                ),
                _ => {}
            },
            Either9::B(bitmap) => canvas_c::canvas_native_webgl_tex_image2d_image_asset(
                target, level, internalformat, format_or_width, type_or_height, Arc::as_ptr(&bitmap.asset), self.state,
            ),
            Either9::C(asset) => canvas_c::canvas_native_webgl_tex_image2d_image_asset(
                target, level, internalformat, format_or_width, type_or_height, Arc::as_ptr(&asset.asset), self.state,
            ),
            Either9::D(c2d) => {
                c2d.flush_pending();
                canvas_c::canvas_native_webgl_tex_image2d_canvas2d(
                    target, level, internalformat, format_or_width, type_or_height, c2d.context, self.state,
                )
            }
            Either9::E(gl) => canvas_c::canvas_native_webgl_tex_image2d_webgl(
                target, level, internalformat, format_or_width, type_or_height, gl.state, self.state,
            ),
            Either9::F(gl2) => canvas_c::canvas_native_webgl_tex_image2d_webgl(
                target, level, internalformat, format_or_width, type_or_height, gl2.state, self.state,
            ),
            Either9::G(image_data) => {
                let inner = image_data.data.inner();
                let (width, height) = inner.dimensions();
                let data = inner.data();
                canvas_c::canvas_native_webgl_tex_image2d(
                    target, level, internalformat, width, height, 0, format_or_width, type_or_height, data.as_ptr(),
                    data.len(), self.state,
                )
            }
            Either9::H(source) => canvas_c::canvas_native_webgl_tex_image2d_image_asset(
                target, level, internalformat, format_or_width, type_or_height, Arc::as_ptr(&source.image.asset),
                self.state,
            ),
            Either9::I(source) => match source.context {
                Either4::A(c2d) => {
                    c2d.flush_pending();
                    canvas_c::canvas_native_webgl_tex_image2d_canvas2d(
                        target, level, internalformat, format_or_width, type_or_height, c2d.context, self.state,
                    )
                }
                Either4::B(gl) => canvas_c::canvas_native_webgl_tex_image2d_webgl(
                    target, level, internalformat, format_or_width, type_or_height, gl.state, self.state,
                ),
                Either4::C(gl2) => canvas_c::canvas_native_webgl_tex_image2d_webgl(
                    target, level, internalformat, format_or_width, type_or_height, gl2.state, self.state,
                ),
                Either4::D(gpu) => {
                    if !canvas_c::canvas_native_webgl_tex_image2d_webgpu(
                        target, level, internalformat, format_or_width, type_or_height, gpu.context, self.state,
                    ) {
                        return Err(Error::from_reason("texImage2D: the WebGPU canvas has no 8-bit frame to read"));
                    }
                }
            },
        }
        Ok(())
    }


    /// Linux: `texImage2D/3D` (or `texSubImage*` with `sub`) from a canvas-media `NSCVideoFrame`
    /// address, on the GPU when the frame is a GL texture. `false`: use the frame's pixels.
    #[napi(js_name = "__texImageVideoFrame")]
    pub fn tex_image_video_frame(
        &self,
        Idl(frame): Idl<f64>,
        Idl(target): Idl<u32>,
        Idl(level): Idl<i32>,
        Idl(internalformat): Idl<i32>,
        Idl(three_d): Idl<bool>,
        Idl(sub): Idl<bool>,
        Idl(xoffset): Idl<i32>,
        Idl(yoffset): Idl<i32>,
        Idl(zoffset): Idl<i32>,
    ) -> bool {
        #[cfg(target_os = "linux")]
        return unsafe {
            canvas_c::linux_video_frame::canvas_native_webgl_tex_image_video_frame(
                frame as usize as *mut std::ffi::c_void,
                target, level, internalformat, three_d, sub, xoffset, yoffset, zoffset, self.state,
            )
        };
        #[cfg(not(target_os = "linux"))]
        {
            let _ = (frame, target, level, internalformat, three_d, sub, xoffset, yoffset, zoffset);
            false
        }
    }

    #[napi]
    pub fn tex_parameterf(&self, Idl(target): Idl<u32>, Idl(pname): Idl<u32>, Idl(param): Idl<f64>) {
        canvas_c::canvas_native_webgl_tex_parameterf(target, pname, param as f32, self.state);
    }

    #[napi]
    pub fn tex_parameteri(&self, Idl(target): Idl<u32>, Idl(pname): Idl<u32>, Idl(param): Idl<i32>) {
        canvas_c::canvas_native_webgl_tex_parameteri(target, pname, param, self.state);
    }

    #[napi]
    pub fn tex_sub_image_2_d(
    &self,
    Idl(target): Idl<u32>,
    Idl(level): Idl<i32>,
    Idl(xoffset): Idl<i32>,
    Idl(yoffset): Idl<i32>,
    Idl(format_or_width): Idl<i32>,
    Idl(type_or_height): Idl<i32>,
    pixels_or_format: Either9<
      u32,
      &crate::image_bitmap::ImageBitmap,
      &crate::image_asset::ImageAsset,
      &crate::c2d::CanvasRenderingContext2D,
      &crate::gl::web_g_l_rendering_context,
      &crate::gl2::web_g_l_2_rendering_context,
      &crate::c2d::image_data::ImageData,
      HTMLImageSource,
      HTMLCanvasSource
    >,
    type_: Option<i32>,
    pixels: Option<Either<crate::module::JsBytes, i64>>,
    offset: Option<i64>,
  ) -> Result<()> {
    match pixels_or_format {
        Either9::A(format) => match (type_, pixels) {
        (Some(type_), Some(pixels)) => match pixels {
          Either::A(buf) => {
            let buf = buf.as_slice();
            canvas_c::canvas_native_webgl_tex_sub_image2d(
              target,
              level,
              xoffset,
              yoffset,
              format_or_width,
              type_or_height,
              format,
              type_,
              buf.as_ptr(),
              buf.len(),
              self.state,
            );
          }
          Either::B(offset) => {
            canvas_c::canvas_native_webgl_tex_sub_image2d_offset(
              target,
              level,
              xoffset,
              yoffset,
              format_or_width,
              type_or_height,
              format,
              type_,
              offset,
              self.state,
            );
          }
        },
        _ => {}
      },
      Either9::B(bitmap) => canvas_c::canvas_native_webgl_tex_sub_image2d_asset(
        target,
        level,
        xoffset,
        yoffset,
        format_or_width as u32,
        type_or_height,
        Arc::as_ptr(&bitmap.asset),
        self.state,
      ),
      Either9::C(asset) => canvas_c::canvas_native_webgl_tex_sub_image2d_asset(
        target,
        level,
        xoffset,
        yoffset,
        format_or_width as u32,
        type_or_height,
        Arc::as_ptr(&asset.asset),
        self.state,
      ),
      Either9::D(c2d) => {
        // todo
        canvas_c::canvas_native_webgl_tex_sub_image2d_canvas2d(
          target,
          level,
          xoffset,
          yoffset,
          format_or_width as u32,
          type_or_height,
          c2d.context as _,
          self.state,
        )
      }
      Either9::E(gl) => canvas_c::canvas_native_webgl_tex_sub_image2d_webgl(
        target,
        level,
        xoffset,
        yoffset,
        format_or_width as u32,
        type_or_height,
        gl.state as _,
        self.state,
      ),
      Either9::F(gl2) => canvas_c::canvas_native_webgl_tex_sub_image2d_webgl(
        target,
        level,
        xoffset,
        yoffset,
        format_or_width as u32,
        type_or_height,
        gl2.state as _,
        self.state,
      ),
      Either9::G(data) => {
        let inner = data.data.inner();
        let (width, height) = inner.dimensions();
        let data = inner.data();
        canvas_c::canvas_native_webgl_tex_sub_image2d(
          target,
          level,
          xoffset,
          yoffset,
          width,
          height,
          format_or_width as u32,
          type_or_height,
          data.as_ptr(),
          data.len(),
          self.state,
        );
      }
      Either9::H(source) => {
        canvas_c::canvas_native_webgl_tex_sub_image2d_asset(
          target,
          level,
          xoffset,
          yoffset,
          format_or_width as u32,
          type_or_height,
          Arc::as_ptr(&source.image.asset),
          self.state,
        )
      }
      Either9::I(source) => {
        match source.context {
            Either4::A(c2d) => {
                canvas_c::canvas_native_webgl_tex_sub_image2d_canvas2d(
                target,
                level,
                xoffset,
                yoffset,
                format_or_width as u32,
                type_or_height,
                c2d.context as _,
                self.state,
                )
            }
            Either4::B(gl) => {
                canvas_c::canvas_native_webgl_tex_sub_image2d_webgl(
                target,
                level,
                xoffset,
                yoffset,
                format_or_width as u32,
                type_or_height,
                gl.state as _,
                self.state,
                )
            }
            Either4::C(gl2) => {
                canvas_c::canvas_native_webgl_tex_sub_image2d_webgl(
                target,
                level,
                xoffset,
                yoffset,
                format_or_width as u32,
                type_or_height,
                gl2.state as _,
                self.state,
                )
            }
            Either4::D(gpu) => {
                if !canvas_c::canvas_native_webgl_tex_sub_image2d_webgpu(
                target,
                level,
                xoffset,
                yoffset,
                format_or_width as u32,
                type_or_height,
                gpu.context,
                self.state,
                ) {
                    return Err(Error::from_reason("texSubImage2D: the WebGPU canvas has no 8-bit frame to read"));
                }
            }
        }
      }
    }
    Ok(())
  }


    #[napi(js_name = "uniform1f")]
    pub fn uniform1f(&self, location: Option<ClassInstance<WebGLUniformLocation>>, Idl(v0): Idl<f64>) {
        let Some(location) = location else { return };
        canvas_c::canvas_native_webgl_uniform1f(location.0, v0 as f32, self.state);
    }


    #[napi(js_name = "uniform1iv")]
    pub fn uniform1iv(&self, location: Option<ClassInstance<WebGLUniformLocation>>, value: Either<Seq<i32>, Int32Array>) {
        let Some(location) = location else { return };
        match value {
            Either::A(array) => {
                canvas_c::canvas_native_webgl_uniform1iv(location.0, array.as_ptr(), array.len(), self.state);
            }
            Either::B(buffer) => {
                canvas_c::canvas_native_webgl_uniform1iv(location.0, buffer.as_ptr(), buffer.len(), self.state);
            }
        }
    }

    #[napi(js_name = "uniform1fv")]
    pub fn uniform1fv(&self, location: Option<ClassInstance<WebGLUniformLocation>>, value: Either<Seq<f64>, Float32Array>) {
        let Some(location) = location else { return };
        match value {
            Either::A(array) => {
                let array = array.into_iter().map(|v| v as f32).collect::<Vec<f32>>();
                canvas_c::canvas_native_webgl_uniform1fv(location.0, array.as_ptr(), array.len(), self.state);
            }
            Either::B(buffer) => {
                canvas_c::canvas_native_webgl_uniform1fv(location.0, buffer.as_ptr(), buffer.len(), self.state);
            }
        }
    }

    #[napi(js_name = "uniform1i")]
    pub fn uniform1i(&self, location: Option<ClassInstance<WebGLUniformLocation>>, v0: Either<i32, bool>) {
        let Some(location) = location else { return };
          let v0 = match v0 {
              Either::A(v) => v,
              Either::B(v) => if v { 1 } else { 0 },
          };
        canvas_c::canvas_native_webgl_uniform1i(location.0, v0, self.state);
    }

    #[napi(js_name = "uniform2f")]
    pub fn uniform2f(&self, location: Option<ClassInstance<WebGLUniformLocation>>, Idl(v0): Idl<f64>, Idl(v1): Idl<f64>) {
        let Some(location) = location else { return };
        canvas_c::canvas_native_webgl_uniform2f(location.0, v0 as f32, v1 as f32, self.state);
    }

    #[napi(js_name = "uniform2iv")]
    pub fn uniform2iv(&self, location: Option<ClassInstance<WebGLUniformLocation>>, value: Either<Seq<i32>, Int32Array>) {
        let Some(location) = location else { return };
        match value {
            Either::A(array) => {
                canvas_c::canvas_native_webgl_uniform2iv(location.0, array.as_ptr(), array.len(), self.state);
            }
            Either::B(buffer) => {
                canvas_c::canvas_native_webgl_uniform2iv(location.0, buffer.as_ptr(), buffer.len(), self.state);
            }
        }
    }

    #[napi(js_name = "uniform2fv")]
    pub fn uniform2fv(&self, location: Option<ClassInstance<WebGLUniformLocation>>, value: Either<Seq<f64>, Float32Array>) {
        let Some(location) = location else { return };
        match value {
            Either::A(array) => {
                let array = array.into_iter().map(|v| v as f32).collect::<Vec<f32>>();
                canvas_c::canvas_native_webgl_uniform2fv(location.0, array.as_ptr(), array.len(), self.state);
            }
            Either::B(buffer) => {
                canvas_c::canvas_native_webgl_uniform2fv(location.0, buffer.as_ptr(), buffer.len(), self.state);
            }
        }
    }

    #[napi(js_name = "uniform2i")]
    pub fn uniform2i(&self, location: Option<ClassInstance<WebGLUniformLocation>>, Idl(v0): Idl<i32>, Idl(v1): Idl<i32>) {
        let Some(location) = location else { return };
        canvas_c::canvas_native_webgl_uniform2i(location.0, v0, v1, self.state);
    }

    #[napi(js_name = "uniform3f")]
    pub fn uniform3f(&self, location: Option<ClassInstance<WebGLUniformLocation>>, Idl(v0): Idl<f64>, Idl(v1): Idl<f64>, Idl(v2): Idl<f64>) {
        let Some(location) = location else { return };
        canvas_c::canvas_native_webgl_uniform3f(location.0, v0 as f32, v1 as f32, v2 as f32, self.state);
    }

    #[napi(js_name = "uniform3iv")]
    pub fn uniform3iv(&self, location: Option<ClassInstance<WebGLUniformLocation>>, value: Either<Seq<i32>, Int32Array>) {
        let Some(location) = location else { return };
        match value {
            Either::A(array) => {
                canvas_c::canvas_native_webgl_uniform3iv(location.0, array.as_ptr(), array.len(), self.state);
            }
            Either::B(buffer) => {
                canvas_c::canvas_native_webgl_uniform3iv(location.0, buffer.as_ptr(), buffer.len(), self.state);
            }
        }
    }

    #[napi(js_name = "uniform3fv")]
    pub fn uniform3fv(&self, location: Option<ClassInstance<WebGLUniformLocation>>, value: Either<Seq<f64>, Float32Array>) {
        let Some(location) = location else { return };
        match value {
            Either::A(array) => {
                let array = array.into_iter().map(|v| v as f32).collect::<Vec<f32>>();
                canvas_c::canvas_native_webgl_uniform3fv(location.0, array.as_ptr(), array.len(), self.state);
            }
            Either::B(buffer) => {
                canvas_c::canvas_native_webgl_uniform3fv(location.0, buffer.as_ptr(), buffer.len(), self.state);
            }
        }
    }

    #[napi(js_name = "uniform3i")]
    pub fn uniform3i(&self, location: Option<ClassInstance<WebGLUniformLocation>>, Idl(v0): Idl<i32>, Idl(v1): Idl<i32>, Idl(v2): Idl<i32>) {
        let Some(location) = location else { return };
        canvas_c::canvas_native_webgl_uniform3i(location.0, v0, v1, v2, self.state);
    }

    #[napi(js_name = "uniform4f")]
    pub fn uniform4f(&self, location: Option<ClassInstance<WebGLUniformLocation>>, Idl(v0): Idl<f64>, Idl(v1): Idl<f64>, Idl(v2): Idl<f64>, Idl(v3): Idl<f64>) {
        let Some(location) = location else { return };
        canvas_c::canvas_native_webgl_uniform4f(location.0, v0 as f32, v1 as f32, v2 as f32, v3 as f32, self.state);
    }

    #[napi(js_name = "uniform4iv")]
    pub fn uniform4iv(&self, location: Option<ClassInstance<WebGLUniformLocation>>, value: Either<Seq<i32>, Int32Array>) {
        let Some(location) = location else { return };
        match value {
            Either::A(array) => {
                canvas_c::canvas_native_webgl_uniform4iv(location.0, array.as_ptr(), array.len(), self.state);
            }
            Either::B(buffer) => {
                canvas_c::canvas_native_webgl_uniform4iv(location.0, buffer.as_ptr(), buffer.len(), self.state);
            }
        }
    }

    #[napi(js_name = "uniform4fv")]
    pub fn uniform4fv(&self, location: Option<ClassInstance<WebGLUniformLocation>>, value: Either<Seq<f64>, Float32Array>) {
        let Some(location) = location else { return };
        match value {
            Either::A(array) => {
                let array = array.into_iter().map(|v| v as f32).collect::<Vec<f32>>();
                canvas_c::canvas_native_webgl_uniform4fv(location.0, array.as_ptr(), array.len(), self.state);
            }
            Either::B(buffer) => {
                canvas_c::canvas_native_webgl_uniform4fv(location.0, buffer.as_ptr(), buffer.len(), self.state);
            }
        }
    }

    #[napi(js_name = "uniform4i")]
    pub fn uniform4i(&self, location: Option<ClassInstance<WebGLUniformLocation>>, Idl(v0): Idl<i32>, Idl(v1): Idl<i32>, Idl(v2): Idl<i32>, Idl(v3): Idl<i32>) {
        let Some(location) = location else { return };
        canvas_c::canvas_native_webgl_uniform4i(location.0, v0, v1, v2, v3, self.state);
    }

    #[napi(js_name = "uniformMatrix2fv")]
    pub fn uniform_matrix2fv(&self, location: Option<ClassInstance<WebGLUniformLocation>>, Idl(transpose): Idl<bool>, value: Either<Seq<f64>, Float32Array>) {
        let Some(location) = location else { return };
        match value {
            Either::A(array) => {
                let array = array.into_iter().map(|v| v as f32).collect::<Vec<f32>>();
                canvas_c::canvas_native_webgl_uniform_matrix2fv(location.0, transpose, array.as_ptr(), array.len(), self.state);
            }
            Either::B(buffer) => {
                canvas_c::canvas_native_webgl_uniform_matrix2fv(location.0, transpose, buffer.as_ptr(), buffer.len(), self.state);
            }
        }
    }

    #[napi(js_name = "uniformMatrix3fv")]
    pub fn uniform_matrix3fv(&self, location: Option<ClassInstance<WebGLUniformLocation>>, Idl(transpose): Idl<bool>, value: Either<Seq<f64>, Float32Array>) {
        let Some(location) = location else { return };
        match value {
            Either::A(array) => {
                let array = array.into_iter().map(|v| v as f32).collect::<Vec<f32>>();
                canvas_c::canvas_native_webgl_uniform_matrix3fv(location.0, transpose, array.as_ptr(), array.len(), self.state);
            }
            Either::B(buffer) => {
                canvas_c::canvas_native_webgl_uniform_matrix3fv(location.0, transpose, buffer.as_ptr(), buffer.len(), self.state);
            }
        }
    }

    #[napi(js_name = "uniformMatrix4fv")]
    pub fn uniform_matrix4fv(&self, location: Option<ClassInstance<WebGLUniformLocation>>, Idl(transpose): Idl<bool>, value: Either<Seq<f64>, Float32Array>) {
        let Some(location) = location else { return };
        match value {
            Either::A(array) => {
                let array = array.into_iter().map(|v| v as f32).collect::<Vec<f32>>();
                canvas_c::canvas_native_webgl_uniform_matrix4fv(location.0, transpose, array.as_ptr(), array.len(), self.state);
            }
            Either::B(buffer) => {
                canvas_c::canvas_native_webgl_uniform_matrix4fv(location.0, transpose, buffer.as_ptr(), buffer.len(), self.state);
            }
        }
    }

    #[napi]
    pub fn use_program(&self, program: crate::gl::GLObject<WebGLProgram>) {
        let program = program.name(|p| p.0);
        canvas_c::canvas_native_webgl_use_program(program, self.state)
    }

    #[napi]
    pub fn validate_program(&self, program: ClassInstance<WebGLProgram>) {
        canvas_c::canvas_native_webgl_validate_program(program.0, self.state)
    }

    #[napi(js_name = "vertexAttrib1f")]
    pub fn vertex_attrib1f(&self, Idl(index): Idl<u32>, Idl(v0): Idl<f64>) {
        canvas_c::canvas_native_webgl_vertex_attrib1f(index, v0 as f32, self.state);
    }

    #[napi(js_name = "vertexAttrib1fv")]
    pub fn vertex_attrib1fv(&self, Idl(index): Idl<u32>, value: Either<Seq<f64>, Float32Array>) {
        match value {
            Either::A(array) => {
                let array = array.into_iter().map(|v| v as f32).collect::<Vec<f32>>();
                canvas_c::canvas_native_webgl_vertex_attrib1fv(index, array.as_ptr(), array.len(), self.state);
            }
            Either::B(buffer) => {
                canvas_c::canvas_native_webgl_vertex_attrib1fv(index, buffer.as_ptr(), buffer.len(), self.state);
            }
        }
    }


    #[napi(js_name = "vertexAttrib2f")]
    pub fn vertex_attrib2f(&self, Idl(index): Idl<u32>, Idl(v0): Idl<f64>, Idl(v1): Idl<f64>) {
        canvas_c::canvas_native_webgl_vertex_attrib2f(index, v0 as f32, v1 as f32, self.state);
    }

    #[napi(js_name = "vertexAttrib2fv")]
    pub fn vertex_attrib2fv(&self, Idl(index): Idl<u32>, value: Either<Seq<f64>, Float32Array>) {
        match value {
            Either::A(array) => {
                let array = array.into_iter().map(|v| v as f32).collect::<Vec<f32>>();
                canvas_c::canvas_native_webgl_vertex_attrib2fv(index, array.as_ptr(), array.len(), self.state);
            }
            Either::B(buffer) => {
                canvas_c::canvas_native_webgl_vertex_attrib2fv(index, buffer.as_ptr(), buffer.len(), self.state);
            }
        }
    }

    #[napi(js_name = "vertexAttrib3f")]
    pub fn vertex_attrib3f(&self, Idl(index): Idl<u32>, Idl(v0): Idl<f64>, Idl(v1): Idl<f64>, Idl(v2): Idl<f64>) {
        canvas_c::canvas_native_webgl_vertex_attrib3f(index, v0 as f32, v1 as f32, v2 as f32, self.state);
    }

    #[napi(js_name = "vertexAttrib3fv")]
    pub fn vertex_attrib3fv(&self, Idl(index): Idl<u32>, value: Either<Seq<f64>, Float32Array>) {
        match value {
            Either::A(array) => {
                let array = array.into_iter().map(|v| v as f32).collect::<Vec<f32>>();
                canvas_c::canvas_native_webgl_vertex_attrib3fv(index, array.as_ptr(), array.len(), self.state);
            }
            Either::B(buffer) => {
                canvas_c::canvas_native_webgl_vertex_attrib3fv(index, buffer.as_ptr(), buffer.len(), self.state);
            }
        }
    }

    #[napi(js_name = "vertexAttrib4f")]
    pub fn vertex_attrib4f(&self, Idl(index): Idl<u32>, Idl(v0): Idl<f64>, Idl(v1): Idl<f64>, Idl(v2): Idl<f64>, Idl(v3): Idl<f64>) {
        canvas_c::canvas_native_webgl_vertex_attrib4f(index, v0 as f32, v1 as f32, v2 as f32, v3 as f32, self.state);
    }

    #[napi(js_name = "vertexAttrib4fv")]
    pub fn vertex_attrib4fv(&self, Idl(index): Idl<u32>, value: Either<Seq<f64>, Float32Array>) {
        match value {
            Either::A(array) => {
                let array = array.into_iter().map(|v| v as f32).collect::<Vec<f32>>();
                canvas_c::canvas_native_webgl_vertex_attrib4fv(index, array.as_ptr(), array.len(), self.state);
            }
            Either::B(buffer) => {
                canvas_c::canvas_native_webgl_vertex_attrib4fv(index, buffer.as_ptr(), buffer.len(), self.state);
            }
        }
    }

    #[napi(
        ts_args_type = "index: number, size: number, type: number, normalized: boolean, stride: number, offset: number"
    )]
    pub fn vertex_attrib_pointer(&self, Idl(index): Idl<u32>, Idl(size): Idl<i32>, Idl(type_): Idl<u32>, Idl(normalized): Idl<bool>, Idl(stride): Idl<i32>, Idl(offset): Idl<i64>) {
        canvas_c::canvas_native_webgl_vertex_attrib_pointer(
            index, size, type_, normalized, stride, offset as isize, self.state,
        )
    }

    #[napi]
    pub fn viewport(&self, Idl(x): Idl<i32>, Idl(y): Idl<i32>, Idl(width): Idl<i32>, Idl(height): Idl<i32>) {
        canvas_c::canvas_native_webgl_viewport(x, y, width, height, self.state);
    }


    #[napi(js_name = "__toDataURL")]
    pub fn __to_data_url(&self, format: Option<String>, encoderOptions: Option<f64>) -> String {
        self.to_data_url(format, encoderOptions)
    }

    /// Whether the drawing buffer is read back bottom-up (UNPACK_FLIP_Y_WEBGL state).
    #[napi(getter, js_name = "__flipY")]
    pub fn __flip_y(&self) -> bool {
        canvas_c::canvas_native_webgl_state_get_flip_y(self.state)
    }

    /// The supported extension names, comma-separated.
    #[napi(js_name = "__getSupportedExtensions")]
    pub fn __get_supported_extensions(&self) -> String {
        let ret = canvas_c::canvas_native_webgl_get_supported_extensions_to_string(self.state);
        if ret.is_null() {
            return String::new();
        }
        unsafe { CString::from_raw(ret as _) }.to_string_lossy().into_owned()
    }

    #[napi(js_name = "__resized")]
    pub fn __resized(&self) {
        canvas_c::canvas_native_webgl_resized(self.state);
    }

    /// `__startRaf` / `__stopRaf`: a paused context keeps its pending frame but is not presented.
    #[napi(js_name = "__startRaf")]
    pub fn __start_raf(&self) {
        self.frame.set_paused(false);
    }

    #[napi(js_name = "__stopRaf")]
    pub fn __stop_raf(&self) {
        self.frame.set_paused(true);
    }

    #[napi(getter)]
    pub fn continuous_render_mode(&self) -> bool {
        self.continuous_render.get()
    }

    #[napi(setter)]
    pub fn set_continuous_render_mode(&self, Idl(value): Idl<bool>) {
        self.continuous_render.set(value);
    }

    #[napi(js_name = "toDataURL")]
    pub fn to_data_url(&self, format: Option<String>, encoderOptions: Option<f64>) -> String {
        let c_str = CString::new(format.unwrap_or("image/png".to_string())).unwrap();
        let quality = encoderOptions
            .map(|v| v as f32)
            .unwrap_or(0.92)
            .try_into()
            .unwrap_or(0.92);
        let quality: u32 = (quality * 100.) as u32;
        let ret = canvas_c::canvas_native_webgl_to_data_url(self.state, c_str.as_ptr(), quality);
        unsafe { CString::from_raw(ret as _).to_string_lossy().to_string() }
    }

    #[napi(js_name = "setXRCompatible")]
    pub fn set_xr_compatible(&self, Idl(compatible): Idl<bool>) {
        canvas_c::canvas_native_webgl_set_xr_compatible(compatible, self.state);
    }

    #[napi(js_name = "__createXROpaqueFramebuffer")]
    pub fn create_xr_opaque_framebuffer(
        &self,
        color_texture: Option<u32>,
        depth_texture: Option<u32>,
        width: Option<u32>,
        height: Option<u32>,
        depth: Option<bool>,
        stencil: Option<bool>,
        antialias: Option<bool>,
    ) -> Option<web_g_l_framebuffer> {
        let buffer = canvas_c::canvas_native_webgl_create_xr_opaque_framebuffer(
            color_texture.unwrap_or(0),
            depth_texture.unwrap_or(0),
            width.unwrap_or(1),
            height.unwrap_or(1),
            depth.unwrap_or(true),
            stencil.unwrap_or(false),
            antialias.unwrap_or(false),
            self.state,
        );
        (buffer != 0).then_some(web_g_l_framebuffer { buffer })
    }

    #[napi(js_name = "__setXROpaqueFramebufferActive")]
    pub fn set_xr_opaque_framebuffer_active(
        &self,
        framebuffer: crate::gl::GLObject<web_g_l_framebuffer>,
        Idl(active): Idl<bool>,
    ) {
        let id = framebuffer.name(|f| f.buffer);
        if id != 0 {
            canvas_c::canvas_native_webgl_set_xr_opaque_framebuffer_active(id, active, self.state);
        }
    }

    #[napi(js_name = "__attachXRColorTexture")]
    pub fn attach_xr_color_texture(
        &self,
        framebuffer: crate::gl::GLObject<web_g_l_framebuffer>,
        Idl(gl_texture): Idl<u32>,
    ) {
        let id = framebuffer.name(|f| f.buffer);
        if id != 0 {
            canvas_c::canvas_native_webgl_attach_xr_opaque_framebuffer_color_texture(
                id,
                gl_texture,
                self.state,
            );
        }
    }

    #[napi(js_name = "__attachXRD3D11Texture")]
    pub fn attach_xr_d3d11_texture(
        &self,
        framebuffer: crate::gl::GLObject<web_g_l_framebuffer>,
        Idl(d3d11_tex_ptr): Idl<f64>,
    ) {
        let id = framebuffer.name(|f| f.buffer);
        if id != 0 && d3d11_tex_ptr.is_finite() && d3d11_tex_ptr > 0.0 {
            let ptr = d3d11_tex_ptr as u64 as usize;
            let state = unsafe { &mut *self.state };
            state.call_sync(|state| {
                state.attach_xr_opaque_framebuffer_d3d11_texture(id, ptr);
            });
        }
    }

    #[napi(js_name = "__destroyXROpaqueFramebuffer")]
    pub fn destroy_xr_opaque_framebuffer(
        &self,
        framebuffer: crate::gl::GLObject<web_g_l_framebuffer>,
    ) {
        let id = framebuffer.name(|f| f.buffer);
        if id != 0 {
            canvas_c::canvas_native_webgl_destroy_xr_opaque_framebuffer(id, self.state);
        }
    }

    #[napi(js_name = "__flushXR")]
    pub fn flush_xr(&self) {
        canvas_c::canvas_native_webgl_flush_xr(self.state);
    }

    #[napi(js_name = "__getXRGraphicsBinding")]
    pub fn get_xr_graphics_binding(&self) -> crate::gl::context_attributes::XRGraphicsBinding {
        let binding = canvas_c::canvas_native_webgl_get_xr_graphics_binding(self.state);
        crate::gl::context_attributes::XRGraphicsBinding::from_c(binding)
    }
    }
  };
}
