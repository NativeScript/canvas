//! WebGL extension objects, with the members the V8 bindings' templates give them: `ext_name`
//! (packages/canvas's `getExtension` switches on it), the extension's constants and its methods,
//! under the web names (`drawArraysInstancedANGLE`, not napi-rs's `drawArraysInstancedAngle`).

use crate::js::ToJs;
use napi::bindgen_prelude::{ClassInstance, Either, Int32Array, Null, ObjectFinalize, Uint32Array, Unknown};
use napi::*;
use napi_derive::napi;

use crate::gl::constants::{define, Constants};
use crate::webidl::{Idl, Seq};
use std::ffi::CStr;

/// An extension that only adds constants: class `$js`, with `ext_name` and its `CONSTANTS`.
macro_rules! constant_extension {
  ($rust:ident, $js:literal $(, $name:literal = $value:expr)* $(,)?) => {
    #[napi(js_name = $js)]
    pub struct $rust;

    #[napi]
    impl $rust {
      #[napi(getter, js_name = "ext_name")]
      pub fn ext_name(&self) -> &'static str {
        $js
      }
    }

    impl $rust {
      pub(crate) const CONSTANTS: &Constants = &[$(($name, $value)),*];
    }
  };
}

constant_extension!(OES_fbo_render_mipmap, "OES_fbo_render_mipmap");

constant_extension!(
  EXT_blend_minmax,
  "EXT_blend_minmax",
  "MIN_EXT" = 0x8007,
  "MAX_EXT" = 0x8008,
);

constant_extension!(
  EXT_color_buffer_half_float,
  "EXT_color_buffer_half_float",
  "RGBA16F_EXT" = 0x881A,
  "RGB16F_EXT" = 0x881B,
  "FRAMEBUFFER_ATTACHMENT_COMPONENT_TYPE_EXT" = 0x8211,
  "UNSIGNED_NORMALIZED_EXT" = 0x8C17,
);

// WebGL 2's float render targets (the formats are core; the extension makes them renderable).
constant_extension!(
  EXT_color_buffer_float,
  "EXT_color_buffer_float",
  "R16F" = 0x822D,
  "RG16F" = 0x822F,
  "RGB16F" = 0x881B,
  "R32F" = 0x822E,
  "RG32F" = 0x8230,
  "RGBA32F" = 0x8814,
  "R11F_G11F_B10F" = 0x8C3A,
);

constant_extension!(
  EXT_sRGB,
  "EXT_sRGB",
  "SRGB_EXT" = 0x8C40,
  "SRGB_ALPHA_EXT" = 0x8C42,
  "SRGB8_ALPHA8_EXT" = 0x8C43,
  "FRAMEBUFFER_ATTACHMENT_COLOR_ENCODING_EXT" = 0x8210,
);

constant_extension!(EXT_shader_texture_lod, "EXT_shader_texture_lod");

constant_extension!(
  KHR_parallel_shader_compile,
  "KHR_parallel_shader_compile",
  "COMPLETION_STATUS_KHR" = 0x91B1,
);

constant_extension!(
  EXT_texture_filter_anisotropic,
  "EXT_texture_filter_anisotropic",
  "TEXTURE_MAX_ANISOTROPY_EXT" = 0x84FE,
  "MAX_TEXTURE_MAX_ANISOTROPY_EXT" = 0x84FF,
);

constant_extension!(
  OES_element_index_uint,
  "OES_element_index_uint",
  "UNSIGNED_INT" = 0x1405,
);

constant_extension!(OES_standard_derivatives, "OES_standard_derivatives",
  "FRAGMENT_SHADER_DERIVATIVE_HINT_OES" = 0x8B8B,
);

constant_extension!(OES_texture_float, "OES_texture_float");

constant_extension!(OES_texture_float_linear, "OES_texture_float_linear");

constant_extension!(
  OES_texture_half_float,
  "OES_texture_half_float",
  "HALF_FLOAT_OES" = 0x8D61,
);

constant_extension!(OES_texture_half_float_linear, "OES_texture_half_float_linear");

constant_extension!(
  WEBGL_color_buffer_float,
  "WEBGL_color_buffer_float",
  "RGBA32F_EXT" = 0x8814,
  "RGB32F_EXT" = 0x8815,
  "FRAMEBUFFER_ATTACHMENT_COMPONENT_TYPE_EXT" = 0x8211,
  "UNSIGNED_NORMALIZED_EXT" = 0x8C17,
);

