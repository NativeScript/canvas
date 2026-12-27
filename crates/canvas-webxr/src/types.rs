use std::fmt;
use std::str::FromStr;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct XrError {
    pub name: &'static str,
    pub message: String,
}

impl XrError {
    fn new(name: &'static str, message: impl Into<String>) -> Self {
        Self {
            name,
            message: message.into(),
        }
    }

    pub fn not_supported(message: impl Into<String>) -> Self {
        Self::new("NotSupportedError", message)
    }

    pub fn invalid_state(message: impl Into<String>) -> Self {
        Self::new("InvalidStateError", message)
    }

    pub fn type_error(message: impl Into<String>) -> Self {
        Self::new("TypeError", message)
    }

    pub fn operation(message: impl Into<String>) -> Self {
        Self::new("OperationError", message)
    }
}

/// `Name: message`, which the JS side turns back into a DOMException.
impl fmt::Display for XrError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.name, self.message)
    }
}

impl std::error::Error for XrError {}

/// An enum JS knows by its strings. It crosses as the discriminant: `CODES` in codec.ts lists the
/// strings in the same order.
macro_rules! js_enum {
    ($name:ident { $($variant:ident = $text:literal),+ $(,)? }) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        #[repr(u8)]
        pub enum $name { $($variant),+ }

        impl $name {
            const ALL: &'static [Self] = &[$(Self::$variant),+];

            pub fn as_str(self) -> &'static str {
                match self { $(Self::$variant => $text),+ }
            }

            pub fn code(self) -> f64 {
                self as u8 as f64
            }

            pub fn from_code(code: u32) -> Result<Self, XrError> {
                Self::ALL.get(code as usize).copied().ok_or_else(|| {
                    XrError::type_error(format!(concat!("Invalid ", stringify!($name), " {}"), code))
                })
            }
        }

        impl FromStr for $name {
            type Err = XrError;

            fn from_str(text: &str) -> Result<Self, XrError> {
                Self::ALL
                    .iter()
                    .copied()
                    .find(|value| value.as_str() == text)
                    .ok_or_else(|| {
                        XrError::type_error(format!(concat!("Invalid ", stringify!($name), " '{}'"), text))
                    })
            }
        }
    };
}

js_enum!(XrSessionMode {
    Inline = "inline",
    ImmersiveVr = "immersive-vr",
    ImmersiveAr = "immersive-ar",
});

impl XrSessionMode {
    pub fn is_immersive(self) -> bool {
        self != Self::Inline
    }
}

js_enum!(XrReferenceSpaceType {
    Viewer = "viewer",
    Local = "local",
    LocalFloor = "local-floor",
    BoundedFloor = "bounded-floor",
    Unbounded = "unbounded",
});

js_enum!(XrVisibilityState {
    Visible = "visible",
    VisibleBlurred = "visible-blurred",
    Hidden = "hidden",
});

js_enum!(XrEye {
    None = "none",
    Left = "left",
    Right = "right",
});

js_enum!(XrHandedness {
    None = "none",
    Left = "left",
    Right = "right",
});

js_enum!(XrTargetRayMode {
    Gaze = "gaze",
    TrackedPointer = "tracked-pointer",
    Screen = "screen",
    TransientPointer = "transient-pointer",
});

js_enum!(XrEnvironmentBlendMode {
    Opaque = "opaque",
    AlphaBlend = "alpha-blend",
    Additive = "additive",
});

js_enum!(XrInteractionMode {
    ScreenSpace = "screen-space",
    WorldSpace = "world-space",
});

js_enum!(XrEventKind {
    VisibilityChange = "visibilitychange",
    End = "end",
    Reset = "reset",
    FrameRateChange = "frameratechange",
    SelectStart = "selectstart",
    Select = "select",
    SelectEnd = "selectend",
    SqueezeStart = "squeezestart",
    Squeeze = "squeeze",
    SqueezeEnd = "squeezeend",
});

/// The features a session has: one bit per `XrReferenceSpaceType`, then `CODES.feature` in codec.ts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct XrFeatures(pub u32);

