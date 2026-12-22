// The V8 side of canvas-jolt (iOS, Android): one generic slow and fast callback per C entry point,
// the JSImplementation dispatcher, and errors rethrown as JS exceptions.
#pragma once

#include <cmath>
#include <string>
#include <tuple>
#include <type_traits>
#include <utility>

#include "include/v8.h"
#include "include/v8-fast-api-calls.h"
#include "canvas_jolt.h"

namespace jolt {

struct Entry {
    uint16_t group;
    const char *name;
    v8::FunctionCallback slow;
    const v8::CFunction *fast;
    int length;
};

extern const char *const kGroups[];
extern const uint32_t kGroupCount;
extern const Entry kEntries[];
extern const uint32_t kEntryCount;

/// Per thread, as each NativeScript isolate (main, workers) has its own.
struct State {
    v8::Isolate *isolate = nullptr;
    v8::Global<v8::Function> dispatcher;
    v8::Global<v8::Value> pending;
};

State &CurrentState();

inline v8::Local<v8::String> Str(v8::Isolate *isolate, const char *s) {
    return v8::String::NewFromUtf8(isolate, s != nullptr ? s : "").ToLocalChecked();
}

/// Throws the error the last call left on this thread; false if there was none.
inline bool ThrowPending(v8::Isolate *isolate) {
    const char *message = nullptr;
    switch (canvas_jolt_take_error(&message)) {
        case 1: {
            v8::HandleScope scope(isolate);
            isolate->ThrowException(v8::Exception::Error(Str(isolate, message)));
            return true;
        }
        case 2: {
            v8::HandleScope scope(isolate);
            auto &state = CurrentState();
            if (!state.pending.IsEmpty()) {
                auto exception = state.pending.Get(isolate);
                state.pending.Reset();
                isolate->ThrowException(exception);
            }
            return true;
        }
        default:
            return false;
    }
}

inline bool Pending() {
    return canvas_jolt_pending.load(std::memory_order_relaxed) != 0;
}

inline double ToNumber(v8::Local<v8::Context> context, v8::Local<v8::Value> value) {
    if (value->IsNumber()) {
        return value.As<v8::Number>()->Value();
    }
    return value->NumberValue(context).FromMaybe(NAN);
}

template <typename T>
struct Arg;

template <>
struct Arg<double> {
    double value;
    Arg(v8::Isolate *, v8::Local<v8::Context> context, v8::Local<v8::Value> v) : value(ToNumber(context, v)) {}
    double get() const { return value; }
};

// Booleans as is; anything else through ToInt32, as wasm takes an i32.
template <>
struct Arg<bool> {
    bool value;
    Arg(v8::Isolate *, v8::Local<v8::Context> context, v8::Local<v8::Value> v) {
        if (v->IsBoolean()) {
            value = v->IsTrue();
        } else {
            double d = ToNumber(context, v);
            value = std::isfinite(d) && std::fmod(std::trunc(d), 4294967296.0) != 0;
        }
    }
    bool get() const { return value; }
};

template <>
struct Arg<const char *> {
    std::string value;
    Arg(v8::Isolate *isolate, v8::Local<v8::Context>, v8::Local<v8::Value> v) {
        v8::String::Utf8Value utf8(isolate, v);
        if (*utf8 != nullptr) {
            value.assign(*utf8, utf8.length());
        }
    }
    const char *get() const { return value.c_str(); }
};

inline void Return(const v8::FunctionCallbackInfo<v8::Value> &info, double r) {
    info.GetReturnValue().Set(r);
}

inline void Return(const v8::FunctionCallbackInfo<v8::Value> &info, const char *r) {
    info.GetReturnValue().Set(Str(info.GetIsolate(), r));
}

template <typename F, F Fn>
struct Bind;

template <typename R, typename... A, R (*Fn)(A...)>
struct Bind<R (*)(A...), Fn> {
    static void Slow(const v8::FunctionCallbackInfo<v8::Value> &info) {
        Call(info, std::index_sequence_for<A...>{});
    }

    template <size_t... I>
    static void Call(const v8::FunctionCallbackInfo<v8::Value> &info, std::index_sequence<I...>) {
        auto *isolate = info.GetIsolate();
        auto context = isolate->GetCurrentContext();
        std::tuple<Arg<A>...> args{Arg<A>(isolate, context, info[I])...};
        (void) args;
        if constexpr (std::is_void_v<R>) {
            Fn(std::get<I>(args).get()...);
            if (Pending()) [[unlikely]] {
                ThrowPending(isolate);
            }
        } else {
            R r = Fn(std::get<I>(args).get()...);
            if (Pending()) [[unlikely]] {
                if (ThrowPending(isolate)) {
                    return;
                }
            }
            Return(info, r);
        }
    }

    // Only taken for entry points that cannot reach a JS listener (see jolt.py).
    static R Fast(v8::Local<v8::Object>, A... a, v8::FastApiCallbackOptions &options) {
        if constexpr (std::is_void_v<R>) {
            Fn(a...);
            if (Pending()) [[unlikely]] {
                ThrowPending(options.isolate);
            }
        } else {
            R r = Fn(a...);
            if (Pending()) [[unlikely]] {
                ThrowPending(options.isolate);
            }
            return r;
        }
    }

    static inline const v8::CFunction kFast = v8::CFunction::Make(Fast);
};

void Install(v8::Isolate *isolate);

}  // namespace jolt
