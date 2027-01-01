//
// Created by Osei Fortune on 18/06/2024.
//

#include "GPUDeviceImpl.h"
#include "Caches.h"
#include "GPUAdapterImpl.h"
#include "GPUQueueImpl.h"
#include "GPUCommandEncoderImpl.h"
#include "GPUShaderModuleImpl.h"
#include "GPUPipelineLayoutImpl.h"
#include "GPURenderPipelineImpl.h"
#include "JSICallback.h"
#include "GPUBindGroupImpl.h"
#include "GPUBindGroupLayoutImpl.h"
#include "GPUSamplerImpl.h"
#include "GPUTextureViewImpl.h"
#include "GPUBufferImpl.h"
#include "GPUTextureImpl.h"
#include "GPUExternalTextureImpl.h"
#include "GPUComputePipelineImpl.h"
#include "GPUQuerySetImpl.h"
#include "GPUAccelerationStructureImpl.h"
#include "GPURenderBundleEncoderImpl.h"
#include "GPUUtils.h"
#include "GPULabel.h"

GPUDeviceImpl::GPUDeviceImpl(const CanvasGPUDevice *device) : device_(device) {}

const CanvasGPUDevice *GPUDeviceImpl::GetGPUDevice() {
    return this->device_.get();
}


void GPUDeviceImpl::Init(v8::Local<v8::Object> canvasModule, v8::Isolate *isolate) {
    v8::Locker locker(isolate);
    v8::Isolate::Scope isolate_scope(isolate);
    v8::HandleScope handle_scope(isolate);

    auto ctor = GetCtor(isolate);
    auto context = isolate->GetCurrentContext();
    auto func = ctor->GetFunction(context).ToLocalChecked();

    canvasModule->Set(context, ConvertToV8String(isolate, "GPUDevice"), func).FromJust();
}

GPUDeviceImpl *GPUDeviceImpl::GetPointer(const v8::Local<v8::Object> &object) {
    auto ptr = object->GetAlignedPointerFromInternalField(0, ObjectWrapperImpl::kInternalFieldTag);
    if (ptr == nullptr) {
        return nullptr;
    }
    return static_cast<GPUDeviceImpl *>(ptr);
}

v8::Local<v8::FunctionTemplate> GPUDeviceImpl::GetCtor(v8::Isolate *isolate) {
    auto cache = Caches::Get(isolate);
    auto ctor = cache->GPUDeviceTmpl.get();
    if (ctor != nullptr) {
        return ctor->Get(isolate);
    }

    v8::Local<v8::FunctionTemplate> ctorTmpl = v8::FunctionTemplate::New(isolate);
    ctorTmpl->InstanceTemplate()->SetInternalFieldCount(2);
    ctorTmpl->SetClassName(ConvertToV8String(isolate, "GPUDevice"));

    auto tmpl = ctorTmpl->InstanceTemplate();
    tmpl->SetInternalFieldCount(2);

    tmpl->SetLazyDataProperty(
            ConvertToV8String(isolate, "label"),
            GetLabel
    );

    tmpl->SetLazyDataProperty(
            ConvertToV8String(isolate, "features"),
            GetFeatures
    );

    tmpl->SetLazyDataProperty(
            ConvertToV8String(isolate, "queue"),
            GetQueue
    );

    tmpl->SetLazyDataProperty(
            ConvertToV8String(isolate, "limits"),
            GetLimits
    );

    tmpl->SetLazyDataProperty(
            ConvertToV8String(isolate, "lost"),
            GetLost
    );

    tmpl->Set(
            ConvertToV8String(isolate, "createBindGroup"),
            v8::FunctionTemplate::New(isolate, &CreateBindGroup));

    tmpl->Set(
            ConvertToV8String(isolate, "__getMetalDevicePointer"),
            v8::FunctionTemplate::New(isolate, &GetMetalDevicePointer));

    tmpl->Set(
            ConvertToV8String(isolate, "createBindGroupLayout"),
            v8::FunctionTemplate::New(isolate, &CreateBindGroupLayout));

    tmpl->Set(
            ConvertToV8String(isolate, "createBuffer"),
            v8::FunctionTemplate::New(isolate, &CreateBuffer));

    tmpl->Set(
            ConvertToV8String(isolate, "createCommandEncoder"),
            v8::FunctionTemplate::New(isolate, &CreateCommandEncoder));

    tmpl->Set(
            ConvertToV8String(isolate, "createComputePipeline"),
            v8::FunctionTemplate::New(isolate, &CreateComputePipeline));

    tmpl->Set(
            ConvertToV8String(isolate, "createComputePipelineAsync"),
            v8::FunctionTemplate::New(isolate, &CreateComputePipelineAsync));

    tmpl->Set(
            ConvertToV8String(isolate, "createPipelineLayout"),
            v8::FunctionTemplate::New(isolate, &CreatePipelineLayout));

    tmpl->Set(
            ConvertToV8String(isolate, "createQuerySet"),
            v8::FunctionTemplate::New(isolate, &CreateQuerySet));

    tmpl->Set(
            ConvertToV8String(isolate, "createBlas"),
            v8::FunctionTemplate::New(isolate, &CreateBlas));

    tmpl->Set(
            ConvertToV8String(isolate, "createTlas"),
            v8::FunctionTemplate::New(isolate, &CreateTlas));

    tmpl->Set(
            ConvertToV8String(isolate, "createRenderBundleEncoder"),
            v8::FunctionTemplate::New(isolate, &CreateRenderBundleEncoder));

    tmpl->Set(
            ConvertToV8String(isolate, "createRenderPipeline"),
            v8::FunctionTemplate::New(isolate, &CreateRenderPipeline));

    tmpl->Set(
            ConvertToV8String(isolate, "createRenderPipelineAsync"),
            v8::FunctionTemplate::New(isolate, &CreateRenderPipelineAsync));

    tmpl->Set(
            ConvertToV8String(isolate, "createSampler"),
            v8::FunctionTemplate::New(isolate, &CreateSampler));

    tmpl->Set(
            ConvertToV8String(isolate, "createShaderModule"),
            v8::FunctionTemplate::New(isolate, &CreateShaderModule));

    tmpl->Set(
            ConvertToV8String(isolate, "createTexture"),
            v8::FunctionTemplate::New(isolate, &CreateTexture));

    tmpl->Set(
            ConvertToV8String(isolate, "importExternalTexture"),
            v8::FunctionTemplate::New(isolate, &ImportExternalTexture));

    tmpl->Set(
            ConvertToV8String(isolate, "destroy"),
            v8::FunctionTemplate::New(isolate, &Destroy));

    tmpl->Set(
            ConvertToV8String(isolate, "popErrorScope"),
            v8::FunctionTemplate::New(isolate, &PopErrorScope));

    tmpl->Set(
            ConvertToV8String(isolate, "pushErrorScope"),
            v8::FunctionTemplate::New(isolate, &PushErrorScope));


    tmpl->Set(
            ConvertToV8String(isolate, "setuncapturederror"),
            v8::FunctionTemplate::New(isolate, &SetUncapturedError));


    cache->GPUDeviceTmpl =
            std::make_unique<v8::Persistent<v8::FunctionTemplate>>(isolate, ctorTmpl);
    return ctorTmpl;
}

void
GPUDeviceImpl::GetLabel(v8::Local<v8::Name> name,
                        const v8::PropertyCallbackInfo<v8::Value> &info) {
    auto ptr = GetPointer(info.Holder());
    if (ptr != nullptr) {
        auto label = canvas_native_webgpu_device_get_label(ptr->device_.get());
        if (label == nullptr) {
            info.GetReturnValue().SetEmptyString();
            return;
        }
        info.GetReturnValue().Set(
                ConvertToV8String(info.GetIsolate(), label)
        );
        canvas_native_string_destroy(label);
        return;
    }

    info.GetReturnValue().SetEmptyString();
}

void
GPUDeviceImpl::SetUncapturedError(const v8::FunctionCallbackInfo<v8::Value> &args) {
    auto *ptr = GetPointer(args.This());
    if (ptr == nullptr) {
        return;
    }
    auto isolate = args.GetIsolate();
    auto cb = args[0];
    auto callback = new JSICallback(isolate, cb.As<v8::Function>());

    canvas_native_webgpu_device_set_uncaptured_error_callback(ptr->GetGPUDevice(),
                                                              [](CanvasGPUErrorType type, char *msg,
                                                                 void *data) {

                                                                  auto cb = static_cast<JSICallback *>(data);

                                                                  v8::Isolate *isolate = cb->isolate_;
                                                                  v8::Locker locker(isolate);
                                                                  v8::Isolate::Scope isolate_scope(
                                                                          isolate);
                                                                  v8::HandleScope handle_scope(
                                                                          isolate);
                                                                  v8::Local<v8::Function> callback = cb->callback_->Get(
                                                                          isolate);
                                                                  v8::Local<v8::Context> context = callback->GetCreationContextChecked();
                                                                  v8::Context::Scope context_scope(
                                                                          context);
                                                                  v8::Local<v8::Value> typ;
                                                                  v8::Local<v8::Value> message;
                                                                  switch (type) {
                                                                      case CanvasGPUErrorType::CanvasGPUErrorTypeNone:
                                                                          typ = v8::Number::New(
                                                                                  isolate, 0);
                                                                          message = v8::Null(
                                                                                  isolate);
                                                                          break;
                                                                      case CanvasGPUErrorType::CanvasGPUErrorTypeLost:
                                                                          typ = v8::Number::New(
                                                                                  isolate, 1);
                                                                          message = v8::Null(
                                                                                  isolate);
                                                                          break;
                                                                      case CanvasGPUErrorType::CanvasGPUErrorTypeOutOfMemory:
                                                                          typ = v8::Number::New(
                                                                                  isolate, 2);
                                                                          message = v8::Null(
                                                                                  isolate);
                                                                          break;
                                                                      case CanvasGPUErrorType::CanvasGPUErrorTypeValidation:
                                                                          typ = v8::Number::New(
                                                                                  isolate, 3);
                                                                          message = ConvertToV8String(
                                                                                  isolate, msg);
                                                                          break;
                                                                      case CanvasGPUErrorType::CanvasGPUErrorTypeInternal:
                                                                          typ = v8::Number::New(
                                                                                  isolate, 4);
                                                                          message = v8::Null(
                                                                                  isolate);
                                                                          break;
                                                                  }
                                                                  v8::Local<v8::Value> args[2] = {
                                                                          typ, message
                                                                  };

                                                                  callback->Call(context,
                                                                                 context->Global(),
                                                                                 2, args);

                                                                  // todo clean up
//                                                                  delete static_cast<JSICallback *>(data);

                                                              }, callback);


}


void
GPUDeviceImpl::GetFeatures(v8::Local<v8::Name> name,
                           const v8::PropertyCallbackInfo<v8::Value> &info) {
    auto ptr = GetPointer(info.Holder());
    auto isolate = info.GetIsolate();
    if (ptr != nullptr) {
        auto context = isolate->GetCurrentContext();

        auto features = canvas_native_webgpu_device_get_features(ptr->GetGPUDevice());

        auto len = canvas_native_string_buffer_get_length(features);

        auto set = v8::Set::New(isolate);
        for (int i = 0; i < len; ++i) {
            auto item = canvas_native_string_buffer_get_value_at(features, i);
            if (item != nullptr) {
                auto keyValue = ConvertToV8String(isolate, (char *) item);
                set->Add(context, keyValue);
                canvas_native_string_destroy(item);
            }

        }
        canvas_native_string_buffer_release(features);

        info.GetReturnValue().Set(set);

        return;
    }

    info.GetReturnValue().Set(v8::Map::New(info.GetIsolate()));
}


void
GPUDeviceImpl::GetLimits(v8::Local<v8::Name> name,
                         const v8::PropertyCallbackInfo<v8::Value> &info) {
    auto ptr = GetPointer(info.Holder());
    if (ptr != nullptr) {
        auto limits = canvas_native_webgpu_device_get_limits(ptr->GetGPUDevice());

        auto ret = GPUSupportedLimitsImpl::NewInstance(info.GetIsolate(),
                                                       new GPUSupportedLimitsImpl(limits));
        info.GetReturnValue().Set(ret);
        return;
    }
    info.GetReturnValue().SetUndefined();
}


void
GPUDeviceImpl::GetQueue(v8::Local<v8::Name> name,
                        const v8::PropertyCallbackInfo<v8::Value> &info) {
    auto ptr = GetPointer(info.Holder());
    if (ptr != nullptr) {
        auto queue = canvas_native_webgpu_device_get_queue(ptr->GetGPUDevice());
        auto ret = GPUQueueImpl::NewInstance(info.GetIsolate(),
                                             new GPUQueueImpl(queue));
        info.GetReturnValue().Set(ret);
        return;
    }
    info.GetReturnValue().SetUndefined();
}