constant_extension!(
  WEBGL_compressed_texture_atc,
  "WEBGL_compressed_texture_atc",
  "COMPRESSED_RGB_ATC_WEBGL" = 0x8C92,
  "COMPRESSED_RGBA_ATC_EXPLICIT_ALPHA_WEBGL" = 0x8C93,
  "COMPRESSED_RGBA_ATC_INTERPOLATED_ALPHA_WEBGL" = 0x87EE,
);

constant_extension!(
  WEBGL_compressed_texture_etc,
  "WEBGL_compressed_texture_etc",
  "COMPRESSED_R11_EAC" = 0x9270,
  "COMPRESSED_SIGNED_R11_EAC" = 0x9271,
  "COMPRESSED_RG11_EAC" = 0x9272,
  "COMPRESSED_SIGNED_RG11_EAC" = 0x9273,
  "COMPRESSED_RGB8_ETC2" = 0x9274,
  "COMPRESSED_SRGB8_ETC2" = 0x9275,
  "COMPRESSED_RGB8_PUNCHTHROUGH_ALPHA1_ETC2" = 0x9276,
  "COMPRESSED_SRGB8_PUNCHTHROUGH_ALPHA1_ETC2" = 0x9277,
  "COMPRESSED_RGBA8_ETC2_EAC" = 0x9278,
  "COMPRESSED_SRGB8_ALPHA8_ETC2_EAC" = 0x9279,
);

constant_extension!(
  WEBGL_compressed_texture_etc1,
  "WEBGL_compressed_texture_etc1",
  "COMPRESSED_RGB_ETC1_WEBGL" = 0x8D64,
);

constant_extension!(
  WEBGL_compressed_texture_pvrtc,
  "WEBGL_compressed_texture_pvrtc",
  "COMPRESSED_RGB_PVRTC_4BPPV1_IMG" = 0x8C00,
  "COMPRESSED_RGB_PVRTC_2BPPV1_IMG" = 0x8C01,
  "COMPRESSED_RGBA_PVRTC_4BPPV1_IMG" = 0x8C02,
  "COMPRESSED_RGBA_PVRTC_2BPPV1_IMG" = 0x8C03,
);

constant_extension!(
  WEBGL_compressed_texture_s3tc,
  "WEBGL_compressed_texture_s3tc",
  "COMPRESSED_RGB_S3TC_DXT1_EXT" = 0x83F0,
  "COMPRESSED_RGBA_S3TC_DXT1_EXT" = 0x83F1,
  "COMPRESSED_RGBA_S3TC_DXT3_EXT" = 0x83F2,
  "COMPRESSED_RGBA_S3TC_DXT5_EXT" = 0x83F3,
);

constant_extension!(
  WEBGL_compressed_texture_s3tc_srgb,
  "WEBGL_compressed_texture_s3tc_srgb",
  "COMPRESSED_SRGB_S3TC_DXT1_EXT" = 0x8C4C,
  "COMPRESSED_SRGB_ALPHA_S3TC_DXT1_EXT" = 0x8C4D,
  "COMPRESSED_SRGB_ALPHA_S3TC_DXT3_EXT" = 0x8C4E,
  "COMPRESSED_SRGB_ALPHA_S3TC_DXT5_EXT" = 0x8C4F,
);

constant_extension!(
  EXT_texture_compression_bptc,
  "EXT_texture_compression_bptc",
  "COMPRESSED_RGBA_BPTC_UNORM_EXT" = 0x8E8C,
  "COMPRESSED_SRGB_ALPHA_BPTC_UNORM_EXT" = 0x8E8D,
  "COMPRESSED_RGB_BPTC_SIGNED_FLOAT_EXT" = 0x8E8E,
  "COMPRESSED_RGB_BPTC_UNSIGNED_FLOAT_EXT" = 0x8E8F,
);