impl XrFeatures {
    pub const VIEWER: Self = Self::of(XrReferenceSpaceType::Viewer);
    pub const LOCAL: Self = Self::of(XrReferenceSpaceType::Local);
    pub const LOCAL_FLOOR: Self = Self::of(XrReferenceSpaceType::LocalFloor);
    pub const BOUNDED_FLOOR: Self = Self::of(XrReferenceSpaceType::BoundedFloor);
    pub const UNBOUNDED: Self = Self::of(XrReferenceSpaceType::Unbounded);
    /// The session is drawn with WebGPU, not WebGL.
    pub const WEBGPU: Self = Self(1 << XrReferenceSpaceType::ALL.len());

    pub const fn of(space: XrReferenceSpaceType) -> Self {
        Self(1 << space as u8)
    }

    pub const fn with(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    pub fn contains(self, other: Self) -> bool {
        self.0 & other.0 == other.0
    }
}

#[derive(Debug, Clone, Copy)]
pub struct XrSessionInit {
    pub mode: XrSessionMode,
    pub required: XrFeatures,
    pub optional: XrFeatures,
}

impl XrSessionInit {
    pub fn new(mode: XrSessionMode) -> Self {
        Self {
            mode,
            required: XrFeatures::default(),
            optional: XrFeatures::default(),
        }
    }

