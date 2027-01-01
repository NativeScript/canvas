pub use wgpu_core;
pub use wgt;


// Using this as the wgpu-core returns empty ....
#[macro_use]
pub mod macros {
    #[macro_export]
    #[cfg(any(target_os = "ios", target_os = "macos", target_os = "visionos", target_os = "tvos"))]
    macro_rules! gfx_select {
        ($id:expr => $p0:ident.$p1:tt.$method:ident $params:tt) => {
          gfx_select!($id => {$p0.$p1}, $method $params)
        };

        ($id:expr => $p0:ident.$method:ident $params:tt) => {
          gfx_select!($id => {$p0}, $method $params)
        };

        ($id:expr => {$($c:tt)*}, $method:ident $params:tt) => {
            $($c)*.$method::<wgpu_core::api::Metal> $params
        };
      }

    #[macro_export]
    #[cfg(any(target_os = "android"))]
    macro_rules! gfx_select {
        ($id:expr => $p0:ident.$p1:tt.$method:ident $params:tt) => {
          gfx_select!($id => {$p0.$p1}, $method $params)
        };

        ($id:expr => $p0:ident.$method:ident $params:tt) => {
          gfx_select!($id => {$p0}, $method $params)
        };

        ($id:expr => {$($c:tt)*}, $method:ident $params:tt) => {
             $($c)*.$method::<wgpu_core::api::Vulkan> $params
        };
      }
}



pub mod enums;
pub mod gpu_acceleration_structure;
pub mod error;
pub mod gpu;
pub mod gpu_adapter;
pub mod gpu_adapter_info;
pub mod gpu_bind_group;
pub mod gpu_bind_group_layout;
pub mod gpu_buffer;
pub mod gpu_canvas_context;
pub mod gpu_command_buffer;
pub mod gpu_command_encoder;
pub mod gpu_compute_pass_encoder;
pub mod gpu_compute_pipeline;
pub mod gpu_device;
pub mod gpu_external_texture;
pub mod gpu_native_texture;
pub mod gpu_pipeline_layout;
pub mod gpu_query_set;
pub mod gpu_queue;
pub mod gpu_render_bundle;
pub mod gpu_render_bundle_encoder;
pub mod gpu_render_pass_encoder;
pub mod gpu_render_pipeline;
pub mod gpu_sampler;
pub mod gpu_shader_module;
#[cfg(target_os = "windows")]
pub mod gpu_shared_frame;
pub mod gpu_supported_limits;
pub mod gpu_texture;
pub mod gpu_texture_view;
#[cfg(all(feature = "gl", target_os = "android"))]
pub mod android_canvas_copy;
#[cfg(target_os = "linux")]
pub mod linux_frames;
#[cfg(target_os = "linux")]
pub mod linux_video_frame;
pub mod pipeline_cache;
pub mod prelude;
#[cfg_attr(target_os = "linux", allow(dead_code))]
pub(crate) mod present_blit;
pub(crate) mod queue_thread;
pub mod share;
pub mod structs;
pub(crate) mod xr;
