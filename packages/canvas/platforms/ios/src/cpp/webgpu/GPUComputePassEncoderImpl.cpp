//
// Created by Osei Fortune on 23/06/2024.
//

#include "GPUComputePassEncoderImpl.h"
#include "GPUUtils.h"
#include "Caches.h"
#include "GPUBindGroupImpl.h"
#include "GPUComputePipelineImpl.h"
#include "GPUBufferImpl.h"

static void SetImmediateBytes(GPUComputePassEncoderImpl *encoder, uint32_t rangeOffset,
                              const v8::Local<v8::Value> &data, double offset, double size) {
    WithByteRange(data, offset, size, [&](const uint8_t *bytes, size_t len) {
        canvas_native_webgpu_compute_pass_encoder_set_immediates(encoder->GetComputePass(), rangeOffset,
                                                           bytes, len);
    });
}

static void FastSetImmediates(v8::Local<v8::Object> receiver_obj, uint32_t rangeOffset,
                              v8::Local<v8::Value> data, double offset, double size) {
    auto *ptr = GPUComputePassEncoderImpl::GetPointer(receiver_obj);
    if (ptr != nullptr) {
        SetImmediateBytes(ptr, rangeOffset, data, offset, size);
    }
}

static v8::CFunction fast_set_immediates_ = v8::CFunction::Make(FastSetImmediates);

/// `setImmediates(rangeOffset, data, dataOffset, size)`, the last two in bytes.
static void SetImmediates(const v8::FunctionCallbackInfo<v8::Value> &args) {
    auto *ptr = GPUComputePassEncoderImpl::GetPointer(args.This());
    if (ptr == nullptr || !args[3]->IsNumber()) {
        return;
    }
    auto context = args.GetIsolate()->GetCurrentContext();
    SetImmediateBytes(ptr, args[0]->Uint32Value(context).FromMaybe(0), args[1],
                      args[2]->NumberValue(context).FromMaybe(0), args[3].As<v8::Number>()->Value());
}

GPUComputePassEncoderImpl::GPUComputePassEncoderImpl(const CanvasGPUComputePassEncoder *pass)
        : computePass_(
        pass) {}

v8::CFunction GPUComputePassEncoderImpl::fast_dispatch_workgroups_ = v8::CFunction::Make(
        GPUComputePassEncoderImpl::FastDispatchWorkgroups);
v8::CFunction GPUComputePassEncoderImpl::fast_dispatch_workgroups_indirect_ = v8::CFunction::Make(
        GPUComputePassEncoderImpl::FastDispatchWorkgroupsIndirect);
v8::CFunction GPUComputePassEncoderImpl::fast_set_pipeline_ = v8::CFunction::Make(
        GPUComputePassEncoderImpl::FastSetPipeline);
v8::CFunction GPUComputePassEncoderImpl::fast_set_bind_group_[2] = {
        v8::CFunction::Make(GPUComputePassEncoderImpl::FastSetBindGroupNoOffsets),
        v8::CFunction::Make(GPUComputePassEncoderImpl::FastSetBindGroup),
};
v8::CFunction GPUComputePassEncoderImpl::fast_end_ = v8::CFunction::Make(
        GPUComputePassEncoderImpl::FastEnd);
v8::CFunction GPUComputePassEncoderImpl::fast_destroy_ = v8::CFunction::Make(
        GPUComputePassEncoderImpl::FastDestroy);

void GPUComputePassEncoderImpl::FastEnd(v8::Local<v8::Object> receiver_obj) {
    auto *ptr = GetPointer(receiver_obj);
    if (ptr == nullptr) {
        return;
    }
    canvas_native_webgpu_compute_pass_encoder_end(ptr->GetComputePass());
}

void GPUComputePassEncoderImpl::FastDestroy(v8::Local<v8::Object> receiver_obj) {
    auto *ptr = GetPointer(receiver_obj);
    if (ptr == nullptr) {
        return;
    }
    ptr->Release();
}

void GPUComputePassEncoderImpl::FastDispatchWorkgroups(v8::Local<v8::Object> receiver_obj,
                                                       uint32_t x, uint32_t y, uint32_t z) {
    auto *ptr = GetPointer(receiver_obj);
    if (ptr == nullptr) {
        return;
    }
    canvas_native_webgpu_compute_pass_encoder_dispatch_workgroups(ptr->GetComputePass(), x, y, z);
}

void GPUComputePassEncoderImpl::FastDispatchWorkgroupsIndirect(v8::Local<v8::Object> receiver_obj,
                                                               v8::Local<v8::Object> buffer_obj,
                                                               double offset) {
    auto *ptr = GetPointer(receiver_obj);
    if (ptr == nullptr) {
        return;
    }
    if (GetNativeType(buffer_obj) != NativeType::GPUBuffer) {
        return;
    }
    auto buffer = GPUBufferImpl::GetPointer(buffer_obj);
    if (buffer == nullptr) {
        return;
    }
    canvas_native_webgpu_compute_pass_encoder_dispatch_workgroups_indirect(
            ptr->GetComputePass(), buffer->GetGPUBuffer(), (uint64_t) offset);
}

