#[macro_export]
macro_rules! webgl_context_imports {
  () => {
    use crate::gl::webgl_buffer::WebGLBuffer;
    use crate::gl::webgl_framebuffer::web_g_l_framebuffer;
    use crate::gl::webgl_program::WebGLProgram;
    use crate::gl::webgl_renderbuffer::WebGLRenderbuffer;
    use crate::gl::webgl_shader::WebGLShader;
    use crate::gl::webgl_texture::WebGLTexture;

    use napi::*;
    use crate::webidl::{Idl, Seq};

    use crate::gl::webgl_active_info::web_g_l_active_info;
    use crate::gl::webgl_shader_precision_format::web_g_l_shader_precision_format;
    use crate::gl::webgl_uniform_location::WebGLUniformLocation;
    use canvas_c::{WebGLExtension, WebGLResultType, WebGLState};
    use std::ffi::{c_void, CString, IntoStringError};

    use canvas_c::InvalidateState;

    use crate::gl::extensions::{
      w_e_b_g_l_lose_context, ANGLE_instanced_arrays, EXT_blend_minmax, EXT_color_buffer_float,
      EXT_color_buffer_half_float, EXT_disjoint_timer_query, EXT_disjoint_timer_query_webgl2,
      EXT_sRGB, EXT_shader_texture_lod, EXT_texture_compression_bptc,
      EXT_texture_filter_anisotropic, KHR_parallel_shader_compile, OES_element_index_uint, OES_fbo_render_mipmap,
      OES_standard_derivatives, OES_texture_float, OES_texture_float_linear,
      OES_texture_half_float, OES_texture_half_float_linear, OES_vertex_array_object,
      WEBGL_color_buffer_float, WEBGL_compressed_texture_astc, WEBGL_compressed_texture_atc, WEBGL_debug_renderer_info, WEBGL_clip_cull_distance, WEBGL_compressed_texture_etc,
      WEBGL_compressed_texture_etc1, WEBGL_compressed_texture_pvrtc, WEBGL_compressed_texture_s3tc,
      WEBGL_compressed_texture_s3tc_srgb, WEBGL_depth_texture, WEBGL_draw_buffers,
      WEBGL_multi_draw,
    };
    use napi::bindgen_prelude::{
      Array, Buffer, ClassInstance, Either3, Either4, Either5, Either6, Either7, Either9,
      Float32Array, Int32Array, ObjectFinalize, Uint32Array, Unknown,
    };
    use napi::bindgen_prelude::Null;
    use crate::js::AnyArrayBuffer;
    use crate::js::ToJs;
    use std::sync::Arc;
  };
}
