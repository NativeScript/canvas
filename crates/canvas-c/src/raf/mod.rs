#[cfg(any(target_os = "android", target_os = "ios", target_os = "visionos", target_os = "tvos"))]
mod after_frame;

#[cfg(target_os = "android")]
mod android;

#[cfg(target_os = "android")]
pub use android::*;

#[cfg(any(target_os = "ios", target_os = "visionos", target_os = "tvos"))]
mod apple;
#[cfg(any(target_os = "ios", target_os = "visionos", target_os = "tvos"))]
pub use apple::*;
