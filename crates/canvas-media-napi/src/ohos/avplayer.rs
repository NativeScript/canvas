use std::ffi::{c_char, c_void, CStr};

pub type Handle = *mut c_void;
pub type Format = *mut c_void;

pub const IDLE: i32 = 0;
pub const INITIALIZED: i32 = 1;
pub const PREPARED: i32 = 2;
pub const PLAYING: i32 = 3;
pub const PAUSED: i32 = 4;
pub const COMPLETED: i32 = 6;

pub const INFO_SEEK_DONE: i32 = 0;
pub const INFO_STATE: i32 = 4;
pub const INFO_RESOLUTION: i32 = 8;
pub const INFO_BUFFERING: i32 = 9;
pub const INFO_DURATION: i32 = 12;

pub const BUFFERING_START: i32 = 1;
pub const SEEK_CLOSEST: i32 = 2;

pub type OnInfo = unsafe extern "C" fn(Handle, i32, Format, *mut c_void);
pub type OnError = unsafe extern "C" fn(Handle, i32, *const c_char, *mut c_void);

#[link(name = "avplayer")]
extern "C" {
  pub fn OH_AVPlayer_Create() -> Handle;
  pub fn OH_AVPlayer_SetURLSource(player: Handle, url: *const c_char) -> i32;
  pub fn OH_AVPlayer_SetFDSource(player: Handle, fd: i32, offset: i64, size: i64) -> i32;
  pub fn OH_AVPlayer_SetVideoSurface(player: Handle, window: *mut c_void) -> i32;
  pub fn OH_AVPlayer_Prepare(player: Handle) -> i32;
  pub fn OH_AVPlayer_Play(player: Handle) -> i32;
  pub fn OH_AVPlayer_Pause(player: Handle) -> i32;
  pub fn OH_AVPlayer_Reset(player: Handle) -> i32;
  pub fn OH_AVPlayer_ReleaseSync(player: Handle) -> i32;
  pub fn OH_AVPlayer_SetVolume(player: Handle, left: f32, right: f32) -> i32;
  pub fn OH_AVPlayer_Seek(player: Handle, milliseconds: i32, mode: i32) -> i32;
  pub fn OH_AVPlayer_SetLooping(player: Handle, looping: bool) -> i32;
  pub fn OH_AVPlayer_GetCurrentTime(player: Handle, milliseconds: *mut i32) -> i32;
  pub fn OH_AVPlayer_GetDuration(player: Handle, milliseconds: *mut i32) -> i32;
  pub fn OH_AVPlayer_GetVideoWidth(player: Handle, width: *mut i32) -> i32;
  pub fn OH_AVPlayer_GetVideoHeight(player: Handle, height: *mut i32) -> i32;
  pub fn OH_AVPlayer_SetOnInfoCallback(player: Handle, callback: OnInfo, data: *mut c_void) -> i32;
  pub fn OH_AVPlayer_SetOnErrorCallback(player: Handle, callback: OnError, data: *mut c_void) -> i32;

  static OH_PLAYER_STATE: *const c_char;
  static OH_PLAYER_BUFFERING_TYPE: *const c_char;
  static OH_PLAYER_VIDEO_WIDTH: *const c_char;
  static OH_PLAYER_VIDEO_HEIGHT: *const c_char;
}

#[link(name = "native_media_core")]
extern "C" {
  fn OH_AVFormat_GetIntValue(format: Format, key: *const c_char, value: *mut i32) -> bool;
}

unsafe fn int(format: Format, key: *const c_char) -> Option<i32> {
  let mut value = 0;
  unsafe { OH_AVFormat_GetIntValue(format, key, &mut value) }.then_some(value)
}

pub unsafe fn state(format: Format) -> Option<i32> {
  unsafe { int(format, OH_PLAYER_STATE) }
}

pub unsafe fn buffering(format: Format) -> Option<i32> {
  unsafe { int(format, OH_PLAYER_BUFFERING_TYPE) }
}

pub unsafe fn resolution(format: Format) -> Option<(i32, i32)> {
  unsafe { Some((int(format, OH_PLAYER_VIDEO_WIDTH)?, int(format, OH_PLAYER_VIDEO_HEIGHT)?)) }
}

pub fn read(player: Handle, get: unsafe extern "C" fn(Handle, *mut i32) -> i32) -> Option<i32> {
  let mut value = 0;
  (unsafe { get(player, &mut value) } == 0).then_some(value)
}

pub unsafe fn message(text: *const c_char) -> String {
  if text.is_null() {
    return String::new();
  }
  unsafe { CStr::from_ptr(text) }.to_string_lossy().into_owned()
}