void GPUComputePassEncoderImpl::FastSetPipeline(v8::Local<v8::Object> receiver_obj,
                                                v8::Local<v8::Object> pipeline_obj) {
    auto *ptr = GetPointer(receiver_obj);
    if (ptr == nullptr) {
        return;
    }
    if (GetNativeType(pipeline_obj) != NativeType::GPUComputePipeline) {
        return;
    }
    auto pipeline = GPUComputePipelineImpl::GetPointer(pipeline_obj);
    if (pipeline == nullptr) {
        return;
    }
    canvas_native_webgpu_compute_pass_encoder_set_pipeline(ptr->GetComputePass(),
                                                           pipeline->GetGPUPipeline());
}

void GPUComputePassEncoderImpl::FastSetBindGroupNoOffsets(v8::Local<v8::Object> receiver_obj,
                                                          uint32_t index,
                                                          v8::Local<v8::Object> bind_group_obj) {
    auto *ptr = GetPointer(receiver_obj);
    if (ptr == nullptr) {
        return;
    }
    const CanvasGPUBindGroup *bindGroup = nullptr;
    if (GetNativeType(bind_group_obj) == NativeType::GPUBindGroup) {
        auto group = GPUBindGroupImpl::GetPointer(bind_group_obj);
        if (group != nullptr) {
            bindGroup = group->GetBindGroup();
        }
    }
    canvas_native_webgpu_compute_pass_encoder_set_bind_group(ptr->GetComputePass(), index, bindGroup,
                                                             nullptr, 0, 0, 0);
}

void GPUComputePassEncoderImpl::FastSetBindGroup(v8::Local<v8::Object> receiver_obj, uint32_t index,
                                                 v8::Local<v8::Object> bind_group_obj,
                                                 v8::Local<v8::Value> dynamic_offsets, double start,
                                                 double length) {
    auto *ptr = GetPointer(receiver_obj);
    if (ptr == nullptr) {
        return;
    }
    const CanvasGPUBindGroup *bindGroup = nullptr;
    if (GetNativeType(bind_group_obj) == NativeType::GPUBindGroup) {
        auto group = GPUBindGroupImpl::GetPointer(bind_group_obj);
        if (group != nullptr) {
            bindGroup = group->GetBindGroup();
        }
    }

    if (!dynamic_offsets.IsEmpty() && dynamic_offsets->IsUint32Array()) {
        auto buf = dynamic_offsets.As<v8::Uint32Array>();
        WithTypedArrayData<uint32_t>(buf, [&](const uint32_t *data, size_t count) {
            canvas_native_webgpu_compute_pass_encoder_set_bind_group(
                    ptr->GetComputePass(), index, bindGroup,
                    data, count,
                    static_cast<size_t>(start), static_cast<size_t>(length));
        });
        return;
    }

    canvas_native_webgpu_compute_pass_encoder_set_bind_group(ptr->GetComputePass(), index, bindGroup,
                                                             nullptr, 0, 0, 0);
}

const CanvasGPUComputePassEncoder *GPUComputePassEncoderImpl::GetComputePass() {
    return this->computePass_.get();
}


void GPUComputePassEncoderImpl::Init(v8::Local<v8::Object> canvasModule, v8::Isolate *isolate) {
    v8::Locker locker(isolate);
    v8::Isolate::Scope isolate_scope(isolate);
    v8::HandleScope handle_scope(isolate);

    auto ctor = GetCtor(isolate);
    auto context = isolate->GetCurrentContext();
    auto func = ctor->GetFunction(context).ToLocalChecked();

    canvasModule->Set(context, ConvertToV8String(isolate, "GPUComputePassEncoder"),
                      func).FromJust();
}

GPUComputePassEncoderImpl *
GPUComputePassEncoderImpl::GetPointer(const v8::Local<v8::Object> &object) {
    auto ptr = object->GetAlignedPointerFromInternalField(0, ObjectWrapperImpl::kInternalFieldTag);
    if (ptr == nullptr) {
        return nullptr;
    }
    return static_cast<GPUComputePassEncoderImpl *>(ptr);
}