struct LostData {
    int32_t reason;
    char *message;
};

void
GPUDeviceImpl::GetLost(v8::Local<v8::Name> name,
                       const v8::PropertyCallbackInfo<v8::Value> &info) {
    auto ptr = GetPointer(info.Holder());
    auto isolate = info.GetIsolate();
    auto resolver = v8::Promise::Resolver::New(isolate->GetCurrentContext()).ToLocalChecked();
    info.GetReturnValue().Set(resolver->GetPromise());
    if (ptr != nullptr) {
        auto callback = new PromiseCallback{
                isolate,
                resolver,
                [](bool done, void *data) {
                    if (data != nullptr) {
                        auto async_data = static_cast<PromiseCallback *>(data);
                        auto func = async_data->inner_.get();
                        if (func != nullptr && func->isolate_ != nullptr) {
                            v8::Isolate *isolate = func->isolate_;
                            v8::Locker locker(isolate);
                            v8::Isolate::Scope isolate_scope(
                                    isolate);
                            v8::HandleScope handle_scope(
                                    isolate);
                            v8::Local<v8::Promise::Resolver> callback = func->callback_.Get(
                                    isolate);
                            v8::Local<v8::Context> context = callback->GetCreationContextChecked();
                            v8::Context::Scope context_scope(
                                    context);

                            auto ret = v8::Object::New(
                                    isolate);
                            LostData *lostData = nullptr;
                            if (func->data != nullptr) {
                                lostData = static_cast<LostData *>(func->data);
                            }

                            if (lostData != nullptr) {

                                if (lostData->message != nullptr) {
                                    ret->Set(context,
                                             ConvertToV8String(
                                                     isolate,
                                                     "message"),
                                             ConvertToV8String(
                                                     isolate,
                                                     lostData->message));
                                    canvas_native_string_destroy(
                                            lostData->message);
                                }

                                ret->Set(context,
                                         ConvertToV8String(
                                                 isolate,
                                                 "reason"),
                                         v8::Int32::New(isolate,
                                                        lostData->reason)).IsJust();
                            } else {
                                ret->Set(context,
                                         ConvertToV8String(
                                                 isolate,
                                                 "message"),
                                         v8::String::Empty(
                                                 isolate));
                            }

                            delete lostData;
                            callback->Resolve(context, ret);
                            delete static_cast<PromiseCallback *>(data);
                        }
                    }
                }
        };

        callback->prepare();

        canvas_native_webgpu_device_set_lost_callback(ptr->GetGPUDevice(),
                                                      [](int32_t reason, char *message,
                                                         void *data) {
                                                          if (data != nullptr) {
                                                              auto async_data = static_cast<PromiseCallback *>(data);
                                                              auto inner = async_data->inner_.get();
                                                              if (inner != nullptr) {
                                                                  inner->data = new LostData{
                                                                          reason, message
                                                                  };
                                                                  async_data->execute(true);
                                                              }
                                                          }
                                                      }, callback);
    }
}


void GPUDeviceImpl::CreateBindGroup(const v8::FunctionCallbackInfo<v8::Value> &args) {
    GPUDeviceImpl *ptr = GetPointer(args.This());
    if (ptr == nullptr) {
        return;
    }
    auto isolate = args.GetIsolate();
    auto context = isolate->GetCurrentContext();
    GPULabel label;

    auto optionsVal = args[0];

    std::vector<CanvasBindGroupEntry> entries;

    if (optionsVal->IsObject()) {
        auto options = optionsVal.As<v8::Object>();
        v8::Local<v8::Value> labelVal;
        options->Get(context, ConvertToV8String(isolate, "label")).ToLocal(&labelVal);


        label = GPULabel(isolate, labelVal);

        const CanvasGPUBindGroupLayout *layout = nullptr;

        v8::Local<v8::Value> layoutVal;
        options->Get(context, ConvertToV8String(isolate, "layout")).ToLocal(&layoutVal);

        if (!layoutVal.IsEmpty() && layoutVal->IsObject()) {
            auto layoutObj = layoutVal.As<v8::Object>();
            auto layoutImpl = GPUBindGroupLayoutImpl::GetPointer(layoutObj);
            if (layoutImpl != nullptr) {
                layout = layoutImpl->GetBindGroupLayout();
            }
        }


        v8::Local<v8::Value> entriesVal;
        options->Get(context, ConvertToV8String(isolate, "entries")).ToLocal(&entriesVal);

        std::vector<std::vector<CanvasBindGroupEntryResource>> arrays;
        entries = ParseBindGroupEntries(isolate, entriesVal, arrays);

        auto bind_group = canvas_native_webgpu_device_create_bind_group(ptr->GetGPUDevice(),
                                                                        *label,
                                                                        layout, entries.data(),
                                                                        entries.size());

        if (bind_group != nullptr) {
            auto ret = GPUBindGroupImpl::NewInstance(isolate, new GPUBindGroupImpl(bind_group));
            args.GetReturnValue().Set(ret);
            return;
        }
    }

    args.GetReturnValue().SetUndefined();
}

void GPUDeviceImpl::CreateBindGroupLayout(const v8::FunctionCallbackInfo<v8::Value> &args) {
    GPUDeviceImpl *ptr = GetPointer(args.This());
    if (ptr == nullptr) {
        return;
    }
    auto isolate = args.GetIsolate();
    auto context = isolate->GetCurrentContext();
    GPULabel label;

    auto optionsVal = args[0];

    if (optionsVal->IsObject()) {
        auto options = optionsVal.As<v8::Object>();
        v8::Local<v8::Value> labelVal;
        options->Get(context, ConvertToV8String(isolate, "label")).ToLocal(&labelVal);

        label = GPULabel(isolate, labelVal);

        v8::Local<v8::Value> entriesVal;
        options->Get(context, ConvertToV8String(isolate, "entries")).ToLocal(&entriesVal);

        std::vector<CanvasBindGroupLayoutEntry> entries = ParseBindGroupLayoutEntries(isolate,
                                                                                      entriesVal);

        auto bind_group = canvas_native_webgpu_device_create_bind_group_layout(ptr->GetGPUDevice(),
                                                                               *label,
                                                                               entries.data(),
                                                                               entries.size());

        if (bind_group != nullptr) {
            auto ret = GPUBindGroupLayoutImpl::NewInstance(isolate,
                                                           new GPUBindGroupLayoutImpl(bind_group));
            args.GetReturnValue().Set(ret);
            return;
        }
    }

    args.GetReturnValue().SetUndefined();
}

void GPUDeviceImpl::CreateBuffer(const v8::FunctionCallbackInfo<v8::Value> &args) {
    GPUDeviceImpl *ptr = GetPointer(args.This());
    if (ptr == nullptr) {
        return;
    }
    auto isolate = args.GetIsolate();
    auto context = isolate->GetCurrentContext();
    GPULabel label;
    bool mappedAtCreation = false;
    uint64_t size = 0;
    uint32_t usage = 0;

    auto optionsVal = args[0];

    if (optionsVal->IsObject()) {
        auto options = optionsVal.As<v8::Object>();
        v8::Local<v8::Value> labelVal;
        options->Get(context, ConvertToV8String(isolate, "label")).ToLocal(&labelVal);

        label = GPULabel(isolate, labelVal);
        v8::Local<v8::Value> mappedAtCreationVal;

        options->Get(context, ConvertToV8String(isolate, "mappedAtCreation")).ToLocal(
                &mappedAtCreationVal);

        if (!mappedAtCreationVal.IsEmpty()) {
            mappedAtCreation = mappedAtCreationVal->BooleanValue(isolate);
        }

        v8::Local<v8::Value> sizeVal;
        options->Get(context, ConvertToV8String(isolate, "size")).ToLocal(&sizeVal);

        if (sizeVal->IsNumber()) {
            size = (uint64_t) sizeVal->NumberValue(context).ToChecked();
        }


        v8::Local<v8::Value> usageVal;
        options->Get(context, ConvertToV8String(isolate, "usage")).ToLocal(&usageVal);

        if (usageVal->IsNumber()) {
            usage = usageVal->Uint32Value(context).ToChecked();
        }
    }

    auto buffer = canvas_native_webgpu_device_create_buffer(ptr->GetGPUDevice(), *label,
                                                            size, usage,
                                                            mappedAtCreation);

    if (buffer != nullptr) {
        auto bufImpl = new GPUBufferImpl(buffer);
        auto ret = GPUBufferImpl::NewInstance(isolate, bufImpl);
        args.GetReturnValue().Set(ret);

    } else {
        // todo return invalid buffer
        args.GetReturnValue().SetUndefined();
    }
}

void GPUDeviceImpl::CreateCommandEncoder(const v8::FunctionCallbackInfo<v8::Value> &args) {
    GPUDeviceImpl *ptr = GetPointer(args.This());
    if (ptr == nullptr) {
        return;
    }
    auto isolate = args.GetIsolate();

    auto label = GPULabel(isolate, args[0]);

    auto encoder = canvas_native_webgpu_device_create_command_encoder(ptr->GetGPUDevice(),
                                                                      *label);

    if (encoder != nullptr) {
        auto instance = new GPUCommandEncoderImpl(encoder);
        auto ret = GPUCommandEncoderImpl::NewInstance(isolate, instance);
        args.GetReturnValue().Set(ret);
        return;
    }

    args.GetReturnValue().SetUndefined();

}

namespace {

struct CanvasConstantsDeleter {
    void operator()(CanvasConstants *constants) const noexcept {
        if (constants != nullptr) {
            canvas_native_webgpu_constants_destroy(constants);
        }
    }
};

using ConstantsPtr = std::unique_ptr<CanvasConstants, CanvasConstantsDeleter>;

ConstantsPtr ParseConstantsMap(v8::Isolate *isolate, v8::Local<v8::Context> context,
                               const v8::Local<v8::Value> &constantsVal) {
    if (constantsVal.IsEmpty() || !constantsVal->IsMap()) {
        return nullptr;
    }
    auto constants = constantsVal.As<v8::Map>();
    auto keyValues = constants->AsArray();
    auto length = keyValues->Length();
    if (length == 0) {
        return nullptr;
    }
    ConstantsPtr store(canvas_native_webgpu_constants_create());
    for (uint32_t i = 0; i + 1 < length; i += 2) {
        v8::Local<v8::Value> keyVal;
        v8::Local<v8::Value> valueVal;
        if (keyValues->Get(context, i).ToLocal(&keyVal) &&
            keyValues->Get(context, i + 1).ToLocal(&valueVal) &&
            !keyVal.IsEmpty() && keyVal->IsString() &&
            !valueVal.IsEmpty() && valueVal->IsNumber()) {
            auto key = ConvertFromV8String(isolate, keyVal);
            canvas_native_webgpu_constants_insert(
                    store.get(),
                    key.c_str(),
                    valueVal.As<v8::Number>()->Value()
            );
        }
    }
    return store;
}

struct ParsedComputePipelineDescriptor {
    GPULabel label;
    CanvasGPUPipelineLayoutOrGPUAutoLayoutMode layout{
            CanvasGPUPipelineLayoutOrGPUAutoLayoutModeAuto
    };
    ConstantsPtr constants;
    std::string entry_point;
    bool has_entry_point = false;
    CanvasProgrammableStage stage{};

