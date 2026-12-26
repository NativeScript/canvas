use serde::{Deserialize, Serialize};
use std::fmt;
use std::str::FromStr;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct XrError {
    pub name: &'static str,
    pub message: String,
}

impl XrError {
    pub fn not_supported(msg: impl Into<String>) -> Self {
        Self {
            name: "NotSupportedError",
            message: msg.into(),
        }
    }

    pub fn invalid_state(msg: impl Into<String>) -> Self {
        Self {
            name: "InvalidStateError",
            message: msg.into(),
        }
    }

    pub fn security(msg: impl Into<String>) -> Self {
        Self {
            name: "SecurityError",
            message: msg.into(),
        }
    }

    pub fn type_error(msg: impl Into<String>) -> Self {
        Self {
            name: "TypeError",
            message: msg.into(),
        }
    }

    pub fn operation(msg: impl Into<String>) -> Self {
        Self {
            name: "OperationError",
            message: msg.into(),
        }
    }

    pub fn to_error_json(&self) -> String {
        #[derive(Serialize)]
        struct ErrBody<'a> {
            name: &'a str,
            message: &'a str,
        }
        #[derive(Serialize)]
        struct ErrWrap<'a> {
            error: ErrBody<'a>,
        }
        serde_json::to_string(&ErrWrap {
            error: ErrBody {
                name: self.name,
                message: &self.message,
            },
        })
        .unwrap_or_else(|_| {
            r#"{"error":{"name":"OperationError","message":"serialization failed"}}"#.to_string()
        })
    }
}

impl fmt::Display for XrError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.name, self.message)
    }
}

impl std::error::Error for XrError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum XrSessionMode {
    #[serde(rename = "inline")]
    Inline,
    #[serde(rename = "immersive-vr")]
    ImmersiveVr,
    #[serde(rename = "immersive-ar")]
    ImmersiveAr,
}

impl XrSessionMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Inline => "inline",
            Self::ImmersiveVr => "immersive-vr",
            Self::ImmersiveAr => "immersive-ar",
        }
    }

    pub fn is_immersive(self) -> bool {
        matches!(self, Self::ImmersiveVr | Self::ImmersiveAr)
    }
}

impl FromStr for XrSessionMode {
    type Err = XrError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "inline" => Ok(Self::Inline),
            "immersive-vr" => Ok(Self::ImmersiveVr),
            "immersive-ar" => Ok(Self::ImmersiveAr),
            other => Err(XrError::type_error(format!(
                "Invalid XRSessionMode '{other}'"
            ))),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum XrReferenceSpaceType {
    #[serde(rename = "viewer")]
    Viewer,
    #[serde(rename = "local")]
    Local,
    #[serde(rename = "local-floor")]
    LocalFloor,
    #[serde(rename = "bounded-floor")]
    BoundedFloor,
    #[serde(rename = "unbounded")]
    Unbounded,
}

impl XrReferenceSpaceType {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Viewer => "viewer",
            Self::Local => "local",
            Self::LocalFloor => "local-floor",
            Self::BoundedFloor => "bounded-floor",
            Self::Unbounded => "unbounded",
        }
    }
}

impl FromStr for XrReferenceSpaceType {
    type Err = XrError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "viewer" => Ok(Self::Viewer),
            "local" => Ok(Self::Local),
            "local-floor" => Ok(Self::LocalFloor),
            "bounded-floor" => Ok(Self::BoundedFloor),
            "unbounded" => Ok(Self::Unbounded),
            other => Err(XrError::type_error(format!(
                "Invalid XRReferenceSpaceType '{other}'"
            ))),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum XrVisibilityState {
    #[serde(rename = "visible")]
    Visible,
    #[serde(rename = "visible-blurred")]
    VisibleBlurred,
    #[serde(rename = "hidden")]
    Hidden,
}

impl XrVisibilityState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Visible => "visible",
            Self::VisibleBlurred => "visible-blurred",
            Self::Hidden => "hidden",
        }
    }
}

impl FromStr for XrVisibilityState {
    type Err = XrError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "visible" => Ok(Self::Visible),
            "visible-blurred" => Ok(Self::VisibleBlurred),
            "hidden" => Ok(Self::Hidden),
            other => Err(XrError::type_error(format!(
                "Invalid XRVisibilityState '{other}'"
            ))),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum XrEye {
    #[serde(rename = "none")]
    None,
    #[serde(rename = "left")]
    Left,
    #[serde(rename = "right")]
    Right,
}

impl XrEye {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Left => "left",
            Self::Right => "right",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum XrHandedness {
    #[serde(rename = "none")]
    None,
    #[serde(rename = "left")]
    Left,
    #[serde(rename = "right")]
    Right,
}

impl XrHandedness {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Left => "left",
            Self::Right => "right",
        }
    }
}

impl FromStr for XrHandedness {
    type Err = XrError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "none" => Ok(Self::None),
            "left" => Ok(Self::Left),
            "right" => Ok(Self::Right),
            other => Err(XrError::type_error(format!(
                "Invalid XRHandedness '{other}'"
            ))),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum XrTargetRayMode {
    #[serde(rename = "gaze")]
    Gaze,
    #[serde(rename = "tracked-pointer")]
    TrackedPointer,
    #[serde(rename = "screen")]
    Screen,
    #[serde(rename = "transient-pointer")]
    TransientPointer,
}

impl XrTargetRayMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Gaze => "gaze",
            Self::TrackedPointer => "tracked-pointer",
            Self::Screen => "screen",
            Self::TransientPointer => "transient-pointer",
        }
    }
}

