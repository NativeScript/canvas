use std::ffi::{c_char, c_void};

pub type Ptr = *mut c_void;

/// The display the app's views are drawn on.
pub fn display() -> Ptr {
  #[cfg(target_env = "ohos")]
  return unsafe { eglGetDisplay(std::ptr::null_mut()) };
  #[cfg(not(target_env = "ohos"))]
  return crate::tizen::system::display();
}

pub const EGL_NONE: i32 = 0x3038;
pub const EGL_OPENGL_ES3_BIT: i32 = 0x40;
pub const EGL_RENDERABLE_TYPE: i32 = 0x3040;
pub const EGL_SURFACE_TYPE: i32 = 0x3033;
#[cfg(target_env = "ohos")]
pub const EGL_WINDOW_AND_PBUFFER: i32 = 5;
#[cfg(not(target_env = "ohos"))]
pub const EGL_PBUFFER_BIT: i32 = 1;
pub const EGL_RED_SIZE: i32 = 0x3024;
pub const EGL_GREEN_SIZE: i32 = 0x3023;
pub const EGL_BLUE_SIZE: i32 = 0x3022;
pub const EGL_ALPHA_SIZE: i32 = 0x3021;
pub const EGL_CONTEXT_CLIENT_VERSION: i32 = 0x3098;
pub const EGL_WIDTH: i32 = 0x3057;
pub const EGL_HEIGHT: i32 = 0x3056;
pub const EGL_GL_TEXTURE_2D: u32 = 0x30B1;

pub const FRAMEBUFFER: u32 = 0x8D40;
pub const COLOR_ATTACHMENT0: u32 = 0x8CE0;
pub const TEXTURE_2D: u32 = 0x0DE1;
pub const TEXTURE_EXTERNAL: u32 = 0x8D65;
pub const TEXTURE_MIN_FILTER: u32 = 0x2801;
pub const TEXTURE_MAG_FILTER: u32 = 0x2800;
pub const TEXTURE_WRAP_S: u32 = 0x2802;
pub const TEXTURE_WRAP_T: u32 = 0x2803;
pub const LINEAR: i32 = 0x2601;
pub const CLAMP_TO_EDGE: i32 = 0x812F;
pub const RGBA8: u32 = 0x8058;
pub const RGBA: u32 = 0x1908;
pub const UNSIGNED_BYTE: u32 = 0x1401;
pub const VERTEX_SHADER: u32 = 0x8B31;
pub const FRAGMENT_SHADER: u32 = 0x8B30;
pub const LINK_STATUS: u32 = 0x8B82;
pub const TRIANGLES: u32 = 4;
pub const READ_FRAMEBUFFER: u32 = 0x8CA8;
pub const DRAW_FRAMEBUFFER: u32 = 0x8CA9;
pub const TEXTURE0: u32 = 0x84C0;
pub const TEXTURE_SWIZZLE_R: u32 = 0x8E42;
pub const TEXTURE_SWIZZLE_G: u32 = 0x8E43;
pub const UNPACK_ALIGNMENT: u32 = 0x0CF5;
pub const UNPACK_ROW_LENGTH: u32 = 0x0CF2;
pub const R8: u32 = 0x8229;
pub const RG8: u32 = 0x822B;
pub const RED: u32 = 0x1903;
pub const GREEN: u32 = 0x1904;
pub const RG: u32 = 0x8227;
pub const COLOR_BUFFER_BIT: u32 = 0x4000;

/// Linked on HarmonyOS. The sysroot for TVs has no GL, so there they are looked up when first called.
macro_rules! functions {
  ($library:literal, $file:literal, { $(pub fn $name:ident($($argument:ident: $type:ty),* $(,)?) $(-> $result:ty)?;)* }) => {
    #[cfg(target_env = "ohos")]
    #[link(name = $library)]
    extern "C" {
      $(pub fn $name($($argument: $type),*) $(-> $result)?;)*
    }

    $(
      #[cfg(not(target_env = "ohos"))]
      #[allow(non_snake_case, clippy::too_many_arguments)]
      pub unsafe fn $name($($argument: $type),*) $(-> $result)? {
        static ADDRESS: std::sync::LazyLock<usize> =
          std::sync::LazyLock::new(|| $crate::egl::gl::address($file, concat!(stringify!($name), "\0")));
        let function: unsafe extern "C" fn($($type),*) $(-> $result)? = unsafe { std::mem::transmute(*ADDRESS) };
        unsafe { function($($argument),*) }
      }
    )*
  };
}
#[cfg(not(target_env = "ohos"))]
pub(crate) use functions;

