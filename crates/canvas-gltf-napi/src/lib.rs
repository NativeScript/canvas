use std::ffi::{c_char, c_void, CStr};
use std::ptr;

use napi::bindgen_prelude::Object;
use napi::sys::{self, napi_callback_info, napi_env, napi_value};
use napi::{Env, JsValue, Result};

extern crate canvasgltf;

const INFO_COUNT: usize = 13;

#[repr(C)]
#[derive(Clone, Copy)]
struct Bytes {
    data: *mut c_void,
    size: usize,
}

type Done = unsafe extern "C" fn(*mut c_void, *mut c_void);

unsafe extern "C" {
    fn canvas_gltf_texture_info(data: *const Bytes, info: *mut i32) -> bool;
    fn canvas_gltf_transcode(data: *const Bytes, target: i32, done: Done, user: *mut c_void);
    fn canvas_gltf_meshopt(
        target: *const Bytes,
        source: *const Bytes,
        count: f64,
        size: f64,
        mode: i32,
        filter: i32,
    ) -> i32;
    fn canvas_gltf_meshopt_async(
        source: *const Bytes,
        count: f64,
        size: f64,
        mode: i32,
        filter: i32,
        done: Done,
        user: *mut c_void,
    );
    fn canvas_gltf_zstd(target: *const Bytes, source: *const Bytes) -> f64;
    fn canvas_gltf_result_error(result: *const c_void) -> *const c_char;
    fn canvas_gltf_result_count(result: *const c_void) -> u32;
    fn canvas_gltf_result_take(result: *mut c_void, index: u32) -> Bytes;
    fn canvas_gltf_result_free(result: *mut c_void);
    fn canvas_gltf_buffer_free(data: *mut c_void);
}

unsafe fn args<const N: usize>(env: napi_env, info: napi_callback_info) -> [napi_value; N] {
    unsafe {
        let mut argc = N;
        let mut argv = [undefined(env); N];
        sys::napi_get_cb_info(
            env,
            info,
            &mut argc,
            argv.as_mut_ptr(),
            ptr::null_mut(),
            ptr::null_mut(),
        );
        argv
    }
}

unsafe fn undefined(env: napi_env) -> napi_value {
    unsafe {
        let mut v = ptr::null_mut();
        sys::napi_get_undefined(env, &mut v);
        v
    }
}

unsafe fn null(env: napi_env) -> napi_value {
    unsafe {
        let mut v = ptr::null_mut();
        sys::napi_get_null(env, &mut v);
        v
    }
}

unsafe fn number(env: napi_env, value: f64) -> napi_value {
    unsafe {
        let mut v = ptr::null_mut();
        sys::napi_create_double(env, value, &mut v);
        v
    }
}

unsafe fn array(env: napi_env) -> napi_value {
    unsafe {
        let mut v = ptr::null_mut();
        sys::napi_create_array(env, &mut v);
        v
    }
}

unsafe fn string(env: napi_env, value: &CStr) -> napi_value {
    unsafe {
        let mut v = ptr::null_mut();
        sys::napi_create_string_utf8(env, value.as_ptr(), -1, &mut v);
        v
    }
}

unsafe fn to_f64(env: napi_env, value: napi_value) -> f64 {
    unsafe {
        let mut v = f64::NAN;
        sys::napi_get_value_double(env, value, &mut v);
        v
    }
}

unsafe fn to_i32(env: napi_env, value: napi_value) -> i32 {
    unsafe {
        let mut v = -1;
        sys::napi_get_value_int32(env, value, &mut v);
        v
    }
}

/// An `ArrayBuffer` or a view of one.
unsafe fn bytes(env: napi_env, value: napi_value) -> Bytes {
    unsafe {
        let mut out = Bytes {
            data: ptr::null_mut(),
            size: 0,
        };
        let mut is = false;
        sys::napi_is_arraybuffer(env, value, &mut is);
        if is {
            sys::napi_get_arraybuffer_info(env, value, &mut out.data, &mut out.size);
            return out;
        }
        sys::napi_is_typedarray(env, value, &mut is);
        if is {
            let (mut kind, mut length) = (0, 0);
            sys::napi_get_typedarray_info(
                env,
                value,
                &mut kind,
                &mut length,
                &mut out.data,
                ptr::null_mut(),
                ptr::null_mut(),
            );
            out.size = length
                * match kind {
                    sys::TypedarrayType::int8_array
                    | sys::TypedarrayType::uint8_array
                    | sys::TypedarrayType::uint8_clamped_array => 1,
                    sys::TypedarrayType::int16_array | sys::TypedarrayType::uint16_array => 2,
                    sys::TypedarrayType::float64_array
                    | sys::TypedarrayType::bigint64_array
                    | sys::TypedarrayType::biguint64_array => 8,
                    _ => 4,
                };
            return out;
        }
        sys::napi_is_dataview(env, value, &mut is);
        if is {
            sys::napi_get_dataview_info(
                env,
                value,
                &mut out.size,
                &mut out.data,
                ptr::null_mut(),
                ptr::null_mut(),
            );
        }
        out
    }
}

unsafe extern "C" fn free_buffer(_env: napi_env, data: *mut c_void, _hint: *mut c_void) {
    unsafe { canvas_gltf_buffer_free(data) }
}

unsafe fn array_buffer(env: napi_env, buffer: Bytes) -> napi_value {
    unsafe {
        let mut v = ptr::null_mut();
        if sys::napi_create_external_arraybuffer(
            env,
            buffer.data,
            buffer.size,
            Some(free_buffer),
            ptr::null_mut(),
            &mut v,
        ) != sys::Status::napi_ok
        {
            let mut data = ptr::null_mut();
            sys::napi_create_arraybuffer(env, buffer.size, &mut data, &mut v);
            if !data.is_null() {
                ptr::copy_nonoverlapping(buffer.data as *const u8, data as *mut u8, buffer.size);
            }
            canvas_gltf_buffer_free(buffer.data);
        }
        v
    }
}

