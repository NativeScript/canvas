// The V8 side of the rapier.js raw classes (iOS, Android): object holders, argument coercion the way
// wasm coerces, JS callbacks lent to one C ABI call, and panics rethrown as JS errors.
#pragma once

#include <cmath>
#include <cstring>
#include <deque>
#include <string>
#include <vector>

#include "include/v8.h"
#include "include/v8-fast-api-calls.h"
#include "canvas_rapier3d.h"

namespace rapier3d {

constexpr uint32_t kMagic = 0x52415049;  // 'RAPI': tells our holders from other plugins' wrappers.

struct Holder {
    uint32_t magic = kMagic;
    uint32_t class_id;
    void *ptr;
    v8::Global<v8::Object> weak;
};

using FreeFn = void (*)(void *);
extern const FreeFn kFree[CanvasRapier3DClass_Count];
extern const char *const kClassNames[CanvasRapier3DClass_Count];

/// Per-isolate class templates; workers each get their own.
struct Templates {
    v8::Isolate *isolate = nullptr;
    v8::Global<v8::FunctionTemplate> classes[CanvasRapier3DClass_Count];
};

Templates &TemplatesFor(v8::Isolate *isolate);

inline v8::Local<v8::String> Str(v8::Isolate *isolate, const char *s) {
    return v8::String::NewFromUtf8(isolate, s, v8::NewStringType::kInternalized).ToLocalChecked();
}

inline void Throw(v8::Isolate *isolate, const std::string &message) {
    v8::HandleScope scope(isolate);
    isolate->ThrowException(v8::Exception::Error(v8::String::NewFromUtf8(isolate, message.c_str()).ToLocalChecked()));
}

/// Throws the panic of the last C ABI call, if there was one.
inline bool ThrowPanic(v8::Isolate *isolate) {
    char *message = canvas_rapier3d_take_panic();
    if (message == nullptr) {
        return false;
    }
    Throw(isolate, message);
    canvas_rapier3d_string_free(message);
    return true;
}

inline void DiscardPanic() {
    canvas_rapier3d_string_free(canvas_rapier3d_take_panic());
}

inline Holder *HolderOf(v8::Local<v8::Value> value) {
    if (value.IsEmpty() || !value->IsObject()) {
        return nullptr;
    }
    auto object = value.As<v8::Object>();
    if (object->InternalFieldCount() != 1) {
        return nullptr;
    }
    auto holder = static_cast<Holder *>(object->GetAlignedPointerFromInternalField(0, v8::kEmbedderDataTypeTagDefault));
    if (holder == nullptr || holder->magic != kMagic) {
        return nullptr;
    }
    return holder;
}

/// The object's pointer, or null (after throwing) if it is not a live `class_id`.
inline void *Unwrap(v8::Isolate *isolate, v8::Local<v8::Value> value, uint32_t class_id) {
    Holder *holder = HolderOf(value);
    if (holder == nullptr || holder->class_id != class_id) {
        Throw(isolate, std::string("expected instance of ") + kClassNames[class_id]);
        return nullptr;
    }
    if (holder->ptr == nullptr) {
        Throw(isolate, "null pointer passed to rust");
        return nullptr;
    }
    return holder->ptr;
}

/// Moves the object into Rust; the JS object is spent, as with wasm-bindgen.
inline void *Take(v8::Isolate *isolate, v8::Local<v8::Value> value, uint32_t class_id) {
    void *ptr = Unwrap(isolate, value, class_id);
    if (ptr != nullptr) {
        HolderOf(value)->ptr = nullptr;
    }
    return ptr;
}

inline void Finalize(const v8::WeakCallbackInfo<Holder> &info) {
    Holder *holder = info.GetParameter();
    holder->weak.Reset();
    if (holder->ptr != nullptr) {
        kFree[holder->class_id](holder->ptr);
    }
    delete holder;
}

inline void Attach(v8::Isolate *isolate, v8::Local<v8::Object> object, uint32_t class_id, void *ptr) {
    auto holder = new Holder{kMagic, class_id, ptr, {}};
    object->SetAlignedPointerInInternalField(0, holder, v8::kEmbedderDataTypeTagDefault);
    holder->weak.Reset(isolate, object);
    holder->weak.SetWeak(holder, Finalize, v8::WeakCallbackType::kParameter);
}

/// A JS object of `class_id` owning `ptr` (a value the C ABI returned).
inline v8::Local<v8::Value> Wrap(v8::Isolate *isolate, v8::Local<v8::Context> context, uint32_t class_id, void *ptr) {
    if (ptr == nullptr) {
        return v8::Undefined(isolate);
    }
    auto tmpl = TemplatesFor(isolate).classes[class_id].Get(isolate);
    v8::Local<v8::Object> object;
    if (!tmpl->InstanceTemplate()->NewInstance(context).ToLocal(&object)) {
        kFree[class_id](ptr);
        return v8::Undefined(isolate);
    }
    Attach(isolate, object, class_id, ptr);
    return object;
}

inline void Free(const v8::FunctionCallbackInfo<v8::Value> &info) {
    if (Holder *holder = HolderOf(info.This())) {
        if (holder->ptr != nullptr) {
            kFree[holder->class_id](holder->ptr);
            holder->ptr = nullptr;
        }
    }
}

/// ToNumber, as wasm applies it to a numeric argument (so `undefined` is NaN).
inline double Num(v8::Local<v8::Context> context, v8::Local<v8::Value> value) {
    if (value->IsNumber()) {
        return value.As<v8::Number>()->Value();
    }
    if (value->IsBoolean()) {
        return value->IsTrue() ? 1 : 0;
    }
    return value->NumberValue(context).FromMaybe(NAN);
}

/// ToUint32: what wasm's ToInt32 leaves in the 32 bits.
inline uint32_t Bits(double n) {
    if (!std::isfinite(n)) {
        return 0;
    }
    double m = std::fmod(std::trunc(n), 4294967296.0);
    if (m < 0) {
        m += 4294967296.0;
    }
    return static_cast<uint32_t>(m);
}

template <typename T>
inline T Conv(double n) {
    if constexpr (std::is_floating_point_v<T>) {
        return static_cast<T>(n);
    } else if constexpr (std::is_same_v<T, bool>) {
        return Bits(n) != 0;
    } else {
        return static_cast<T>(Bits(n));
    }
}

/// Writable memory of a typed array of element type `T`. Small arrays live on the V8 heap until
/// their buffer is asked for; asking moves them off it once, for good.
template <typename T>
inline bool TypedData(v8::Local<v8::Value> value, T **data, size_t *len) {
    if (value.IsEmpty() || !value->IsArrayBufferView()) {
        return false;
    }
    bool match = false;
    if constexpr (std::is_same_v<T, float>) match = value->IsFloat32Array();
    else if constexpr (std::is_same_v<T, uint32_t>) match = value->IsUint32Array();
    else if constexpr (std::is_same_v<T, int32_t>) match = value->IsInt32Array();
    else if constexpr (std::is_same_v<T, uint8_t>) match = value->IsUint8Array();
    if (!match) {
        return false;
    }
    auto view = value.As<v8::TypedArray>();
    auto base = static_cast<uint8_t *>(view->Buffer()->Data());
    *data = reinterpret_cast<T *>(base == nullptr ? nullptr : base + view->ByteOffset());
    *len = view->Length();
    return true;
}

/// A copied `Vec<T>` argument: the matching typed array or any array of numbers, as wasm-bindgen takes.
template <typename T>
inline bool ReadVec(v8::Isolate *isolate, v8::Local<v8::Context> context, v8::Local<v8::Value> value, std::vector<T> &out) {
    T *data;
    size_t len;
    if (TypedData<T>(value, &data, &len)) {
        out.assign(data, data + len);
        return true;
    }
    if (value->IsArray()) {
        auto array = value.As<v8::Array>();
        uint32_t n = array->Length();
        out.resize(n);
        for (uint32_t i = 0; i < n; i++) {
            v8::Local<v8::Value> item;
            if (!array->Get(context, i).ToLocal(&item)) {
                return false;
            }
            out[i] = Conv<T>(Num(context, item));
        }
        return true;
    }
    Throw(isolate, "expected an array of numbers");
    return false;
}

/// Moves every class instance of a JS array into Rust (`Vec<RawShape>` arguments).
inline bool TakeAll(v8::Isolate *isolate, v8::Local<v8::Context> context, v8::Local<v8::Value> value, uint32_t class_id, std::vector<void *> &out) {
    if (!value->IsArray()) {
        Throw(isolate, std::string("expected an array of ") + kClassNames[class_id]);
        return false;
    }
    auto array = value.As<v8::Array>();
    uint32_t n = array->Length();
    for (uint32_t i = 0; i < n; i++) {
        v8::Local<v8::Value> item;
        if (!array->Get(context, i).ToLocal(&item) || Unwrap(isolate, item, class_id) == nullptr) {
            return false;
        }
    }
    for (uint32_t i = 0; i < n; i++) {
        out.push_back(Take(isolate, array->Get(context, i).ToLocalChecked(), class_id));
    }
    return true;
}

/// A vector the C ABI returned, handed to JS as a typed array over the same memory.
template <typename T, typename A>
inline v8::Local<v8::Value> TypedArrayOf(v8::Isolate *isolate, void *vec, const T *(*data)(const void *), size_t (*len)(const void *), void (*free)(void *)) {
    if (vec == nullptr) {
        return v8::Undefined(isolate);
    }
    size_t n = len(vec);
    auto store = v8::ArrayBuffer::NewBackingStore(
        const_cast<T *>(data(vec)), n * sizeof(T),
        [](void *, size_t, void *deleter_data) {
            auto *pair = static_cast<std::pair<void (*)(void *), void *> *>(deleter_data);
            pair->first(pair->second);
            delete pair;
        },
        new std::pair<void (*)(void *), void *>(free, vec));
    auto buffer = v8::ArrayBuffer::New(isolate, std::move(store));
    return A::New(buffer, 0, n);
}

/// One slow call: the JS values the C ABI borrows (host objects, callback results) and the
/// exception a callback threw.
struct Call {
    v8::Isolate *isolate;
    v8::Local<v8::Context> context;
    v8::TryCatch try_catch;
    std::deque<v8::Local<v8::Value>> arena;
    bool threw = false;

