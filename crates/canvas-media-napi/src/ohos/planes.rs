//! Frames the driver can't sample as they are, such as an emulator's: uploads their planes.

use std::ffi::c_void;

use crate::egl::gl::*;
use crate::egl::slots::{program, smooth, VERTEX};

const YCBCR_420_SP: i32 = 24;
const YCRCB_420_SP: i32 = 25;

#[repr(C)]
#[derive(Default)]
struct Config {
  width: i32,
  height: i32,
  format: i32,
  usage: i32,
  stride: i32,
}

#[link(name = "native_image")]
extern "C" {
  fn OH_NativeImage_AcquireNativeWindowBuffer(image: Ptr, buffer: *mut Ptr, fence: *mut i32) -> i32;
  fn OH_NativeImage_ReleaseNativeWindowBuffer(image: Ptr, buffer: Ptr, fence: i32) -> i32;
}

#[link(name = "native_buffer")]
extern "C" {
  fn OH_NativeBuffer_FromNativeWindowBuffer(window_buffer: Ptr, buffer: *mut Ptr) -> i32;
  fn OH_NativeBuffer_GetConfig(buffer: Ptr, config: *mut Config);
  fn OH_NativeBuffer_Map(buffer: Ptr, address: *mut *mut c_void) -> i32;
  fn OH_NativeBuffer_Unmap(buffer: Ptr) -> i32;
}

const FRAGMENT: &str = "#version 300 es
precision highp float;
uniform sampler2D luma;
uniform sampler2D chroma;
uniform bool bt709;
in vec2 uv;
out vec4 color;
void main() {
  float y = (texture(luma, uv).r - 16. / 255.) * 255. / 219.;
  vec2 c = (texture(chroma, uv).rg - 128. / 255.) * 255. / 224.;
  color = vec4(clamp(bt709
    ? vec3(y + 1.5748 * c.y, y - .1873 * c.x - .4681 * c.y, y + 1.8556 * c.x)
    : vec3(y + 1.402 * c.y, y - .3441 * c.x - .7141 * c.y, y + 1.772 * c.x), 0., 1.), 1.);
}\0";

pub struct Planes {
  program: u32,
  textures: [u32; 2],
  bt709: i32,
  matrix: i32,
}

impl Planes {
  pub unsafe fn new() -> Option<Self> {
    unsafe {
      let program = program(VERTEX, FRAGMENT)?;
      glUseProgram(program);
      glUniform1i(glGetUniformLocation(program, c"chroma".as_ptr()), 1);
      let mut textures = [0; 2];
      glGenTextures(2, textures.as_mut_ptr());
      for texture in textures {
        smooth(TEXTURE_2D, texture);
      }
      Some(Self {
        program,
        textures,
        bt709: glGetUniformLocation(program, c"bt709".as_ptr()),
        matrix: glGetUniformLocation(program, c"matrix".as_ptr()),
      })
    }
  }

  /// Draws the image's next frame into the viewport; false if there is none it can read.
  pub unsafe fn draw(&self, image: Ptr, width: i32, height: i32) -> bool {
    let (mut window_buffer, mut fence) = (std::ptr::null_mut(), -1);
    unsafe {
      if OH_NativeImage_AcquireNativeWindowBuffer(image, &mut window_buffer, &mut fence) != 0 {
        return false;
      }
      let mut buffer = std::ptr::null_mut();
      let drawn = OH_NativeBuffer_FromNativeWindowBuffer(window_buffer, &mut buffer) == 0
        && self.upload(buffer, width, height);
      OH_NativeImage_ReleaseNativeWindowBuffer(image, window_buffer, fence);
      if drawn {
        const IDENTITY: [f32; 16] = [1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1.];
        glUseProgram(self.program);
        glUniformMatrix4fv(self.matrix, 1, 0, IDENTITY.as_ptr());
        glUniform1i(self.bt709, (height >= 720) as i32);
        glDrawArrays(TRIANGLES, 0, 3);
      }
      drawn
    }
  }

  unsafe fn upload(&self, buffer: Ptr, width: i32, height: i32) -> bool {
    let (mut config, mut address) = (Config::default(), std::ptr::null_mut());
    unsafe {
      OH_NativeBuffer_GetConfig(buffer, &mut config);
      if !matches!(config.format, YCBCR_420_SP | YCRCB_420_SP) {
        eprintln!("canvas-media: cannot read video frames of format {}", config.format);
        return false;
      }
      if OH_NativeBuffer_Map(buffer, &mut address) != 0 || address.is_null() {
        return false;
      }
      let swapped = config.format == YCRCB_420_SP;
      let stride = config.stride;
      let planes = [
        (0, stride, width, height, R8, RED),
        (stride as usize * config.height as usize, stride / 2, (width + 1) / 2, (height + 1) / 2, RG8, RG),
      ];
      glPixelStorei(UNPACK_ALIGNMENT, 1);
      for (unit, (offset, row, width, height, internal, format)) in planes.into_iter().enumerate() {
        glActiveTexture(TEXTURE0 + unit as u32);
        glBindTexture(TEXTURE_2D, self.textures[unit]);
        glPixelStorei(UNPACK_ROW_LENGTH, row);
        let data = (address as *const u8).add(offset) as *const c_void;
        glTexImage2D(TEXTURE_2D, 0, internal as i32, width, height, 0, format, UNSIGNED_BYTE, data);
      }
      glTexParameteri(TEXTURE_2D, TEXTURE_SWIZZLE_R, if swapped { GREEN } else { RED } as i32);
      glTexParameteri(TEXTURE_2D, TEXTURE_SWIZZLE_G, if swapped { RED } else { GREEN } as i32);
      glPixelStorei(UNPACK_ROW_LENGTH, 0);
      glActiveTexture(TEXTURE0);
      OH_NativeBuffer_Unmap(buffer);
    }
    true
  }
}
