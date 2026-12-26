#![allow(non_snake_case)]

use std::ffi::c_void;
use std::str::FromStr;

use canvas_webxr::types::{
    XrError, XrGraphicsBinding, XrHandedness, XrSessionMode, XrTargetRayMode, XrVisibilityState,
};
use jni::objects::{GlobalRef, JClass, JDoubleArray, JObject, JString};
use jni::sys::{jboolean, jdouble, jdoubleArray, jint, jlong, jstring, JNI_FALSE, JNI_TRUE};
use jni::{JNIEnv, JavaVM};
use std::sync::Mutex;

static ACTIVITY_REF: Mutex<Option<GlobalRef>> = Mutex::new(None);

#[no_mangle]
pub extern "system" fn JNI_OnLoad(_vm: JavaVM, _reserved: *const c_void) -> jint {
    #[cfg(target_os = "android")]
    {
        android_logger::init_once(
            android_logger::Config::default()
                .with_tag("canvaswebxr")
                .with_max_level(log::LevelFilter::Info),
        );
    }
    jni::sys::JNI_VERSION_1_6
}

fn jstring_to_string(env: &mut JNIEnv, s: &JString) -> Option<String> {
    if s.is_null() {
        return None;
    }
    env.get_string(s).ok().map(|js| js.to_string_lossy().into_owned())
}

fn string_to_jstring(env: &JNIEnv, s: &str) -> jstring {
    env.new_string(s)
        .map(|js| js.into_raw())
        .unwrap_or(std::ptr::null_mut())
}

#[no_mangle]
pub extern "system" fn Java_org_nativescript_canvas_webxr_NSCWebXRManager_nativeInitAndroidLoader(
    env: JNIEnv,
    _class: JClass,
    activity: JObject,
) {
    if activity.is_null() {
        return;
    }
    let Ok(vm) = env.get_java_vm() else {
        return;
    };
    let Ok(global_activity) = env.new_global_ref(&activity) else {
        return;
    };
    #[cfg(target_os = "android")]
    {
        let vm_ptr = vm.get_java_vm_pointer() as *mut c_void;
        let act_ptr = global_activity.as_raw() as *mut c_void;
        canvas_webxr::runtime()
            .lock()
            .init_android_loader(vm_ptr, act_ptr);
    }
    #[cfg(not(target_os = "android"))]
    let _ = vm;

    if let Ok(mut guard) = ACTIVITY_REF.lock() {
        *guard = Some(global_activity);
    }
}

#[no_mangle]
pub extern "system" fn Java_org_nativescript_canvas_webxr_NSCWebXRManager_nativeRuntimeInfoJson(
    env: JNIEnv,
    _class: JClass,
) -> jstring {
    let info = canvas_webxr::runtime().lock().runtime_info();
    let json = serde_json::to_string(&info).unwrap_or_else(|_| "{}".to_string());
    string_to_jstring(&env, &json)
}

#[no_mangle]
pub extern "system" fn Java_org_nativescript_canvas_webxr_NSCWebXRManager_nativeSetEmulated(
    _env: JNIEnv,
    _class: JClass,
    enabled: jboolean,
) {
    canvas_webxr::runtime()
        .lock()
        .set_emulated(enabled != JNI_FALSE);
}

#[no_mangle]
pub extern "system" fn Java_org_nativescript_canvas_webxr_NSCWebXRManager_nativeIsSessionSupported(
    mut env: JNIEnv,
    _class: JClass,
    mode: JString,
) -> jboolean {
    let Some(mode_str) = jstring_to_string(&mut env, &mode) else {
        return JNI_FALSE;
    };
    let Ok(parsed) = XrSessionMode::from_str(&mode_str) else {
        return JNI_FALSE;
    };
    if canvas_webxr::runtime().lock().is_session_supported(parsed) {
        JNI_TRUE
    } else {
        JNI_FALSE
    }
}