    explicit Call(v8::Isolate *isolate) : isolate(isolate), context(isolate->GetCurrentContext()), try_catch(isolate) {}

    CanvasRapier3DValue ToC(v8::Local<v8::Value> value) {
        CanvasRapier3DValue out{0, 0, 0, nullptr};
        if (value.IsEmpty() || value->IsUndefined()) {
        } else if (value->IsNull()) {
            out.kind = 1;
        } else if (value->IsBoolean()) {
            out.kind = 2;
            out.number = value->IsTrue() ? 1 : 0;
        } else if (value->IsNumber()) {
            out.kind = 3;
            out.number = value.As<v8::Number>()->Value();
        } else {
            arena.push_back(value);
            out.kind = 5;
            out.ptr = &arena.back();
        }
        return out;
    }

    v8::Local<v8::Value> FromC(const CanvasRapier3DValue &value) {
        switch (value.kind) {
            case 1: return v8::Null(isolate);
            case 2: return v8::Boolean::New(isolate, value.number != 0);
            case 3: return v8::Number::New(isolate, value.number);
            case 4: return Wrap(isolate, context, value.class_id, value.ptr);
            case 5: return *static_cast<v8::Local<v8::Value> *>(value.ptr);
            default: return v8::Undefined(isolate);
        }
    }