constant_extension!(
  WEBGL_clip_cull_distance,
  "WEBGL_clip_cull_distance",
  "MAX_CLIP_DISTANCES_WEBGL" = 0x0D32,
  "MAX_CULL_DISTANCES_WEBGL" = 0x82F9,
  "MAX_COMBINED_CLIP_AND_CULL_DISTANCES_WEBGL" = 0x82FA,
  "CLIP_DISTANCE0_WEBGL" = 0x3000,
  "CLIP_DISTANCE1_WEBGL" = 0x3001,
  "CLIP_DISTANCE2_WEBGL" = 0x3002,
  "CLIP_DISTANCE3_WEBGL" = 0x3003,
  "CLIP_DISTANCE4_WEBGL" = 0x3004,
  "CLIP_DISTANCE5_WEBGL" = 0x3005,
  "CLIP_DISTANCE6_WEBGL" = 0x3006,
  "CLIP_DISTANCE7_WEBGL" = 0x3007,
);

constant_extension!(
  WEBGL_debug_renderer_info,
  "WEBGL_debug_renderer_info",
  "UNMASKED_VENDOR_WEBGL" = 0x9245,
  "UNMASKED_RENDERER_WEBGL" = 0x9246,
);

#[napi(js_name = "WEBGL_compressed_texture_astc")]
pub struct WEBGL_compressed_texture_astc {
  pub(crate) hdr: bool,
}

#[napi]
impl WEBGL_compressed_texture_astc {
  #[napi(getter, js_name = "ext_name")]
  pub fn ext_name(&self) -> &'static str {
    "WEBGL_compressed_texture_astc"
  }

  #[napi(js_name = "getSupportedProfiles")]
  pub fn get_supported_profiles(&self) -> Vec<&'static str> {
    if self.hdr { vec!["ldr", "hdr"] } else { vec!["ldr"] }
  }
}

impl WEBGL_compressed_texture_astc {
  pub(crate) const CONSTANTS: &Constants = &[
    ("COMPRESSED_RGBA_ASTC_4x4_KHR", 0x93B0),
    ("COMPRESSED_RGBA_ASTC_5x4_KHR", 0x93B1),
    ("COMPRESSED_RGBA_ASTC_5x5_KHR", 0x93B2),
    ("COMPRESSED_RGBA_ASTC_6x5_KHR", 0x93B3),
    ("COMPRESSED_RGBA_ASTC_6x6_KHR", 0x93B4),
    ("COMPRESSED_RGBA_ASTC_8x5_KHR", 0x93B5),
    ("COMPRESSED_RGBA_ASTC_8x6_KHR", 0x93B6),
    ("COMPRESSED_RGBA_ASTC_8x8_KHR", 0x93B7),
    ("COMPRESSED_RGBA_ASTC_10x5_KHR", 0x93B8),
    ("COMPRESSED_RGBA_ASTC_10x6_KHR", 0x93B9),
    ("COMPRESSED_RGBA_ASTC_10x8_KHR", 0x93BA),
    ("COMPRESSED_RGBA_ASTC_10x10_KHR", 0x93BB),
    ("COMPRESSED_RGBA_ASTC_12x10_KHR", 0x93BC),
    ("COMPRESSED_RGBA_ASTC_12x12_KHR", 0x93BD),
    ("COMPRESSED_SRGB8_ALPHA8_ASTC_4x4_KHR", 0x93D0),
    ("COMPRESSED_SRGB8_ALPHA8_ASTC_5x4_KHR", 0x93D1),
    ("COMPRESSED_SRGB8_ALPHA8_ASTC_5x5_KHR", 0x93D2),
    ("COMPRESSED_SRGB8_ALPHA8_ASTC_6x5_KHR", 0x93D3),
    ("COMPRESSED_SRGB8_ALPHA8_ASTC_6x6_KHR", 0x93D4),
    ("COMPRESSED_SRGB8_ALPHA8_ASTC_8x5_KHR", 0x93D5),
    ("COMPRESSED_SRGB8_ALPHA8_ASTC_8x6_KHR", 0x93D6),
    ("COMPRESSED_SRGB8_ALPHA8_ASTC_8x8_KHR", 0x93D7),
    ("COMPRESSED_SRGB8_ALPHA8_ASTC_10x5_KHR", 0x93D8),
    ("COMPRESSED_SRGB8_ALPHA8_ASTC_10x6_KHR", 0x93D9),
    ("COMPRESSED_SRGB8_ALPHA8_ASTC_10x8_KHR", 0x93DA),
    ("COMPRESSED_SRGB8_ALPHA8_ASTC_10x10_KHR", 0x93DB),
    ("COMPRESSED_SRGB8_ALPHA8_ASTC_12x10_KHR", 0x93DC),
    ("COMPRESSED_SRGB8_ALPHA8_ASTC_12x12_KHR", 0x93DD),
  ];
}