    ParsedComputePipelineDescriptor() = default;
    ParsedComputePipelineDescriptor(const ParsedComputePipelineDescriptor &) = delete;
    ParsedComputePipelineDescriptor &operator=(const ParsedComputePipelineDescriptor &) = delete;
};

bool ParseComputePipelineDescriptor(v8::Isolate *isolate, v8::Local<v8::Context> context,
                                    v8::Local<v8::Object> options,
                                    ParsedComputePipelineDescriptor &out) {
    v8::Local<v8::Value> labelVal;
    options->Get(context, ConvertToV8String(isolate, "label")).ToLocal(&labelVal);
    out.label = GPULabel(isolate, labelVal);

    v8::Local<v8::Value> layoutVal;
    if (options->Get(context, ConvertToV8String(isolate, "layout")).ToLocal(&layoutVal) &&
        !layoutVal.IsEmpty() && layoutVal->IsObject()) {
        auto layoutImpl = GPUPipelineLayoutImpl::GetPointer(layoutVal.As<v8::Object>());
        if (layoutImpl != nullptr) {
            out.layout.tag = CanvasGPUPipelineLayoutOrGPUAutoLayoutModeLayout;
            out.layout.layout = layoutImpl->GetPipeline();
        }
    }

    v8::Local<v8::Value> computeVal;
    if (!options->Get(context, ConvertToV8String(isolate, "compute")).ToLocal(&computeVal) ||
        computeVal.IsEmpty() || !computeVal->IsObject()) {
        return false;
    }

    auto computeObj = computeVal.As<v8::Object>();

    v8::Local<v8::Value> constantsVal;
    computeObj->Get(context, ConvertToV8String(isolate, "constants")).ToLocal(&constantsVal);
    out.constants = ParseConstantsMap(isolate, context, constantsVal);

    v8::Local<v8::Value> entryPoint;
    if (computeObj->Get(context, ConvertToV8String(isolate, "entryPoint")).ToLocal(&entryPoint) &&
        !entryPoint.IsEmpty() && entryPoint->IsString()) {
        out.entry_point = ConvertFromV8String(isolate, entryPoint);
        out.has_entry_point = true;
    }

    v8::Local<v8::Value> moduleVal;
    if (!computeObj->Get(context, ConvertToV8String(isolate, "module")).ToLocal(&moduleVal) ||
        moduleVal.IsEmpty() || !moduleVal->IsObject()) {
        return false;
    }

    auto module = GPUShaderModuleImpl::GetPointer(moduleVal.As<v8::Object>());
    if (module == nullptr) {
        return false;
    }

    out.stage = CanvasProgrammableStage{
            module->GetShaderModule(),
            out.has_entry_point ? out.entry_point.c_str() : nullptr,
            out.constants.get()
    };
    return true;
}

}

void GPUDeviceImpl::CreateComputePipeline(const v8::FunctionCallbackInfo<v8::Value> &args) {
    GPUDeviceImpl *ptr = GetPointer(args.This());
    if (ptr == nullptr) {
        return;
    }
    auto isolate = args.GetIsolate();
    auto context = isolate->GetCurrentContext();

    auto optionsVal = args[0];
    if (!optionsVal->IsObject()) {
        return;
    }

    ParsedComputePipelineDescriptor parsed;
    if (ParseComputePipelineDescriptor(isolate, context, optionsVal.As<v8::Object>(), parsed)) {
        auto pipeline = canvas_native_webgpu_device_create_compute_pipeline(
                ptr->GetGPUDevice(),
                *parsed.label,
                parsed.layout,
                &parsed.stage);

        if (pipeline != nullptr) {
            auto ret = GPUComputePipelineImpl::NewInstance(isolate,
                                                           new GPUComputePipelineImpl(pipeline));
            args.GetReturnValue().Set(ret);
            return;
        }
    }

    args.GetReturnValue().SetUndefined();
}

struct ComputePipeLineAsyncData {
    enum CanvasGPUErrorType type;
    char *errorMessage;
    const CanvasGPUComputePipeline *pipeline;

    ~ComputePipeLineAsyncData() {
        if (errorMessage != nullptr) {
            canvas_native_string_destroy(errorMessage);
            errorMessage = nullptr;
        }
    }
};

void GPUDeviceImpl::CreateComputePipelineAsync(const v8::FunctionCallbackInfo<v8::Value> &args) {
    GPUDeviceImpl *ptr = GetPointer(args.This());
    if (ptr == nullptr) {
        return;
    }
    auto isolate = args.GetIsolate();
    auto context = isolate->GetCurrentContext();

    auto optionsVal = args[0];
    auto callback = args[1];

    if (!optionsVal->IsObject() || callback.IsEmpty() || !callback->IsFunction()) {
        return;
    }

    ParsedComputePipelineDescriptor parsed;
    if (!ParseComputePipelineDescriptor(isolate, context, optionsVal.As<v8::Object>(), parsed)) {
        args.GetReturnValue().SetUndefined();
        return;
    }

    auto async_callback = new AsyncCallback(isolate, callback.As<v8::Function>(),
                                            [](bool success, void *data) {
                                                if (data != nullptr) {

                                                    auto async_data = static_cast<AsyncCallback *>(data);
                                                    auto func = async_data->inner_.get();
                                                    if (func != nullptr &&
                                                        func->isolate_ != nullptr) {
                                                        v8::Isolate *isolate = func->isolate_;
                                                        v8::Locker locker(isolate);
                                                        v8::Isolate::Scope isolate_scope(
                                                                isolate);
                                                        v8::HandleScope handle_scope(isolate);
                                                        v8::Local<v8::Function> callback = func->callback_.Get(
                                                                isolate);
                                                        v8::Local<v8::Context> context = callback->GetCreationContextChecked();
                                                        v8::Context::Scope context_scope(
                                                                context);

                                                        ComputePipeLineAsyncData *pipelineData = nullptr;
                                                        if (func->data != nullptr) {
                                                            pipelineData = static_cast<ComputePipeLineAsyncData *>(func->data);
                                                        }

                                                        if (pipelineData == nullptr) {
                                                            auto error = v8::Object::New(
                                                                    isolate);
                                                            error->Set(context,
                                                                       ConvertToV8String(
                                                                               isolate,
                                                                               "error"),
                                                                       v8::Exception::Error(
                                                                               ConvertToV8String(
                                                                                       isolate,
                                                                                       "Internal Error")));
                                                            error->Set(context,
                                                                       ConvertToV8String(
                                                                               isolate,
                                                                               "type"),
                                                                       v8::Uint32::NewFromUnsigned(
                                                                               isolate,
                                                                               (uint32_t) CanvasGPUErrorType::CanvasGPUErrorTypeInternal));


                                                            v8::Local<v8::Value> args[1] = {
                                                                    error};

                                                            callback->Call(context,
                                                                           context->Global(),
                                                                           1,
                                                                           args);
                                                            delete static_cast<AsyncCallback *>(data);

                                                            return;
                                                        }

                                                        if (pipelineData->type !=
                                                            CanvasGPUErrorType::CanvasGPUErrorTypeNone) {

                                                            auto error = v8::Object::New(
                                                                    isolate);
                                                            error->Set(context,
                                                                       ConvertToV8String(
                                                                               isolate,
                                                                               "error"),
                                                                       v8::Exception::Error(
                                                                               ConvertToV8String(
                                                                                       isolate,
                                                                                       pipelineData->errorMessage)));

                                                            error->Set(context,
                                                                       ConvertToV8String(
                                                                               isolate,
                                                                               "type"),
                                                                       v8::Uint32::NewFromUnsigned(
                                                                               isolate,
                                                                               (uint32_t) pipelineData->type));

                                                            v8::Local<v8::Value> args[1] = {
                                                                    error};

                                                            callback->Call(context,
                                                                           context->Global(),
                                                                           1,
                                                                           args);
                                                        } else {

                                                            auto ret = GPUComputePipelineImpl::NewInstance(
                                                                    isolate,
                                                                    new GPUComputePipelineImpl(
                                                                            pipelineData->pipeline));

                                                            v8::Local<v8::Value> args[2] = {
                                                                    v8::Null(isolate), ret};


                                                            callback->Call(context,
                                                                           context->Global(),
                                                                           2,
                                                                           args);
                                                        }

                                                        if (pipelineData != nullptr) {
                                                            delete pipelineData;
                                                            pipelineData = nullptr;
                                                        }

                                                        delete static_cast<AsyncCallback *>(data);
                                                    }
                                                }
                                            });
    async_callback->inner_->data = new ComputePipeLineAsyncData{
            CanvasGPUErrorType::CanvasGPUErrorTypeNone,
            nullptr,
            nullptr
    };
    async_callback->prepare();
    canvas_native_webgpu_device_create_compute_pipeline_async(ptr->GetGPUDevice(),
                                                              *parsed.label, parsed.layout,
                                                              &parsed.stage,
                                                              [](const struct CanvasGPUComputePipeline *pipeline,
                                                                 enum CanvasGPUErrorType type,
                                                                 char *message,
                                                                 void *data) {
                                                                  if (data != nullptr) {
                                                                      auto async_data = static_cast<AsyncCallback *>(data);
                                                                      auto inner = async_data->inner_.get();
                                                                      if (inner != nullptr) {
                                                                          auto pipeline_data = static_cast<ComputePipeLineAsyncData *>(inner->data);
                                                                          pipeline_data->errorMessage = message;
                                                                          pipeline_data->type = type;
                                                                          pipeline_data->pipeline = pipeline;
                                                                          async_data->execute(
                                                                                  true);
                                                                      }
                                                                  }
                                                              }, async_callback);

    args.GetReturnValue().SetUndefined();
}

void GPUDeviceImpl::CreatePipelineLayout(const v8::FunctionCallbackInfo<v8::Value> &args) {
    GPUDeviceImpl *ptr = GetPointer(args.This());
    if (ptr == nullptr) {
        return;
    }
    auto isolate = args.GetIsolate();
    auto context = isolate->GetCurrentContext();

    auto optionsVal = args[0];

    if (!optionsVal->IsObject()) {
        // should error at this point
        return;
    }
    auto options = optionsVal.As<v8::Object>();

    v8::Local<v8::Value> labelVal;
    options->Get(context, ConvertToV8String(isolate, "label")).ToLocal(&labelVal);

    auto label = GPULabel(isolate, labelVal);


    uint32_t immediateSize = 0;
    v8::Local<v8::Value> immediateSizeVal;
    if (options->Get(context, ConvertToV8String(isolate, "immediateSize")).ToLocal(&immediateSizeVal) &&
        immediateSizeVal->IsNumber()) {
        immediateSize = immediateSizeVal->Uint32Value(context).FromMaybe(0);
    }

    std::vector<const CanvasGPUBindGroupLayout *> group_layouts;

    v8::Local<v8::Value> groupLayoutsVal;
    options->Get(context, ConvertToV8String(isolate, "bindGroupLayouts")).ToLocal(&groupLayoutsVal);

    if (!groupLayoutsVal.IsEmpty() && groupLayoutsVal->IsArray()) {
        auto groupLayoutsArray = groupLayoutsVal.As<v8::Array>();
        auto len = groupLayoutsArray->Length();
        for (int i = 0; i < len; i++) {
            v8::Local<v8::Value> groupVal;
            groupLayoutsArray->Get(context, i).ToLocal(&groupVal);
            if (GetNativeType(groupVal) == NativeType::GPUBindGroupLayout) {
                auto layout = GPUBindGroupLayoutImpl::GetPointer(groupVal.As<v8::Object>());
                if (layout != nullptr) {
                    group_layouts.push_back(layout->GetBindGroupLayout());
                }
            }
        }

        auto layout = canvas_native_webgpu_device_create_pipeline_layout(ptr->GetGPUDevice(),
                                                                         *label,
                                                                         group_layouts.data(),
                                                                         group_layouts.size(),
                                                                         immediateSize);

        if (layout != nullptr) {
            auto ret = GPUPipelineLayoutImpl::NewInstance(isolate,
                                                          new GPUPipelineLayoutImpl(layout));
            args.GetReturnValue().Set(ret);
            return;
        }
    }


    args.GetReturnValue().SetUndefined();
}

void GPUDeviceImpl::CreateQuerySet(const v8::FunctionCallbackInfo<v8::Value> &args) {
    GPUDeviceImpl *ptr = GetPointer(args.This());
    if (ptr == nullptr) {
        return;
    }
    auto isolate = args.GetIsolate();
    auto context = isolate->GetCurrentContext();

    auto optionsVal = args[0];

    if (!optionsVal->IsObject()) {
        // should error at this point
        return;
    }
    auto options = optionsVal.As<v8::Object>();

    v8::Local<v8::Value> labelVal;
    options->Get(context, ConvertToV8String(isolate, "label")).ToLocal(&labelVal);

    auto label = GPULabel(isolate, labelVal);
    v8::Local<v8::Value> typeVal;
    options->Get(context, ConvertToV8String(isolate, "type")).ToLocal(&typeVal);


    v8::Local<v8::Value> countVal;
    options->Get(context, ConvertToV8String(isolate, "count")).ToLocal(&countVal);

    auto typeStr = ConvertFromV8String(isolate, typeVal);

    const CanvasGPUQuerySet *query_set = nullptr;
    if (typeStr == "occlusion") {
        query_set = canvas_native_webgpu_device_create_query_set(ptr->GetGPUDevice(), *label,
                                                                 CanvasQueryTypeOcclusion,
                                                                 countVal->Uint32Value(
                                                                         context).FromJust());
    } else if (typeStr == "timestamp") {
        query_set = canvas_native_webgpu_device_create_query_set(ptr->GetGPUDevice(), *label,
                                                                 CanvasQueryTypeTimestamp,
                                                                 countVal->Uint32Value(
                                                                         context).FromJust());
    } else {
        // todo throw
    }


    if (query_set != nullptr) {
        auto ret = GPUQuerySetImpl::NewInstance(isolate, new GPUQuerySetImpl(query_set));
        args.GetReturnValue().Set(ret);
        return;
    }

    args.GetReturnValue().SetUndefined();

}

