use std::borrow::Cow;
use std::ffi::CString;
use std::{ffi::CStr, os::raw::c_char};

pub(crate) use canvas_core::ffi::ptr_into_slice;

#[inline]
pub(crate) fn ptr_into_label<'a>(ptr: *const std::ffi::c_char) -> wgpu_core::Label<'a> {
    unsafe { ptr.as_ref() }.and_then(|ptr| {
        unsafe { CStr::from_ptr(ptr) }
            .to_str()
            .map(|value| value.to_string())
            .ok()
            .map(Cow::Owned)
    })
}

#[inline]
pub(crate) fn ptr_into_string(ptr: *const std::ffi::c_char) -> Option<Cow<'static, str>> {
    unsafe {
        if ptr.is_null() {
            return None;
        }
        CStr::from_ptr(ptr)
            .to_str()
            .map(|v| v.into())
            .map(Cow::Owned)
            .ok()
    }
}

#[inline]
pub(crate) fn label_to_ptr(label: Option<Cow<'static, str>>) -> *mut c_char {
    label
        .map(|label| {
            CString::new(label.to_string())
                .map(|label| label.into_raw())
                .unwrap_or(std::ptr::null_mut())
        })
        .unwrap_or(std::ptr::null_mut())
}

/// The name of each optional feature, for both listing and requesting it.
const FEATURES: &[(&str, wgt::Features)] = &[
    ("clip-distances", wgt::Features::CLIP_DISTANCES),
    ("float32-blendable", wgt::Features::FLOAT32_BLENDABLE),
    ("texture-compression-astc-sliced-3d", wgt::Features::TEXTURE_COMPRESSION_ASTC_SLICED_3D),
    ("texture-compression-bc-sliced-3d", wgt::Features::TEXTURE_COMPRESSION_BC_SLICED_3D),
    ("depth-clip-control", wgt::Features::DEPTH_CLIP_CONTROL),
    ("timestamp-query", wgt::Features::TIMESTAMP_QUERY),
    ("indirect-first-instance", wgt::Features::INDIRECT_FIRST_INSTANCE),
    ("shader-f16", wgt::Features::SHADER_F16),
    ("depth32float-stencil8", wgt::Features::DEPTH32FLOAT_STENCIL8),
    ("texture-compression-bc", wgt::Features::TEXTURE_COMPRESSION_BC),
    ("texture-compression-etc2", wgt::Features::TEXTURE_COMPRESSION_ETC2),
    ("texture-compression-astc", wgt::Features::TEXTURE_COMPRESSION_ASTC),
    ("rg11b10ufloat-renderable", wgt::Features::RG11B10UFLOAT_RENDERABLE),
    ("bgra8unorm-storage", wgt::Features::BGRA8UNORM_STORAGE),
    ("float32-filterable", wgt::Features::FLOAT32_FILTERABLE),
    ("dual-source-blending", wgt::Features::DUAL_SOURCE_BLENDING),
    ("primitive-index", wgt::Features::PRIMITIVE_INDEX),
    ("subgroups", wgt::Features::SUBGROUP),
    // Beyond the spec.
    ("immediates", wgt::Features::IMMEDIATES),
    ("texture-format-16-bit-norm", wgt::Features::TEXTURE_FORMAT_16BIT_NORM),
    ("texture-compression-astc-hdr", wgt::Features::TEXTURE_COMPRESSION_ASTC_HDR),
    (
        "texture-adapter-specific-format-features",
        wgt::Features::TEXTURE_ADAPTER_SPECIFIC_FORMAT_FEATURES,
    ),
    ("pipeline-statistics-query", wgt::Features::PIPELINE_STATISTICS_QUERY),
    ("timestamp-query-inside-passes", wgt::Features::TIMESTAMP_QUERY_INSIDE_PASSES),
    ("mappable-primary-buffers", wgt::Features::MAPPABLE_PRIMARY_BUFFERS),
    ("texture-binding-array", wgt::Features::TEXTURE_BINDING_ARRAY),
    ("buffer-binding-array", wgt::Features::BUFFER_BINDING_ARRAY),
    ("storage-resource-binding-array", wgt::Features::STORAGE_RESOURCE_BINDING_ARRAY),
    (
        "sampled-texture-and-storage-buffer-array-non-uniform-indexing",
        wgt::Features::SAMPLED_TEXTURE_AND_STORAGE_BUFFER_ARRAY_NON_UNIFORM_INDEXING,
    ),
    (
        "storage-texture-array-non-uniform-indexing",
        wgt::Features::STORAGE_TEXTURE_ARRAY_NON_UNIFORM_INDEXING,
    ),
    ("partially-bound-binding-array", wgt::Features::PARTIALLY_BOUND_BINDING_ARRAY),
    ("multi-draw-indirect-count", wgt::Features::MULTI_DRAW_INDIRECT_COUNT),
    ("address-mode-clamp-to-zero", wgt::Features::ADDRESS_MODE_CLAMP_TO_ZERO),
    ("address-mode-clamp-to-border", wgt::Features::ADDRESS_MODE_CLAMP_TO_BORDER),
    ("polygon-mode-line", wgt::Features::POLYGON_MODE_LINE),
    ("polygon-mode-point", wgt::Features::POLYGON_MODE_POINT),
    ("conservative-rasterization", wgt::Features::CONSERVATIVE_RASTERIZATION),
    ("vertex-writable-storage", wgt::Features::VERTEX_WRITABLE_STORAGE),
    ("clear-texture", wgt::Features::CLEAR_TEXTURE),
    ("spirv-shader-passthrough", wgt::Features::PASSTHROUGH_SHADERS),
    ("multiview", wgt::Features::MULTIVIEW),
    ("vertex-attribute-64-bit", wgt::Features::VERTEX_ATTRIBUTE_64BIT),
    ("shader-f64", wgt::Features::SHADER_F64),
    ("shader-i16", wgt::Features::SHADER_I16),
    ("shader-early-depth-test", wgt::Features::SHADER_EARLY_DEPTH_TEST),
    ("wgpu-ray-query", wgt::Features::EXPERIMENTAL_RAY_QUERY),
    ("wgpu-ray-hit-vertex-return", wgt::Features::EXPERIMENTAL_RAY_HIT_VERTEX_RETURN),
];