#[no_mangle]
pub extern "system" fn Java_org_nativescript_canvas_webxr_NSCWebXRManager_nativeRequestSessionJson(
    mut env: JNIEnv,
    _class: JClass,
    mode: JString,
    required_json: JString,
    optional_json: JString,
    graphics_binding_json: JString,
) -> jstring {
    let Some(mode_str) = jstring_to_string(&mut env, &mode) else {
        return string_to_jstring(&env, &XrError::type_error("mode is required").to_error_json());
    };
    let parsed = match XrSessionMode::from_str(&mode_str) {
        Ok(m) => m,
        Err(e) => return string_to_jstring(&env, &e.to_error_json()),
    };
    let required: Vec<String> = jstring_to_string(&mut env, &required_json)
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default();
    let optional: Vec<String> = jstring_to_string(&mut env, &optional_json)
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default();
    let binding: Option<XrGraphicsBinding> = jstring_to_string(&mut env, &graphics_binding_json)
        .and_then(|s| {
            if s.trim().is_empty() {
                None
            } else {
                serde_json::from_str(&s).ok()
            }
        });

    let result = canvas_webxr::runtime().lock().request_session(
        parsed,
        &required,
        &optional,
        binding.as_ref(),
    );

    let json = match result {
        Ok(info) => serde_json::to_string(&info)
            .unwrap_or_else(|e| XrError::operation(e.to_string()).to_error_json()),
        Err(err) => err.to_error_json(),
    };
    string_to_jstring(&env, &json)
}

#[no_mangle]
pub extern "system" fn Java_org_nativescript_canvas_webxr_NSCWebXRManager_nativeEndSession(
    _env: JNIEnv,
    _class: JClass,
    session_id: jlong,
) {
    if session_id > 0 {
        canvas_webxr::runtime().lock().end_session(session_id as u32);
    }
}

#[no_mangle]
pub extern "system" fn Java_org_nativescript_canvas_webxr_NSCWebXRManager_nativeUpdateRenderState(
    _env: JNIEnv,
    _class: JClass,
    session_id: jlong,
    depth_near: jdouble,
    depth_far: jdouble,
    inline_vertical_fov: jdouble,
) {
    if session_id <= 0 {
        return;
    }
    let fov = if inline_vertical_fov.is_nan() {
        None
    } else {
        Some(inline_vertical_fov)
    };
    let _ = canvas_webxr::runtime().lock().update_render_state(
        session_id as u32,
        depth_near,
        depth_far,
        fov,
    );
}

#[no_mangle]
pub extern "system" fn Java_org_nativescript_canvas_webxr_NSCWebXRManager_nativeUpdateTargetFrameRate(
    _env: JNIEnv,
    _class: JClass,
    session_id: jlong,
    rate: jdouble,
) -> jdouble {
    if session_id <= 0 {
        return f64::NAN;
    }
    canvas_webxr::runtime()
        .lock()
        .update_target_frame_rate(session_id as u32, rate)
        .unwrap_or(f64::NAN)
}

#[no_mangle]
pub extern "system" fn Java_org_nativescript_canvas_webxr_NSCWebXRManager_nativeGetBoundsGeometry(
    env: JNIEnv,
    _class: JClass,
    session_id: jlong,
) -> jdoubleArray {
    if session_id <= 0 {
        return std::ptr::null_mut();
    }
    let Some(bounds) = canvas_webxr::runtime()
        .lock()
        .get_bounds_geometry(session_id as u32)
    else {
        return std::ptr::null_mut();
    };
    let Ok(arr) = env.new_double_array(bounds.len() as i32) else {
        return std::ptr::null_mut();
    };
    if env.set_double_array_region(&arr, 0, &bounds).is_err() {
        return std::ptr::null_mut();
    }
    arr.into_raw()
}