void GPUDeviceImpl::CreateBlas(const v8::FunctionCallbackInfo<v8::Value> &args) {
    auto ptr = GetPointer(args.This());
    if (ptr == nullptr) {
        args.GetReturnValue().SetUndefined();
        return;
    }
    GPUBlasImpl::Create(args, ptr->GetGPUDevice());
}

void GPUDeviceImpl::CreateTlas(const v8::FunctionCallbackInfo<v8::Value> &args) {
    auto ptr = GetPointer(args.This());
    if (ptr == nullptr) {
        args.GetReturnValue().SetUndefined();
        return;
    }
    GPUTlasImpl::Create(args, ptr->GetGPUDevice());
}

void GPUDeviceImpl::CreateRenderBundleEncoder(const v8::FunctionCallbackInfo<v8::Value> &args) {
    GPUDeviceImpl *ptr = GetPointer(args.This());
    if (ptr == nullptr) {
        return;
    }
    auto isolate = args.GetIsolate();
    auto context = isolate->GetCurrentContext();

    auto optionsVal = args[0];

    if (!optionsVal->IsObject()) {
        // should error at this point
        return;
    }
    auto options = optionsVal.As<v8::Object>();

    v8::Local<v8::Value> labelVal;
    options->Get(context, ConvertToV8String(isolate, "label")).ToLocal(&labelVal);

    auto label = GPULabel(isolate, labelVal);

    std::vector<CanvasGPUTextureFormat> colorFormats;

    v8::Local<v8::Value> colorFormatsVal;
    options->Get(context, ConvertToV8String(isolate, "colorFormats")).ToLocal(&colorFormatsVal);

    if (!colorFormatsVal.IsEmpty() && colorFormatsVal->IsArray()) {
        auto colorFormatsArray = colorFormatsVal.As<v8::Array>();
        auto len = colorFormatsArray->Length();
        for (int i = 0; i < len; i++) {
            v8::Local<v8::Value> formatVal;
            colorFormatsArray->Get(context, i).ToLocal(&formatVal);
            if (!formatVal.IsEmpty() && formatVal->IsString()) {
                auto formatStr = ConvertFromV8String(isolate, formatVal);
                auto format = canvas_native_webgpu_enum_string_to_gpu_texture(formatStr.c_str());
                if (format.tag == CanvasOptionalGPUTextureFormatSome) {
                    colorFormats.push_back(format.some);
                }
            }

        }
    }


    auto depthStencilFormat = CanvasOptionalGPUTextureFormat{
            CanvasOptionalGPUTextureFormatNone
    };

    v8::Local<v8::Value> depthStencilFormatVal;
    options->Get(context, ConvertToV8String(isolate, "depthStencilFormat")).ToLocal(
            &depthStencilFormatVal);

    if (!depthStencilFormatVal.IsEmpty() && depthStencilFormatVal->IsString()) {
        auto depthStencilFormatStr = ConvertFromV8String(isolate, depthStencilFormatVal);
        depthStencilFormat = canvas_native_webgpu_enum_string_to_gpu_texture(
                depthStencilFormatStr.c_str());
    }

    uint32_t sampleCount = 1;
    v8::Local<v8::Value> sampleCountVal;
    if (options->Get(context, ConvertToV8String(isolate, "sampleCount")).ToLocal(&sampleCountVal) &&
        sampleCountVal->IsUint32()) {
        sampleCount = sampleCountVal->Uint32Value(context).FromJust();
    }

    bool depthReadOnly = false;
    v8::Local<v8::Value> depthReadOnlyVal;
    if (options->Get(context, ConvertToV8String(isolate, "depthReadOnly")).ToLocal(&depthReadOnlyVal)) {
        depthReadOnly = depthReadOnlyVal->BooleanValue(isolate);
    }

    bool stencilReadOnly = false;
    v8::Local<v8::Value> stencilReadOnlyVal;
    if (options->Get(context, ConvertToV8String(isolate, "stencilReadOnly")).ToLocal(&stencilReadOnlyVal)) {
        stencilReadOnly = stencilReadOnlyVal->BooleanValue(isolate);
    }

    CanvasCreateRenderBundleEncoderDescriptor descriptor{
            *label,
            colorFormats.data(),
            colorFormats.size(),
            depthStencilFormat,
            sampleCount,
            depthReadOnly,
            stencilReadOnly
    };


    auto encoder = canvas_native_webgpu_device_create_render_bundle_encoder(ptr->GetGPUDevice(),
                                                                            &descriptor);

    if (encoder != nullptr) {
        auto ret = GPURenderBundleEncoderImpl::NewInstance(isolate,
                                                           new GPURenderBundleEncoderImpl(encoder));
        args.GetReturnValue().Set(ret);
        return;
    }

    args.GetReturnValue().SetUndefined();
}

struct RenderPipeLineAsyncData {
    enum CanvasGPUErrorType type;
    char *errorMessage;
    const CanvasGPURenderPipeline *pipeline;

    ~RenderPipeLineAsyncData() {
        if (errorMessage != nullptr) {
            canvas_native_string_destroy(errorMessage);
            errorMessage = nullptr;
        }
    }
};

namespace {

struct ParsedRenderPipelineDescriptor {
    GPULabel label;
    CanvasDepthStencilState depth_stencil{};
    CanvasFragmentState fragment{};
    std::vector<CanvasColorTargetState> targets;
    ConstantsPtr fragment_constants;
    std::string fragment_entry_point;
    bool has_fragment_entry_point = false;
    CanvasMultisampleState multisample{};
    CanvasPrimitiveState primitive{};
    CanvasVertexState vertex{};
    ConstantsPtr vertex_constants;
    std::vector<CanvasVertexBufferLayout> buffer_layouts;
    std::vector<std::vector<CanvasVertexAttribute>> attributes;
    std::string vertex_entry_point;
    bool has_vertex_entry_point = false;
    CanvasCreateRenderPipelineDescriptor descriptor{};

