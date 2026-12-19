//
// Created by Osei Fortune on 23/06/2024.
//

#ifndef CANVAS_ANDROID_GPUCOMMANDENCODERIMPL_H
#define CANVAS_ANDROID_GPUCOMMANDENCODERIMPL_H

#include "Helpers.h"
#include "ObjectWrapperImpl.h"
#include "GPUUtils.h"
#include "ArcHandle.h"

class GPUCommandEncoderImpl : ObjectWrapperImpl {
public:
    static v8::CFunction fast_destroy_;
    static v8::CFunction fast_copy_buffer_to_buffer_;

    static void FastDestroy(v8::Local<v8::Object> receiver_obj);

    explicit GPUCommandEncoderImpl(const CanvasGPUCommandEncoder *encoder);

    // Deterministic dispose, called from Destroy() at encoder.finish(). See ArcHandle.h.
    void Release() { encoder_.reset(); }

    const CanvasGPUCommandEncoder *GetEncoder();

    static void Destroy(const v8::FunctionCallbackInfo<v8::Value> &args);

    static void Init(v8::Local<v8::Object> canvasModule, v8::Isolate *isolate);

    static GPUCommandEncoderImpl *GetPointer(const v8::Local<v8::Object> &object);

    static v8::Local<v8::FunctionTemplate> GetCtor(v8::Isolate *isolate);

    static v8::Local<v8::Object> NewInstance(v8::Isolate *isolate, GPUCommandEncoderImpl *encoder) {
        auto context = isolate->GetCurrentContext();
        v8::EscapableHandleScope scope(isolate);
        auto object = GPUCommandEncoderImpl::GetCtor(isolate)->GetFunction(
                context).ToLocalChecked()->NewInstance(context).ToLocalChecked();
        SetNativeType(encoder, NativeType::GPUCommandEncoder);
        object->SetAlignedPointerInInternalField(0, encoder, ObjectWrapperImpl::kInternalFieldTag);
        encoder->BindFinalizer(isolate, object);
        return scope.Escape(object);
    }

    static void GetLabel(v8::Local<v8::Name> name,
                         const v8::PropertyCallbackInfo<v8::Value> &info);

    static void BeginComputePass(const v8::FunctionCallbackInfo<v8::Value> &args);

    static void BeginRenderPass(const v8::FunctionCallbackInfo<v8::Value> &args);

    static void ClearBuffer(const v8::FunctionCallbackInfo<v8::Value> &args);

    static void BuildAccelerationStructures(const v8::FunctionCallbackInfo<v8::Value> &args);

    static void CopyBufferToBuffer(const v8::FunctionCallbackInfo<v8::Value> &args);

    static void FastCopyBufferToBuffer(v8::Local<v8::Object> receiver_obj,
                                       v8::Local<v8::Object> source_obj, double source_offset,
                                       v8::Local<v8::Object> destination_obj,
                                       double destination_offset, double size);

    static void CopyBufferToTexture(const v8::FunctionCallbackInfo<v8::Value> &args);

    static void CopyTextureToBuffer(const v8::FunctionCallbackInfo<v8::Value> &args);

    static void CopyTextureToTexture(const v8::FunctionCallbackInfo<v8::Value> &args);

    static void Finish(const v8::FunctionCallbackInfo<v8::Value> &args);

    static void InsertDebugMarker(const v8::FunctionCallbackInfo<v8::Value> &args);

    static void PopDebugGroup(const v8::FunctionCallbackInfo<v8::Value> &args);

    static void PushDebugGroup(const v8::FunctionCallbackInfo<v8::Value> &args);

    static void ResolveQuerySet(const v8::FunctionCallbackInfo<v8::Value> &args);

    static void WriteTimestamp(const v8::FunctionCallbackInfo<v8::Value> &args);

private:
    ArcHandle<CanvasGPUCommandEncoder, canvas_native_webgpu_command_encoder_release> encoder_;
};


#endif //CANVAS_ANDROID_GPUCOMMANDENCODERIMPL_H
