use crate::types::{
    XrError, XrGraphicsBinding, XrNativeEvent, XrNativeFrame, XrSessionInfo, XrSessionMode,
    XrSwapchainInfo,
};

pub trait XrBackend: Send {
    fn name(&self) -> &'static str;

    fn is_session_supported(&mut self, mode: XrSessionMode) -> bool;

    fn request_session(
        &mut self,
        session_id: u32,
        mode: XrSessionMode,
        required_features: &[String],
        optional_features: &[String],
        graphics_binding: Option<&XrGraphicsBinding>,
    ) -> Result<XrSessionInfo, XrError>;

    fn end_session(&mut self, session_id: u32);

    fn update_render_state(
        &mut self,
        session_id: u32,
        depth_near: f64,
        depth_far: f64,
        inline_vertical_fov: Option<f64>,
    ) -> Result<(), XrError>;

    fn update_target_frame_rate(&mut self, session_id: u32, rate: f64) -> Result<f64, XrError>;

    fn get_bounds_geometry(&self, session_id: u32) -> Option<Vec<f64>>;

    #[allow(clippy::too_many_arguments)]
    fn create_swapchain(
        &mut self,
        session_id: u32,
        swapchain_id: u32,
        width: u32,
        height: u32,
        sample_count: u32,
        depth: bool,
        stencil: bool,
        alpha: bool,
    ) -> Result<XrSwapchainInfo, XrError>;

    fn destroy_swapchain(&mut self, session_id: u32, swapchain_id: u32);

    fn begin_frame(&mut self, session_id: u32) -> Option<XrNativeFrame>;

    fn end_frame(&mut self, session_id: u32, swapchain_id: u32);

    fn poll_events(&mut self, session_id: u32) -> Vec<XrNativeEvent>;

    fn set_inline_orientation(&mut self, session_id: u32, quat: [f64; 4]);
}