    ParsedRenderPipelineDescriptor() = default;
    ParsedRenderPipelineDescriptor(const ParsedRenderPipelineDescriptor &) = delete;
    ParsedRenderPipelineDescriptor &operator=(const ParsedRenderPipelineDescriptor &) = delete;
};

void ParseStencilFace(v8::Isolate *isolate, v8::Local<v8::Context> context,
                      v8::Local<v8::Object> faceObj, CanvasStencilFaceState &face) {
    v8::Local<v8::Value> compareVal;
    faceObj->Get(context, ConvertToV8String(isolate, "compare")).ToLocal(&compareVal);
    face.compare = ParseCompareFunction(isolate, compareVal, face.compare);

    v8::Local<v8::Value> depthFailOpVal;
    faceObj->Get(context, ConvertToV8String(isolate, "depthFailOp")).ToLocal(&depthFailOpVal);
    face.depth_fail_op = ParseStencilOperation(isolate, depthFailOpVal, face.depth_fail_op);

    v8::Local<v8::Value> failOpVal;
    faceObj->Get(context, ConvertToV8String(isolate, "failOp")).ToLocal(&failOpVal);
    face.fail_op = ParseStencilOperation(isolate, failOpVal, face.fail_op);

    v8::Local<v8::Value> passOpVal;
    faceObj->Get(context, ConvertToV8String(isolate, "passOp")).ToLocal(&passOpVal);
    face.pass_op = ParseStencilOperation(isolate, passOpVal, face.pass_op);
}

CanvasBlendComponent ParseBlendComponent(v8::Isolate *isolate, v8::Local<v8::Context> context,
                                         v8::Local<v8::Object> compObj) {
    v8::Local<v8::Value> srcFactorVal;
    compObj->Get(context, ConvertToV8String(isolate, "srcFactor")).ToLocal(&srcFactorVal);
    auto srcFactor = ParseBlendFactor(isolate, srcFactorVal, CanvasBlendFactorZero);

    v8::Local<v8::Value> dstFactorVal;
    compObj->Get(context, ConvertToV8String(isolate, "dstFactor")).ToLocal(&dstFactorVal);
    auto dstFactor = ParseBlendFactor(isolate, dstFactorVal, CanvasBlendFactorZero);

    v8::Local<v8::Value> operationVal;
    compObj->Get(context, ConvertToV8String(isolate, "operation")).ToLocal(&operationVal);
    auto operation = ParseBlendOperation(isolate, operationVal, CanvasBlendOperationAdd);

    return CanvasBlendComponent{srcFactor, dstFactor, operation};
}

bool ParseRenderPipelineDescriptor(v8::Isolate *isolate, v8::Local<v8::Context> context,
                                   v8::Local<v8::Object> options,
                                   ParsedRenderPipelineDescriptor &out) {
    out.descriptor.label = nullptr;

    v8::Local<v8::Value> stencilValue;
    if (options->Get(context, ConvertToV8String(isolate, "depthStencil")).ToLocal(&stencilValue) &&
        !stencilValue.IsEmpty() && stencilValue->IsObject()) {
        auto stencilObj = stencilValue.As<v8::Object>();
        auto &stencil = out.depth_stencil;
        stencil.depth_bias = 0;
        stencil.depth_bias_clamp = 0;
        stencil.depth_bias_slope_scale = 0;
        stencil.stencil_read_mask = 0xFFFFFFFF;
        stencil.stencil_write_mask = 0xFFFFFFFF;
        stencil.stencil_front = CanvasStencilFaceState{
                CanvasCompareFunctionAlways,
                CanvasStencilOperationKeep,
                CanvasStencilOperationKeep,
                CanvasStencilOperationKeep
        };
        stencil.stencil_back = CanvasStencilFaceState{
                CanvasCompareFunctionAlways,
                CanvasStencilOperationKeep,
                CanvasStencilOperationKeep,
                CanvasStencilOperationKeep
        };

        v8::Local<v8::Value> formatValue;
        stencilObj->Get(context, ConvertToV8String(isolate, "format")).ToLocal(&formatValue);
        if (!formatValue.IsEmpty() && formatValue->IsString()) {
            auto val = ConvertFromV8String(isolate, formatValue);
            auto format = canvas_native_webgpu_enum_string_to_gpu_texture(val.c_str());
            if (format.tag == CanvasOptionalGPUTextureFormatSome) {
                stencil.format = format.some;
            }
        }

        v8::Local<v8::Value> depthBiasVal;
        if (stencilObj->Get(context, ConvertToV8String(isolate, "depthBias")).ToLocal(&depthBiasVal) &&
            !depthBiasVal.IsEmpty() && depthBiasVal->IsInt32()) {
            stencil.depth_bias = depthBiasVal->Int32Value(context).FromJust();
        }

        v8::Local<v8::Value> depthBiasClampVal;
        if (stencilObj->Get(context, ConvertToV8String(isolate, "depthBiasClamp")).ToLocal(&depthBiasClampVal) &&
            !depthBiasClampVal.IsEmpty() && depthBiasClampVal->IsNumber()) {
            stencil.depth_bias_clamp = static_cast<float>(depthBiasClampVal->NumberValue(context).FromJust());
        }

        v8::Local<v8::Value> depthBiasSlopeScaleVal;
        if (stencilObj->Get(context, ConvertToV8String(isolate, "depthBiasSlopeScale")).ToLocal(&depthBiasSlopeScaleVal) &&
            !depthBiasSlopeScaleVal.IsEmpty() && depthBiasSlopeScaleVal->IsNumber()) {
            stencil.depth_bias_slope_scale = static_cast<float>(depthBiasSlopeScaleVal->NumberValue(context).FromJust());
        }

        v8::Local<v8::Value> depthCompareVal;
        stencilObj->Get(context, ConvertToV8String(isolate, "depthCompare")).ToLocal(&depthCompareVal);
        auto depthCompareStr = ConvertFromV8String(isolate, depthCompareVal);
        CanvasOptionalCompareFunction depthCompare{CanvasOptionalCompareFunctionNone};
        if (depthCompareStr == "never") {
            depthCompare = {CanvasOptionalCompareFunctionSome, CanvasCompareFunctionNever};
        } else if (depthCompareStr == "less") {
            depthCompare = {CanvasOptionalCompareFunctionSome, CanvasCompareFunctionLess};
        } else if (depthCompareStr == "equal") {
            depthCompare = {CanvasOptionalCompareFunctionSome, CanvasCompareFunctionEqual};
        } else if (depthCompareStr == "less-equal") {
            depthCompare = {CanvasOptionalCompareFunctionSome, CanvasCompareFunctionLessEqual};
        } else if (depthCompareStr == "greater") {
            depthCompare = {CanvasOptionalCompareFunctionSome, CanvasCompareFunctionGreater};
        } else if (depthCompareStr == "not-equal") {
            depthCompare = {CanvasOptionalCompareFunctionSome, CanvasCompareFunctionNotEqual};
        } else if (depthCompareStr == "greater-equal") {
            depthCompare = {CanvasOptionalCompareFunctionSome, CanvasCompareFunctionGreaterEqual};
        } else if (depthCompareStr == "always") {
            depthCompare = {CanvasOptionalCompareFunctionSome, CanvasCompareFunctionAlways};
        }
        stencil.depth_compare = depthCompare;

        v8::Local<v8::Value> depthWriteValue;
        CanvasOptionalBool depthWriteEnabled{CanvasOptionalBoolNone};
        if (stencilObj->Get(context, ConvertToV8String(isolate, "depthWriteEnabled")).ToLocal(&depthWriteValue) &&
            !depthWriteValue.IsEmpty() && !depthWriteValue->IsUndefined()) {
            depthWriteEnabled.tag = CanvasOptionalBoolSome;
            depthWriteEnabled.some = depthWriteValue->BooleanValue(isolate);
        }
        stencil.depth_write_enabled = depthWriteEnabled;

        v8::Local<v8::Value> stencilBackVal;
        if (stencilObj->Get(context, ConvertToV8String(isolate, "stencilBack")).ToLocal(&stencilBackVal) &&
            !stencilBackVal.IsEmpty() && stencilBackVal->IsObject()) {
            ParseStencilFace(isolate, context, stencilBackVal.As<v8::Object>(), stencil.stencil_back);
        }

        v8::Local<v8::Value> stencilFrontVal;
        if (stencilObj->Get(context, ConvertToV8String(isolate, "stencilFront")).ToLocal(&stencilFrontVal) &&
            !stencilFrontVal.IsEmpty() && stencilFrontVal->IsObject()) {
            ParseStencilFace(isolate, context, stencilFrontVal.As<v8::Object>(), stencil.stencil_front);
        }

        v8::Local<v8::Value> stencilReadMaskVal;
        if (stencilObj->Get(context, ConvertToV8String(isolate, "stencilReadMask")).ToLocal(&stencilReadMaskVal) &&
            !stencilReadMaskVal.IsEmpty() && stencilReadMaskVal->IsUint32()) {
            stencil.stencil_read_mask = stencilReadMaskVal->Uint32Value(context).FromJust();
        }

        v8::Local<v8::Value> stencilWriteMaskVal;
        if (stencilObj->Get(context, ConvertToV8String(isolate, "stencilWriteMask")).ToLocal(&stencilWriteMaskVal) &&
            !stencilWriteMaskVal.IsEmpty() && stencilWriteMaskVal->IsUint32()) {
            stencil.stencil_write_mask = stencilWriteMaskVal->Uint32Value(context).FromJust();
        }

        out.descriptor.depth_stencil = &out.depth_stencil;
    }

    v8::Local<v8::Value> fragmentValue;
    if (options->Get(context, ConvertToV8String(isolate, "fragment")).ToLocal(&fragmentValue) &&
        !fragmentValue.IsEmpty() && fragmentValue->IsObject()) {
        auto fragmentValueObj = fragmentValue.As<v8::Object>();
        auto &fragment = out.fragment;
        fragment.entry_point = nullptr;

        v8::Local<v8::Value> targetsVal;
        if (fragmentValueObj->Get(context, ConvertToV8String(isolate, "targets")).ToLocal(&targetsVal) &&
            !targetsVal.IsEmpty() && targetsVal->IsArray()) {
            auto targetsArray = targetsVal.As<v8::Array>();
            auto len = targetsArray->Length();
            out.targets.reserve(len);

            for (uint32_t i = 0; i < len; i++) {
                v8::Local<v8::Value> stateVal;
                if (!targetsArray->Get(context, i).ToLocal(&stateVal) ||
                    stateVal.IsEmpty() || !stateVal->IsObject()) {
                    return false;
                }
                auto state = stateVal.As<v8::Object>();

                v8::Local<v8::Value> formatVal;
                state->Get(context, ConvertToV8String(isolate, "format")).ToLocal(&formatVal);
                auto formatStr = ConvertFromV8String(isolate, formatVal);
                auto formatResult = canvas_native_webgpu_enum_string_to_gpu_texture(formatStr.c_str());

                if (formatResult.tag == CanvasOptionalGPUTextureFormatNone) {
                    return false;
                }

                CanvasGPUTextureFormat format{formatResult.some.tag};

                uint32_t writeMask = 0xF;
                v8::Local<v8::Value> writeMaskVal;
                if (state->Get(context, ConvertToV8String(isolate, "writeMask")).ToLocal(&writeMaskVal) &&
                    !writeMaskVal.IsEmpty() && writeMaskVal->IsUint32()) {
                    writeMask = writeMaskVal->Uint32Value(context).FromJust();
                }

                CanvasOptionalBlendState blend{CanvasOptionalBlendStateNone};
                v8::Local<v8::Value> blendVal;
                if (state->Get(context, ConvertToV8String(isolate, "blend")).ToLocal(&blendVal) &&
                    !blendVal.IsEmpty() && blendVal->IsObject()) {
                    auto blendObj = blendVal.As<v8::Object>();
                    CanvasBlendComponent alpha_val{CanvasBlendFactorZero, CanvasBlendFactorZero, CanvasBlendOperationAdd};
                    CanvasBlendComponent color_val{CanvasBlendFactorZero, CanvasBlendFactorZero, CanvasBlendOperationAdd};

                    v8::Local<v8::Value> alphaVal;
                    if (blendObj->Get(context, ConvertToV8String(isolate, "alpha")).ToLocal(&alphaVal) &&
                        !alphaVal.IsEmpty() && alphaVal->IsObject()) {
                        alpha_val = ParseBlendComponent(isolate, context, alphaVal.As<v8::Object>());
                    }

                    v8::Local<v8::Value> colorVal;
                    if (blendObj->Get(context, ConvertToV8String(isolate, "color")).ToLocal(&colorVal) &&
                        !colorVal.IsEmpty() && colorVal->IsObject()) {
                        color_val = ParseBlendComponent(isolate, context, colorVal.As<v8::Object>());
                    }

                    blend = CanvasOptionalBlendState{
                            CanvasOptionalBlendStateSome,
                            CanvasBlendState{color_val, alpha_val}
                    };
                }

                out.targets.push_back(CanvasColorTargetState{format, blend, writeMask});
            }

            if (!out.targets.empty()) {
                fragment.targets = out.targets.data();
                fragment.targets_size = out.targets.size();
            }
        }

        v8::Local<v8::Value> constantsVal;
        fragmentValueObj->Get(context, ConvertToV8String(isolate, "constants")).ToLocal(&constantsVal);
        out.fragment_constants = ParseConstantsMap(isolate, context, constantsVal);
        fragment.constants = out.fragment_constants.get();

        v8::Local<v8::Value> entryPoint;
        if (fragmentValueObj->Get(context, ConvertToV8String(isolate, "entryPoint")).ToLocal(&entryPoint) &&
            !entryPoint.IsEmpty() && entryPoint->IsString()) {
            out.fragment_entry_point = ConvertFromV8String(isolate, entryPoint);
            out.has_fragment_entry_point = true;
            fragment.entry_point = out.fragment_entry_point.c_str();
        }

        v8::Local<v8::Value> moduleVal;
        if (!fragmentValueObj->Get(context, ConvertToV8String(isolate, "module")).ToLocal(&moduleVal) ||
            moduleVal.IsEmpty() || !moduleVal->IsObject()) {
            return false;
        }
        auto module = GPUShaderModuleImpl::GetPointer(moduleVal.As<v8::Object>());
        if (module == nullptr) {
            return false;
        }
        fragment.module = module->GetShaderModule();
        out.descriptor.fragment = &out.fragment;
    }

    v8::Local<v8::Value> labelVal;
    options->Get(context, ConvertToV8String(isolate, "label")).ToLocal(&labelVal);
    out.label = GPULabel(isolate, labelVal);
    out.descriptor.label = *out.label;

    v8::Local<v8::Value> layoutVal;
    options->Get(context, ConvertToV8String(isolate, "layout")).ToLocal(&layoutVal);
    CanvasGPUPipelineLayoutOrGPUAutoLayoutMode layout{CanvasGPUPipelineLayoutOrGPUAutoLayoutModeAuto};
    if (!layoutVal.IsEmpty() && !layoutVal->IsString() && !layoutVal->IsNullOrUndefined() &&
        layoutVal->IsObject()) {
        auto pipeline = GPUPipelineLayoutImpl::GetPointer(layoutVal.As<v8::Object>());
        if (pipeline != nullptr) {
            layout.tag = CanvasGPUPipelineLayoutOrGPUAutoLayoutModeLayout;
            layout.layout = pipeline->GetPipeline();
        }
    }
    out.descriptor.layout = layout;

    v8::Local<v8::Value> multisampleValue;
    if (options->Get(context, ConvertToV8String(isolate, "multisample")).ToLocal(&multisampleValue) &&
        !multisampleValue.IsEmpty() && multisampleValue->IsObject()) {
        auto multisampleObj = multisampleValue.As<v8::Object>();
        auto &multisample = out.multisample;
        multisample.alpha_to_coverage_enabled = false;
        multisample.count = 1;
        multisample.mask = 0xFFFFFFFF;

        v8::Local<v8::Value> alphaToCoverageEnabled;
        if (multisampleObj->Get(context, ConvertToV8String(isolate, "alphaToCoverageEnabled")).ToLocal(&alphaToCoverageEnabled) &&
            !alphaToCoverageEnabled.IsEmpty() && alphaToCoverageEnabled->IsBoolean()) {
            multisample.alpha_to_coverage_enabled = alphaToCoverageEnabled->BooleanValue(isolate);
        }

        v8::Local<v8::Value> count;
        if (multisampleObj->Get(context, ConvertToV8String(isolate, "count")).ToLocal(&count) &&
            !count.IsEmpty() && count->IsUint32()) {
            multisample.count = count.As<v8::Uint32>()->Value();
        }

        v8::Local<v8::Value> mask;
        if (multisampleObj->Get(context, ConvertToV8String(isolate, "mask")).ToLocal(&mask) &&
            !mask.IsEmpty() && mask->IsNumber()) {
            multisample.mask = static_cast<uint64_t>(mask.As<v8::Number>()->Value());
        }

        out.descriptor.multisample = &out.multisample;
    }

    v8::Local<v8::Value> primitiveValue;
    if (options->Get(context, ConvertToV8String(isolate, "primitive")).ToLocal(&primitiveValue) &&
        !primitiveValue.IsEmpty() && primitiveValue->IsObject()) {
        auto primitiveObj = primitiveValue.As<v8::Object>();
        auto &primitive = out.primitive;
        primitive.cull_mode = CanvasCullMode::CanvasCullModeNone;
        primitive.front_face = CanvasFrontFaceCcw;
        primitive.strip_index_format = CanvasOptionalIndexFormat{CanvasOptionalIndexFormatNone};
        primitive.topology = CanvasOptionalPrimitiveTopology{CanvasOptionalPrimitiveTopologyNone};
        primitive.unclipped_depth = false;

        v8::Local<v8::Value> cullModeValue;
        if (primitiveObj->Get(context, ConvertToV8String(isolate, "cullMode")).ToLocal(&cullModeValue) &&
            !cullModeValue.IsEmpty()) {
            if (cullModeValue->IsUint32()) {
                switch (cullModeValue.As<v8::Uint32>()->Value()) {
                    case 0: primitive.cull_mode = CanvasCullMode::CanvasCullModeNone; break;
                    case 1: primitive.cull_mode = CanvasCullMode::CanvasCullModeFront; break;
                    case 2: primitive.cull_mode = CanvasCullMode::CanvasCullModeBack; break;
                    default: break;
                }
            } else if (cullModeValue->IsString()) {
                auto cullMode = ConvertFromV8String(isolate, cullModeValue);
                if (cullMode == "none") primitive.cull_mode = CanvasCullMode::CanvasCullModeNone;
                else if (cullMode == "front") primitive.cull_mode = CanvasCullMode::CanvasCullModeFront;
                else if (cullMode == "back") primitive.cull_mode = CanvasCullMode::CanvasCullModeBack;
            }
        }

        v8::Local<v8::Value> frontFaceValue;
        if (primitiveObj->Get(context, ConvertToV8String(isolate, "frontFace")).ToLocal(&frontFaceValue) &&
            !frontFaceValue.IsEmpty()) {
            if (frontFaceValue->IsUint32()) {
                switch (frontFaceValue.As<v8::Uint32>()->Value()) {
                    case 0: primitive.front_face = CanvasFrontFace::CanvasFrontFaceCcw; break;
                    case 1: primitive.front_face = CanvasFrontFace::CanvasFrontFaceCw; break;
                    default: break;
                }
            } else if (frontFaceValue->IsString()) {
                auto frontFace = ConvertFromV8String(isolate, frontFaceValue);
                if (frontFace == "ccw") primitive.front_face = CanvasFrontFace::CanvasFrontFaceCcw;
                else if (frontFace == "cw") primitive.front_face = CanvasFrontFace::CanvasFrontFaceCw;
            }
        }

        v8::Local<v8::Value> stripIndexFormatValue;
        if (primitiveObj->Get(context, ConvertToV8String(isolate, "stripIndexFormat")).ToLocal(&stripIndexFormatValue) &&
            !stripIndexFormatValue.IsEmpty()) {
            if (stripIndexFormatValue->IsUint32()) {
                switch (stripIndexFormatValue.As<v8::Uint32>()->Value()) {
                    case 0:
                        primitive.strip_index_format = {CanvasOptionalIndexFormatSome, CanvasIndexFormat::CanvasIndexFormatUint16};
                        break;
                    case 1:
                        primitive.strip_index_format = {CanvasOptionalIndexFormatSome, CanvasIndexFormat::CanvasIndexFormatUint32};
                        break;
                    default: break;
                }
            } else if (stripIndexFormatValue->IsString()) {
                auto stripIndexFormat = ConvertFromV8String(isolate, stripIndexFormatValue);
                if (stripIndexFormat == "uint16") {
                    primitive.strip_index_format = {CanvasOptionalIndexFormatSome, CanvasIndexFormat::CanvasIndexFormatUint16};
                } else if (stripIndexFormat == "uint32") {
                    primitive.strip_index_format = {CanvasOptionalIndexFormatSome, CanvasIndexFormat::CanvasIndexFormatUint32};
                }
            }
        }

        v8::Local<v8::Value> topologyValue;
        if (primitiveObj->Get(context, ConvertToV8String(isolate, "topology")).ToLocal(&topologyValue) &&
            !topologyValue.IsEmpty()) {
            if (topologyValue->IsUint32()) {
                switch (topologyValue.As<v8::Uint32>()->Value()) {
                    case 0:
                        primitive.topology = {CanvasOptionalPrimitiveTopologySome, CanvasPrimitiveTopology::CanvasPrimitiveTopologyPointList};
                        break;
                    case 1:
                        primitive.topology = {CanvasOptionalPrimitiveTopologySome, CanvasPrimitiveTopology::CanvasPrimitiveTopologyLineList};
                        break;
                    case 2:
                        primitive.topology = {CanvasOptionalPrimitiveTopologySome, CanvasPrimitiveTopology::CanvasPrimitiveTopologyLineStrip};
                        break;
                    case 3:
                        primitive.topology = {CanvasOptionalPrimitiveTopologySome, CanvasPrimitiveTopology::CanvasPrimitiveTopologyTriangleList};
                        break;
                    case 4:
                        primitive.topology = {CanvasOptionalPrimitiveTopologySome, CanvasPrimitiveTopology::CanvasPrimitiveTopologyTriangleStrip};
                        break;
                    default: break;
                }
            } else if (topologyValue->IsString()) {
                auto topology = ConvertFromV8String(isolate, topologyValue);
                if (topology == "line-list") {
                    primitive.topology = {CanvasOptionalPrimitiveTopologySome, CanvasPrimitiveTopology::CanvasPrimitiveTopologyLineList};
                } else if (topology == "line-strip") {
                    primitive.topology = {CanvasOptionalPrimitiveTopologySome, CanvasPrimitiveTopology::CanvasPrimitiveTopologyLineStrip};
                } else if (topology == "point-list") {
                    primitive.topology = {CanvasOptionalPrimitiveTopologySome, CanvasPrimitiveTopology::CanvasPrimitiveTopologyPointList};
                } else if (topology == "triangle-list") {
                    primitive.topology = {CanvasOptionalPrimitiveTopologySome, CanvasPrimitiveTopology::CanvasPrimitiveTopologyTriangleList};
                } else if (topology == "triangle-strip") {
                    primitive.topology = {CanvasOptionalPrimitiveTopologySome, CanvasPrimitiveTopology::CanvasPrimitiveTopologyTriangleStrip};
                }
            }
        }

        v8::Local<v8::Value> unclippedDepthValue;
        if (primitiveObj->Get(context, ConvertToV8String(isolate, "unclippedDepth")).ToLocal(&unclippedDepthValue) &&
            !unclippedDepthValue.IsEmpty() && unclippedDepthValue->IsBoolean()) {
            primitive.unclipped_depth = unclippedDepthValue->BooleanValue(isolate);
        }

        out.descriptor.primitive = &out.primitive;
    }

    v8::Local<v8::Value> vertexValue;
    if (options->Get(context, ConvertToV8String(isolate, "vertex")).ToLocal(&vertexValue) &&
        !vertexValue.IsEmpty() && vertexValue->IsObject()) {
        auto vertexObj = vertexValue.As<v8::Object>();
        auto &vertex = out.vertex;
        vertex.entry_point = nullptr;

        v8::Local<v8::Value> moduleVal;
        if (!vertexObj->Get(context, ConvertToV8String(isolate, "module")).ToLocal(&moduleVal) ||
            moduleVal.IsEmpty() || !moduleVal->IsObject()) {
            return false;
        }
        auto module = GPUShaderModuleImpl::GetPointer(moduleVal.As<v8::Object>());
        if (module == nullptr) {
            return false;
        }
        vertex.module = module->GetShaderModule();

        v8::Local<v8::Value> constantsVal;
        vertexObj->Get(context, ConvertToV8String(isolate, "constants")).ToLocal(&constantsVal);
        out.vertex_constants = ParseConstantsMap(isolate, context, constantsVal);
        vertex.constants = out.vertex_constants.get();

        v8::Local<v8::Value> buffersVal;
        if (vertexObj->Get(context, ConvertToV8String(isolate, "buffers")).ToLocal(&buffersVal) &&
            !buffersVal.IsEmpty() && buffersVal->IsArray()) {
            auto buffers = buffersVal.As<v8::Array>();
            auto len = buffers->Length();
            out.attributes.reserve(len);
            out.buffer_layouts.reserve(len);

            for (uint32_t i = 0; i < len; i++) {
                v8::Local<v8::Value> bufferVal;
                if (!buffers->Get(context, i).ToLocal(&bufferVal) ||
                    bufferVal.IsEmpty() || !bufferVal->IsObject()) {
                    continue;
                }
                auto buffer = bufferVal.As<v8::Object>();

                uint64_t stride = 0;
                v8::Local<v8::Value> arrayStride;
                if (buffer->Get(context, ConvertToV8String(isolate, "arrayStride")).ToLocal(&arrayStride) &&
                    !arrayStride.IsEmpty() && arrayStride->IsNumber()) {
                    stride = static_cast<uint64_t>(arrayStride.As<v8::Number>()->Value());
                }

                out.attributes.emplace_back();
                auto &attrs = out.attributes.back();

                v8::Local<v8::Value> attributesValue;
                if (buffer->Get(context, ConvertToV8String(isolate, "attributes")).ToLocal(&attributesValue) &&
                    !attributesValue.IsEmpty() && attributesValue->IsArray()) {
                    auto attributes_array = attributesValue.As<v8::Array>();
                    auto attributes_len = attributes_array->Length();
                    attrs.reserve(attributes_len);

                    for (uint32_t j = 0; j < attributes_len; j++) {
                        v8::Local<v8::Value> attrVal;
                        if (!attributes_array->Get(context, j).ToLocal(&attrVal) ||
                            attrVal.IsEmpty() || !attrVal->IsObject()) {
                            continue;
                        }
                        auto attr = attrVal.As<v8::Object>();

                        uint32_t format = 0;
                        v8::Local<v8::Value> formatVal;
                        if (attr->Get(context, ConvertToV8String(isolate, "format")).ToLocal(&formatVal) &&
                            !formatVal.IsEmpty() && formatVal->IsUint32()) {
                            format = formatVal.As<v8::Uint32>()->Value();
                        }

                        uint64_t offset = 0;
                        v8::Local<v8::Value> offsetVal;
                        if (attr->Get(context, ConvertToV8String(isolate, "offset")).ToLocal(&offsetVal) &&
                            !offsetVal.IsEmpty() && offsetVal->IsNumber()) {
                            offset = static_cast<uint64_t>(offsetVal.As<v8::Number>()->Value());
                        }

                        uint32_t shaderLocation = 0;
                        v8::Local<v8::Value> shaderLocationVal;
                        if (attr->Get(context, ConvertToV8String(isolate, "shaderLocation")).ToLocal(&shaderLocationVal) &&
                            !shaderLocationVal.IsEmpty() && shaderLocationVal->IsUint32()) {
                            shaderLocation = shaderLocationVal.As<v8::Uint32>()->Value();
                        }

                        attrs.push_back(CanvasVertexAttribute{
                                static_cast<CanvasVertexFormat>(format),
                                offset,
                                shaderLocation
                        });
                    }
                }

                CanvasVertexStepMode stepMode = CanvasVertexStepModeVertex;
                v8::Local<v8::Value> stepModeVal;
                buffer->Get(context, ConvertToV8String(isolate, "stepMode")).ToLocal(&stepModeVal);
                if (!stepModeVal.IsEmpty()) {
                    if (stepModeVal->IsUint32()) {
                        switch (stepModeVal.As<v8::Uint32>()->Value()) {
                            case 0: stepMode = CanvasVertexStepMode::CanvasVertexStepModeVertex; break;
                            case 1: stepMode = CanvasVertexStepMode::CanvasVertexStepModeInstance; break;
                            default: break;
                        }
                    } else if (stepModeVal->IsString()) {
                        auto stepModeStr = ConvertFromV8String(isolate, stepModeVal);
                        if (stepModeStr == "vertex") stepMode = CanvasVertexStepMode::CanvasVertexStepModeVertex;
                        else if (stepModeStr == "instance") stepMode = CanvasVertexStepMode::CanvasVertexStepModeInstance;
                    }
                }

                out.buffer_layouts.push_back(CanvasVertexBufferLayout{
                        stride,
                        stepMode,
                        attrs.empty() ? nullptr : attrs.data(),
                        attrs.size()
                });
            }

            vertex.buffers = out.buffer_layouts.empty() ? nullptr : out.buffer_layouts.data();
            vertex.buffers_size = out.buffer_layouts.size();
        }

        v8::Local<v8::Value> entryPoint;
        if (vertexObj->Get(context, ConvertToV8String(isolate, "entryPoint")).ToLocal(&entryPoint) &&
            !entryPoint.IsEmpty() && entryPoint->IsString()) {
            out.vertex_entry_point = ConvertFromV8String(isolate, entryPoint);
            out.has_vertex_entry_point = true;
            vertex.entry_point = out.vertex_entry_point.c_str();
        }

        out.descriptor.vertex = &out.vertex;
    }

    return out.descriptor.vertex != nullptr;
}

}

