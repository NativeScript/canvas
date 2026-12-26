use napi_derive::napi;

use canvas_core::context_attributes::PowerPreference;

#[napi(object)]
#[derive(Clone, Debug, Default)]
pub struct ContextAttributes {
    pub alpha: bool,
    pub antialias: bool,
    pub depth: bool,
    pub fail_if_major_performance_caveat: bool,
    pub power_preference: String,
    pub premultiplied_alpha: bool,
    pub preserve_drawing_buffer: bool,
    pub stencil: bool,
    pub desynchronized: bool,
    pub xr_compatible: bool,
}


impl ContextAttributes {
    pub fn from_c(value: *mut canvas_c::ContextAttributes) -> Self {
        let attributes = unsafe { &*value };
        Self {
            alpha: attributes.get_alpha(),
            antialias: attributes.get_antialias(),
            depth: attributes.get_depth(),
            fail_if_major_performance_caveat: attributes.get_fail_if_major_performance_caveat(),
            power_preference: match attributes.get_power_preference() {
                PowerPreference::Default => "default",
                PowerPreference::HighPerformance => "high-performance",
                PowerPreference::LowPower => "low-power"
            }.to_string(),
            premultiplied_alpha: attributes.get_premultiplied_alpha(),
            preserve_drawing_buffer: attributes.get_preserve_drawing_buffer(),
            stencil: attributes.get_stencil(),
            desynchronized: attributes.get_desynchronized(),
            xr_compatible: attributes.get_xr_compatible(),
        }
    }
}

#[napi(object)]
#[derive(Clone, Debug, Default)]
pub struct XRGraphicsBinding {
    #[napi(js_name = "d3d11DevicePtr")]
    pub d3d11_device_ptr: Option<f64>,
    #[napi(js_name = "eglDisplayPtr")]
    pub egl_display_ptr: Option<f64>,
    #[napi(js_name = "eglConfigPtr")]
    pub egl_config_ptr: Option<f64>,
    #[napi(js_name = "eglContextPtr")]
    pub egl_context_ptr: Option<f64>,
    pub width: Option<u32>,
    pub height: Option<u32>,
}

impl XRGraphicsBinding {
    pub fn from_c(value: canvas_c::XRGraphicsBinding) -> Self {
        let ptr_to_opt = |ptr: *mut std::ffi::c_void| {
            let addr = ptr as usize;
            (addr != 0).then_some(addr as u64 as f64)
        };
        Self {
            d3d11_device_ptr: ptr_to_opt(value.d3d11_device),
            egl_display_ptr: ptr_to_opt(value.egl_display),
            egl_config_ptr: ptr_to_opt(value.egl_config),
            egl_context_ptr: ptr_to_opt(value.egl_context),
            width: (value.width > 0).then_some(value.width),
            height: (value.height > 0).then_some(value.height),
        }
    }
}