constant_extension!(
  WEBGL_depth_texture,
  "WEBGL_depth_texture",
  "UNSIGNED_INT_24_8_WEBGL" = 0x84FA,
);

#[napi(js_name = "ANGLE_instanced_arrays", custom_finalize)]
pub struct ANGLE_instanced_arrays(pub(crate) *const canvas_c::ANGLE_instanced_arrays);

impl ObjectFinalize for ANGLE_instanced_arrays {
  fn finalize(self, _: Env) -> Result<()> {
    canvas_c::canvas_native_webgl_ANGLE_instanced_arrays_destroy(self.0 as _);
    Ok(())
  }
}

#[napi]
impl ANGLE_instanced_arrays {
  #[napi(getter, js_name = "ext_name")]
  pub fn ext_name(&self) -> &'static str {
    "ANGLE_instanced_arrays"
  }

  #[napi(js_name = "drawArraysInstancedANGLE")]
  pub fn draw_arrays_instanced_angle(&self, Idl(mode): Idl<u32>, Idl(first): Idl<i32>, Idl(count): Idl<i32>, Idl(primcount): Idl<i32>) {
    canvas_c::canvas_native_webgl_angle_instanced_arrays_draw_arrays_instanced_angle(
      mode, first, count, primcount, self.0,
    )
  }

  #[napi(
    js_name = "drawElementsInstancedANGLE",
    ts_args_type = "mode: number, count: number, type: number, offset: number, primcount: number"
  )]
  pub fn draw_elements_instanced_angle(
    &self,
    Idl(mode): Idl<u32>,
    Idl(count): Idl<i32>,
    Idl(type_): Idl<u32>,
    Idl(offset): Idl<i32>,
    Idl(primcount): Idl<i32>,
  ) {
    canvas_c::canvas_native_webgl_angle_instanced_arrays_draw_elements_instanced_angle(
      mode, count, type_, offset, primcount, self.0,
    )
  }

  #[napi(js_name = "vertexAttribDivisorANGLE")]
  pub fn vertex_attrib_divisor_angle(&self, Idl(index): Idl<u32>, Idl(divisor): Idl<u32>) {
    canvas_c::canvas_native_webgl_angle_instanced_arrays_vertex_attrib_divisor_angle(
      index, divisor, self.0,
    )
  }
}

impl ANGLE_instanced_arrays {
  pub(crate) const CONSTANTS: &Constants = &[
    ("VERTEX_ATTRIB_ARRAY_DIVISOR_ANGLE", 0x88FE),
  ];
}

#[napi(js_name = "EXT_disjoint_timer_query", custom_finalize)]
pub struct EXT_disjoint_timer_query(pub(crate) *const canvas_c::EXT_disjoint_timer_query);

impl ObjectFinalize for EXT_disjoint_timer_query {
  fn finalize(self, _: Env) -> Result<()> {
    canvas_c::canvas_native_webgl_EXT_disjoint_timer_query_destroy(self.0 as _);
    Ok(())
  }
}

