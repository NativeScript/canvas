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

#include "GltfModule.h"
#include "canvas_gltf.h"

namespace canvasgltf {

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

using Result = std::unique_ptr<CanvasGltfResult, decltype(&canvas_gltf_result_free)>;
using Info = v8::FunctionCallbackInfo<v8::Value>;

v8::Local<v8::String> Str(v8::Isolate *isolate, const char *s) {
    return v8::String::NewFromUtf8(isolate, s).ToLocalChecked();
}

CanvasGltfBytes ToBytes(v8::Local<v8::Value> value) {
    if (value->IsArrayBuffer()) {
        auto buffer = value.As<v8::ArrayBuffer>();
        return {buffer->Data(), buffer->ByteLength()};
    }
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

double ToNumber(v8::Local<v8::Value> value) { return value->IsNumber() ? value.As<v8::Number>()->Value() : -1; }

int32_t ToInt(v8::Local<v8::Value> value) { return value->IsInt32() ? value.As<v8::Int32>()->Value() : -1; }

// A dropped request may outlive its isolate.
struct Request {
    v8::Isolate *isolate;
    v8::Global<v8::Context> context;
    v8::Global<v8::Function> callback;
    std::shared_ptr<Loop> loop;

    std::mutex mutex;
    std::condition_variable ready;
    CanvasGltfResult *result = nullptr;

    void Deliver(CanvasGltfResult *decoded) {
        v8::Locker locker(isolate);
        v8::Isolate::Scope isolate_scope(isolate);
        v8::HandleScope scope(isolate);
        auto local = context.Get(isolate);
        v8::Context::Scope context_scope(local);
        const char *error = canvas_gltf_result_error(decoded);
        auto buffers = v8::Array::New(isolate);
        for (uint32_t i = 0; error == nullptr && i < canvas_gltf_result_count(decoded); i++) {
            auto free = [](void *data, size_t, void *) { canvas_gltf_buffer_free(data); };
            const CanvasGltfBytes bytes = canvas_gltf_result_take(decoded, i);
            auto store = v8::ArrayBuffer::NewBackingStore(bytes.data, bytes.size, free, nullptr);
            buffers->Set(local, i, v8::ArrayBuffer::New(isolate, std::move(store))).Check();
        }
        v8::Local<v8::Value> args[] = {v8::Null(isolate), buffers};
        if (error != nullptr) {
            args[0] = Str(isolate, error);
        }
        auto function = callback.Get(isolate);
        callback.Reset();
        context.Reset();
        (void) function->Call(local, v8::Undefined(isolate), 2, args);
    }
};

// On a decoder thread.
void Decoded(void *user, CanvasGltfResult *result) {
    auto *request = static_cast<Request *>(user);
    if (request->loop == nullptr) {
        std::lock_guard<std::mutex> guard(request->mutex);
        request->result = result;
        request->ready.notify_one();
        return;
    }
    auto loop = std::move(request->loop);
    std::shared_ptr<CanvasGltfResult> owned(result, canvas_gltf_result_free);
    loop->Post([request, owned] {
        request->Deliver(owned.get());
        delete request;
    });
}

template <typename Start>
void Run(const Info &info, int callback, Start start) {
    auto *isolate = info.GetIsolate();
    if (!info[callback]->IsFunction()) {
        isolate->ThrowException(v8::Exception::TypeError(Str(isolate, "A callback is expected")));
        return;
    }
    auto *request = new Request{isolate, v8::Global<v8::Context>(isolate, isolate->GetCurrentContext()),
                                v8::Global<v8::Function>(isolate, info[callback].As<v8::Function>()), Loop::Current()};
    const bool wait = request->loop == nullptr;
    start(request);
    if (wait) {
        {
            std::unique_lock<std::mutex> lock(request->mutex);
            request->ready.wait(lock, [request] { return request->result != nullptr; });
        }
        Result result(request->result, canvas_gltf_result_free);
        request->Deliver(result.get());
        delete request;
    }
}

void TextureInfo(const Info &info) {
    auto *isolate = info.GetIsolate();
    auto context = isolate->GetCurrentContext();
    const CanvasGltfBytes data = ToBytes(info[0]);
    int32_t values[CANVAS_GLTF_INFO_COUNT];
    if (!canvas_gltf_texture_info(&data, values)) {
        info.GetReturnValue().SetNull();
        return;
    }
    auto out = v8::Array::New(isolate, CANVAS_GLTF_INFO_COUNT);
    for (uint32_t i = 0; i < CANVAS_GLTF_INFO_COUNT; i++) {
        out->Set(context, i, v8::Integer::New(isolate, values[i])).Check();
    }
    info.GetReturnValue().Set(out);
}

void Transcode(const Info &info) {
    const CanvasGltfBytes data = ToBytes(info[0]);
    Run(info, 2, [&](Request *request) { canvas_gltf_transcode(&data, ToInt(info[1]), Decoded, request); });
}

void Meshopt(const Info &info) {
    const CanvasGltfBytes target = ToBytes(info[0]);
    const CanvasGltfBytes source = ToBytes(info[1]);
    info.GetReturnValue().Set(canvas_gltf_meshopt(&target, &source, ToNumber(info[2]), ToNumber(info[3]), ToInt(info[4]), ToInt(info[5])));
}

void MeshoptAsync(const Info &info) {
    const CanvasGltfBytes source = ToBytes(info[0]);
    Run(info, 5, [&](Request *request) {
        canvas_gltf_meshopt_async(&source, ToNumber(info[1]), ToNumber(info[2]), ToInt(info[3]), ToInt(info[4]), Decoded, request);
    });
}

void Zstd(const Info &info) {
    const CanvasGltfBytes target = ToBytes(info[0]);
    const CanvasGltfBytes source = ToBytes(info[1]);
    info.GetReturnValue().Set(canvas_gltf_zstd(&target, &source));
}

}  // namespace

void Install(v8::Isolate *isolate) {
    v8::HandleScope handle_scope(isolate);
    auto context = isolate->GetCurrentContext();
    auto global = context->Global();
    auto name = Str(isolate, "CanvasGltfModule");
    if (global->HasOwnProperty(context, name).FromMaybe(false)) {
        return;
    }
    const std::pair<const char *, v8::FunctionCallback> functions[] = {
        {"textureInfo", TextureInfo}, {"transcode", Transcode}, {"meshopt", Meshopt}, {"meshoptAsync", MeshoptAsync}, {"zstd", Zstd}};
    auto module = v8::Object::New(isolate);
    for (const auto &[key, callback] : functions) {
        module->Set(context, Str(isolate, key), v8::Function::New(context, callback).ToLocalChecked()).Check();
    }
    global->Set(context, name, module).Check();
}

}  // namespace canvasgltf

#ifdef __ANDROID__

extern "C" __attribute__((visibility("default"))) void NSMain(const v8::FunctionCallbackInfo<v8::Value> &args) {
    canvasgltf::Install(args.GetIsolate());
}

#endif