#[no_mangle]
pub extern "system" fn Java_org_nativescript_canvas_webxr_NSCWebXRManager_nativeCreateSwapchainJson(
    env: JNIEnv,
    _class: JClass,
    session_id: jlong,
    width: jint,
    height: jint,
    sample_count: jint,
    depth: jboolean,
    stencil: jboolean,
    alpha: jboolean,
) -> jstring {
    if session_id <= 0 {
        return string_to_jstring(&env, &XrError::invalid_state("Invalid sessionId").to_error_json());
    }
    let res = canvas_webxr::runtime().lock().create_swapchain(
        session_id as u32,
        width.max(1) as u32,
        height.max(1) as u32,
        sample_count.max(1) as u32,
        depth != JNI_FALSE,
        stencil != JNI_FALSE,
        alpha != JNI_FALSE,
    );
    let json = match res {
        Ok(sc) => serde_json::to_string(&sc)
            .unwrap_or_else(|e| XrError::operation(e.to_string()).to_error_json()),
        Err(err) => err.to_error_json(),
    };
    string_to_jstring(&env, &json)
}

#[no_mangle]
pub extern "system" fn Java_org_nativescript_canvas_webxr_NSCWebXRManager_nativeDestroySwapchain(
    _env: JNIEnv,
    _class: JClass,
    session_id: jlong,
    swapchain_id: jlong,
) {
    if session_id > 0 && swapchain_id > 0 {
        canvas_webxr::runtime()
            .lock()
            .destroy_swapchain(session_id as u32, swapchain_id as u32);
    }
}

#[no_mangle]
pub extern "system" fn Java_org_nativescript_canvas_webxr_NSCWebXRManager_nativeBeginFrameJson(
    env: JNIEnv,
    _class: JClass,
    session_id: jlong,
) -> jstring {
    if session_id <= 0 {
        return std::ptr::null_mut();
    }
    let Some(frame) = canvas_webxr::runtime().lock().begin_frame(session_id as u32) else {
        return std::ptr::null_mut();
    };
    let Ok(json) = serde_json::to_string(&frame) else {
        return std::ptr::null_mut();
    };
    string_to_jstring(&env, &json)
}

#[no_mangle]
pub extern "system" fn Java_org_nativescript_canvas_webxr_NSCWebXRManager_nativeEndFrame(
    _env: JNIEnv,
    _class: JClass,
    session_id: jlong,
    swapchain_id: jlong,
) {
    if session_id > 0 {
        canvas_webxr::runtime()
            .lock()
            .end_frame(session_id as u32, swapchain_id.max(0) as u32);
    }
}

#[no_mangle]
pub extern "system" fn Java_org_nativescript_canvas_webxr_NSCWebXRManager_nativePollEventsJson(
    env: JNIEnv,
    _class: JClass,
    session_id: jlong,
) -> jstring {
    if session_id <= 0 {
        return string_to_jstring(&env, "[]");
    }
    let events = canvas_webxr::runtime().lock().poll_events(session_id as u32);
    let json = serde_json::to_string(&events).unwrap_or_else(|_| "[]".to_string());
    string_to_jstring(&env, &json)
}

#[no_mangle]
pub extern "system" fn Java_org_nativescript_canvas_webxr_NSCWebXRManager_nativeSetInlineOrientation(
    _env: JNIEnv,
    _class: JClass,
    session_id: jlong,
    x: jdouble,
    y: jdouble,
    z: jdouble,
    w: jdouble,
) {
    if session_id > 0 {
        canvas_webxr::runtime()
            .lock()
            .set_inline_orientation(session_id as u32, [x, y, z, w]);
    }
}

#[no_mangle]
pub extern "system" fn Java_org_nativescript_canvas_webxr_NSCWebXRManager_nativeEmulatedSetViewerPose(
    env: JNIEnv,
    _class: JClass,
    session_id: jlong,
    pos: JDoubleArray,
    ori: JDoubleArray,
) {
    if session_id <= 0 || pos.is_null() || ori.is_null() {
        return;
    }
    let Ok(pos_len) = env.get_array_length(&pos) else {
        return;
    };
    let Ok(ori_len) = env.get_array_length(&ori) else {
        return;
    };
    if pos_len < 3 || ori_len < 4 {
        return;
    }
    let mut pos_buf = [0.0f64; 3];
    let mut ori_buf = [0.0f64; 4];
    if env.get_double_array_region(&pos, 0, &mut pos_buf).is_ok()
        && env.get_double_array_region(&ori, 0, &mut ori_buf).is_ok()
    {
        let _ = canvas_webxr::runtime().lock().emulated_set_viewer_pose(
            session_id as u32,
            pos_buf,
            ori_buf,
        );
    }
}

