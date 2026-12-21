// The C ABI over JoltPhysics.js's glue classes. Built against Jolt's compile options (CMakeLists.txt).
#include "JoltJS.h"

#include <atomic>
#include <cmath>
#include <cstdlib>
#include <mutex>

#include "canvas_jolt.h"

extern "C" CJ_EXPORT std::atomic<int> canvas_jolt_pending{0};

namespace {

// Pointers cross to JS as doubles. Addresses fit in 48 bits; Android's tagged heap pointers put a
// tag in the top byte, which is swapped for a small table index so the value stays below 2^53.
constexpr uint64_t kLow48 = (uint64_t(1) << 48) - 1;
constexpr uint32_t kMaxTags = 32;
uint64_t gTags[kMaxTags];
std::atomic<uint32_t> gTagCount{1};
std::mutex gTagLock;

thread_local int tErrorKind = 0;
thread_local const char *tErrorMessage = nullptr;
CanvasJoltDispatch gDispatch = nullptr;

uint64_t TagIndex(uint64_t tag) {
    uint32_t count = gTagCount.load(std::memory_order_acquire);
    for (uint32_t i = 1; i < count; i++) {
        if (gTags[i] == tag) {
            return i;
        }
    }
    std::lock_guard<std::mutex> lock(gTagLock);
    count = gTagCount.load(std::memory_order_relaxed);
    for (uint32_t i = 1; i < count; i++) {
        if (gTags[i] == tag) {
            return i;
        }
    }
    if (count == kMaxTags) {
        std::abort();
    }
    gTags[count] = tag;
    gTagCount.store(count + 1, std::memory_order_release);
    return count;
}

inline double cj_from_ptr(const void *p) {
    uint64_t v = static_cast<uint64_t>(reinterpret_cast<uintptr_t>(p));
    uint64_t tag = v >> 48;
    if (tag == 0) {
        return static_cast<double>(v);
    }
    return static_cast<double>((TagIndex(tag) << 48) | (v & kLow48));
}

inline void *cj_ptr(double d) {
    if (!(d > 0)) {
        return nullptr;
    }
    uint64_t v = static_cast<uint64_t>(d);
    uint64_t index = v >> 48;
    if (index == 0) {
        return reinterpret_cast<void *>(static_cast<uintptr_t>(v));
    }
    if (index >= kMaxTags) {
        return nullptr;
    }
    return reinterpret_cast<void *>(static_cast<uintptr_t>((gTags[index] << 48) | (v & kLow48)));
}

// wasm passes JS numbers to integer parameters through ToInt32 / ToUint32.
inline uint32_t cj_u32(double d) {
    if (d >= 0 && d < 4294967296.0) {
        return static_cast<uint32_t>(d);
    }
    if (!std::isfinite(d)) {
        return 0;
    }
    double m = std::fmod(std::trunc(d), 4294967296.0);
    if (m < 0) {
        m += 4294967296.0;
    }
    return static_cast<uint32_t>(m);
}

inline int32_t cj_i32(double d) {
    if (d > -2147483649.0 && d < 2147483648.0) {
        return static_cast<int32_t>(d);
    }
    return static_cast<int32_t>(cj_u32(d));
}

void cj_raise(int kind, const char *message) {
    if (tErrorKind == 0) {
        tErrorKind = kind;
        tErrorMessage = message;
        canvas_jolt_pending.fetch_add(1, std::memory_order_relaxed);
    }
}

double cj_fail(const char *message) {
    cj_raise(1, message);
    return 0;
}

double cj_dispatch(uint32_t impl, const void *self, uint32_t method, const double *args, uint32_t argc) {
    // After a callback threw, the step finishes without JS; the binding rethrows once it returns.
    if (tErrorKind != 0 || gDispatch == nullptr) {
        return 0;
    }
    return gDispatch(impl, cj_from_ptr(self), method, args, argc);
}

// Held by every JSImplementation object: while one is alive, JoltInterface steps on this thread.
struct CJLive {
    CJLive() { sCanvasJoltJSCallbacks.fetch_add(1, std::memory_order_relaxed); }
    CJLive(const CJLive &) : CJLive() {}
    CJLive &operator=(const CJLive &) { return *this; }
    ~CJLive() { sCanvasJoltJSCallbacks.fetch_sub(1, std::memory_order_relaxed); }
};

}  // namespace

extern "C" {

CJ_EXPORT int canvas_jolt_take_error(const char **message) {
    int kind = tErrorKind;
    if (kind != 0) {
        *message = tErrorMessage;
        tErrorKind = 0;
        tErrorMessage = nullptr;
        canvas_jolt_pending.fetch_sub(1, std::memory_order_relaxed);
    }
    return kind;
}

CJ_EXPORT void canvas_jolt_raise_js(void) { cj_raise(2, nullptr); }

CJ_EXPORT void canvas_jolt_set_dispatch(CanvasJoltDispatch fn) { gDispatch = fn; }

CJ_EXPORT void *canvas_jolt_decode_ptr(double ptr) { return cj_ptr(ptr); }

CJ_EXPORT double canvas_jolt_encode_ptr(const void *ptr) { return cj_from_ptr(ptr); }

CJ_EXPORT double canvas_jolt_malloc(double size) { return cj_from_ptr(std::malloc(static_cast<size_t>(size))); }

CJ_EXPORT void canvas_jolt_free(double ptr) { std::free(cj_ptr(ptr)); }

}  // extern "C"

#include "JoltBindings.inc"