#[napi]
impl EXT_disjoint_timer_query {
  #[napi(getter, js_name = "ext_name")]
  pub fn ext_name(&self) -> &'static str {
    "EXT_disjoint_timer_query"
  }

  #[napi]
  pub fn create_query_ext(&self) -> Option<u32> {
    let id = canvas_c::canvas_native_webgl_ext_disjoint_timer_query_create_query_ext(self.0);
    (id != 0).then_some(id)
  }

  #[napi]
  pub fn delete_query_ext(&self, Idl(query): Idl<u32>) {
    canvas_c::canvas_native_webgl_ext_disjoint_timer_query_delete_query_ext(query, self.0)
  }

  #[napi]
  pub fn is_query_ext(&self, Idl(query): Idl<u32>) -> bool {
    canvas_c::canvas_native_webgl_ext_disjoint_timer_query_is_query_ext(query, self.0)
  }

  #[napi]
  pub fn begin_query_ext(&self, Idl(target): Idl<u32>, Idl(query): Idl<u32>) {
    canvas_c::canvas_native_webgl_ext_disjoint_timer_query_begin_query_ext(target, query, self.0)
  }

  #[napi]
  pub fn end_query_ext(&self, Idl(target): Idl<u32>) {
    canvas_c::canvas_native_webgl_ext_disjoint_timer_query_end_query_ext(target, self.0)
  }

  #[napi]
  pub fn query_counter_ext(&self, Idl(query): Idl<u32>, Idl(target): Idl<u32>) {
    canvas_c::canvas_native_webgl_ext_disjoint_timer_query_query_counter_ext(query, target, self.0)
  }

  #[napi]
  pub fn get_query_ext(&self, Idl(target): Idl<u32>, Idl(pname): Idl<u32>) -> i32 {
    canvas_c::canvas_native_webgl_ext_disjoint_timer_query_get_query_ext(target, pname, self.0)
  }

  #[napi]
  pub fn get_query_object_ext<'env>(
    &self,
    env: &'env Env,
    Idl(target): Idl<u32>,
    Idl(pname): Idl<u32>,
  ) -> Result<Unknown<'env>> {
    let obj = canvas_c::canvas_native_webgl_ext_disjoint_timer_query_get_query_object_ext(
      target, pname, self.0,
    );
    if obj.is_null() {
      return Null.to_js(env);
    }

    // QUERY_RESULT_AVAILABLE
    if pname == 0x8867 {
      let ret = canvas_c::canvas_native_webgl_result_get_bool(obj as _);
      canvas_c::canvas_native_webgl_WebGLResult_destroy(obj);
      return ret.to_js(env);
    }
    let ret = canvas_c::canvas_native_webgl_result_get_f64(obj as _);
    canvas_c::canvas_native_webgl_WebGLResult_destroy(obj);
    ret.to_js(env)
  }

  /// The V8 bindings' name for `getQueryObjectExt`.
  #[napi]
  pub fn get_query_parameter_ext<'env>(
    &self,
    env: &'env Env,
    Idl(query): Idl<u32>,
    Idl(pname): Idl<u32>,
  ) -> Result<Unknown<'env>> {
    self.get_query_object_ext(env, Idl(query), Idl(pname))
  }
}

impl EXT_disjoint_timer_query {
  pub(crate) const CONSTANTS: &Constants = &[
    ("QUERY_COUNTER_BITS_EXT", 0x8864),
    ("CURRENT_QUERY_EXT", 0x8865),
    ("QUERY_RESULT_EXT", 0x8866),
    ("QUERY_RESULT_AVAILABLE_EXT", 0x8867),
    ("TIME_ELAPSED_EXT", 0x88BF),
    ("TIMESTAMP_EXT", 0x8E28),
    ("GPU_DISJOINT_EXT", 0x8FBB),
  ];
}

/// WebGL 2's timer queries use the context's query calls; this adds the constants and
/// `queryCounterEXT`.
#[napi(js_name = "EXT_disjoint_timer_query_webgl2", custom_finalize)]
pub struct EXT_disjoint_timer_query_webgl2(
  pub(crate) *const canvas_c::EXT_disjoint_timer_query_webgl2,
);

impl ObjectFinalize for EXT_disjoint_timer_query_webgl2 {
  fn finalize(self, _: Env) -> Result<()> {
    canvas_c::canvas_native_webgl_EXT_disjoint_timer_query_webgl2_destroy(self.0 as _);
    Ok(())
  }
}

#[napi]
impl EXT_disjoint_timer_query_webgl2 {
  #[napi(getter, js_name = "ext_name")]
  pub fn ext_name(&self) -> &'static str {
    "EXT_disjoint_timer_query_webgl2"
  }

  #[napi(js_name = "queryCounterEXT")]
  pub fn query_counter_ext(&self, query: ClassInstance<crate::gl2::webgl_query::WebGLQuery>, Idl(target): Idl<u32>) {
    canvas_c::canvas_native_webgl_ext_disjoint_timer_query_webgl2_query_counter_ext(
      query.0, target, self.0,
    )
  }
}

impl EXT_disjoint_timer_query_webgl2 {
  pub(crate) const CONSTANTS: &Constants = &[
    ("QUERY_COUNTER_BITS_EXT", 0x8864),
    ("TIME_ELAPSED_EXT", 0x88BF),
    ("TIMESTAMP_EXT", 0x8E28),
    ("GPU_DISJOINT_EXT", 0x8FBB),
  ];
}

type DrawList = Either<Int32Array, Vec<i32>>;