    /// The features to enable out of `supported`; an error if a required one is missing.
    pub fn enable(&self, supported: XrFeatures) -> Result<XrFeatures, XrError> {
        let features = XrReferenceSpaceType::ALL
            .iter()
            .map(|&space| (XrFeatures::of(space), space.as_str()))
            .chain([(XrFeatures::WEBGPU, "webgpu")]);
        for (feature, name) in features {
            if self.required.contains(feature) && !supported.contains(feature) {
                return Err(XrError::not_supported(format!(
                    "Required feature '{name}' is not supported"
                )));
            }
        }
        let mut enabled = XrFeatures::VIEWER;
        if self.mode.is_immersive() {
            enabled = enabled.with(XrFeatures::LOCAL);
        }
        Ok(XrFeatures(
            (enabled.0 | self.required.0 | self.optional.0) & supported.0,
        ))
    }
}

#[derive(Debug, Clone)]
pub struct XrRuntimeInfo {
    pub backend: &'static str,
    pub openxr_runtime: Option<String>,
}

#[derive(Debug, Clone)]
pub struct XrSessionInfo {
    pub session_id: u32,
    pub environment_blend_mode: XrEnvironmentBlendMode,
    pub interaction_mode: XrInteractionMode,
    pub visibility_state: XrVisibilityState,
    pub features: XrFeatures,
    pub recommended_width: u32,
    pub recommended_height: u32,
    /// The layer is the canvas's own drawing buffer, which the platform composites, rather than a
    /// swapchain.
    pub renders_to_canvas: bool,
    pub frame_rate: Option<f64>,
    pub supported_frame_rates: Vec<f64>,
}

js_enum!(XrColorFormat {
    Rgba8Unorm = "rgba8unorm",
    Bgra8Unorm = "bgra8unorm",
    Rgba16Float = "rgba16float",
});

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum XrSwapchainImages {
    /// Both eyes side by side in one GL texture.
    SideBySide,
    /// One WebGPU array layer per eye. `usage` has GPUTextureUsage bits.
    Layered { format: XrColorFormat, usage: u32 },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct XrSwapchainInit {
    pub width: u32,
    pub height: u32,
    pub images: XrSwapchainImages,
}

impl XrSwapchainInit {
    /// Where an eye is drawn.
    pub fn eye_viewport(&self, eye: usize) -> XrNativeViewport {
        let Self { width, height, .. } = *self;
        let half = (width / 2).max(1);
        let (x, width) = match (self.images, eye) {
            (XrSwapchainImages::Layered { .. }, _) => (0, width),
            (XrSwapchainImages::SideBySide, 0) => (0, half),
            (XrSwapchainImages::SideBySide, _) => (half, width - half),
        };
        XrNativeViewport {
            x,
            y: 0,
            width,
            height,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct XrSwapchainInfo {
    pub swapchain_id: u32,
    pub width: u32,
    pub height: u32,
    /// In the texture's array.
    pub layers: u32,
}

impl XrSwapchainInfo {
    pub fn new(swapchain_id: u32, init: &XrSwapchainInit) -> Self {
        Self {
            swapchain_id,
            width: init.width,
            height: init.height,
            layers: match init.images {
                XrSwapchainImages::SideBySide => 1,
                XrSwapchainImages::Layered { .. } => 2,
            },
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct XrVelocity {
    pub linear: [f64; 3],
    pub angular: [f64; 3],
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct XrNativePose {
    pub position: [f64; 3],
    pub orientation: [f64; 4],
    pub emulated_position: bool,
    pub velocity: Option<XrVelocity>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct XrNativeViewport {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone, Copy)]
pub struct XrNativeView {
    pub eye: XrEye,
    pub position: [f64; 3],
    pub orientation: [f64; 4],
    pub projection_matrix: [f64; 16],
    pub viewport: XrNativeViewport,
    pub recommended_viewport_scale: Option<f64>,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct XrNativeGamepadButton {
    pub pressed: bool,
    pub touched: bool,
    pub value: f64,
}

impl XrNativeGamepadButton {
    pub fn analog(value: f64) -> Self {
        Self {
            pressed: value > 0.5,
            touched: value > 0.05,
            value,
        }
    }

    pub fn digital(pressed: bool) -> Self {
        Self {
            pressed,
            touched: pressed,
            value: pressed as u8 as f64,
        }
    }
}

#[derive(Debug, Clone)]
pub struct XrNativeGamepad {
    pub buttons: Vec<XrNativeGamepadButton>,
    pub axes: Vec<f64>,
}

/// `profiles` are asked for once per id (`XrBackend::input_profiles`), so a source that changes
/// them needs a new id.
#[derive(Debug, Clone)]
pub struct XrNativeInputSource {
    pub id: u32,
    pub handedness: XrHandedness,
    pub target_ray_mode: XrTargetRayMode,
    pub target_ray_pose: Option<XrNativePose>,
    pub grip_pose: Option<XrNativePose>,
    pub gamepad: Option<XrNativeGamepad>,
}

#[derive(Debug, Clone)]
pub struct XrNativeFrame {
    pub predicted_display_time: f64,
    pub should_render: bool,
    pub visibility_state: XrVisibilityState,
    pub viewer_pose: Option<XrNativePose>,
    pub floor_offset_y: f64,
    pub views: Vec<XrNativeView>,
    pub input_sources: Vec<XrNativeInputSource>,
    /// The swapchain image to draw into: its GL name, or for WebGPU its number from 1. 0 for none.
    pub color_texture: u32,
    /// `ID3D11Texture2D*` on Windows. A user-space address, so a double holds it exactly.
    pub color_texture_d3d11: u64,
}

impl XrNativeFrame {
    /// A frame with nothing to draw.
    pub fn hidden(predicted_display_time: f64) -> Self {
        Self {
            predicted_display_time,
            should_render: false,
            visibility_state: XrVisibilityState::Hidden,
            viewer_pose: None,
            floor_offset_y: 0.0,
            views: Vec::new(),
            input_sources: Vec::new(),
            color_texture: 0,
            color_texture_d3d11: 0,
        }
    }
}

/// `value` depends on the kind: the new visibility state, the reference space type (or -1 for every
/// one), the frame rate, or the input source id.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct XrNativeEvent {
    pub kind: XrEventKind,
    pub value: f64,
}

impl XrNativeEvent {
    pub fn end() -> Self {
        Self {
            kind: XrEventKind::End,
            value: 0.0,
        }
    }

    pub fn visibility_change(state: XrVisibilityState) -> Self {
        Self {
            kind: XrEventKind::VisibilityChange,
            value: state.code(),
        }
    }

    pub fn reset(space: Option<XrReferenceSpaceType>) -> Self {
        Self {
            kind: XrEventKind::Reset,
            value: space.map_or(-1.0, XrReferenceSpaceType::code),
        }
    }

    pub fn frame_rate_change(rate: f64) -> Self {
        Self {
            kind: XrEventKind::FrameRateChange,
            value: rate,
        }
    }

    pub fn input(kind: XrEventKind, source_id: u32) -> Self {
        Self {
            kind,
            value: source_id as f64,
        }
    }
}
