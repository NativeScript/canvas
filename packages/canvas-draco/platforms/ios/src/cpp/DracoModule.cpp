#include <condition_variable>
#include <functional>
#include <memory>
#include <mutex>
#include <vector>

#ifdef __ANDROID__
#include <android/looper.h>
#include <sys/eventfd.h>
#include <unistd.h>
#else
#include <CoreFoundation/CoreFoundation.h>
#include <pthread.h>
#endif

#include "DracoRuntime.h"

namespace canvasdraco {

namespace {

using Task = std::function<void()>;

// Tasks posted after its thread ends are dropped.
#ifdef __ANDROID__

class Loop {
public:
    static std::shared_ptr<Loop> Current() {
        thread_local Owner owner;
        if (owner.loop == nullptr) {
            ALooper *looper = ALooper_forThread();
            int fd = looper != nullptr ? eventfd(0, EFD_NONBLOCK | EFD_CLOEXEC) : -1;
            if (fd < 0) {
                return nullptr;
            }
            owner.loop = std::make_shared<Loop>(looper, fd);
            ALooper_addFd(looper, fd, ALOOPER_POLL_CALLBACK, ALOOPER_EVENT_INPUT, Run, owner.loop.get());
        }
        return owner.loop;
    }

    void Post(Task task) {
        std::lock_guard<std::mutex> guard(mutex_);
        if (fd_ >= 0) {
            tasks_.push_back(std::move(task));
            eventfd_write(fd_, 1);
        }
    }

    Loop(ALooper *looper, int fd) : looper_(looper), fd_(fd) { ALooper_acquire(looper); }

    ~Loop() { ALooper_release(looper_); }

private:
    struct Owner {
        std::shared_ptr<Loop> loop;
        ~Owner() {
            if (loop != nullptr) {
                loop->Close();
            }
        }
    };

    void Close() {
        std::vector<Task> dropped;
        std::lock_guard<std::mutex> guard(mutex_);
        ALooper_removeFd(looper_, fd_);
        close(fd_);
        fd_ = -1;
        dropped.swap(tasks_);
    }

    static int Run(int fd, int, void *data) {
        eventfd_t count;
        eventfd_read(fd, &count);
        auto *self = static_cast<Loop *>(data);
        std::vector<Task> tasks;
        {
            std::lock_guard<std::mutex> guard(self->mutex_);
            tasks.swap(self->tasks_);
        }
        for (auto &task : tasks) {
            task();
        }
        return 1;
    }

    ALooper *looper_;
    std::mutex mutex_;
    int fd_;
    std::vector<Task> tasks_;
};

#else

class Loop {
public:
    /// Null in a worker whose loop has not started.
    static std::shared_ptr<Loop> Current() {
        CFRunLoopRef loop = CFRunLoopGetCurrent();
        if (!pthread_main_np()) {
            CFStringRef mode = CFRunLoopCopyCurrentMode(loop);
            if (mode == nullptr) {
                return nullptr;
            }
            CFRelease(mode);
        }
        return std::make_shared<Loop>(loop);
    }

    void Post(Task task) {
        auto shared = std::make_shared<Task>(std::move(task));
        CFRunLoopPerformBlock(loop_, kCFRunLoopCommonModes, ^{
            (*shared)();
        });
        CFRunLoopWakeUp(loop_);
    }

    explicit Loop(CFRunLoopRef loop) : loop_(loop) { CFRetain(loop); }

    ~Loop() { CFRelease(loop_); }

private:
    CFRunLoopRef loop_;
};

#endif

using Geometry = std::unique_ptr<CanvasDracoGeometry, decltype(&canvas_draco_geometry_free)>;

v8::Local<v8::Value> ToArrayBuffer(v8::Isolate *isolate, const CanvasDracoBuffer &buffer) {
    if (buffer.data == nullptr) {
        return v8::Null(isolate);
    }
    auto free = [](void *data, size_t, void *) { canvas_draco_buffer_free(data); };
    return v8::ArrayBuffer::New(isolate, v8::ArrayBuffer::NewBackingStore(buffer.data, buffer.size, free, nullptr));
}

// A dropped request may outlive its isolate.
struct Request {
    v8::Isolate *isolate;
    v8::Global<v8::Context> context;
    v8::Global<v8::Function> callback;
    uint32_t attributes;
    std::shared_ptr<Loop> loop;

    std::mutex mutex;
    std::condition_variable ready;
    CanvasDracoGeometry *geometry = nullptr;

