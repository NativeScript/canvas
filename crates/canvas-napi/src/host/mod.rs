//! The native side of the canvas view on each Node-API host: Windows (WinUI 3 `SwapChainPanel`),
//! Linux (a GTK 4 widget), Samsung TVs (a NUI view) and HarmonyOS (an ArkUI XComponent), with the same `NSCCanvas` surface.

#[cfg(target_os = "windows")]
pub mod windows;

#[cfg(all(target_os = "linux", not(target_env = "ohos")))]
#[cfg_attr(feature = "tizen", path = "tizen.rs")]
pub mod linux;

#[cfg(target_env = "ohos")]
pub mod ohos;
