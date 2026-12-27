use crate::graphics::XrGraphicsBinding;
use crate::types::{
    XrError, XrNativeEvent, XrNativeFrame, XrSessionInfo, XrSessionInit, XrSessionMode,
    XrSwapchainInfo, XrSwapchainInit,
};

pub trait XrBackend: Send {
    fn is_session_supported(&mut self, mode: XrSessionMode) -> bool;

    fn request_session(
        &mut self,
        session_id: u32,
        init: &XrSessionInit,
    ) -> Result<XrSessionInfo, XrError>;

    fn end_session(&mut self, session_id: u32);

    fn update_render_state(
        &mut self,
        session_id: u32,
        depth_near: f64,
        depth_far: f64,
        inline_vertical_fov: Option<f64>,
    ) -> Result<(), XrError>;

    /// The rate now in effect.
    fn update_target_frame_rate(&mut self, _session_id: u32, _rate: f64) -> Result<f64, XrError> {
        Err(XrError::not_supported(
            "The frame rate of this session cannot be changed",
        ))
    }

    /// x, y, z, w per vertex, clockwise.
    fn bounds_geometry(&self, _session_id: u32) -> Option<Vec<f64>> {
        None
    }

    /// `binding` is what the layer renders with.
    fn create_swapchain(
        &mut self,
        session_id: u32,
        swapchain_id: u32,
        init: &XrSwapchainInit,
        binding: Option<XrGraphicsBinding>,
    ) -> Result<XrSwapchainInfo, XrError>;

    /// The runtime's images as `VkImage` or `ID3D12Resource*`. None if it has none, as when
    /// emulated.
    fn swapchain_images(&self, _session_id: u32, _swapchain_id: u32) -> Vec<u64> {
        Vec::new()
    }

    fn destroy_swapchain(&mut self, _session_id: u32, _swapchain_id: u32) {}

    /// None when there is no frame to run now; JS asks again later. Otherwise `end_frame` follows.
    fn begin_frame(&mut self, session_id: u32) -> Option<XrNativeFrame>;

    /// `rendered` is false if JS drew nothing.
    fn end_frame(&mut self, _session_id: u32, _rendered: bool) {}

    /// Appends what happened since the last call.
    fn poll_events(&mut self, session_id: u32, events: &mut Vec<XrNativeEvent>);

    fn input_profiles(&self, _session_id: u32, _source_id: u32) -> Vec<String> {
        Vec::new()
    }

    fn set_inline_orientation(&mut self, _session_id: u32, _orientation: [f64; 4]) {}
}
