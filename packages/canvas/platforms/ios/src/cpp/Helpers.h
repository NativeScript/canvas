//
// Created by Osei Fortune on 25/02/2023.
//

#pragma once

#include <memory>
#include <vector>
#include "Common.h"
#include "OneByteStringResource.h"
#include "v8-fast-api-calls.h"
#include "AsyncCallback.h"
#include "PromiseCallback.h"
//#ifdef __APPLE__
//#ifdef __OBJC__
//#include <Foundation/Foundation.h>
//#else
//#include <CoreFoundation/CoreFoundation.h>
//extern "C" void NSLog(CFStringRef format, ...);
//#endif
//#endif

static const char *LOG_TAG = "JS";
static int m_maxLogcatObjectSize = 4096;

#ifdef __ANDROID__

static void sendToADBLogcat(const std::string &message, android_LogPriority logPriority) {
    // limit the size of the message that we send to logcat using the predefined value in package.json
    auto messageToLog = message;
    if (messageToLog.length() > m_maxLogcatObjectSize) {
        messageToLog = messageToLog.erase(m_maxLogcatObjectSize, std::string::npos);
        messageToLog = messageToLog + "...";
    }

    // split strings into chunks of 4000 characters
    // __android_log_write can't send more than 4000 to the stdout at a time
    auto messageLength = messageToLog.length();
    int maxStringLength = 4000;

    if (messageLength < maxStringLength) {
        __android_log_write(logPriority, LOG_TAG, messageToLog.c_str());
    } else {
        for (int i = 0; i < messageLength; i += maxStringLength) {
            auto messagePart = messageToLog.substr(i, maxStringLength);

            __android_log_write(logPriority, LOG_TAG, messagePart.c_str());
        }
    }
}

#endif

//#ifdef __APPLE__
//#ifndef __OBJC__
//#define Log(fmt, ...) NSLog(CFSTR(fmt), ##__VA_ARGS__)
//#else
//#define Log(...) NSLog(__VA_ARGS__)
//#endif
//#endif



static void LogToConsole(const std::string &message) {
#ifdef __ANDROID__
    sendToADBLogcat(message, android_LogPriority::ANDROID_LOG_INFO);
#endif

#ifdef __APPLE__
    // Log("%s", message.c_str());
#endif
}

inline static v8::Local<v8::String>
ConvertToV8OneByteString(v8::Isolate *isolate, std::string string) {
    auto value = new OneByteStringResource(std::move(string));
    auto ret = v8::String::NewExternalOneByte(isolate, value);
    return ret.ToLocalChecked();
}


inline static v8::Local<v8::String>
ConvertToV8OneByteString(v8::Isolate *isolate, char *string) {
    auto value = new OneByteStringResource(string);
    auto ret = v8::String::NewExternalOneByte(isolate, value);
    return ret.ToLocalChecked();
}

inline static v8::Local<v8::String>
ConvertToV8String(v8::Isolate *isolate, const std::string &string) {
    return v8::String::NewFromUtf8(isolate, string.c_str()).ToLocalChecked();
}

inline static std::string
ConvertFromV8String(v8::Isolate *isolate, const v8::Local<v8::Value> &value) {
    if (value.IsEmpty()) {
        return {};
    }

    if (value->IsStringObject()) {
        v8::Local<v8::String> obj = value.As<v8::StringObject>()->ValueOf();
        return ConvertFromV8String(isolate, obj);
    }

    v8::String::Utf8Value result(isolate, value);

    const char *val = *result;

    if (val == nullptr) {
        return {};
    }

    return {*result};
}

// Copies a V8 fast-API one-byte string into a NUL-terminated scratch buffer.
// `v8::FastOneByteString` (v8-fast-api-calls.h) is only ever handed to a fast
// method when the JS argument is actually stored one-byte/Latin1-internally
// (V8's optimizing compiler checks this before calling in); anything else
// (two-byte strings, non-strings) falls back to the registered slow
// v8::FunctionCallback automatically, so callers don't need to re-validate
// the type here. `str.data` is not itself NUL-terminated, and downstream FFI
// calls generally expect a C string, hence the copy.
inline static const char *
CopyFastOneByteStringToScratch(const v8::FastOneByteString &str, std::vector<char> &scratch) {
    scratch.resize(static_cast<size_t>(str.length) + 1);
    std::memcpy(scratch.data(), str.data, str.length);
    scratch[str.length] = '\0';
    return scratch.data();
}

// Both return a copy: a view would point into the Utf8Value, which is gone once they return.
inline static std::string
ConvertFromV8StringView(v8::Isolate *isolate, const v8::Local<v8::Value> &value) {
    if (value.IsEmpty()) {
        return {};
    }

    if (value->IsStringObject()) {
        v8::Local<v8::String> obj = value.As<v8::StringObject>()->ValueOf();
        return ConvertFromV8StringView(isolate, obj);
    }

    v8::String::Utf8Value result(isolate, value);

    const char *val = *result;

    if (val == nullptr) {
        return {};
    }

    return {val, static_cast<size_t>(result.length())};
}

