#include <mutex>
#include <new>
#include <unordered_map>

#include "Rapier2DRuntime.h"

namespace rapier2d {

void RegisterClasses(v8::Isolate *isolate, v8::Local<v8::Context> context, v8::Local<v8::Object> module, Templates &templates);

Templates &TemplatesFor(v8::Isolate *isolate) {
    // By isolate, not by thread: JS runs on whichever thread has its isolate locked.
    thread_local v8::Isolate *last = nullptr;
    thread_local Templates *found = nullptr;
    if (last != isolate) {
        static std::mutex lock;
        static auto &all = *new std::unordered_map<v8::Isolate *, Templates>();
        std::lock_guard<std::mutex> guard(lock);
        found = &all[isolate];
        last = isolate;
    }
    return *found;
}

void Install(v8::Isolate *isolate) {
    v8::HandleScope handle_scope(isolate);
    auto context = isolate->GetCurrentContext();
    auto global = context->Global();
    auto name = Str(isolate, "CanvasRapier2DModule");
    if (global->HasOwnProperty(context, name).FromMaybe(false)) {
        return;
    }
    auto module = v8::Object::New(isolate);
    // Overwritten, not reset: what's there belonged to a worker's isolate that had this address, and
    // its handles went with it.
    auto *templates = new (&TemplatesFor(isolate)) Templates();
    RegisterClasses(isolate, context, module, *templates);
    global->Set(context, name, module).Check();
}

}  // namespace rapier2d

// NSMain: NativeScript's entry point for system_lib:// native modules on Android. Apple installs
// through NSCCanvasRapier2D.install(), and canvas's own bridge defines NSMain there.
#ifdef __ANDROID__

extern "C" __attribute__((visibility("default"))) void NSMain(const v8::FunctionCallbackInfo<v8::Value> &args) {
    rapier2d::Install(args.GetIsolate());
}

#endif
