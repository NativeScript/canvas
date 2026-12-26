//! OpenGL ES sessions on an EGL context (XR_MNDX_egl_enable), which the openxr crate only has for
//! Android.

use openxr as xr;
use std::ffi::c_void;
use std::ptr;

pub enum LinuxEglOpenGlEs {}

pub struct SessionCreateInfo {
    pub display: *mut c_void,
    pub config: *mut c_void,
    pub context: *mut c_void,
}

fn load_egl_get_proc_address() -> Option<xr::sys::pfn::EglGetProcAddressMNDX> {
    use std::ffi::{c_char, c_int};
    use std::sync::OnceLock;

    const RTLD_LAZY: c_int = 0x00001;
    const RTLD_LOCAL: c_int = 0x00000;
    const RTLD_NOLOAD: c_int = 0x00004;

    extern "C" {
        fn dlopen(filename: *const c_char, flags: c_int) -> *mut c_void;
        fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void;
    }

    static EGL_GET_PROC: OnceLock<Option<xr::sys::pfn::EglGetProcAddressMNDX>> = OnceLock::new();
    *EGL_GET_PROC.get_or_init(|| unsafe {
        let candidates: [&[u8]; 3] = [b"libEGL.so.1\0", b"libEGL.so\0", b"libEGL.so.0\0"];
        let mut handle = ptr::null_mut();
        for lib in candidates {
            handle = dlopen(
                lib.as_ptr() as *const c_char,
                RTLD_LAZY | RTLD_LOCAL | RTLD_NOLOAD,
            );
            if !handle.is_null() {
                break;
            }
        }
        if handle.is_null() {
            for lib in candidates {
                handle = dlopen(lib.as_ptr() as *const c_char, RTLD_LAZY | RTLD_LOCAL);
                if !handle.is_null() {
                    break;
                }
            }
        }
        // Fall back to RTLD_DEFAULT (null handle on glibc) if libEGL was globally loaded.
        let sym = dlsym(handle, b"eglGetProcAddress\0".as_ptr() as *const c_char);
        if sym.is_null() {
            return None;
        }
        Some(std::mem::transmute::<
            *mut c_void,
            xr::sys::pfn::EglGetProcAddressMNDX,
        >(sym))
    })
}

impl xr::Graphics for LinuxEglOpenGlEs {
    type Requirements = xr::opengles::Requirements;
    type SessionCreateInfo = SessionCreateInfo;
    type Format = u32;
    type SwapchainImage = u32;

    fn raise_format(x: i64) -> u32 {
        x as u32
    }

    fn lower_format(x: u32) -> i64 {
        x.into()
    }

    fn requirements(inst: &xr::Instance, system: xr::SystemId) -> xr::Result<Self::Requirements> {
        <xr::OpenGlEs as xr::Graphics>::requirements(inst, system)
    }

    unsafe fn create_session(
        instance: &xr::Instance,
        system: xr::SystemId,
        info: &Self::SessionCreateInfo,
    ) -> xr::Result<xr::sys::Session> {
        let Some(get_proc_address) = load_egl_get_proc_address() else {
            return Err(xr::sys::Result::ERROR_INITIALIZATION_FAILED);
        };
        let binding = xr::sys::GraphicsBindingEGLMNDX {
            ty: xr::sys::GraphicsBindingEGLMNDX::TYPE,
            next: ptr::null(),
            get_proc_address: Some(get_proc_address),
            display: info.display,
            config: info.config,
            context: info.context,
        };
        let create_info = xr::sys::SessionCreateInfo {
            ty: xr::sys::SessionCreateInfo::TYPE,
            next: &binding as *const _ as *const c_void,
            create_flags: Default::default(),
            system_id: system,
        };
        let mut out = xr::sys::Session::NULL;
        let res = (instance.fp().create_session)(instance.as_raw(), &create_info, &mut out);
        if res.into_raw() >= 0 {
            Ok(out)
        } else {
            Err(res)
        }
    }

    fn enumerate_swapchain_images(
        swapchain: &xr::Swapchain<Self>,
    ) -> xr::Result<Vec<Self::SwapchainImage>> {
        let mut count = 0u32;
        let res = unsafe {
            (swapchain.instance().fp().enumerate_swapchain_images)(
                swapchain.as_raw(),
                0,
                &mut count,
                ptr::null_mut(),
            )
        };
        if res.into_raw() < 0 {
            return Err(res);
        }
        let mut images = vec![
            xr::sys::SwapchainImageOpenGLESKHR {
                ty: xr::sys::SwapchainImageOpenGLESKHR::TYPE,
                next: ptr::null_mut(),
                image: 0,
            };
            count as usize
        ];
        let res = unsafe {
            (swapchain.instance().fp().enumerate_swapchain_images)(
                swapchain.as_raw(),
                count,
                &mut count,
                images.as_mut_ptr() as *mut _,
            )
        };
        if res.into_raw() < 0 {
            return Err(res);
        }
        Ok(images.into_iter().map(|i| i.image).collect())
    }
}