unsafe extern "C" fn decoded(user: *mut c_void, result: *mut c_void) {
    unsafe {
        let function = user as sys::napi_threadsafe_function;
        if sys::napi_call_threadsafe_function(
            function,
            result,
            sys::ThreadsafeFunctionCallMode::nonblocking,
        ) != sys::Status::napi_ok
        {
            canvas_gltf_result_free(result);
            return;
        }
        sys::napi_release_threadsafe_function(
            function,
            sys::ThreadsafeFunctionReleaseMode::release,
        );
    }
}

unsafe extern "C" fn deliver(
    env: napi_env,
    callback: napi_value,
    _context: *mut c_void,
    result: *mut c_void,
) {
    unsafe {
        if !env.is_null() {
            let error = canvas_gltf_result_error(result);
            let buffers = array(env);
            if error.is_null() {
                for i in 0..canvas_gltf_result_count(result) {
                    sys::napi_set_element(
                        env,
                        buffers,
                        i,
                        array_buffer(env, canvas_gltf_result_take(result, i)),
                    );
                }
            }
            let argv = [
                if error.is_null() {
                    null(env)
                } else {
                    string(env, CStr::from_ptr(error))
                },
                buffers,
            ];
            sys::napi_call_function(
                env,
                undefined(env),
                callback,
                argv.len(),
                argv.as_ptr(),
                ptr::null_mut(),
            );
        }
        canvas_gltf_result_free(result);
    }
}

/// Null, with an exception pending, unless `callback` is a function.
unsafe fn request(env: napi_env, callback: napi_value) -> *mut c_void {
    unsafe {
        let mut function = ptr::null_mut();
        let name = string(env, c"canvasGltfDecode");
        let status = sys::napi_create_threadsafe_function(
            env,
            callback,
            ptr::null_mut(),
            name,
            0,
            1,
            ptr::null_mut(),
            None,
            ptr::null_mut(),
            Some(deliver),
            &mut function,
        );
        if status != sys::Status::napi_ok {
            sys::napi_throw_type_error(env, ptr::null(), c"A callback is expected".as_ptr());
            return ptr::null_mut();
        }
        function as *mut c_void
    }
}

unsafe extern "C" fn texture_info(env: napi_env, info: napi_callback_info) -> napi_value {
    unsafe {
        let a = args::<1>(env, info);
        let mut values = [0i32; INFO_COUNT];
        if !canvas_gltf_texture_info(&bytes(env, a[0]), values.as_mut_ptr()) {
            return null(env);
        }
        let out = array(env);
        for (i, value) in values.into_iter().enumerate() {
            sys::napi_set_element(env, out, i as u32, number(env, value as f64));
        }
        out
    }
}

unsafe extern "C" fn transcode(env: napi_env, info: napi_callback_info) -> napi_value {
    unsafe {
        let a = args::<3>(env, info);
        let user = request(env, a[2]);
        if !user.is_null() {
            canvas_gltf_transcode(&bytes(env, a[0]), to_i32(env, a[1]), decoded, user);
        }
        undefined(env)
    }
}

unsafe extern "C" fn meshopt(env: napi_env, info: napi_callback_info) -> napi_value {
    unsafe {
        let a = args::<6>(env, info);
        let (target, source) = (bytes(env, a[0]), bytes(env, a[1]));
        number(
            env,
            canvas_gltf_meshopt(
                &target,
                &source,
                to_f64(env, a[2]),
                to_f64(env, a[3]),
                to_i32(env, a[4]),
                to_i32(env, a[5]),
            ) as f64,
        )
    }
}

unsafe extern "C" fn meshopt_async(env: napi_env, info: napi_callback_info) -> napi_value {
    unsafe {
        let a = args::<6>(env, info);
        let user = request(env, a[5]);
        if !user.is_null() {
            canvas_gltf_meshopt_async(
                &bytes(env, a[0]),
                to_f64(env, a[1]),
                to_f64(env, a[2]),
                to_i32(env, a[3]),
                to_i32(env, a[4]),
                decoded,
                user,
            );
        }
        undefined(env)
    }
}

unsafe extern "C" fn zstd(env: napi_env, info: napi_callback_info) -> napi_value {
    unsafe {
        let a = args::<2>(env, info);
        number(env, canvas_gltf_zstd(&bytes(env, a[0]), &bytes(env, a[1])))
    }
}

type Callback = unsafe extern "C" fn(napi_env, napi_callback_info) -> napi_value;

#[napi_derive::napi(module_exports)]
pub fn install_global(exports: Object, env: Env) -> Result<()> {
    let env = env.raw();
    unsafe {
        let exports = exports.raw();
        let functions: [(&CStr, Callback); 5] = [
            (c"textureInfo", texture_info),
            (c"transcode", transcode),
            (c"meshopt", meshopt),
            (c"meshoptAsync", meshopt_async),
            (c"zstd", zstd),
        ];
        for (name, callback) in functions {
            let mut f = ptr::null_mut();
            sys::napi_create_function(
                env,
                name.as_ptr(),
                -1,
                Some(callback),
                ptr::null_mut(),
                &mut f,
            );
            sys::napi_set_named_property(env, exports, name.as_ptr(), f);
        }
        let mut global = ptr::null_mut();
        sys::napi_get_global(env, &mut global);
        let mut has = false;
        sys::napi_has_named_property(env, global, c"CanvasGltfModule".as_ptr(), &mut has);
        if !has {
            sys::napi_set_named_property(env, global, c"CanvasGltfModule".as_ptr(), exports);
        }
    }
    Ok(())
}