#[no_mangle]
pub extern "system" fn Java_org_nativescript_canvas_webxr_NSCWebXRManager_nativeEmulatedAddInputSource(
    mut env: JNIEnv,
    _class: JClass,
    session_id: jlong,
    handedness: JString,
    target_ray_mode: JString,
    profiles_json: JString,
) -> jint {
    if session_id <= 0 {
        return 0;
    }
    let Some(h_str) = jstring_to_string(&mut env, &handedness) else {
        return 0;
    };
    let Some(trm_str) = jstring_to_string(&mut env, &target_ray_mode) else {
        return 0;
    };
    let Ok(h) = XrHandedness::from_str(&h_str) else {
        return 0;
    };
    let Ok(trm) = XrTargetRayMode::from_str(&trm_str) else {
        return 0;
    };
    let profiles: Vec<String> = jstring_to_string(&mut env, &profiles_json)
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default();
    canvas_webxr::runtime()
        .lock()
        .emulated_add_input_source(session_id as u32, h, trm, profiles)
        .map(|id| id as jint)
        .unwrap_or(0)
}

#[no_mangle]
pub extern "system" fn Java_org_nativescript_canvas_webxr_NSCWebXRManager_nativeEmulatedRemoveInputSource(
    _env: JNIEnv,
    _class: JClass,
    session_id: jlong,
    source_id: jint,
) {
    if session_id > 0 && source_id > 0 {
        canvas_webxr::runtime()
            .lock()
            .emulated_remove_input_source(session_id as u32, source_id as u32);
    }
}

#[no_mangle]
pub extern "system" fn Java_org_nativescript_canvas_webxr_NSCWebXRManager_nativeEmulatedTriggerSelect(
    _env: JNIEnv,
    _class: JClass,
    session_id: jlong,
    source_id: jint,
    cancelled: jboolean,
) {
    if session_id > 0 && source_id > 0 {
        canvas_webxr::runtime().lock().emulated_trigger_select(
            session_id as u32,
            source_id as u32,
            cancelled != JNI_FALSE,
        );
    }
}

#[no_mangle]
pub extern "system" fn Java_org_nativescript_canvas_webxr_NSCWebXRManager_nativeEmulatedTriggerSqueeze(
    _env: JNIEnv,
    _class: JClass,
    session_id: jlong,
    source_id: jint,
    cancelled: jboolean,
) {
    if session_id > 0 && source_id > 0 {
        canvas_webxr::runtime().lock().emulated_trigger_squeeze(
            session_id as u32,
            source_id as u32,
            cancelled != JNI_FALSE,
        );
    }
}

#[no_mangle]
pub extern "system" fn Java_org_nativescript_canvas_webxr_NSCWebXRManager_nativeEmulatedSetVisibility(
    mut env: JNIEnv,
    _class: JClass,
    session_id: jlong,
    state: JString,
) {
    if session_id <= 0 {
        return;
    }
    if let Some(s) = jstring_to_string(&mut env, &state) {
        if let Ok(vis) = XrVisibilityState::from_str(&s) {
            canvas_webxr::runtime()
                .lock()
                .emulated_set_visibility(session_id as u32, vis);
        }
    }
}

#[no_mangle]
pub extern "system" fn Java_org_nativescript_canvas_webxr_NSCWebXRManager_nativeEmulatedTriggerReset(
    _env: JNIEnv,
    _class: JClass,
    session_id: jlong,
) {
    if session_id > 0 {
        canvas_webxr::runtime()
            .lock()
            .emulated_trigger_reset(session_id as u32);
    }
}