inline static std::string
ConvertFromV8StringViewValue(v8::Isolate *isolate, v8::Local<v8::Value> value) {
    if (value.IsEmpty()) {
        return {};
    }

    if (value->IsStringObject()) {
        v8::Local<v8::String> obj = value.As<v8::StringObject>()->ValueOf();
        return ConvertFromV8StringViewValue(isolate, obj);
    }

    v8::String::Utf8Value result(isolate, value);

    const char *val = *result;

    if (val == nullptr) {
        return {};
    }

    return {val, static_cast<size_t>(result.length())};
}


static void SetFastMethod(v8::Isolate *isolate,
                          v8::Local<v8::Template> that,
                          const char *name,
                          v8::FunctionCallback slow_callback,
                          const v8::CFunction *c_function,
                          v8::Local<v8::Value> data) {
    v8::Local<v8::FunctionTemplate> t =
            v8::FunctionTemplate::New(isolate,
                                      slow_callback,
                                      data,
                                      v8::Local<v8::Signature>(),
                                      0,
                                      v8::ConstructorBehavior::kThrow,
                                      v8::SideEffectType::kHasSideEffect,
                                      c_function);
    // kInternalized strings are created in the old space.
    const v8::NewStringType type = v8::NewStringType::kInternalized;
    v8::Local<v8::String> name_string =
            v8::String::NewFromUtf8(isolate, name, type).ToLocalChecked();
    that->Set(name_string, t);
}


// Takes the overload set by reference so its extent is deduced. The previous
// signature took `const v8::CFunction *`, and NUM(&method_overloads) measured
// a pointer-to-pointer rather than the array -- it evaluated to 1 for every
// call site, so only the first overload of each set was ever registered with
// V8. That silently dropped 23 of the 41 declared overloads.
//
// Registering the full sets then exposed a second bug the first one had been
// masking: many sets held two overloads of the same arity (bindTexture(target,
// tex) vs bindTexture(target, null), fill(path) vs fill(rule), ...). V8 has no
// way to choose between those, so those sets are now slow-callback only and
// the loop below flags any that come back.
template <size_t N>
static void SetFastMethodWithOverLoads(v8::Isolate *isolate,
                                       v8::Local<v8::Template> that,
                                       const char *name,
                                       v8::FunctionCallback slow_callback,
                                       const v8::CFunction (&method_overloads)[N],
                                       v8::Local<v8::Value> data) {
    // V8 dispatches an overload set on argument count alone, so two entries of
    // the same arity are unresolvable -- it traps inside
    // NewWithCFunctionOverloads with no unwindable stack, which makes the
    // offender very hard to find. Name it first. (Type-based overloads belong
    // on the slow callback, which can inspect the argument.)
    for (size_t i = 0; i < N; i++) {
        for (size_t j = i + 1; j < N; j++) {
            if (method_overloads[i].ArgumentCount() ==
                method_overloads[j].ArgumentCount()) {
                LogToConsole(std::string("fast-API overload set for '") + name +
                             "' has two entries of arity " +
                             std::to_string(method_overloads[i].ArgumentCount()) +
                             "; V8 resolves overloads by arity alone");
            }
        }
    }

    v8::Local<v8::FunctionTemplate> t =
            v8::FunctionTemplate::NewWithCFunctionOverloads(isolate,
                                                            slow_callback,
                                                            data,
                                                            v8::Local<v8::Signature>(),
                                                            0,
                                                            v8::ConstructorBehavior::kThrow,
                                                            v8::SideEffectType::kHasSideEffect,
                                                            {method_overloads, N});
    // kInternalized strings are created in the old space.
    const v8::NewStringType type = v8::NewStringType::kInternalized;
    v8::Local<v8::String> name_string =
            v8::String::NewFromUtf8(isolate, name, type).ToLocalChecked();
    that->Set(name_string, t);
}


static void SetFastMethod(v8::Local<v8::Context> context,
                          v8::Local<v8::Object> that,
                          const char *name,
                          v8::FunctionCallback slow_callback,
                          const v8::CFunction *c_function,
                          v8::Local<v8::Value> data = v8::Local<v8::Value>()) {
    v8::Isolate *isolate = v8::Isolate::GetCurrent();
    v8::Local<v8::Function> function =
            v8::FunctionTemplate::New(isolate,
                                      slow_callback,
                                      data,
                                      v8::Local<v8::Signature>(),
                                      0,
                                      v8::ConstructorBehavior::kThrow,
                                      v8::SideEffectType::kHasSideEffect,
                                      c_function)
                    ->GetFunction(context)
                    .ToLocalChecked();
    const v8::NewStringType type = v8::NewStringType::kInternalized;
    v8::Local<v8::String> name_string =
            v8::String::NewFromUtf8(isolate, name, type).ToLocalChecked();
    that->Set(context, name_string, function).Check();
}

