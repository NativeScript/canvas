//! Pixels are premultiplied RGBA8.

use std::ffi::c_void;

const RGBA_8888: i32 = 3;
const PREMULTIPLIED: i32 = 2;

#[link(name = "pixelmap")]
extern "C" {
    fn OH_PixelmapNative_GetImageInfo(pixelmap: *mut c_void, info: *mut c_void) -> i32;
    fn OH_PixelmapNative_ReadPixels(pixelmap: *mut c_void, pixels: *mut u8, size: *mut usize) -> i32;
    fn OH_PixelmapNative_CreatePixelmap(
        pixels: *const u8,
        size: usize,
        options: *mut c_void,
        pixelmap: *mut *mut c_void,
    ) -> i32;
    fn OH_PixelmapImageInfo_Create(info: *mut *mut c_void) -> i32;
    fn OH_PixelmapImageInfo_GetWidth(info: *mut c_void, value: *mut u32) -> i32;
    fn OH_PixelmapImageInfo_GetHeight(info: *mut c_void, value: *mut u32) -> i32;
    fn OH_PixelmapImageInfo_GetRowStride(info: *mut c_void, value: *mut u32) -> i32;
    fn OH_PixelmapImageInfo_GetPixelFormat(info: *mut c_void, value: *mut i32) -> i32;
    fn OH_PixelmapImageInfo_Release(info: *mut c_void) -> i32;
    fn OH_PixelmapInitializationOptions_Create(options: *mut *mut c_void) -> i32;
    fn OH_PixelmapInitializationOptions_SetWidth(options: *mut c_void, value: u32) -> i32;
    fn OH_PixelmapInitializationOptions_SetHeight(options: *mut c_void, value: u32) -> i32;
    fn OH_PixelmapInitializationOptions_SetPixelFormat(options: *mut c_void, value: i32) -> i32;
    fn OH_PixelmapInitializationOptions_SetSrcPixelFormat(options: *mut c_void, value: i32) -> i32;
    fn OH_PixelmapInitializationOptions_SetAlphaType(options: *mut c_void, value: i32) -> i32;
    fn OH_PixelmapInitializationOptions_Release(options: *mut c_void) -> i32;
}

pub fn read(pixelmap: *mut c_void) -> Option<(u32, u32, Vec<u8>)> {
    if pixelmap.is_null() {
        return None;
    }
    let (mut width, mut height, mut stride, mut format) = (0u32, 0u32, 0u32, 0i32);
    unsafe {
        let mut info = std::ptr::null_mut();
        if OH_PixelmapImageInfo_Create(&mut info) != 0 {
            return None;
        }
        OH_PixelmapNative_GetImageInfo(pixelmap, info);
        OH_PixelmapImageInfo_GetWidth(info, &mut width);
        OH_PixelmapImageInfo_GetHeight(info, &mut height);
        OH_PixelmapImageInfo_GetRowStride(info, &mut stride);
        OH_PixelmapImageInfo_GetPixelFormat(info, &mut format);
        OH_PixelmapImageInfo_Release(info);
    }
    if width == 0 || height == 0 || format != RGBA_8888 {
        return None;
    }
    let row = width as usize * 4;
    let mut size = row.max(stride as usize) * height as usize;
    let mut pixels = vec![0u8; size];
    if unsafe { OH_PixelmapNative_ReadPixels(pixelmap, pixels.as_mut_ptr(), &mut size) } != 0 {
        return None;
    }
    pixels.truncate(row * height as usize);
    Some((width, height, pixels))
}

pub fn create(width: u32, height: u32, pixels: &[u8]) -> *mut c_void {
    let mut pixelmap = std::ptr::null_mut();
    let mut options = std::ptr::null_mut();
    unsafe {
        if width == 0 || height == 0 || OH_PixelmapInitializationOptions_Create(&mut options) != 0 {
            return pixelmap;
        }
        OH_PixelmapInitializationOptions_SetWidth(options, width);
        OH_PixelmapInitializationOptions_SetHeight(options, height);
        OH_PixelmapInitializationOptions_SetPixelFormat(options, RGBA_8888);
        OH_PixelmapInitializationOptions_SetSrcPixelFormat(options, RGBA_8888);
        OH_PixelmapInitializationOptions_SetAlphaType(options, PREMULTIPLIED);
        OH_PixelmapNative_CreatePixelmap(pixels.as_ptr(), pixels.len(), options, &mut pixelmap);
        OH_PixelmapInitializationOptions_Release(options);
    }
    pixelmap
}