v8::Local<v8::FunctionTemplate> GPUComputePassEncoderImpl::GetCtor(v8::Isolate *isolate) {
    auto cache = Caches::Get(isolate);
    auto ctor = cache->GPUComputePassEncoderTmpl.get();
    if (ctor != nullptr) {
        return ctor->Get(isolate);
    }

    v8::Local<v8::FunctionTemplate> ctorTmpl = v8::FunctionTemplate::New(isolate);
    ctorTmpl->InstanceTemplate()->SetInternalFieldCount(2);
    ctorTmpl->SetClassName(ConvertToV8String(isolate, "GPUComputePassEncoder"));

    auto tmpl = ctorTmpl->InstanceTemplate();
    tmpl->SetInternalFieldCount(2);

    tmpl->SetLazyDataProperty(
            ConvertToV8String(isolate, "label"),
            GetLabel
    );

    SetFastMethod(isolate, tmpl, "dispatchWorkgroups", DispatchWorkgroups,
                  &fast_dispatch_workgroups_, v8::Local<v8::Value>());

    SetFastMethod(isolate, tmpl, "dispatchWorkgroupsIndirect", DispatchWorkgroupsIndirect,
                  &fast_dispatch_workgroups_indirect_, v8::Local<v8::Value>());

    SetFastMethod(isolate, tmpl, "end", End, &fast_end_, v8::Local<v8::Value>());

    tmpl->Set(
            ConvertToV8String(isolate, "insertDebugMarker"),
            v8::FunctionTemplate::New(isolate, &InsertDebugMarker));

    tmpl->Set(
            ConvertToV8String(isolate, "popDebugGroup"),
            v8::FunctionTemplate::New(isolate, &PopDebugGroup));

    tmpl->Set(
            ConvertToV8String(isolate, "pushDebugGroup"),
            v8::FunctionTemplate::New(isolate, &PushDebugGroup));

    SetFastMethodWithOverLoads(isolate, tmpl, "setBindGroup", SetBindGroup,
                               fast_set_bind_group_, v8::Local<v8::Value>());

    SetFastMethod(isolate, tmpl, "setImmediates", SetImmediates, &fast_set_immediates_,
                  v8::Local<v8::Value>());
    SetFastMethod(isolate, tmpl, "setPipeline", SetPipeline, &fast_set_pipeline_,
                  v8::Local<v8::Value>());

    SetFastMethod(isolate, tmpl, "destroy", Destroy, &fast_destroy_, v8::Local<v8::Value>());


    cache->GPUComputePassEncoderTmpl =
            std::make_unique<v8::Persistent<v8::FunctionTemplate>>
                    (isolate, ctorTmpl);
    return ctorTmpl;
}

void GPUComputePassEncoderImpl::Destroy(const v8::FunctionCallbackInfo<v8::Value> &args) {
    auto ptr = GetPointer(args.This());
    if (ptr != nullptr) {
        ptr->Release();
    }
}