fn draw_list(list: &DrawList) -> (*const i32, usize) {
  match list {
    Either::A(array) => (array.as_ptr(), array.len()),
    Either::B(array) => (array.as_ptr(), array.len()),
  }
}

#[napi(js_name = "WEBGL_multi_draw", custom_finalize)]
pub struct WEBGL_multi_draw(pub(crate) *const canvas_c::WEBGL_multi_draw);

impl ObjectFinalize for WEBGL_multi_draw {
  fn finalize(self, _: Env) -> Result<()> {
    canvas_c::canvas_native_webgl_WEBGL_multi_draw_destroy(self.0 as _);
    Ok(())
  }
}

#[napi]
impl WEBGL_multi_draw {
  #[napi(getter, js_name = "ext_name")]
  pub fn ext_name(&self) -> &'static str {
    "WEBGL_multi_draw"
  }

  #[napi(js_name = "multiDrawArraysWEBGL")]
  pub fn multi_draw_arrays_webgl(
    &self,
    Idl(mode): Idl<u32>,
    firsts: DrawList,
    Idl(firsts_offset): Idl<i32>,
    counts: DrawList,
    Idl(counts_offset): Idl<i32>,
    Idl(drawcount): Idl<i32>,
  ) {
    let (firsts, firsts_len) = draw_list(&firsts);
    let (counts, counts_len) = draw_list(&counts);
    canvas_c::canvas_native_webgl_multi_draw_arrays(
      mode, firsts, firsts_len, firsts_offset, counts, counts_len, counts_offset, drawcount,
      self.0,
    )
  }

  #[napi(js_name = "multiDrawElementsWEBGL")]
  pub fn multi_draw_elements_webgl(
    &self,
    Idl(mode): Idl<u32>,
    counts: DrawList,
    Idl(counts_offset): Idl<i32>,
    Idl(type_): Idl<u32>,
    offsets: DrawList,
    Idl(offsets_offset): Idl<i32>,
    Idl(drawcount): Idl<i32>,
  ) {
    let (counts, counts_len) = draw_list(&counts);
    let (offsets, offsets_len) = draw_list(&offsets);
    canvas_c::canvas_native_webgl_multi_draw_elements(
      mode, counts, counts_len, counts_offset, type_, offsets, offsets_len, offsets_offset,
      drawcount, self.0,
    )
  }

  #[napi(js_name = "multiDrawArraysInstancedWEBGL")]
  pub fn multi_draw_arrays_instanced_webgl(
    &self,
    Idl(mode): Idl<u32>,
    firsts: DrawList,
    Idl(firsts_offset): Idl<i32>,
    counts: DrawList,
    Idl(counts_offset): Idl<i32>,
    instance_counts: DrawList,
    Idl(instance_counts_offset): Idl<i32>,
    Idl(drawcount): Idl<i32>,
  ) {
    let (firsts, firsts_len) = draw_list(&firsts);
    let (counts, counts_len) = draw_list(&counts);
    let (instance_counts, instance_counts_len) = draw_list(&instance_counts);
    canvas_c::canvas_native_webgl_multi_draw_arrays_instanced(
      mode, firsts, firsts_len, firsts_offset, counts, counts_len, counts_offset, instance_counts,
      instance_counts_len, instance_counts_offset, drawcount, self.0,
    )
  }

  #[napi(js_name = "multiDrawElementsInstancedWEBGL")]
  pub fn multi_draw_elements_instanced_webgl(
    &self,
    Idl(mode): Idl<u32>,
    counts: DrawList,
    Idl(counts_offset): Idl<i32>,
    Idl(type_): Idl<u32>,
    offsets: DrawList,
    Idl(offsets_offset): Idl<i32>,
    instance_counts: DrawList,
    Idl(instance_counts_offset): Idl<i32>,
    Idl(drawcount): Idl<i32>,
  ) {
    let (counts, counts_len) = draw_list(&counts);
    let (offsets, offsets_len) = draw_list(&offsets);
    let (instance_counts, instance_counts_len) = draw_list(&instance_counts);
    canvas_c::canvas_native_webgl_multi_draw_elements_instanced(
      mode, counts, counts_len, counts_offset, type_, offsets, offsets_len, offsets_offset,
      instance_counts, instance_counts_len, instance_counts_offset, drawcount, self.0,
    )
  }
}

