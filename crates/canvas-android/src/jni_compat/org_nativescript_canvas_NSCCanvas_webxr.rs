use std::ffi::c_void;

use jni::objects::{JClass, JObject};
use jni::{JNIEnv, NativeMethod};

pub extern "system" fn nativeInitWebXR(env: JNIEnv, _: JClass, activity: JObject) {
    let (Ok(vm), Ok(activity)) = (env.get_java_vm(), env.new_global_ref(activity)) else {
        return;
    };
    unsafe {
        canvas_c::webxr::canvas_native_webxr_set_activity(
            vm.get_java_vm_pointer().cast(),
            activity.as_obj().as_raw().cast(),
        )
    };
    // OpenXR may use it for as long as the process runs.
    std::mem::forget(activity);
}

/// Not @FastNative: it makes a global reference.
pub fn register(env: &mut JNIEnv, class: &JClass) {
    let method = NativeMethod {
        name: "nativeInitWebXR".into(),
        sig: "(Landroid/app/Activity;)V".into(),
        fn_ptr: nativeInitWebXR as *mut c_void,
    };
    let _ = env.register_native_methods(class, &[method]);
}
