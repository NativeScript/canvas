//! Functions of the TV's libraries, which the sysroot the module is built with doesn't have.

use std::ffi::{c_char, c_int};
use std::sync::OnceLock;

use crate::egl::gl::{self, Ptr};


macro_rules! library {
  ($name:ident, $file:literal, { $($(#[$meta:meta])* fn $function:ident($($argument:ty),*) $(-> $result:ty)?;)* }) => {
    pub struct $name {
      $($(#[$meta])* pub $function: unsafe extern "C" fn($($argument),*) $(-> $result)?,)*
    }

    impl $name {
      pub fn get() -> Option<&'static Self> {
        static LOADED: OnceLock<Option<$name>> = OnceLock::new();
        LOADED
          .get_or_init(|| unsafe {
            let library = libloading::Library::new($file).ok()?;
            let loaded = $name { $($function: *library.get(stringify!($function).as_bytes()).ok()?,)* };
            std::mem::forget(library);
            Some(loaded)
          })
          .as_ref()
      }
    }
  };
}

pub type Done = unsafe extern "C" fn(Ptr);
pub type Code = unsafe extern "C" fn(c_int, Ptr);
pub type Packet = unsafe extern "C" fn(Ptr, Ptr);

library!(Player, "libcapi-media-player.so.0", {
  fn player_create(*mut Ptr) -> c_int;
  fn player_destroy(Ptr) -> c_int;
  fn player_set_uri(Ptr, *const c_char) -> c_int;
  fn player_set_audio_codec_type(Ptr, c_int) -> c_int;
  fn player_set_video_codec_type(Ptr, c_int) -> c_int;
  fn player_get_codec_info(Ptr, *mut *mut c_char, *mut *mut c_char) -> c_int;
  fn player_prepare_async(Ptr, Done, Ptr) -> c_int;
  fn player_unprepare(Ptr) -> c_int;
  fn player_start(Ptr) -> c_int;
  fn player_stop(Ptr) -> c_int;
  fn player_pause(Ptr) -> c_int;
  fn player_set_volume(Ptr, f32, f32) -> c_int;
  fn player_set_mute(Ptr, bool) -> c_int;
  fn player_set_looping(Ptr, bool) -> c_int;
  fn player_set_play_position(Ptr, c_int, bool, Done, Ptr) -> c_int;
  fn player_get_play_position(Ptr, *mut c_int) -> c_int;
  fn player_get_duration(Ptr, *mut c_int) -> c_int;
  fn player_get_video_size(Ptr, *mut c_int, *mut c_int) -> c_int;
  fn player_set_completed_cb(Ptr, Done, Ptr) -> c_int;
  fn player_set_interrupted_cb(Ptr, Code, Ptr) -> c_int;
  fn player_set_error_cb(Ptr, Code, Ptr) -> c_int;
  fn player_set_media_packet_video_frame_decoded_cb(Ptr, Packet, Ptr) -> c_int;
});

library!(Packets, "libcapi-media-tool.so.0", {
  fn media_packet_get_tbm_surface(Ptr, *mut Ptr) -> c_int;
  fn media_packet_destroy(Ptr) -> c_int;
});

library!(Surfaces, "libtbm.so.1", {
  fn tbm_surface_get_width(Ptr) -> c_int;
  fn tbm_surface_get_height(Ptr) -> c_int;
});

library!(Messages, "libcapi-base-common.so.0", {
  fn get_error_message(c_int) -> *const c_char;
});

library!(Wayland, "libecore_wl2.so.1", {
  fn ecore_wl2_connected_display_get(*const c_char) -> Ptr;
  fn ecore_wl2_display_get(Ptr) -> Ptr;
});

/// NUI's EGL display. It belongs to the app's Wayland connection, which is open before the first view.
pub fn display() -> Ptr {
  static DISPLAY: OnceLock<usize> = OnceLock::new();
  *DISPLAY.get_or_init(|| unsafe {
    let Some(wayland) = Wayland::get() else {
      return 0;
    };
    let connection = (wayland.ecore_wl2_connected_display_get)(std::ptr::null());
    if connection.is_null() {
      return 0;
    }
    gl::eglGetDisplay((wayland.ecore_wl2_display_get)(connection)) as usize
  }) as Ptr
}

/// What the system says about one of its error codes.
pub fn message(code: c_int) -> String {
  let text = Messages::get().map(|messages| unsafe { (messages.get_error_message)(code) });
  match text.filter(|text| !text.is_null()) {
    Some(text) => format!("{} ({code:#x})", unsafe { std::ffi::CStr::from_ptr(text) }.to_string_lossy()),
    None => format!("The system's media player failed ({code:#x})"),
  }
}