impl FromStr for XrTargetRayMode {
    type Err = XrError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "gaze" => Ok(Self::Gaze),
            "tracked-pointer" => Ok(Self::TrackedPointer),
            "screen" => Ok(Self::Screen),
            "transient-pointer" => Ok(Self::TransientPointer),
            other => Err(XrError::type_error(format!(
                "Invalid XRTargetRayMode '{other}'"
            ))),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum XrEnvironmentBlendMode {
    #[serde(rename = "opaque")]
    Opaque,
    #[serde(rename = "alpha-blend")]
    AlphaBlend,
    #[serde(rename = "additive")]
    Additive,
}

impl XrEnvironmentBlendMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Opaque => "opaque",
            Self::AlphaBlend => "alpha-blend",
            Self::Additive => "additive",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum XrInteractionMode {
    #[serde(rename = "screen-space")]
    ScreenSpace,
    #[serde(rename = "world-space")]
    WorldSpace,
}

impl XrInteractionMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::ScreenSpace => "screen-space",
            Self::WorldSpace => "world-space",
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct XrGraphicsBinding {
    pub d3d11_device_ptr: Option<u64>,
    pub adapter_luid_low: Option<u32>,
    pub adapter_luid_high: Option<i32>,
    pub egl_display_ptr: Option<u64>,
    pub egl_config_ptr: Option<u64>,
    pub egl_context_ptr: Option<u64>,
    pub width: Option<u32>,
    pub height: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct XrRuntimeInfo {
    pub backend: String,
    pub openxr_available: bool,
    pub openxr_runtime_name: Option<String>,
    pub emulated: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct XrSessionInfo {
    pub session_id: u32,
    pub mode: String,
    pub environment_blend_mode: String,
    pub interaction_mode: String,
    pub visibility_state: String,
    pub enabled_features: Vec<String>,
    pub recommended_width: u32,
    pub recommended_height: u32,
    pub frame_rate: Option<f64>,
    pub supported_frame_rates: Option<Vec<f64>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct XrSwapchainInfo {
    pub swapchain_id: u32,
    pub width: u32,
    pub height: u32,
    pub sample_count: u32,
    pub color_texture: u32,
    pub depth_texture: u32,
    pub native_handle: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct XrNativePose {
    pub position: [f64; 3],
    pub orientation: [f64; 4],
    pub emulated_position: bool,
    pub linear_velocity: Option<[f64; 3]>,
    pub angular_velocity: Option<[f64; 3]>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct XrNativeViewport {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct XrNativeView {
    pub eye: String,
    pub position: [f64; 3],
    pub orientation: [f64; 4],
    pub projection_matrix: [f64; 16],
    pub viewport: XrNativeViewport,
    pub recommended_viewport_scale: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct XrNativeGamepadButton {
    pub pressed: bool,
    pub touched: bool,
    pub value: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct XrNativeGamepad {
    pub connected: bool,
    pub buttons: Vec<XrNativeGamepadButton>,
    pub axes: Vec<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct XrNativeInputSource {
    pub id: u32,
    pub handedness: String,
    pub target_ray_mode: String,
    pub profiles: Vec<String>,
    pub target_ray_pose: Option<XrNativePose>,
    pub grip_pose: Option<XrNativePose>,
    pub gamepad: Option<XrNativeGamepad>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct XrNativeFrame {
    pub predicted_display_time: f64,
    pub should_render: bool,
    pub visibility_state: String,
    pub viewer_pose: Option<XrNativePose>,
    pub floor_offset_y: f64,
    pub views: Vec<XrNativeView>,
    pub input_sources: Vec<XrNativeInputSource>,
    pub swapchain_image_index: Option<u32>,
    pub color_texture: u32,
    pub color_texture_native_handle: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct XrNativeEvent {
    pub kind: String,
    pub visibility_state: Option<String>,
    pub reference_space_type: Option<String>,
    pub frame_rate: Option<f64>,
    pub input_source_id: Option<u32>,
    pub added: Option<Vec<u32>>,
    pub removed: Option<Vec<u32>>,
}

impl XrNativeEvent {
    pub fn simple(kind: &str) -> Self {
        Self {
            kind: kind.to_string(),
            visibility_state: None,
            reference_space_type: None,
            frame_rate: None,
            input_source_id: None,
            added: None,
            removed: None,
        }
    }

    pub fn visibility_change(state: XrVisibilityState) -> Self {
        let mut e = Self::simple("visibilitychange");
        e.visibility_state = Some(state.as_str().to_string());
        e
    }

    pub fn reset(space: Option<&str>) -> Self {
        let mut e = Self::simple("reset");
        e.reference_space_type = space.map(|s| s.to_string());
        e
    }

    pub fn frame_rate_change(rate: f64) -> Self {
        let mut e = Self::simple("frameratechange");
        e.frame_rate = Some(rate);
        e
    }

    pub fn input_sources_change(added: Vec<u32>, removed: Vec<u32>) -> Self {
        let mut e = Self::simple("inputsourceschange");
        e.added = Some(added);
        e.removed = Some(removed);
        e
    }

    pub fn input_action(kind: &str, source_id: u32) -> Self {
        let mut e = Self::simple(kind);
        e.input_source_id = Some(source_id);
        e
    }
}
