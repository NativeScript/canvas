use std::ffi::c_void;

pub type Builder = *mut c_void;
pub type Native = *mut c_void;

pub const TYPE_RENDERER: i32 = 1;
pub const TYPE_CAPTURER: i32 = 2;
pub const SAMPLE_S16LE: i32 = 1;
pub const SAMPLE_S32LE: i32 = 3;
/// API 17.
pub const SAMPLE_F32LE: i32 = 4;
pub const F32_API: i32 = 17;
pub const LATENCY_FAST: i32 = 1;
pub const USAGE_MUSIC: i32 = 1;
pub const USAGE_GAME: i32 = 11;
pub const SOURCE_MIC: i32 = 0;
pub const INTERRUPT_RESUME: i32 = 1;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Callbacks {
    pub data: unsafe extern "C" fn(Native, *mut c_void, *mut c_void, i32) -> i32,
    pub event: unsafe extern "C" fn(Native, *mut c_void, i32) -> i32,
    pub interrupt: unsafe extern "C" fn(Native, *mut c_void, i32, i32) -> i32,
    pub error: unsafe extern "C" fn(Native, *mut c_void, i32) -> i32,
}

#[link(name = "ohaudio")]
extern "C" {
    pub fn OH_AudioStreamBuilder_Create(builder: *mut Builder, kind: i32) -> i32;
    pub fn OH_AudioStreamBuilder_Destroy(builder: Builder) -> i32;
    pub fn OH_AudioStreamBuilder_SetSamplingRate(builder: Builder, rate: i32) -> i32;
    pub fn OH_AudioStreamBuilder_SetChannelCount(builder: Builder, channels: i32) -> i32;
    pub fn OH_AudioStreamBuilder_SetSampleFormat(builder: Builder, format: i32) -> i32;
    pub fn OH_AudioStreamBuilder_SetLatencyMode(builder: Builder, mode: i32) -> i32;
    pub fn OH_AudioStreamBuilder_SetFrameSizeInCallback(builder: Builder, frames: i32) -> i32;
    pub fn OH_AudioStreamBuilder_SetRendererInfo(builder: Builder, usage: i32) -> i32;
    pub fn OH_AudioStreamBuilder_SetCapturerInfo(builder: Builder, source: i32) -> i32;
    pub fn OH_AudioStreamBuilder_SetRendererCallback(builder: Builder, callbacks: Callbacks, data: *mut c_void) -> i32;
    pub fn OH_AudioStreamBuilder_SetCapturerCallback(builder: Builder, callbacks: Callbacks, data: *mut c_void) -> i32;
    pub fn OH_AudioStreamBuilder_GenerateRenderer(builder: Builder, renderer: *mut Native) -> i32;
    pub fn OH_AudioStreamBuilder_GenerateCapturer(builder: Builder, capturer: *mut Native) -> i32;

    pub fn OH_AudioRenderer_Start(renderer: Native) -> i32;
    pub fn OH_AudioRenderer_Pause(renderer: Native) -> i32;
    pub fn OH_AudioRenderer_Stop(renderer: Native) -> i32;
    pub fn OH_AudioRenderer_Release(renderer: Native) -> i32;
    pub fn OH_AudioRenderer_GetFramesWritten(renderer: Native, frames: *mut i64) -> i32;
    pub fn OH_AudioRenderer_GetTimestamp(renderer: Native, clock: i32, frame: *mut i64, nanos: *mut i64) -> i32;
    pub fn OH_AudioRenderer_GetFrameSizeInCallback(renderer: Native, frames: *mut i32) -> i32;
    pub fn OH_AudioRenderer_GetUnderflowCount(renderer: Native, count: *mut u32) -> i32;

    pub fn OH_AudioCapturer_Start(capturer: Native) -> i32;
    pub fn OH_AudioCapturer_Pause(capturer: Native) -> i32;
    pub fn OH_AudioCapturer_Stop(capturer: Native) -> i32;
    pub fn OH_AudioCapturer_Release(capturer: Native) -> i32;
    pub fn OH_AudioCapturer_GetFramesRead(capturer: Native, frames: *mut i64) -> i32;
    pub fn OH_AudioCapturer_GetTimestamp(capturer: Native, clock: i32, frame: *mut i64, nanos: *mut i64) -> i32;
    pub fn OH_AudioCapturer_GetFrameSizeInCallback(capturer: Native, frames: *mut i32) -> i32;
    pub fn OH_AudioCapturer_GetOverflowCount(capturer: Native, count: *mut u32) -> i32;
}

#[link(name = "deviceinfo_ndk.z")]
extern "C" {
    pub fn OH_GetSdkApiVersion() -> i32;
}