#[napi(js_name = "OES_vertex_array_object", custom_finalize)]
pub struct OES_vertex_array_object(pub(crate) *const canvas_c::OES_vertex_array_object);

impl ObjectFinalize for OES_vertex_array_object {
  fn finalize(self, _: Env) -> Result<()> {
    canvas_c::canvas_native_webgl_OES_vertex_array_object_destroy(self.0 as _);
    Ok(())
  }
}

#[napi]
impl OES_vertex_array_object {
  #[napi(getter, js_name = "ext_name")]
  pub fn ext_name(&self) -> &'static str {
    "OES_vertex_array_object"
  }

  #[napi(js_name = "createVertexArrayOES")]
  pub fn create_vertex_array_oes(&self) -> Option<u32> {
    let id = canvas_c::canvas_native_webgl_oes_vertex_array_object_create_vertex_array_oes(self.0);
    (id != 0).then_some(id)
  }

  #[napi(js_name = "deleteVertexArrayOES")]
  pub fn delete_vertex_array_oes(&self, Idl(array_object): Idl<u32>) {
    canvas_c::canvas_native_webgl_oes_vertex_array_object_delete_vertex_array_oes(
      array_object,
      self.0,
    )
  }

  #[napi(js_name = "isVertexArrayOES")]
  pub fn is_vertex_array_oes(&self, Idl(array_object): Idl<u32>) -> bool {
    canvas_c::canvas_native_webgl_oes_vertex_array_object_is_vertex_array_oes(array_object, self.0)
  }

  /// `null` unbinds.
  #[napi(js_name = "bindVertexArrayOES")]
  pub fn bind_vertex_array_oes(&self, array_object: Option<u32>) {
    canvas_c::canvas_native_webgl_oes_vertex_array_object_bind_vertex_array_oes(
      array_object.unwrap_or(0),
      self.0,
    )
  }
}

impl OES_vertex_array_object {
  pub(crate) const CONSTANTS: &Constants = &[
    ("VERTEX_ARRAY_BINDING_OES", 0x85B5),
  ];
}

#[napi(js_name = "WEBGL_lose_context", custom_finalize)]
pub struct w_e_b_g_l_lose_context(pub(crate) *const canvas_c::WEBGL_lose_context);

impl ObjectFinalize for w_e_b_g_l_lose_context {
  fn finalize(self, _: Env) -> Result<()> {
    canvas_c::canvas_native_webgl_WEBGL_lose_context_destroy(self.0 as _);
    Ok(())
  }
}

#[napi]
impl w_e_b_g_l_lose_context {
  #[napi(getter, js_name = "ext_name")]
  pub fn ext_name(&self) -> &'static str {
    "WEBGL_lose_context"
  }

  /// True when this call lost the context.
  #[napi]
  pub fn lose_context(&self) -> bool {
    canvas_c::canvas_native_webgl_lose_context_lose_context(self.0)
  }

  /// True when the context came back.
  #[napi]
  pub fn restore_context(&self) -> bool {
    canvas_c::canvas_native_webgl_lose_context_restore_context(self.0)
  }
}

#[napi(js_name = "WEBGL_draw_buffers", custom_finalize)]
pub struct WEBGL_draw_buffers(pub(crate) *const canvas_c::WEBGL_draw_buffers);

impl ObjectFinalize for WEBGL_draw_buffers {
  fn finalize(self, _: Env) -> Result<()> {
    canvas_c::canvas_native_webgl_WEBGL_draw_buffers_destroy(self.0 as _);
    Ok(())
  }
}

#[napi]
impl WEBGL_draw_buffers {
  #[napi(getter, js_name = "ext_name")]
  pub fn ext_name(&self) -> &'static str {
    "WEBGL_draw_buffers"
  }

  #[napi(js_name = "drawBuffersWEBGL")]
  pub fn draw_buffers_webgl(&self, buffers: Either<Seq<u32>, Uint32Array>) {
    let buffers: &[u32] = match &buffers {
      Either::A(buffers) => buffers,
      Either::B(buffers) => buffers,
    };
    canvas_c::canvas_native_webgl_draw_buffers_draw_buffers_webgl(
      buffers.as_ptr(),
      buffers.len(),
      self.0,
    )
  }
}

