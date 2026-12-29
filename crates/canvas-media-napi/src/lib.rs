#![deny(clippy::all)]

#[cfg(target_os = "windows")]
mod windows;

#[cfg(all(target_os = "linux", not(target_env = "ohos")))]
mod linux;

#[cfg(target_env = "ohos")]
mod ohos;