    void Deliver(CanvasDracoGeometry *result) {
        v8::Locker locker(isolate);
        v8::Isolate::Scope isolate_scope(isolate);
        v8::HandleScope scope(isolate);
        auto local = context.Get(isolate);
        v8::Context::Scope context_scope(local);
        const char *error = canvas_draco_geometry_error(result);
        auto buffers = v8::Array::New(isolate);
        auto info = v8::Array::New(isolate);
        for (uint32_t i = 0; error == nullptr && i <= attributes; i++) {
            CanvasDracoBuffer buffer = canvas_draco_geometry_take(result, i);
            buffers->Set(local, i, ToArrayBuffer(isolate, buffer)).Check();
            info->Set(local, i * 3, v8::Number::New(isolate, buffer.count)).Check();
            info->Set(local, i * 3 + 1, v8::Integer::New(isolate, buffer.item_size)).Check();
            info->Set(local, i * 3 + 2, v8::Integer::New(isolate, buffer.stride)).Check();
        }
        v8::Local<v8::Value> args[] = {v8::Null(isolate), buffers, info};
        if (error != nullptr) {
            args[0] = Str(isolate, error);
        }
        auto function = callback.Get(isolate);
        callback.Reset();
        context.Reset();
        (void) function->Call(local, v8::Undefined(isolate), 3, args);
    }
};

// On a decoder thread.
void Decoded(void *user, CanvasDracoGeometry *geometry) {
    auto *request = static_cast<Request *>(user);
    if (request->loop == nullptr) {
        std::lock_guard<std::mutex> guard(request->mutex);
        request->geometry = geometry;
        request->ready.notify_one();
        return;
    }
    auto loop = std::move(request->loop);
    std::shared_ptr<CanvasDracoGeometry> owned(geometry, canvas_draco_geometry_free);
    loop->Post([request, owned] {
        request->Deliver(owned.get());
        delete request;
    });
}

void DecodeGeometry(const v8::FunctionCallbackInfo<v8::Value> &info) {
    auto *isolate = info.GetIsolate();
    if (!info[2]->IsFunction()) {
        isolate->ThrowException(v8::Exception::TypeError(Str(isolate, "decodeGeometry expects a callback")));
        return;
    }
    const CanvasDracoBytes data = ToBytes(info[0]);
    const CanvasDracoBytes attributes = ToBytes(info[1]);
    const auto count = static_cast<uint32_t>(attributes.size / (3 * sizeof(int32_t)));
    auto *request = new Request{isolate, v8::Global<v8::Context>(isolate, isolate->GetCurrentContext()),
                                v8::Global<v8::Function>(isolate, info[2].As<v8::Function>()), count, Loop::Current()};
    const bool wait = request->loop == nullptr;
    canvas_draco_decode_geometry(&data, static_cast<const int32_t *>(attributes.data), count, Decoded, request);
    if (wait) {
        {
            std::unique_lock<std::mutex> lock(request->mutex);
            request->ready.wait(lock, [request] { return request->geometry != nullptr; });
        }
        Geometry geometry(request->geometry, canvas_draco_geometry_free);
        request->Deliver(geometry.get());
        delete request;
    }
}

void Enums(const v8::FunctionCallbackInfo<v8::Value> &info) {
    auto *isolate = info.GetIsolate();
    auto context = isolate->GetCurrentContext();
    v8::String::Utf8Value tag(isolate, info[0]);
    uint32_t count = 0;
    const int *values = *tag != nullptr && std::string(*tag) == "dec" ? canvas_draco_dec_enums(&count) : canvas_draco_enc_enums(&count);
    auto array = v8::Array::New(isolate, static_cast<int>(count));
    for (uint32_t i = 0; i < count; i++) {
        array->Set(context, i, v8::Integer::New(isolate, values[i])).Check();
    }
    info.GetReturnValue().Set(array);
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
    auto name = Str(isolate, "CanvasDracoModule");
    if (global->HasOwnProperty(context, name).FromMaybe(false)) {
        return;
    }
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
    SetFunction(isolate, context, runtime, "enums", Enums, nullptr, 1);
    SetFunction(isolate, context, runtime, "decodeGeometry", DecodeGeometry, nullptr, 3);
    module->Set(context, Str(isolate, "__runtime"), runtime).Check();
    global->Set(context, name, module).Check();
}

}  // namespace canvasdraco

#ifdef __ANDROID__

extern "C" __attribute__((visibility("default"))) void NSMain(const v8::FunctionCallbackInfo<v8::Value> &args) {
    canvasdraco::Install(args.GetIsolate());
}

#endif
