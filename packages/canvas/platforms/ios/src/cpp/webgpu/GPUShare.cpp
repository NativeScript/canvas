#include "GPUShare.h"
#include "GPUDeviceImpl.h"
#include "GPUBufferImpl.h"
#include "GPUTextureImpl.h"
#include "GPUSamplerImpl.h"
#include "GPUBindGroupLayoutImpl.h"
#include "GPUBindGroupImpl.h"
#include "GPUPipelineLayoutImpl.h"
#include "GPUShaderModuleImpl.h"
#include "GPURenderPipelineImpl.h"
#include "GPUComputePipelineImpl.h"
#include "GPURenderBundleImpl.h"
#include "GPUCommandBufferImpl.h"

// Kind (as in NativeType::GPU<kind> and CanvasGPU<kind>), wrapper class, its getter.
#define GPU_SHARED_KINDS(V) \
    V(Device, GPUDeviceImpl, GetGPUDevice) \
    V(Buffer, GPUBufferImpl, GetGPUBuffer) \
    V(Texture, GPUTextureImpl, GetTexture) \
    V(Sampler, GPUSamplerImpl, GetSampler) \
    V(BindGroupLayout, GPUBindGroupLayoutImpl, GetBindGroupLayout) \
    V(BindGroup, GPUBindGroupImpl, GetBindGroup) \
    V(PipelineLayout, GPUPipelineLayoutImpl, GetPipeline) \
    V(ShaderModule, GPUShaderModuleImpl, GetShaderModule) \
    V(RenderPipeline, GPURenderPipelineImpl, GetGPUPipeline) \
    V(ComputePipeline, GPUComputePipelineImpl, GetGPUPipeline) \
    V(RenderBundle, GPURenderBundleImpl, GetBundle) \
    V(CommandBuffer, GPUCommandBufferImpl, GetGPUCommandBuffer)

static GPUDeviceImpl *DeviceOf(const v8::Local<v8::Value> &value) {
    if (ObjectWrapperImpl::GetNativeType(value) != NativeType::GPUDevice) {
        return nullptr;
    }
    return GPUDeviceImpl::GetPointer(value.As<v8::Object>());
}

static uint32_t HandleOf(const v8::FunctionCallbackInfo<v8::Value> &args) {
    return args[0]->IsUint32() ? args[0].As<v8::Uint32>()->Value() : 0;
}

/// 0 when the object can't be shared.
static void Share(const v8::FunctionCallbackInfo<v8::Value> &args) {
    uint32_t handle = 0;
    auto device = DeviceOf(args[0]);
    if (device != nullptr) {
        switch (ObjectWrapperImpl::GetNativeType(args[1])) {
#define SHARE(kind, type, getter)                                                                  \
            case NativeType::GPU##kind:                                                            \
                handle = canvas_native_webgpu_share(                                               \
                        device->GetGPUDevice(), CanvasGPUSharedKind##kind,                         \
                        type::GetPointer(args[1].As<v8::Object>())->getter());                     \
                break;
            GPU_SHARED_KINDS(SHARE)
#undef SHARE
            default:
                break;
        }
    }
    args.GetReturnValue().Set(handle);
}

static void Kind(const v8::FunctionCallbackInfo<v8::Value> &args) {
    args.GetReturnValue().Set(static_cast<uint32_t>(canvas_native_webgpu_shared_kind(HandleOf(args))));
}

static void Receive(const v8::FunctionCallbackInfo<v8::Value> &args) {
    auto isolate = args.GetIsolate();
    auto handle = HandleOf(args);
    auto device = DeviceOf(args[1]);
    auto kind = canvas_native_webgpu_shared_kind(handle);
    auto object = canvas_native_webgpu_receive(device == nullptr ? nullptr : device->GetGPUDevice(), handle);
    args.GetReturnValue().SetNull();
    if (object == nullptr) {
        return;
    }
    switch (kind) {
#define RECEIVE(kind, type, getter)                                                                \
        case CanvasGPUSharedKind##kind:                                                            \
            args.GetReturnValue().Set(type::NewInstance(                                           \
                    isolate, new type(static_cast<const CanvasGPU##kind *>(object))));             \
            break;
        GPU_SHARED_KINDS(RECEIVE)
#undef RECEIVE
        default:
            break;
    }
}

static void Release(const v8::FunctionCallbackInfo<v8::Value> &args) {
    args.GetReturnValue().Set(canvas_native_webgpu_release_shared(HandleOf(args)));
}

void InitGPUShare(const v8::Local<v8::Object> &canvasModule, v8::Isolate *isolate) {
    auto context = isolate->GetCurrentContext();
    auto set = [&](const char *name, v8::FunctionCallback callback) {
        canvasModule->Set(context, ConvertToV8String(isolate, name),
                          v8::Function::New(context, callback).ToLocalChecked()).FromJust();
    };
    set("shareGPUObject", Share);
    set("sharedGPUObjectKind", Kind);
    set("receiveGPUObject", Receive);
    set("releaseGPUObject", Release);
}
