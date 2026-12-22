#include "Rapier3DRuntime.h"

namespace rapier3d {

void RegisterClasses(v8::Isolate *isolate, v8::Local<v8::Context> context, v8::Local<v8::Object> module, Templates &templates);

Templates &TemplatesFor(v8::Isolate *isolate) {
    // One isolate per thread in NativeScript (the main one and each worker's).
    thread_local Templates templates;
    templates.isolate = isolate;
    return templates;
}

void Install(v8::Isolate *isolate) {
    v8::HandleScope handle_scope(isolate);
    auto context = isolate->GetCurrentContext();
    auto global = context->Global();
    auto name = Str(isolate, "CanvasRapier3DModule");
    if (global->HasOwnProperty(context, name).FromMaybe(false)) {
        return;
    }
    auto module = v8::Object::New(isolate);
    RegisterClasses(isolate, context, module, TemplatesFor(isolate));
    global->Set(context, name, module).Check();
}

}  // namespace rapier3d

// NSMain: NativeScript's entry point for system_lib:// native modules on Android. Apple installs
// through NSCCanvasRapier3D.install(), and canvas's own bridge defines NSMain there.
#ifdef __ANDROID__

extern "C" __attribute__((visibility("default"))) void NSMain(const v8::FunctionCallbackInfo<v8::Value> &args) {
    rapier3d::Install(args.GetIsolate());
}

#endif
