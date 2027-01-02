#![deny(clippy::all)]

#[cfg(target_os = "windows")]
mod windows;

#[cfg(all(target_os = "linux", not(target_env = "ohos"), feature = "gtk"))]
mod linux;

#[cfg(all(target_os = "linux", not(target_env = "ohos"), feature = "tizen"))]
mod tizen;

#[cfg(target_env = "ohos")]
mod ohos;

#[cfg(any(target_env = "ohos", all(target_os = "linux", feature = "tizen")))]
mod egl;