    /// Leaves the caught exception (a bad argument, a callback's) to propagate.
    void Bail() {
        if (try_catch.HasCaught()) {
            try_catch.ReThrow();
        }
    }

    /// After the C ABI call: a callback's exception wins over the panic it caused in the raw layer.
    bool Failed() {
        if (try_catch.HasCaught()) {
            DiscardPanic();
            try_catch.ReThrow();
            return true;
        }
        if (ThrowPanic(isolate)) {
            try_catch.ReThrow();
            return true;
        }
        return false;
    }
};

/// A JS function lent to one C ABI call; the raw layer calls it synchronously and never keeps it.
struct Lent {
    Call *call;
    v8::Local<v8::Value> fn;

    CanvasRapier3DFunction Function() {
        CanvasRapier3DFunction out{this, nullptr};
        if (fn->IsFunction()) {
            out.call = &Lent::Trampoline;
        }
        return out;
    }

    static bool Trampoline(void *ctx, const CanvasRapier3DValue *self, const CanvasRapier3DValue *args, size_t argc, CanvasRapier3DValue *result) {
        auto *lent = static_cast<Lent *>(ctx);
        Call &call = *lent->call;
        if (call.threw) {
            for (size_t i = 0; i < argc; i++) {
                if (args[i].kind == 4) kFree[args[i].class_id](args[i].ptr);
            }
            return false;
        }
        v8::EscapableHandleScope scope(call.isolate);
        v8::Local<v8::Value> argv[8];
        std::vector<v8::Local<v8::Value>> many;
        v8::Local<v8::Value> *list = argv;
        if (argc > 8) {
            many.resize(argc);
            list = many.data();
        }
        for (size_t i = 0; i < argc; i++) {
            list[i] = call.FromC(args[i]);
        }
        v8::Local<v8::Value> out;
        if (!lent->fn.As<v8::Function>()->Call(call.context, call.FromC(*self), static_cast<int>(argc), list).ToLocal(&out)) {
            call.threw = true;
            return false;
        }
        *result = call.ToC(scope.Escape(out));
        return true;
    }
};

void Install(v8::Isolate *isolate);

}  // namespace rapier3d
