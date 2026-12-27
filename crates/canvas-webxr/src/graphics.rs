//! The WebGL context or WebGPU device a layer renders with, which canvas-c supplies.

use std::ffi::c_void;

#[derive(Debug, Clone, Copy)]
pub enum XrGraphicsDevice {
    /// Not one a headset can share: GL without EGL.
    Unshared,
    Egl {
        display: *mut c_void,
        config: *mut c_void,
        context: *mut c_void,
    },
    D3D11 {
        device: *mut c_void,
    },
    Vulkan {
        instance: *const c_void,
        physical_device: *const c_void,
        device: *const c_void,
        queue_family: u32,
        queue: u32,
    },
    D3D12 {
        device: *mut c_void,
        queue: *mut c_void,
    },
    /// An `MTLCommandQueue`.
    Metal {
        queue: *mut c_void,
    },
}

pub trait XrGraphicsContext {
    /// Not for use inside `call`.
    fn device(&self) -> XrGraphicsDevice;

    /// The same for every binding of one context or device.
    fn id(&self) -> usize;

    /// Runs `call` where the context is current, or where the device's queue may be used, after
    /// what JS did before, and waits for it.
    fn call(&self, call: &mut dyn FnMut());

    /// `raw` is the one image of `swapchain` for this frame, from runtimes that don't list their
    /// images ahead.
    fn image_ready(&self, _swapchain: u32, _raw: u64) {}

    /// The runtime is about to take back an image of `swapchain`.
    fn image_drawn(&self, _swapchain: u32, _image: usize) {}

    /// The images of `swapchain` are about to be destroyed.
    fn images_expired(&self, _swapchain: u32) {}
}

/// Keeps the context alive.
pub struct XrGraphicsBinding(Box<dyn XrGraphicsContext>);

// The context's own thread does the work, through `call`.
unsafe impl Send for XrGraphicsBinding {}

impl XrGraphicsBinding {
    pub fn new(context: impl XrGraphicsContext + 'static) -> Self {
        Self(Box::new(context))
    }

    pub fn is_same_context(&self, other: &Self) -> bool {
        self.id() == other.id()
    }

    pub fn run<R>(&self, f: impl FnOnce() -> R) -> R {
        let mut f = Some(f);
        let mut result = None;
        self.call(&mut || result = f.take().map(|f| f()));
        result.expect("the graphics context did not run the call")
    }
}

impl std::ops::Deref for XrGraphicsBinding {
    type Target = dyn XrGraphicsContext;

    fn deref(&self) -> &Self::Target {
        &*self.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::rc::Rc;

    struct Context(Rc<Cell<bool>>);

    impl XrGraphicsContext for Context {
        fn device(&self) -> XrGraphicsDevice {
            XrGraphicsDevice::Unshared
        }

        fn id(&self) -> usize {
            Rc::as_ptr(&self.0) as usize
        }

        fn call(&self, call: &mut dyn FnMut()) {
            call();
        }
    }

    impl Drop for Context {
        fn drop(&mut self) {
            self.0.set(true);
        }
    }

    #[test]
    fn a_binding_runs_calls_with_the_context_and_lets_it_go() {
        let released = Rc::new(Cell::new(false));
        let binding = XrGraphicsBinding::new(Context(released.clone()));
        let other = XrGraphicsBinding::new(Context(Rc::default()));
        assert!(!binding.is_same_context(&other));
        let mut touched = false;
        let result = binding.run(|| {
            touched = true;
            7
        });
        assert!(touched);
        assert_eq!(result, 7);
        drop(binding);
        assert!(released.get());
    }
}