static void SetFastMethodNoSideEffect(v8::Local<v8::Context> context,
                                      v8::Local<v8::Object> that,
                                      const char *name,
                                      v8::FunctionCallback slow_callback,
                                      const v8::CFunction *c_function,
                                      v8::Local<v8::Value> data) {
    v8::Isolate *isolate = v8::Isolate::GetCurrent();
    v8::Local<v8::Function> function =
            v8::FunctionTemplate::New(isolate,
                                      slow_callback,
                                      data,
                                      v8::Local<v8::Signature>(),
                                      0,
                                      v8::ConstructorBehavior::kThrow,
                                      v8::SideEffectType::kHasNoSideEffect,
                                      c_function)
                    ->GetFunction(context)
                    .ToLocalChecked();
    const v8::NewStringType type = v8::NewStringType::kInternalized;
    v8::Local<v8::String> name_string =
            v8::String::NewFromUtf8(isolate, name, type).ToLocalChecked();
    that->Set(context, name_string, function).Check();
}

static void SetFastMethodNoSideEffect(v8::Isolate *isolate,
                                      v8::Local<v8::Template> that,
                                      const char *name,
                                      v8::FunctionCallback slow_callback,
                                      const v8::CFunction *c_function,
                                      v8::Local<v8::Value> data) {
    v8::Local<v8::FunctionTemplate> t =
            v8::FunctionTemplate::New(isolate,
                                      slow_callback,
                                      data,
                                      v8::Local<v8::Signature>(),
                                      0,
                                      v8::ConstructorBehavior::kThrow,
                                      v8::SideEffectType::kHasNoSideEffect,
                                      c_function);
    // kInternalized strings are created in the old space.
    const v8::NewStringType type = v8::NewStringType::kInternalized;
    v8::Local<v8::String> name_string =
            v8::String::NewFromUtf8(isolate, name, type).ToLocalChecked();
    that->Set(name_string, t);
}

/// Bytes of an ArrayBuffer or of any view over one (Uint8Array, Uint8ClampedArray, ...).
/// Views carry a byte offset, so honour it.
struct BufferBytes {
    uint8_t *data = nullptr;
    size_t size = 0;
    /// Keeps the memory alive for callers that hand `data` to another thread.
    std::shared_ptr<v8::BackingStore> store;

    explicit operator bool() const { return data != nullptr; }
};

inline static BufferBytes GetBufferBytes(const v8::Local<v8::Value> &value) {
    if (value.IsEmpty()) {
        return {};
    }

    v8::Local<v8::ArrayBuffer> buffer;
    size_t offset = 0;
    size_t length = 0;

    if (value->IsArrayBuffer()) {
        buffer = value.As<v8::ArrayBuffer>();
        length = buffer->ByteLength();
    } else if (value->IsArrayBufferView()) {
        auto view = value.As<v8::ArrayBufferView>();
        buffer = view->Buffer();
        offset = view->ByteOffset();
        length = view->ByteLength();
    } else {
        return {};
    }

    auto store = buffer->GetBackingStore();
    auto base = (uint8_t *) store->Data();
    if (base == nullptr) {
        return {};
    }

    return {base + offset, length, std::move(store)};
}

/// Invokes `fn(data, byte_len)` for synchronous read-only access without
/// allocating a `std::shared_ptr<v8::BackingStore>` or materializing a backing
/// `ArrayBuffer` on the V8 heap for inline (<= 64 B) TypedArrays.
template <typename Fn>
inline void WithArrayBufferViewBytes(const v8::Local<v8::ArrayBufferView> &view, Fn &&fn) {
    const size_t byte_len = view->ByteLength();
    if (view->HasBuffer()) {
        auto *base = static_cast<const uint8_t *>(view->Buffer()->Data());
        if (base == nullptr) {
            if (byte_len == 0) {
                alignas(8) const uint8_t empty = 0;
                fn(&empty, 0);
            }
            return;
        }
        fn(base + view->ByteOffset(), byte_len);
        return;
    }
    if (byte_len <= 64) {
        alignas(8) uint8_t stack_buf[64];
        if (byte_len > 0) {
            view->CopyContents(stack_buf, byte_len);
        }
        fn(static_cast<const uint8_t *>(stack_buf), byte_len);
        return;
    }
    auto *base = static_cast<const uint8_t *>(view->Buffer()->Data());
    if (base == nullptr) {
        return;
    }
    fn(base + view->ByteOffset(), byte_len);
}

template <typename Fn>
inline void WithArrayBufferBytes(const v8::Local<v8::ArrayBuffer> &buffer, Fn &&fn) {
    const size_t byte_len = buffer->ByteLength();
    auto *base = static_cast<const uint8_t *>(buffer->Data());
    if (base == nullptr) {
        if (byte_len == 0) {
            alignas(8) const uint8_t empty = 0;
            fn(&empty, 0);
        }
        return;
    }
    fn(base, byte_len);
}

template <typename T, typename Fn>
inline void WithTypedArrayData(const v8::Local<v8::ArrayBufferView> &view, Fn &&fn) {
    WithArrayBufferViewBytes(view, [&](const uint8_t *bytes, size_t byte_len) {
        fn(reinterpret_cast<const T *>(bytes), byte_len / sizeof(T));
    });
}
