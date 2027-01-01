#include <mutex>
#include <new>
#include <unordered_map>
#include <vector>

#include "JoltRuntime.h"

namespace jolt {

State &StateFor(v8::Isolate *isolate) {
    // By isolate, not by thread: JS runs on whichever thread has its isolate locked.
    thread_local v8::Isolate *last = nullptr;
    thread_local State *found = nullptr;
    if (last != isolate) {
        static std::mutex lock;
        static auto &all = *new std::unordered_map<v8::Isolate *, State>();
        std::lock_guard<std::mutex> guard(lock);
        found = &all[isolate];
        last = isolate;
    }
    return *found;
}

namespace {

constexpr uint32_t kMaxDispatchArgs = 16;

double Dispatch(uint32_t impl, double self, uint32_t method, const double *args, uint32_t argc) {
    // Null on Jolt's own threads.
    v8::Isolate *isolate = v8::Isolate::TryGetCurrent();
    if (isolate == nullptr || argc + 3 > kMaxDispatchArgs) {
        return 0;
    }
    auto &state = StateFor(isolate);
    if (state.dispatcher.IsEmpty()) {
        return 0;
    }
    v8::HandleScope scope(isolate);
    auto context = isolate->GetCurrentContext();
    v8::Local<v8::Value> argv[kMaxDispatchArgs];
    argv[0] = v8::Number::New(isolate, impl);
    argv[1] = v8::Number::New(isolate, self);
    argv[2] = v8::Number::New(isolate, method);
    for (uint32_t i = 0; i < argc; i++) {
        argv[3 + i] = v8::Number::New(isolate, args[i]);
    }
    v8::TryCatch try_catch(isolate);
    auto result = state.dispatcher.Get(isolate)->Call(context, v8::Undefined(isolate), static_cast<int>(argc + 3), argv);
    double out = 0;
    if (!result.IsEmpty()) {
        out = ToNumber(context, result.ToLocalChecked());
    }
    if (try_catch.HasCaught()) {
        if (try_catch.CanContinue()) {
            state.pending.Reset(isolate, try_catch.Exception());
        }
        canvas_jolt_raise_js();
        return 0;
    }
    return out;
}

void SetDispatcher(const v8::FunctionCallbackInfo<v8::Value> &info) {
    auto *isolate = info.GetIsolate();
    if (!info[0]->IsFunction()) {
        isolate->ThrowException(v8::Exception::TypeError(Str(isolate, "setDispatcher expects a function")));
        return;
    }
    StateFor(isolate).dispatcher.Reset(isolate, info[0].As<v8::Function>());
    canvas_jolt_set_dispatch(Dispatch);
}

void EnumValues(const v8::FunctionCallbackInfo<v8::Value> &info) {
    auto *isolate = info.GetIsolate();
    auto context = isolate->GetCurrentContext();
    uint32_t count = canvas_jolt_enum_count();
    const int *values = canvas_jolt_enum_values();
    auto array = v8::Array::New(isolate, static_cast<int>(count));
    for (uint32_t i = 0; i < count; i++) {
        array->Set(context, i, v8::Integer::New(isolate, values[i])).Check();
    }
    info.GetReturnValue().Set(array);
}

void Utf8ToString(const v8::FunctionCallbackInfo<v8::Value> &info) {
    auto *isolate = info.GetIsolate();
    auto context = isolate->GetCurrentContext();
    auto *p = static_cast<const char *>(canvas_jolt_decode_ptr(ToNumber(context, info[0])));
    if (p == nullptr) {
        info.GetReturnValue().SetEmptyString();
        return;
    }
    double max = ToNumber(context, info[1]);
    int length = -1;
    if (std::isfinite(max) && max >= 0) {
        length = 0;
        while (length < max && p[length] != 0) {
            length++;
        }
    }
    info.GetReturnValue().Set(v8::String::NewFromUtf8(isolate, p, v8::NewStringType::kNormal, length).ToLocalChecked());
}

void Malloc(const v8::FunctionCallbackInfo<v8::Value> &info) {
    info.GetReturnValue().Set(canvas_jolt_malloc(ToNumber(info.GetIsolate()->GetCurrentContext(), info[0])));
}

void Free(const v8::FunctionCallbackInfo<v8::Value> &info) {
    canvas_jolt_free(ToNumber(info.GetIsolate()->GetCurrentContext(), info[0]));
}

void MemoryView(const v8::FunctionCallbackInfo<v8::Value> &info) {
    auto *isolate = info.GetIsolate();
    auto context = isolate->GetCurrentContext();
    void *p = canvas_jolt_decode_ptr(ToNumber(context, info[0]));
    double length = ToNumber(context, info[1]);
    if (p == nullptr || !(length > 0)) {
        info.GetReturnValue().Set(v8::ArrayBuffer::New(isolate, 0));
        return;
    }
    auto store = v8::ArrayBuffer::NewBackingStore(p, static_cast<size_t>(length), v8::BackingStore::EmptyDeleter, nullptr);
    info.GetReturnValue().Set(v8::ArrayBuffer::New(isolate, std::move(store)));
}

template <typename Array, typename T>
T *Elements(v8::Local<v8::Value> value, bool matches, size_t &length) {
    if (!matches) {
        length = 0;
        return nullptr;
    }
    auto array = value.As<Array>();
    length = array->Length();
    return reinterpret_cast<T *>(static_cast<char *>(array->Buffer()->Data()) + array->ByteOffset());
}

void WriteBodyMatrices(const v8::FunctionCallbackInfo<v8::Value> &info) {
    auto *isolate = info.GetIsolate();
    size_t count = 0;
    size_t size = 0;
    size_t scaleCount = 0;
    double system = ToNumber(isolate->GetCurrentContext(), info[0]);
    auto *ids = Elements<v8::Uint32Array, uint32_t>(info[1], info[1]->IsUint32Array(), count);
    auto *out = Elements<v8::Float32Array, float>(info[2], info[2]->IsFloat32Array(), size);
    auto *scales = Elements<v8::Float32Array, float>(info[3], info[3]->IsFloat32Array(), scaleCount);
    if (size / 16 < count || (scales != nullptr && scaleCount != count && scaleCount / 3 < count)) {
        isolate->ThrowException(v8::Exception::RangeError(Str(isolate, "writeBodyMatrices: an array is too small for the bodies")));
        return;
    }
    uint32_t changed = canvas_jolt_write_body_matrices(system, ids, static_cast<uint32_t>(count), out, scales, scaleCount == count ? 1 : 3);
    if (Pending()) {
        ThrowPending(isolate);
        return;
    }
    info.GetReturnValue().Set(changed);
}

void SetFunction(v8::Isolate *isolate, v8::Local<v8::Context> context, v8::Local<v8::Object> target, const char *name,
                 v8::FunctionCallback slow, const v8::CFunction *fast, int length) {
    auto key = v8::String::NewFromUtf8(isolate, name, v8::NewStringType::kInternalized).ToLocalChecked();
    auto t = v8::FunctionTemplate::New(isolate, slow, v8::Local<v8::Value>(), v8::Local<v8::Signature>(), length,
                                       v8::ConstructorBehavior::kThrow, v8::SideEffectType::kHasSideEffect, fast);
    auto fn = t->GetFunction(context).ToLocalChecked();
    fn->SetName(key);
    target->Set(context, key, fn).Check();
}

}  // namespace

void Install(v8::Isolate *isolate) {
    v8::HandleScope handle_scope(isolate);
    auto context = isolate->GetCurrentContext();
    auto global = context->Global();
    auto name = Str(isolate, "CanvasJoltModule");
    if (global->HasOwnProperty(context, name).FromMaybe(false)) {
        return;
    }
    // Overwritten, not reset: what's there belonged to a worker's isolate that had this address, and
    // its handles went with it.
    new (&StateFor(isolate)) State();
    auto module = v8::Object::New(isolate);
    std::vector<v8::Local<v8::Object>> groups;
    groups.reserve(kGroupCount);
    for (uint32_t i = 0; i < kGroupCount; i++) {
        auto group = v8::Object::New(isolate);
        module->Set(context, Str(isolate, kGroups[i]), group).Check();
        groups.push_back(group);
    }
    for (uint32_t i = 0; i < kEntryCount; i++) {
        const Entry &e = kEntries[i];
        SetFunction(isolate, context, groups[e.group], e.name, e.slow, e.fast, e.length);
    }
    auto runtime = v8::Object::New(isolate);
    SetFunction(isolate, context, runtime, "setDispatcher", SetDispatcher, nullptr, 1);
    SetFunction(isolate, context, runtime, "enumValues", EnumValues, nullptr, 0);
    SetFunction(isolate, context, runtime, "UTF8ToString", Utf8ToString, nullptr, 2);
    SetFunction(isolate, context, runtime, "malloc", Malloc, nullptr, 1);
    SetFunction(isolate, context, runtime, "free", Free, nullptr, 1);
    SetFunction(isolate, context, runtime, "memoryView", MemoryView, nullptr, 2);
    SetFunction(isolate, context, runtime, "writeBodyMatrices", WriteBodyMatrices, nullptr, 4);
    module->Set(context, Str(isolate, "__runtime"), runtime).Check();
    global->Set(context, name, module).Check();
}

}  // namespace jolt

// NSMain: NativeScript's entry point for system_lib:// native modules on Android. Apple installs
// through NSCCanvasJolt.install(), and canvas's own bridge defines NSMain there.
#ifdef __ANDROID__

extern "C" __attribute__((visibility("default"))) void NSMain(const v8::FunctionCallbackInfo<v8::Value> &args) {
    jolt::Install(args.GetIsolate());
}

#endif