void GPUDeviceImpl::CreateRenderPipeline(const v8::FunctionCallbackInfo<v8::Value> &args) {
    GPUDeviceImpl *ptr = GetPointer(args.This());
    if (ptr == nullptr) {
        return;
    }
    auto isolate = args.GetIsolate();
    auto context = isolate->GetCurrentContext();

    auto optionsVal = args[0];
    if (!optionsVal->IsObject()) {
        return;
    }

    ParsedRenderPipelineDescriptor parsed;
    if (!ParseRenderPipelineDescriptor(isolate, context, optionsVal.As<v8::Object>(), parsed)) {
        args.GetReturnValue().SetUndefined();
        return;
    }

    auto pipeline = canvas_native_webgpu_device_create_render_pipeline(ptr->GetGPUDevice(),
                                                                       &parsed.descriptor);

    if (pipeline != nullptr) {
        auto ret = GPURenderPipelineImpl::NewInstance(isolate, new GPURenderPipelineImpl(pipeline));
        args.GetReturnValue().Set(ret);
        return;
    }

    args.GetReturnValue().SetUndefined();
}

void GPUDeviceImpl::CreateRenderPipelineAsync(const v8::FunctionCallbackInfo<v8::Value> &args) {
    GPUDeviceImpl *ptr = GetPointer(args.This());
    if (ptr == nullptr) {
        return;
    }
    auto isolate = args.GetIsolate();
    auto context = isolate->GetCurrentContext();

    auto optionsVal = args[0];
    auto callback = args[1];

    if (!optionsVal->IsObject() || callback.IsEmpty() || !callback->IsFunction()) {
        return;
    }

    ParsedRenderPipelineDescriptor parsed;
    if (!ParseRenderPipelineDescriptor(isolate, context, optionsVal.As<v8::Object>(), parsed)) {
        args.GetReturnValue().SetUndefined();
        return;
    }

    auto async_callback = new AsyncCallback(isolate, callback.As<v8::Function>(),
                                            [](bool success, void *data) {
                                                if (data != nullptr) {
                                                    auto async_data = static_cast<AsyncCallback *>(data);
                                                    auto func = async_data->inner_.get();
                                                    if (func != nullptr &&
                                                        func->isolate_ != nullptr) {
                                                        v8::Isolate *isolate = func->isolate_;
                                                        v8::Locker locker(isolate);
                                                        v8::Isolate::Scope isolate_scope(
                                                                isolate);
                                                        v8::HandleScope handle_scope(isolate);
                                                        v8::Local<v8::Function> callback = func->callback_.Get(
                                                                isolate);
                                                        v8::Local<v8::Context> context = callback->GetCreationContextChecked();
                                                        v8::Context::Scope context_scope(
                                                                context);

                                                        RenderPipeLineAsyncData *pipelineData = nullptr;
                                                        if (func->data != nullptr) {
                                                            pipelineData = static_cast<RenderPipeLineAsyncData *>(func->data);
                                                        }

                                                        if (pipelineData == nullptr) {
                                                            // Should never happen
                                                            auto error = v8::Object::New(isolate);
                                                            error->Set(context,
                                                                       ConvertToV8String(isolate,
                                                                                         "error"),
                                                                       v8::Exception::Error(
                                                                               ConvertToV8String(
                                                                                       isolate,
                                                                                       "Internal Error")));
                                                            error->Set(context, ConvertToV8String(
                                                                               isolate,
                                                                               "type"),
                                                                       v8::Uint32::NewFromUnsigned(
                                                                               isolate,
                                                                               (uint32_t) CanvasGPUErrorType::CanvasGPUErrorTypeInternal));

                                                            v8::Local<v8::Value> args[1] = {error};

                                                            callback->Call(context,
                                                                           context->Global(),
                                                                           1,
                                                                           args);
                                                            delete static_cast<AsyncCallback *>(data);

                                                            return;
                                                        }

                                                        if (pipelineData->type !=
                                                            CanvasGPUErrorType::CanvasGPUErrorTypeNone) {


                                                            auto error = v8::Object::New(isolate);
                                                            error->Set(context,
                                                                       ConvertToV8String(isolate,
                                                                                         "error"),
                                                                       v8::Exception::Error(
                                                                               ConvertToV8String(
                                                                                       isolate,
                                                                                       pipelineData->errorMessage)));
                                                            error->Set(context, ConvertToV8String(
                                                                               isolate,
                                                                               "type"),
                                                                       v8::Uint32::NewFromUnsigned(
                                                                               isolate,
                                                                               (uint32_t) pipelineData->type));

                                                            v8::Local<v8::Value> args[1] = {error};

                                                            callback->Call(context,
                                                                           context->Global(),
                                                                           1,
                                                                           args);
                                                        } else {

                                                            auto ret = GPURenderPipelineImpl::NewInstance(
                                                                    isolate,
                                                                    new GPURenderPipelineImpl(
                                                                            pipelineData->pipeline));

                                                            v8::Local<v8::Value> args[2] = {
                                                                    v8::Null(isolate), ret};


                                                            callback->Call(context,
                                                                           context->Global(),
                                                                           2,
                                                                           args);
                                                        }

                                                        if (pipelineData != nullptr) {
                                                            delete pipelineData;
                                                            pipelineData = nullptr;
                                                        }

                                                        delete static_cast<AsyncCallback *>(data);
                                                    }
                                                }
                                            });

    async_callback->inner_->data = new RenderPipeLineAsyncData{
            CanvasGPUErrorType::CanvasGPUErrorTypeNone,
            nullptr,
            nullptr
    };

    async_callback->prepare();

    canvas_native_webgpu_device_create_render_pipeline_async(ptr->GetGPUDevice(),
                                                             &parsed.descriptor, [](
                    const struct CanvasGPURenderPipeline *pipeline,
                    enum CanvasGPUErrorType type,
                    char *message,
                    void *data) {
                if (data != nullptr) {
                    auto async_data = static_cast<AsyncCallback *>(data);
                    auto inner = async_data->inner_.get();
                    if (inner != nullptr) {
                        auto pipeline_data = static_cast<RenderPipeLineAsyncData *>(inner->data);
                        pipeline_data->errorMessage = message;
                        pipeline_data->type = type;
                        pipeline_data->pipeline = pipeline;
                        async_data->execute(
                                true);
                    }
                }
            }, async_callback);
}

