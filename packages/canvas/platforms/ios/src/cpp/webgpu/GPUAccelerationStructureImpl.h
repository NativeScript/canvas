#ifndef CANVAS_ANDROID_GPUACCELERATIONSTRUCTUREIMPL_H
#define CANVAS_ANDROID_GPUACCELERATIONSTRUCTUREIMPL_H

#include "Helpers.h"
#include "ObjectWrapperImpl.h"
#include "ArcHandle.h"

class GPUBlasImpl : ObjectWrapperImpl {
public:
    explicit GPUBlasImpl(const CanvasGPUBlas *blas);

    ~GPUBlasImpl() = default;

    const CanvasGPUBlas *GetBlas();

    static GPUBlasImpl *GetPointer(const v8::Local<v8::Object> &object);

    static v8::Local<v8::FunctionTemplate> GetCtor(v8::Isolate *isolate);

    static v8::Local<v8::Object> NewInstance(v8::Isolate *isolate, GPUBlasImpl *blas) {
        auto context = isolate->GetCurrentContext();
        v8::EscapableHandleScope scope(isolate);
        auto object = GPUBlasImpl::GetCtor(isolate)->GetFunction(
                context).ToLocalChecked()->NewInstance(context).ToLocalChecked();
        SetNativeType(blas, NativeType::GPUBlas);
        object->SetAlignedPointerInInternalField(0, blas, ObjectWrapperImpl::kInternalFieldTag);
        blas->BindFinalizer(isolate, object);
        return scope.Escape(object);
    }

    static void GetLabel(v8::Local<v8::Name> name,
                         const v8::PropertyCallbackInfo<v8::Value> &info);

    static void Destroy(const v8::FunctionCallbackInfo<v8::Value> &args);

    static void Create(const v8::FunctionCallbackInfo<v8::Value> &args,
                       const CanvasGPUDevice *device);

private:
    ArcHandle<CanvasGPUBlas, canvas_native_webgpu_blas_release> blas_;
};

class GPUTlasImpl : ObjectWrapperImpl {
public:
    explicit GPUTlasImpl(const CanvasGPUTlas *tlas);

    ~GPUTlasImpl() = default;

    const CanvasGPUTlas *GetTlas();

    static GPUTlasImpl *GetPointer(const v8::Local<v8::Object> &object);

    static v8::Local<v8::FunctionTemplate> GetCtor(v8::Isolate *isolate);

    static v8::Local<v8::Object> NewInstance(v8::Isolate *isolate, GPUTlasImpl *tlas) {
        auto context = isolate->GetCurrentContext();
        v8::EscapableHandleScope scope(isolate);
        auto object = GPUTlasImpl::GetCtor(isolate)->GetFunction(
                context).ToLocalChecked()->NewInstance(context).ToLocalChecked();
        SetNativeType(tlas, NativeType::GPUTlas);
        object->SetAlignedPointerInInternalField(0, tlas, ObjectWrapperImpl::kInternalFieldTag);
        tlas->BindFinalizer(isolate, object);
        return scope.Escape(object);
    }

    static void GetLabel(v8::Local<v8::Name> name,
                         const v8::PropertyCallbackInfo<v8::Value> &info);

    static void GetMaxInstances(v8::Local<v8::Name> name,
                                const v8::PropertyCallbackInfo<v8::Value> &info);

    static void SetInstances(const v8::FunctionCallbackInfo<v8::Value> &args);

    static void ClearInstances(const v8::FunctionCallbackInfo<v8::Value> &args);

    static void Destroy(const v8::FunctionCallbackInfo<v8::Value> &args);

    static void Create(const v8::FunctionCallbackInfo<v8::Value> &args,
                       const CanvasGPUDevice *device);

    static void Build(const v8::FunctionCallbackInfo<v8::Value> &args,
                      const CanvasGPUCommandEncoder *encoder);

private:
    ArcHandle<CanvasGPUTlas, canvas_native_webgpu_tlas_release> tlas_;
};

#endif //CANVAS_ANDROID_GPUACCELERATIONSTRUCTUREIMPL_H
