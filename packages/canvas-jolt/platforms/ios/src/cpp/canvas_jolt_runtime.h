// The non-generated part of the canvas-jolt C ABI, shared by the V8 and Node-API bindings.
#pragma once

#include <stddef.h>
#include <stdint.h>

#if defined(_WIN32)
#define CJ_EXPORT
#else
#define CJ_EXPORT __attribute__((visibility("default")))
#endif

#ifdef __cplusplus
#include <atomic>
extern "C" {
// Counts threads holding an error; bindings check it after every call and only then take the error.
extern std::atomic<int> canvas_jolt_pending;
#endif

/// The calling thread's error: 0 none, 1 a native message, 2 a JS exception its binding stored.
int canvas_jolt_take_error(const char **message);
/// Marks the calling thread as holding a JS exception, so later JS callbacks are skipped until the
/// outermost call returns and the binding rethrows it.
void canvas_jolt_raise_js(void);

/// Runs a JSImplementation method: `impl` and `method` index the generated tables, `self` is the
/// object's encoded pointer and every argument is a number (pointers encoded).
typedef double (*CanvasJoltDispatch)(uint32_t impl, double self, uint32_t method, const double *args, uint32_t argc);
void canvas_jolt_set_dispatch(CanvasJoltDispatch fn);

void *canvas_jolt_decode_ptr(double ptr);
double canvas_jolt_encode_ptr(const void *ptr);
double canvas_jolt_malloc(double size);
void canvas_jolt_free(double ptr);

#ifdef __cplusplus
}
#endif
