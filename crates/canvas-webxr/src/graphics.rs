//! The WebGL context a layer renders with, which lives in another native library.

use std::ffi::c_void;

/// Keeps the context alive.
pub struct XrGraphicsBinding {
    pub egl_display: *mut c_void,
    pub egl_config: *mut c_void,
    pub egl_context: *mut c_void,
    pub d3d11_device: *mut c_void,
    /// A reference to the context, which `release` gives back.
    pub state: *mut c_void,
    /// Runs the callback on the context's thread, with it current, and waits.
    pub run: fn(*mut c_void, extern "C" fn(*mut c_void), *mut c_void),
    pub release: fn(*mut c_void),
}

// The context's own thread does the work, through `run`.
unsafe impl Send for XrGraphicsBinding {}

impl XrGraphicsBinding {
    pub fn is_same_context(&self, other: &Self) -> bool {
        self.state == other.state
    }

    /// Runs `f` on the context's thread, with the context current, and waits for it.
    pub fn run<R>(&self, f: impl FnOnce() -> R) -> R {
        struct Call<F, R> {
            f: Option<F>,
            result: Option<R>,
        }

        extern "C" fn call<F: FnOnce() -> R, R>(data: *mut c_void) {
            let call = unsafe { &mut *(data as *mut Call<F, R>) };
            if let Some(f) = call.f.take() {
                call.result = Some(f());
            }
        }

        fn callback<F: FnOnce() -> R, R>(_: &F) -> extern "C" fn(*mut c_void) {
            call::<F, R>
        }

        let callback = callback(&f);
        let mut call = Call {
            f: Some(f),
            result: None,
        };
        (self.run)(self.state, callback, &mut call as *mut _ as *mut c_void);
        call.result.expect("the WebGL context did not run the call")
    }
}

impl Drop for XrGraphicsBinding {
    fn drop(&mut self) {
        (self.release)(self.state);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(_: *mut c_void, callback: extern "C" fn(*mut c_void), data: *mut c_void) {
        callback(data)
    }
    fn release(released: *mut c_void) {
        unsafe { *(released as *mut bool) = true };
    }

    #[test]
    fn a_binding_runs_calls_with_the_context_and_lets_it_go() {
        let null = std::ptr::null_mut();
        let mut released = false;
        let binding = XrGraphicsBinding {
            egl_display: null,
            egl_config: null,
            egl_context: null,
            d3d11_device: null,
            state: &mut released as *mut _ as *mut c_void,
            run,
            release,
        };
        let mut touched = false;
        let result = binding.run(|| {
            touched = true;
            7
        });
        assert!(touched);
        assert_eq!(result, 7);
        drop(binding);
        assert!(released);
    }
}
