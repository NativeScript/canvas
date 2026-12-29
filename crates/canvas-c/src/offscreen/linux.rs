//! Linux: a transferred canvas's view takes frames through a hook the host supplies, called on the
//! thread that renders the context (render thread, WebGL thread or owner) at frame end.

use std::sync::Arc;

use canvas_core::gpu::gl::PresentHook;

use super::CanvasOffscreenSurface;
use crate::{CanvasColorSpace, CanvasRenderingContext2D, WebGLState};

pub(super) struct View {
    pub(super) hook: PresentHook,
}

pub(super) fn hook_2d(context: &CanvasRenderingContext2D, hook: PresentHook) {
    crate::canvas_native_context_set_present_hook(context, hook);
}

pub(super) fn hook_webgl(state: &WebGLState, hook: PresentHook) {
    crate::webgl::canvas_native_webgl_set_present_hook(state, hook);
}

/// UI thread. `hook(width, height)` gets every frame of the context made on the surface.
pub fn canvas_native_offscreen_surface_create_linux(
    width: u32,
    height: u32,
    density: f32,
    ppi: f32,
    direction: u32,
    color_space: CanvasColorSpace,
    hook: PresentHook,
) -> *const CanvasOffscreenSurface {
    let surface = CanvasOffscreenSurface::new(
        width.max(1),
        height.max(1),
        density,
        ppi,
        direction,
        color_space,
    );
    surface.inner().view = Some(View { hook });
    Arc::into_raw(Arc::new(surface))
}

/// UI thread. Hands the last frame to the hook again.
#[cfg(target_env = "ohos")]
pub fn canvas_native_offscreen_surface_present_again(surface: *const CanvasOffscreenSurface) {
    use super::Binding;

    let Some(surface) = (unsafe { super::surface(surface) }) else { return };
    let state = match &surface.inner().binding {
        Binding::TwoD(target) => {
            return target.clone().post(|real| {
                if let Some(gl) = real.context.gl_context.as_ref() {
                    gl.swap_buffers();
                }
            });
        }
        Binding::WebGL(state) if state.state().is_threaded() => {
            crate::canvas_native_webgl_state_reference(state.0);
            state.0
        }
        _ => return,
    };
    // Can wait for the WebGL thread, so not under the surface's lock.
    crate::canvas_native_webgl_present(state);
    crate::canvas_native_webgl_state_destroy(state);
}