#[cfg(not(target_env = "ohos"))]
pub fn address(file: &str, name: &str) -> usize {
  unsafe {
    let library = std::mem::ManuallyDrop::new(libloading::Library::new(file).unwrap_or_else(|e| panic!("{e}")));
    library.get::<usize>(name.as_bytes()).map_or_else(|e| panic!("{e}"), |address| *address)
  }
}

functions!("EGL", "libEGL.so.1", {
  pub fn eglGetDisplay(native: Ptr) -> Ptr;
  pub fn eglInitialize(display: Ptr, major: *mut i32, minor: *mut i32) -> u32;
  pub fn eglChooseConfig(display: Ptr, attributes: *const i32, configs: *mut Ptr, size: i32, count: *mut i32) -> u32;
  pub fn eglCreateContext(display: Ptr, config: Ptr, share: Ptr, attributes: *const i32) -> Ptr;
  pub fn eglDestroyContext(display: Ptr, context: Ptr) -> u32;
  pub fn eglCreatePbufferSurface(display: Ptr, config: Ptr, attributes: *const i32) -> Ptr;
  pub fn eglCreateWindowSurface(display: Ptr, config: Ptr, window: Ptr, attributes: *const i32) -> Ptr;
  pub fn eglDestroySurface(display: Ptr, surface: Ptr) -> u32;
  pub fn eglMakeCurrent(display: Ptr, draw: Ptr, read: Ptr, context: Ptr) -> u32;
  pub fn eglSwapBuffers(display: Ptr, surface: Ptr) -> u32;
  pub fn eglGetProcAddress(name: *const c_char) -> Ptr;
});

functions!("GLESv3", "libGLESv2.so.2", {
  pub fn glGenTextures(count: i32, out: *mut u32);
  pub fn glDeleteTextures(count: i32, textures: *const u32);
  pub fn glBindTexture(target: u32, texture: u32);
  pub fn glTexParameteri(target: u32, name: u32, value: i32);
  pub fn glTexStorage2D(target: u32, levels: i32, format: u32, width: i32, height: i32);
  pub fn glGenFramebuffers(count: i32, out: *mut u32);
  pub fn glDeleteFramebuffers(count: i32, framebuffers: *const u32);
  pub fn glBindFramebuffer(target: u32, framebuffer: u32);
  pub fn glFramebufferTexture2D(target: u32, attachment: u32, kind: u32, texture: u32, level: i32);
  pub fn glCreateShader(kind: u32) -> u32;
  pub fn glShaderSource(shader: u32, count: i32, source: *const *const c_char, lengths: *const i32);
  pub fn glCompileShader(shader: u32);
  pub fn glCreateProgram() -> u32;
  pub fn glAttachShader(program: u32, shader: u32);
  pub fn glLinkProgram(program: u32);
  pub fn glGetProgramiv(program: u32, name: u32, out: *mut i32);
  pub fn glUseProgram(program: u32);
  pub fn glGetUniformLocation(program: u32, name: *const c_char) -> i32;
  pub fn glUniformMatrix4fv(location: i32, count: i32, transpose: u8, value: *const f32);
  pub fn glUniform1i(location: i32, value: i32);
  pub fn glActiveTexture(unit: u32);
  pub fn glPixelStorei(name: u32, value: i32);
  pub fn glTexImage2D(
    target: u32,
    level: i32,
    internal: i32,
    width: i32,
    height: i32,
    border: i32,
    format: u32,
    kind: u32,
    data: *const c_void,
  );
  pub fn glBlitFramebuffer(
    from_x0: i32,
    from_y0: i32,
    from_x1: i32,
    from_y1: i32,
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
    mask: u32,
    filter: u32,
  );
  pub fn glGenVertexArrays(count: i32, out: *mut u32);
  pub fn glBindVertexArray(array: u32);
  pub fn glViewport(x: i32, y: i32, width: i32, height: i32);
  pub fn glClearColor(r: f32, g: f32, b: f32, a: f32);
  pub fn glClear(mask: u32);
  pub fn glDrawArrays(mode: u32, first: i32, count: i32);
  pub fn glReadPixels(x: i32, y: i32, width: i32, height: i32, format: u32, kind: u32, out: Ptr);
  pub fn glFlush();
  pub fn glFinish();
});