void GPUDeviceImpl::CreateSampler(const v8::FunctionCallbackInfo<v8::Value> &args) {
    GPUDeviceImpl *ptr = GetPointer(args.This());
    if (ptr == nullptr) {
        return;
    }
    auto isolate = args.GetIsolate();
    auto context = isolate->GetCurrentContext();


    auto optionsVal = args[0];

    if (!optionsVal->IsNullOrUndefined() && optionsVal->IsObject()) {
        auto options = optionsVal.As<v8::Object>();

        v8::Local<v8::Value> labelVal;
        options->Get(context, ConvertToV8String(isolate, "label")).ToLocal(&labelVal);

        GPULabel label(isolate, labelVal);

        auto addressModeU = CanvasAddressModeClampToEdge;

        v8::Local<v8::Value> addressModeUVal;
        options->Get(context, ConvertToV8String(isolate, "addressModeU")).ToLocal(&addressModeUVal);
        auto addressModeUStr = ConvertFromV8String(isolate, addressModeUVal);
        if (addressModeUStr == "repeat") {
            addressModeU = CanvasAddressModeRepeat;
        } else if (addressModeUStr == "mirror-repeat") {
            addressModeU = CanvasAddressModeMirrorRepeat;
        }


        auto addressModeV = CanvasAddressModeClampToEdge;

        v8::Local<v8::Value> addressModeVVal;
        options->Get(context, ConvertToV8String(isolate, "addressModeV")).ToLocal(&addressModeVVal);
        auto addressModeVStr = ConvertFromV8String(isolate, addressModeVVal);
        if (addressModeVStr == "repeat") {
            addressModeV = CanvasAddressModeRepeat;
        } else if (addressModeVStr == "mirror-repeat") {
            addressModeV = CanvasAddressModeMirrorRepeat;
        }


        auto addressModeW = CanvasAddressModeClampToEdge;

        v8::Local<v8::Value> addressModeWVal;
        options->Get(context, ConvertToV8String(isolate, "addressModeW")).ToLocal(&addressModeWVal);
        auto addressModeWStr = ConvertFromV8String(isolate, addressModeWVal);
        if (addressModeWStr == "repeat") {
            addressModeW = CanvasAddressModeRepeat;
        } else if (addressModeWStr == "mirror-repeat") {
            addressModeW = CanvasAddressModeMirrorRepeat;
        }


        auto magFilter = CanvasFilterModeNearest;

        v8::Local<v8::Value> magFilterVal;
        options->Get(context, ConvertToV8String(isolate, "magFilter")).ToLocal(&magFilterVal);
        auto magFilterStr = ConvertFromV8String(isolate, magFilterVal);
        if (magFilterStr == "linear") {
            magFilter = CanvasFilterModeLinear;
        }

        auto minFilter = CanvasFilterModeNearest;

        v8::Local<v8::Value> minFilterVal;
        options->Get(context, ConvertToV8String(isolate, "minFilter")).ToLocal(&minFilterVal);
        auto minFilterStr = ConvertFromV8String(isolate, minFilterVal);
        if (minFilterStr == "linear") {
            minFilter = CanvasFilterModeLinear;
        }


        auto mipmapFilter = CanvasFilterModeNearest;

        v8::Local<v8::Value> mipmapFilterVal;
        options->Get(context, ConvertToV8String(isolate, "mipmapFilter")).ToLocal(&mipmapFilterVal);
        auto mipmapFilterStr = ConvertFromV8String(isolate, mipmapFilterVal);
        if (mipmapFilterStr == "linear") {
            mipmapFilter = CanvasFilterModeLinear;
        }


        float lodMinClamp = 0;

        v8::Local<v8::Value> lodMinClampVal;
        options->Get(context, ConvertToV8String(isolate, "lodMinClamp")).ToLocal(&lodMinClampVal);

        if (!lodMinClampVal.IsEmpty() && lodMinClampVal->IsNumber()) {
            lodMinClamp = (float) lodMinClampVal->NumberValue(context).FromJust();
        }


        float lodMaxClamp = 32;

        v8::Local<v8::Value> lodMaxClampVal;
        options->Get(context, ConvertToV8String(isolate, "lodMaxClamp")).ToLocal(&lodMaxClampVal);

        if (!lodMaxClampVal.IsEmpty() && lodMaxClampVal->IsNumber()) {
            lodMaxClamp = (float) lodMaxClampVal->NumberValue(context).FromJust();
        }


        CanvasOptionalCompareFunction compare{
                CanvasOptionalCompareFunctionNone
        };


        v8::Local<v8::Value> compareVal;
        options->Get(context, ConvertToV8String(isolate, "compare")).ToLocal(&compareVal);

        auto compareStr = ConvertFromV8String(isolate, compareVal);

        if (compareStr == "never") {
            compare.tag = CanvasOptionalCompareFunctionSome;
            compare.some = CanvasCompareFunctionNever;
        } else if (compareStr == "less") {
            compare.tag = CanvasOptionalCompareFunctionSome;
            compare.some = CanvasCompareFunctionLess;
        } else if (compareStr == "equal") {
            compare.tag = CanvasOptionalCompareFunctionSome;
            compare.some = CanvasCompareFunctionEqual;
        } else if (compareStr == "less-equal") {
            compare.tag = CanvasOptionalCompareFunctionSome;
            compare.some = CanvasCompareFunctionLessEqual;
        } else if (compareStr == "greater") {
            compare.tag = CanvasOptionalCompareFunctionSome;
            compare.some = CanvasCompareFunctionGreater;
        } else if (compareStr == "not-equal") {
            compare.tag = CanvasOptionalCompareFunctionSome;
            compare.some = CanvasCompareFunctionNotEqual;
        } else if (compareStr == "greater-equal") {
            compare.tag = CanvasOptionalCompareFunctionSome;
            compare.some = CanvasCompareFunctionGreaterEqual;
        } else if (compareStr == "always") {
            compare.tag = CanvasOptionalCompareFunctionSome;
            compare.some = CanvasCompareFunctionAlways;
        }

        uint16_t maxAnisotropy = 1;

        v8::Local<v8::Value> maxAnisotropyVal;
        options->Get(context, ConvertToV8String(isolate, "maxAnisotropy")).ToLocal(
                &maxAnisotropyVal);

        if (!maxAnisotropyVal.IsEmpty() && maxAnisotropyVal->IsNumber()) {
            maxAnisotropy = (uint16_t) maxAnisotropyVal->NumberValue(context).FromJust();
        }


        CanvasCreateSamplerDescriptor descriptor{
                *label,
                addressModeU,
                addressModeV,
                addressModeW,
                magFilter,
                minFilter,
                mipmapFilter,
                lodMinClamp,
                lodMaxClamp,
                compare,
                maxAnisotropy
        };

        auto sampler = canvas_native_webgpu_device_create_sampler(ptr->GetGPUDevice(), &descriptor);
        if (sampler != nullptr) {
            auto ret = GPUSamplerImpl::NewInstance(isolate, new GPUSamplerImpl(sampler));
            args.GetReturnValue().Set(ret);
            return;
        }

    } else {
        auto sampler = canvas_native_webgpu_device_create_sampler(ptr->GetGPUDevice(), nullptr);
        if (sampler != nullptr) {
            auto ret = GPUSamplerImpl::NewInstance(isolate, new GPUSamplerImpl(sampler));
            args.GetReturnValue().Set(ret);
            return;
        }
    }

    args.GetReturnValue().SetUndefined();

}