/// wgpu needs no feature for these draws, only a backend with indirect ones.
const MULTI_DRAW_INDIRECT: &str = "multi-draw-indirect";

pub fn build_features(
    features: wgt::Features,
    adapter: &wgpu_core::instance::Adapter,
) -> Vec<&'static str> {
    let mut names = FEATURES
        .iter()
        .filter(|(_, feature)| features.contains(*feature))
        .map(|(name, _)| *name)
        .collect::<Vec<_>>();
    if adapter
        .downlevel_capabilities()
        .flags
        .contains(wgt::DownlevelFlags::INDIRECT_EXECUTION)
    {
        names.push(MULTI_DRAW_INDIRECT);
    }
    names
}

/// Names that are not known are ignored.
pub fn parse_required_features(
    required_features: *const *const c_char,
    required_features_length: usize,
) -> wgt::Features {
    if required_features.is_null() || required_features_length == 0 {
        return wgt::Features::empty();
    }
    ptr_into_slice(required_features, required_features_length)
        .iter()
        .filter_map(|name| {
            let name = unsafe { CStr::from_ptr(*name) }.to_str().ok()?;
            match name {
                "shader-primitive-index" => Some(wgt::Features::PRIMITIVE_INDEX),
                _ => FEATURES
                    .iter()
                    .find(|(known, _)| *known == name)
                    .map(|(_, feature)| *feature),
            }
        })
        .fold(wgt::Features::empty(), |all, feature| all | feature)
}
