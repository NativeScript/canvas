#pragma once

#include <cmath>
#include <string>
#include <tuple>
#include <type_traits>
#include <utility>

#include "include/v8.h"
#include "include/v8-fast-api-calls.h"
#include "canvas_draco.h"

namespace canvasdraco {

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

inline v8::Local<v8::String> Str(v8::Isolate *isolate, const char *s) {
    return v8::String::NewFromUtf8(isolate, s != nullptr ? s : "").ToLocalChecked();
}

inline bool ThrowPending(v8::Isolate *isolate) {
    if (canvas_draco_pending.load(std::memory_order_relaxed) == 0) [[likely]] {
        return false;
    }
    const char *message = canvas_draco_take_error();
    if (message == nullptr) {
        return false;
    }
    v8::HandleScope scope(isolate);
    isolate->ThrowException(v8::Exception::Error(Str(isolate, message)));
    return true;
}

inline double ToNumber(v8::Local<v8::Context> context, v8::Local<v8::Value> value) {
    if (value->IsNumber()) {
        return value.As<v8::Number>()->Value();
    }
    return value->NumberValue(context).FromMaybe(NAN);
}

inline CanvasDracoBytes ToBytes(v8::Local<v8::Value> value) {
    if (!value->IsArrayBufferView()) {
        return {nullptr, 0};
    }
    auto view = value.As<v8::ArrayBufferView>();
    auto *data = static_cast<uint8_t *>(view->Buffer()->Data());
    if (data == nullptr) {
        return {nullptr, 0};
    }
    return {data + view->ByteOffset(), view->ByteLength()};
}

template <typename T>
struct Arg;

template <>
struct Arg<double> {
    double value;
    Arg(v8::Isolate *, v8::Local<v8::Context> context, v8::Local<v8::Value> v) : value(ToNumber(context, v)) {}
    double get() const { return value; }
};

template <>
struct Arg<uint32_t> {
    uint32_t value;
    Arg(v8::Isolate *, v8::Local<v8::Context>, v8::Local<v8::Value> v)
        : value(v->IsUint32() ? v.As<v8::Uint32>()->Value() : 0) {}
    uint32_t get() const { return value; }
};

// ToInt32 for anything but a boolean, as wasm does.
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

template <>
struct Arg<const CanvasDracoBytes *> {
    CanvasDracoBytes value;
    Arg(v8::Isolate *, v8::Local<v8::Context>, v8::Local<v8::Value> v) : value(ToBytes(v)) {}
    const CanvasDracoBytes *get() const { return &value; }
};

template <typename T>
struct FastArg {
    using Type = T;
    T value;
    explicit FastArg(T v) : value(v) {}
    T get() const { return value; }
};

template <>
struct FastArg<const CanvasDracoBytes *> {
    using Type = v8::Local<v8::Value>;
    CanvasDracoBytes value;
    explicit FastArg(Type v) : value(ToBytes(v)) {}
    const CanvasDracoBytes *get() const { return &value; }
};

inline void Return(const v8::FunctionCallbackInfo<v8::Value> &info, double r) {
    info.GetReturnValue().Set(r);
}

inline void Return(const v8::FunctionCallbackInfo<v8::Value> &info, uint32_t r) {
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
            ThrowPending(isolate);
        } else {
            R r = Fn(std::get<I>(args).get()...);
            if (!ThrowPending(isolate)) {
                Return(info, r);
            }
        }
    }

    static R Fast(v8::Local<v8::Object>, typename FastArg<A>::Type... a, v8::FastApiCallbackOptions &options) {
        if constexpr ((std::is_same_v<A, const CanvasDracoBytes *> || ...)) {
            v8::HandleScope scope(options.isolate);
            return Invoke(options.isolate, a...);
        } else {
            return Invoke(options.isolate, a...);
        }
    }

    static R Invoke(v8::Isolate *isolate, typename FastArg<A>::Type... a) {
        if constexpr (std::is_void_v<R>) {
            Fn(FastArg<A>(a).get()...);
            ThrowPending(isolate);
        } else {
            R r = Fn(FastArg<A>(a).get()...);
            ThrowPending(isolate);
            return r;
        }
    }

    static inline const v8::CFunction kFast = v8::CFunction::Make(Fast);
};

void Install(v8::Isolate *isolate);

}  // namespace canvasdraco