void GPUDeviceImpl::CreateShaderModule(const v8::FunctionCallbackInfo<v8::Value> &args) {
    GPUDeviceImpl *ptr = GetPointer(args.This());
    if (ptr == nullptr) {
        return;
    }
    auto isolate = args.GetIsolate();
    auto context = isolate->GetCurrentContext();

    auto descVal = args[0];


    if (!descVal->IsNullOrUndefined() && descVal->IsObject()) {
        auto desc = descVal.As<v8::Object>();


        v8::Local<v8::Value> labelVal;
        desc->Get(context, ConvertToV8String(isolate, "label")).ToLocal(&labelVal);

        GPULabel label(isolate, labelVal);

        v8::Local<v8::Value> codeVal;

        std::string code;
        if (desc->Get(context, ConvertToV8String(isolate, "code")).ToLocal(&codeVal) &&
            codeVal->IsString()) {
            code = ConvertFromV8String(isolate, codeVal);
        }

        auto module = canvas_native_webgpu_device_create_shader_module(ptr->GetGPUDevice(),
                                                                       *label,
                                                                       code.c_str());

        if (module != nullptr) {
            auto instance = new GPUShaderModuleImpl(
                    module,
                    static_cast<int64_t>(code.size()) * 4);
            auto ret = GPUShaderModuleImpl::NewInstance(isolate, instance);
            args.GetReturnValue().Set(ret);
            return;
        }

    }

    args.GetReturnValue().SetUndefined();


}

void GPUDeviceImpl::CreateTexture(const v8::FunctionCallbackInfo<v8::Value> &args) {
    GPUDeviceImpl *ptr = GetPointer(args.This());
    if (ptr == nullptr) {
        return;
    }
    auto isolate = args.GetIsolate();
    auto context = isolate->GetCurrentContext();

    CanvasCreateTextureDescriptor descriptor{};
    descriptor.dimension = CanvasTextureDimension::CanvasTextureDimensionD2;
    descriptor.depthOrArrayLayers = 1;
    descriptor.sampleCount = 1;
    descriptor.mipLevelCount = 1;
    descriptor.view_formats = nullptr;
    descriptor.view_formats_size = 0;


    char *error = nullptr;


    auto optionsVal = args[0];


    if (optionsVal->IsObject()) {
        auto options = optionsVal.As<v8::Object>();
        v8::Local<v8::Value> depthOrArrayLayersVal;

        if (options->Get(context, ConvertToV8String(isolate, "depthOrArrayLayers")).ToLocal(
                &depthOrArrayLayersVal) && depthOrArrayLayersVal->IsUint32()) {
            descriptor.depthOrArrayLayers = depthOrArrayLayersVal.As<v8::Uint32>()->Value();
        }


        v8::Local<v8::Value> widthVal;

        if (options->Get(context, ConvertToV8String(isolate, "width")).ToLocal(
                &widthVal) && widthVal->IsUint32()) {
            descriptor.width = widthVal.As<v8::Uint32>()->Value();
        }


        v8::Local<v8::Value> heightVal;

        if (options->Get(context, ConvertToV8String(isolate, "height")).ToLocal(
                &heightVal) && heightVal->IsUint32()) {
            descriptor.height = heightVal.As<v8::Uint32>()->Value();
        }


        v8::Local<v8::Value> usageVal;

        if (options->Get(context, ConvertToV8String(isolate, "usage")).ToLocal(
                &usageVal) && usageVal->IsUint32()) {
            descriptor.usage = usageVal.As<v8::Uint32>()->Value();
        }


        v8::Local<v8::Value> sampleCountVal;
        options->Get(context, ConvertToV8String(isolate, "sampleCount")).ToLocal(
                &sampleCountVal);

        if (sampleCountVal->IsUint32()) {
            descriptor.sampleCount = sampleCountVal.As<v8::Uint32>()->Value();
        }


        v8::Local<v8::Value> mipLevelCountVal;
        options->Get(context, ConvertToV8String(isolate, "mipLevelCount")).ToLocal(
                &mipLevelCountVal);

        if (mipLevelCountVal->IsUint32()) {
            descriptor.mipLevelCount = mipLevelCountVal.As<v8::Uint32>()->Value();
        }


        v8::Local<v8::Value> dimensionVal;
        options->Get(context, ConvertToV8String(isolate, "dimension")).ToLocal(
                &dimensionVal);

        if (dimensionVal->IsString()) {
            auto dimension = ConvertFromV8String(isolate, dimensionVal);
            // todo use enum
            if (dimension == "1d") {
                descriptor.dimension = CanvasTextureDimension::CanvasTextureDimensionD1;
            } else if (dimension == "2d") {
                descriptor.dimension = CanvasTextureDimension::CanvasTextureDimensionD2;
            } else if (dimension == "3d") {
                descriptor.dimension = CanvasTextureDimension::CanvasTextureDimensionD3;
            }

        }


        v8::Local<v8::Value> formatVal;

        if (options->Get(context, ConvertToV8String(isolate, "format")).ToLocal(
                &formatVal) && formatVal->IsString()) {
            auto format = ConvertFromV8String(isolate, formatVal);

            // todo use enum
            //CanvasGPUTextureFormat fmt{};

            auto fmtOpt = canvas_native_webgpu_enum_string_to_gpu_texture(format.c_str());
            if (fmtOpt.tag == CanvasOptionalGPUTextureFormatSome) {
                descriptor.format = fmtOpt.some;
            }
//            if (strcmp(format.c_str(), "bgra8unorm") == 0) {
//                fmt.tag = CanvasGPUTextureFormat_Tag::CanvasGPUTextureFormatBgra8Unorm;
//                descriptor.format = fmt;
//            } else if (strcmp(format.c_str(), "rgba8unorm") == 0) {
//                fmt.tag = CanvasGPUTextureFormat_Tag::CanvasGPUTextureFormatRgba8Unorm;
//                descriptor.format = fmt;
//            }

        }

    }

    auto texture = canvas_native_webgpu_device_create_texture(ptr->GetGPUDevice(), &descriptor);

    if (texture != nullptr) {
        auto textureImpl = new GPUTextureImpl(texture);
        auto ret = GPUTextureImpl::NewInstance(isolate, textureImpl);
        args.GetReturnValue().Set(ret);

    } else {
        if (error != nullptr) {
            isolate->ThrowError(ConvertToV8String(isolate, error));
        }

        args.GetReturnValue().SetUndefined();
    }
}

/// The `MTLDevice` wgpu renders with, as a number, or 0 where there is none.
///
/// `importExternalTexture({ nativeTexture, width, height, label? })`: JS resolves the video to
/// its current frame. Undefined when the backend has no external texture support.
void GPUDeviceImpl::ImportExternalTexture(const v8::FunctionCallbackInfo<v8::Value> &args) {
    GPUDeviceImpl *ptr = GetPointer(args.This());
    if (ptr == nullptr) {
        return;
    }
    auto isolate = args.GetIsolate();
    auto context = isolate->GetCurrentContext();

    auto optionsVal = args[0];
    if (!optionsVal->IsObject()) {
        args.GetReturnValue().SetUndefined();
        return;
    }
    auto options = optionsVal.As<v8::Object>();

    v8::Local<v8::Value> labelVal;
    options->Get(context, ConvertToV8String(isolate, "label")).ToLocal(&labelVal);
    GPULabel label(isolate, labelVal);

    void *nativeTexture = nullptr;
    v8::Local<v8::Value> nativeTextureVal;
    if (options->Get(context, ConvertToV8String(isolate, "nativeTexture")).ToLocal(
            &nativeTextureVal) && nativeTextureVal->IsNumber()) {
        nativeTexture = reinterpret_cast<void *>(
                (uintptr_t) nativeTextureVal->NumberValue(context).FromJust());
    }

    uint32_t width = 0;
    v8::Local<v8::Value> widthVal;
    if (options->Get(context, ConvertToV8String(isolate, "width")).ToLocal(&widthVal) &&
        widthVal->IsUint32()) {
        width = widthVal->Uint32Value(context).FromJust();
    }

    uint32_t height = 0;
    v8::Local<v8::Value> heightVal;
    if (options->Get(context, ConvertToV8String(isolate, "height")).ToLocal(&heightVal) &&
        heightVal->IsUint32()) {
        height = heightVal->Uint32Value(context).FromJust();
    }

    auto texture = canvas_native_webgpu_device_import_external_texture(ptr->GetGPUDevice(),
                                                                        *label, nativeTexture,
                                                                        width, height);
    if (texture == nullptr) {
        args.GetReturnValue().SetUndefined();
        return;
    }

    auto ret = GPUExternalTextureImpl::NewInstance(isolate, new GPUExternalTextureImpl(texture));
    args.GetReturnValue().Set(ret);
}

/// Used to build the `CVMetalTextureCache` that video frames are imported through: it has
/// to be this device and not the system default one. Apple platforms only.
void GPUDeviceImpl::GetMetalDevicePointer(const v8::FunctionCallbackInfo<v8::Value> &args) {
    GPUDeviceImpl *ptr = GetPointer(args.This());
    if (ptr == nullptr) {
        args.GetReturnValue().Set(0);
        return;
    }

#if (defined(TARGET_OS_IOS) || defined(TARGET_OS_MACOS) || defined(TARGET_OS_VISION))
    auto device = canvas_native_webgpu_device_get_metal_device(ptr->GetGPUDevice());
    args.GetReturnValue().Set(
            static_cast<double>(reinterpret_cast<uintptr_t>(device)));
#else
    args.GetReturnValue().Set(0);
#endif
}

void GPUDeviceImpl::Destroy(const v8::FunctionCallbackInfo<v8::Value> &args) {
    GPUDeviceImpl *ptr = GetPointer(args.This());
    if (ptr == nullptr) {
        return;
    }
    canvas_native_webgpu_device_destroy(ptr->GetGPUDevice());
}

void GPUDeviceImpl::PopErrorScope(const v8::FunctionCallbackInfo<v8::Value> &args) {
    GPUDeviceImpl *ptr = GetPointer(args.This());
    if (ptr == nullptr) {
        return;
    }
    auto isolate = args.GetIsolate();
    auto cb = args[0];
    auto callback = new JSICallback(isolate, cb.As<v8::Function>());

    canvas_native_webgpu_device_pop_error_scope(ptr->GetGPUDevice(), [](CanvasGPUErrorType type,
                                                                        char *msg,
                                                                        void *data) {
        auto cb = static_cast<JSICallback *>(data);

        v8::Isolate *isolate = cb->isolate_;
        v8::Locker locker(isolate);
        v8::Isolate::Scope isolate_scope(
                isolate);
        v8::HandleScope handle_scope(
                isolate);
        v8::Local<v8::Function> callback = cb->callback_->Get(
                isolate);
        v8::Local<v8::Context> context = callback->GetCreationContextChecked();
        v8::Context::Scope context_scope(
                context);
        v8::Local<v8::Value> typ;
        v8::Local<v8::Value> message;
        switch (type) {
            case CanvasGPUErrorType::CanvasGPUErrorTypeNone:
                typ = v8::Number::New(
                        isolate, 0);
                message = v8::Null(
                        isolate);
                break;
            case CanvasGPUErrorType::CanvasGPUErrorTypeLost:
                typ = v8::Number::New(
                        isolate, 1);
                message = v8::Null(
                        isolate);
                break;
            case CanvasGPUErrorType::CanvasGPUErrorTypeOutOfMemory:
                typ = v8::Number::New(
                        isolate, 2);
                message = v8::Null(
                        isolate);
                break;
            case CanvasGPUErrorType::CanvasGPUErrorTypeValidation:
                typ = v8::Number::New(
                        isolate, 3);
                message = ConvertToV8String(
                        isolate, msg);
                break;
            case CanvasGPUErrorType::CanvasGPUErrorTypeInternal:
                typ = v8::Number::New(
                        isolate, 4);
                message = v8::Null(
                        isolate);
                break;
        }
        v8::Local<v8::Value> args[2] = {
                typ, message
        };

        callback->Call(context,
                       context->Global(),
                       2, args);

        delete static_cast<JSICallback *>(data);
    }, callback);
}

void GPUDeviceImpl::PushErrorScope(const v8::FunctionCallbackInfo<v8::Value> &args) {
    GPUDeviceImpl *ptr = GetPointer(args.This());
    if (ptr == nullptr) {
        return;
    }
    auto scope = ConvertFromV8String(args.GetIsolate(), args[0]);

    if (scope == "internal") {
        canvas_native_webgpu_device_push_error_scope(ptr->GetGPUDevice(),
                                                     CanvasGPUErrorFilterInternal);
    } else if (scope == "out-of-memory") {
        canvas_native_webgpu_device_push_error_scope(ptr->GetGPUDevice(),
                                                     CanvasGPUErrorFilterOutOfMemory);
    } else if (scope == "validation") {
        canvas_native_webgpu_device_push_error_scope(ptr->GetGPUDevice(),
                                                     CanvasGPUErrorFilterValidation);
    }


}
