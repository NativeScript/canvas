#[cfg(any(target_os = "ios", target_os = "visionos", target_os = "tvos"))]
mod ios;
#[cfg(any(target_os = "ios", target_os = "visionos", target_os = "tvos"))]
pub use ios::*;

#[cfg(target_os = "macos")]
mod mac;

#[cfg(target_os = "macos")]
pub use mac::*;

#[cfg(target_os = "android")]
mod android;

#[cfg(target_os = "android")]
pub use android::*;

#[cfg(any(target_os = "windows", target_os = "linux"))]
mod egl;

#[cfg(any(target_os = "windows", target_os = "linux"))]
mod program_cache;

#[cfg(any(target_os = "windows", target_os = "linux"))]
pub use egl::*;

/// Held while a thread does GL work (`lock_display`), released on drop.
pub struct DisplayGuard(std::marker::PhantomData<*const ()>);

/// Windows: ANGLE drives every context of a display through one D3D11 device context, which is
/// not thread safe, so GL work for contexts on different threads must not overlap. Reentrant;
/// a no-op on other platforms, whose drivers keep each context's state apart.
#[inline]
pub fn lock_display() -> DisplayGuard {
    #[cfg(target_os = "windows")]
    display_lock::enter();
    DisplayGuard(std::marker::PhantomData)
}

/// Runs `f`, which waits for GL work on another thread, without this thread's display lock; then
/// takes it back and makes this thread's context current again if another one drew meanwhile.
pub fn without_display_lock<R>(f: impl FnOnce() -> R) -> R {
    #[cfg(target_os = "windows")]
    {
        let depth = display_lock::suspend();
        let result = f();
        if depth > 0 {
            display_lock::resume(depth);
            egl::rebind_current();
        }
        result
    }
    #[cfg(not(target_os = "windows"))]
    f()
}

#[cfg(target_os = "windows")]
impl Drop for DisplayGuard {
    #[inline]
    fn drop(&mut self) {
        display_lock::exit();
    }
}

#[cfg(target_os = "windows")]
mod display_lock {
    use parking_lot::lock_api::RawMutex as _;
    use std::cell::Cell;

    static LOCK: parking_lot::RawMutex = parking_lot::RawMutex::INIT;

    thread_local! {
        static DEPTH: Cell<u32> = const { Cell::new(0) };
    }

    #[inline]
    pub(super) fn enter() {
        DEPTH.with(|depth| {
            if depth.get() == 0 {
                LOCK.lock();
            }
            depth.set(depth.get() + 1);
        });
    }

    /// Lets go of the lock however deep this thread holds it; returns the depth for `resume`.
    pub(super) fn suspend() -> u32 {
        let depth = DEPTH.with(|depth| depth.replace(0));
        if depth > 0 {
            // SAFETY: this thread holds it.
            unsafe { LOCK.unlock() };
        }
        depth
    }

    pub(super) fn resume(depth: u32) {
        LOCK.lock();
        DEPTH.with(|d| d.set(depth));
    }

    #[inline]
    pub(super) fn exit() {
        DEPTH.with(|depth| {
            depth.set(depth.get() - 1);
            if depth.get() == 0 {
                // SAFETY: this thread took it in `enter`.
                unsafe { LOCK.unlock() };
            }
        });
    }
}

pub fn get_shader_info_log(shader: u32) -> String {
    let mut length = 0i32;
    unsafe { gl_bindings::GetShaderiv(shader, gl_bindings::INFO_LOG_LENGTH, &mut length) }

    if length == 0 {
        return String::new();
    }

    let mut log = vec![0; length as usize];
    let mut len = 0;
    unsafe {
        gl_bindings::GetShaderInfoLog(
            shader,
            length,
            &mut len,
            log.as_mut_ptr() as *mut std::ffi::c_char,
        )
    }

    log.shrink_to(len.try_into().unwrap());
    let c_str = unsafe { std::ffi::CStr::from_ptr(log.as_ptr()) };
    c_str.to_string_lossy().to_string()
}


#[cfg(any(target_os = "macos", target_os = "ios", target_os = "visionos", target_os = "tvos"))]
pub(crate) fn get_proc_address(addr: &str) -> *const std::os::raw::c_void {
    use core_foundation::bundle::{CFBundleGetBundleWithIdentifier, CFBundleGetFunctionPointerForName};
    use core_foundation::string::CFString;
    use core_foundation::base::TCFType;
    let symbol_name = CFString::new(addr);
    #[cfg(any(target_os = "ios", target_os = "visionos", target_os = "tvos"))]
    let framework_name = CFString::new("com.apple.opengles");

    #[cfg(target_os = "macos")]
    let framework_name = CFString::new("com.apple.opengl");
    unsafe {
        let framework = CFBundleGetBundleWithIdentifier(framework_name.as_concrete_TypeRef());
        CFBundleGetFunctionPointerForName(framework, symbol_name.as_concrete_TypeRef()).cast()
    }
}