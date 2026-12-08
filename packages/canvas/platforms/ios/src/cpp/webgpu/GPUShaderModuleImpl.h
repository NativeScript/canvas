//
// Created by Osei Fortune on 23/06/2024.
//

#ifndef CANVAS_ANDROID_GPUSHADERMODULEIMPL_H
#define CANVAS_ANDROID_GPUSHADERMODULEIMPL_H

#include "Common.h"
#include "Helpers.h"
#include "ObjectWrapperImpl.h"
#include "ArcHandle.h"

class GPUShaderModuleImpl : ObjectWrapperImpl {
public:
    explicit GPUShaderModuleImpl(const CanvasGPUShaderModule *shaderModule,
                                 int64_t estimatedBytes = 0);

    ~GPUShaderModuleImpl() override { ReleaseExternalMemory(); }

    const CanvasGPUShaderModule *GetShaderModule();

    static void Init(v8::Local<v8::Object> canvasModule, v8::Isolate *isolate);

    static GPUShaderModuleImpl *GetPointer(const v8::Local<v8::Object> &object);

    static v8::Local<v8::FunctionTemplate> GetCtor(v8::Isolate *isolate);

    static v8::Local<v8::Object>
    NewInstance(v8::Isolate *isolate, GPUShaderModuleImpl *shaderModule) {
        auto context = isolate->GetCurrentContext();
        v8::EscapableHandleScope scope(isolate);
        auto object = GPUShaderModuleImpl::GetCtor(isolate)->GetFunction(
                context).ToLocalChecked()->NewInstance(context).ToLocalChecked();
        SetNativeType(shaderModule, NativeType::GPUShaderModule);
        object->SetAlignedPointerInInternalField(0, shaderModule, ObjectWrapperImpl::kInternalFieldTag);
        shaderModule->BindFinalizer(isolate, object);
        shaderModule->SetExternalMemory(isolate, shaderModule->estimatedBytes_);
        return scope.Escape(object);
    }

    static void GetLabel(v8::Local<v8::Name> name,
                         const v8::PropertyCallbackInfo<v8::Value> &info);

    static void GetCompilationInfo(const v8::FunctionCallbackInfo<v8::Value> &args);

private:
    ArcHandle<CanvasGPUShaderModule, canvas_native_webgpu_shader_module_release> shaderModule_;
    int64_t estimatedBytes_ = 0;
};


#endif //CANVAS_ANDROID_GPUSHADERMODULEIMPL_H