impl WEBGL_draw_buffers {
  pub(crate) const CONSTANTS: &Constants = &[
    ("MAX_COLOR_ATTACHMENTS_EXT", 0x8CDF),
    ("MAX_DRAW_BUFFERS_EXT", 0x8824),
  ];

  /// `COLOR_ATTACHMENT<n>_EXT` and `DRAW_BUFFER<n>_EXT` for n in 0..16.
  fn numbered_constants() -> impl Iterator<Item = (String, i64)> {
    (0..16).flat_map(|n| [(format!("COLOR_ATTACHMENT{n}_EXT"), 0x8CE0 + n), (format!("DRAW_BUFFER{n}_EXT"), 0x8825 + n)])
  }
}

/// Defines each extension's constants like the context's (`gl::constants`).
pub(crate) fn install_constants(env: sys::napi_env, exports: sys::napi_value) -> Result<()> {
  let classes: &[(&CStr, &Constants)] = &[
    (c"OES_fbo_render_mipmap", OES_fbo_render_mipmap::CONSTANTS),
    (c"EXT_blend_minmax", EXT_blend_minmax::CONSTANTS),
    (c"EXT_color_buffer_half_float", EXT_color_buffer_half_float::CONSTANTS),
    (c"EXT_color_buffer_float", EXT_color_buffer_float::CONSTANTS),
    (c"EXT_sRGB", EXT_sRGB::CONSTANTS),
    (c"EXT_shader_texture_lod", EXT_shader_texture_lod::CONSTANTS),
    (c"KHR_parallel_shader_compile", KHR_parallel_shader_compile::CONSTANTS),
    (c"EXT_texture_filter_anisotropic", EXT_texture_filter_anisotropic::CONSTANTS),
    (c"OES_element_index_uint", OES_element_index_uint::CONSTANTS),
    (c"OES_standard_derivatives", OES_standard_derivatives::CONSTANTS),
    (c"OES_texture_float", OES_texture_float::CONSTANTS),
    (c"OES_texture_float_linear", OES_texture_float_linear::CONSTANTS),
    (c"OES_texture_half_float", OES_texture_half_float::CONSTANTS),
    (c"OES_texture_half_float_linear", OES_texture_half_float_linear::CONSTANTS),
    (c"WEBGL_color_buffer_float", WEBGL_color_buffer_float::CONSTANTS),
    (c"WEBGL_compressed_texture_atc", WEBGL_compressed_texture_atc::CONSTANTS),
    (c"WEBGL_compressed_texture_etc", WEBGL_compressed_texture_etc::CONSTANTS),
    (c"WEBGL_compressed_texture_etc1", WEBGL_compressed_texture_etc1::CONSTANTS),
    (c"WEBGL_compressed_texture_pvrtc", WEBGL_compressed_texture_pvrtc::CONSTANTS),
    (c"WEBGL_compressed_texture_s3tc", WEBGL_compressed_texture_s3tc::CONSTANTS),
    (c"WEBGL_compressed_texture_s3tc_srgb", WEBGL_compressed_texture_s3tc_srgb::CONSTANTS),
    (c"EXT_texture_compression_bptc", EXT_texture_compression_bptc::CONSTANTS),
    (c"WEBGL_clip_cull_distance", WEBGL_clip_cull_distance::CONSTANTS),
    (c"WEBGL_debug_renderer_info", WEBGL_debug_renderer_info::CONSTANTS),
    (c"WEBGL_depth_texture", WEBGL_depth_texture::CONSTANTS),
    (c"WEBGL_compressed_texture_astc", WEBGL_compressed_texture_astc::CONSTANTS),
    (c"ANGLE_instanced_arrays", ANGLE_instanced_arrays::CONSTANTS),
    (c"EXT_disjoint_timer_query", EXT_disjoint_timer_query::CONSTANTS),
    (c"EXT_disjoint_timer_query_webgl2", EXT_disjoint_timer_query_webgl2::CONSTANTS),
    (c"OES_vertex_array_object", OES_vertex_array_object::CONSTANTS),
  ];
  unsafe {
    for (class, constants) in classes {
      define(env, exports, class, constants.iter().copied())?;
    }
    define(
      env,
      exports,
      c"WEBGL_draw_buffers",
      WEBGL_draw_buffers::CONSTANTS.iter().map(|&(name, value)| (name.to_string(), value)).chain(WEBGL_draw_buffers::numbered_constants()),
    )
  }
}