void
GPUComputePassEncoderImpl::GetLabel(v8::Local<v8::Name> name,
                                    const v8::PropertyCallbackInfo<v8::Value> &info) {
    auto ptr = GetPointer(info.Holder());
    if (ptr != nullptr) {
        auto label = canvas_native_webgpu_compute_pass_encoder_get_label(ptr->computePass_.get());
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
GPUComputePassEncoderImpl::DispatchWorkgroups(const v8::FunctionCallbackInfo<v8::Value> &args) {
    auto *ptr = GetPointer(args.This());
    if (ptr == nullptr) {
        return;
    }

    auto isolate = args.GetIsolate();
    auto context = isolate->GetCurrentContext();

    auto workgroupCountXVal = args[0];
    auto workgroupCountYVal = args[1];
    auto workgroupCountZVal = args[2];

    uint32_t workgroupCountY = 1;
    uint32_t workgroupCountZ = 1;

    if (workgroupCountYVal->IsUint32()) {
        workgroupCountY = workgroupCountYVal.As<v8::Uint32>()->Value();
    }

    if (workgroupCountZVal->IsUint32()) {
        workgroupCountZ = workgroupCountZVal.As<v8::Uint32>()->Value();
    }

    if (workgroupCountXVal->IsUint32()) {
        canvas_native_webgpu_compute_pass_encoder_dispatch_workgroups(ptr->GetComputePass(),
                                                                      workgroupCountXVal->Uint32Value(
                                                                              context).FromJust(),
                                                                      workgroupCountY,
                                                                      workgroupCountZ);
    }

}

void GPUComputePassEncoderImpl::DispatchWorkgroupsIndirect(
        const v8::FunctionCallbackInfo<v8::Value> &args) {
    auto *ptr = GetPointer(args.This());
    if (ptr == nullptr) {
        return;
    }
    auto isolate = args.GetIsolate();
    auto context = isolate->GetCurrentContext();

    auto indirectBuffer = args[0];
    auto indirectOffset = args[1];

    auto type = GetNativeType(indirectBuffer);


    if (type == NativeType::GPUBuffer) {
        auto buffer = GPUBufferImpl::GetPointer(indirectBuffer.As<v8::Object>());
        auto offset = (size_t) indirectOffset->NumberValue(context).FromJust();
        canvas_native_webgpu_compute_pass_encoder_dispatch_workgroups_indirect(
                ptr->GetComputePass(), buffer->GetGPUBuffer(), offset);
    }

}


void GPUComputePassEncoderImpl::End(const v8::FunctionCallbackInfo<v8::Value> &args) {
    auto *ptr = GetPointer(args.This());
    if (ptr == nullptr) {
        return;
    }

    canvas_native_webgpu_compute_pass_encoder_end(ptr->GetComputePass());
}

void
GPUComputePassEncoderImpl::InsertDebugMarker(const v8::FunctionCallbackInfo<v8::Value> &args) {
    auto *ptr = GetPointer(args.This());
    if (ptr == nullptr) {
        return;
    }

    auto isolate = args.GetIsolate();

    auto markerLabelVal = args[0];
    if (markerLabelVal->IsString()) {
        auto markerLabel = ConvertFromV8String(isolate, markerLabelVal);
        canvas_native_webgpu_compute_pass_encoder_insert_debug_marker(ptr->GetComputePass(),
                                                                      markerLabel.c_str());
    }
}

void GPUComputePassEncoderImpl::PopDebugGroup(const v8::FunctionCallbackInfo<v8::Value> &args) {
    auto *ptr = GetPointer(args.This());
    if (ptr == nullptr) {
        return;
    }

    canvas_native_webgpu_compute_pass_encoder_pop_debug_group(ptr->GetComputePass());
}

void GPUComputePassEncoderImpl::PushDebugGroup(const v8::FunctionCallbackInfo<v8::Value> &args) {
    auto *ptr = GetPointer(args.This());
    if (ptr == nullptr) {
        return;
    }

    auto isolate = args.GetIsolate();

    auto groupLabelVal = args[0];
    if (groupLabelVal->IsString()) {
        auto groupLabel = ConvertFromV8String(isolate, groupLabelVal);
        canvas_native_webgpu_compute_pass_encoder_push_debug_group(ptr->GetComputePass(),
                                                                   groupLabel.c_str());
    }
}

void GPUComputePassEncoderImpl::SetBindGroup(const v8::FunctionCallbackInfo<v8::Value> &args) {
    auto *ptr = GetPointer(args.This());
    if (ptr == nullptr) {
        return;
    }

    auto isolate = args.GetIsolate();
    auto context = isolate->GetCurrentContext();

    auto indexVal = args[0];
    auto bindGroupVal = args[1];
    auto dynamicOffsets = args[2];
    auto dynamicOffsetsStart = args[3];
    auto dynamicOffsetsLength = args[4];

    const CanvasGPUBindGroup *bindGroup = nullptr;

    auto type = GetNativeType(bindGroupVal);

    if (type == NativeType::GPUBindGroup) {
        auto group = GPUBindGroupImpl::GetPointer(bindGroupVal.As<v8::Object>());
        bindGroup = group->GetBindGroup();
    }

    auto index = indexVal->Uint32Value(context).FromJust();


    if (dynamicOffsets->IsUint32Array()) {
        auto buf = dynamicOffsets.As<v8::Uint32Array>();
        auto start = dynamicOffsetsStart->IsNumber()
                     ? static_cast<size_t>(dynamicOffsetsStart.As<v8::Number>()->Value())
                     : 0;
        auto offset_length = dynamicOffsetsLength->IsNumber()
                             ? static_cast<size_t>(dynamicOffsetsLength.As<v8::Number>()->Value())
                             : buf->Length();
        WithTypedArrayData<uint32_t>(buf, [&](const uint32_t *data, size_t count) {
            canvas_native_webgpu_compute_pass_encoder_set_bind_group(ptr->GetComputePass(), index,
                                                                     bindGroup,
                                                                     data, count, start, offset_length);
        });
    } else {
        canvas_native_webgpu_compute_pass_encoder_set_bind_group(ptr->GetComputePass(), index,
                                                                 bindGroup,
                                                                 nullptr, 0, 0, 0);
    }
}

void GPUComputePassEncoderImpl::SetPipeline(const v8::FunctionCallbackInfo<v8::Value> &args) {
    auto *ptr = GetPointer(args.This());
    if (ptr == nullptr) {
        return;
    }

    auto pipelineVal = args[0];
    if (pipelineVal->IsObject()) {
        auto pipeline = GPUComputePipelineImpl::GetPointer(pipelineVal.As<v8::Object>());
        if (pipeline != nullptr) {
            canvas_native_webgpu_compute_pass_encoder_set_pipeline(ptr->GetComputePass(),
                                                                   pipeline->GetGPUPipeline());
        }
    }
}
