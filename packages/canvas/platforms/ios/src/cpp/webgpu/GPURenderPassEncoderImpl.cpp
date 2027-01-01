//
// Created by Osei Fortune on 01/07/2024.
//

#include "GPURenderPassEncoderImpl.h"
#include "Caches.h"
#include "GPURenderPipelineImpl.h"
#include "GPUBufferImpl.h"
#include "GPURenderBundleImpl.h"
#include "GPUQuerySetImpl.h"
#include "GPUBindGroupImpl.h"

static void SetImmediateBytes(GPURenderPassEncoderImpl *encoder, uint32_t rangeOffset,
                              const v8::Local<v8::Value> &data, double offset, double size) {
    WithByteRange(data, offset, size, [&](const uint8_t *bytes, size_t len) {
        canvas_native_webgpu_render_pass_encoder_set_immediates(encoder->GetPass(), rangeOffset,
                                                           bytes, len);
    });
}

static void FastSetImmediates(v8::Local<v8::Object> receiver_obj, uint32_t rangeOffset,
                              v8::Local<v8::Value> data, double offset, double size) {
    auto *ptr = GPURenderPassEncoderImpl::GetPointer(receiver_obj);
    if (ptr != nullptr) {
        SetImmediateBytes(ptr, rangeOffset, data, offset, size);
    }
}

static v8::CFunction fast_set_immediates_ = v8::CFunction::Make(FastSetImmediates);

/// `setImmediates(rangeOffset, data, dataOffset, size)`, the last two in bytes.
static void SetImmediates(const v8::FunctionCallbackInfo<v8::Value> &args) {
    auto *ptr = GPURenderPassEncoderImpl::GetPointer(args.This());
    if (ptr == nullptr || !args[3]->IsNumber()) {
        return;
    }
    auto context = args.GetIsolate()->GetCurrentContext();
    SetImmediateBytes(ptr, args[0]->Uint32Value(context).FromMaybe(0), args[1],
                      args[2]->NumberValue(context).FromMaybe(0), args[3].As<v8::Number>()->Value());
}

GPURenderPassEncoderImpl::GPURenderPassEncoderImpl(const CanvasGPURenderPassEncoder *pass) : pass_(
        pass) {}

v8::CFunction GPURenderPassEncoderImpl::fast_draw_ = v8::CFunction::Make(
        GPURenderPassEncoderImpl::FastDraw);
v8::CFunction GPURenderPassEncoderImpl::fast_draw_indexed_ = v8::CFunction::Make(
        GPURenderPassEncoderImpl::FastDrawIndexed);
v8::CFunction GPURenderPassEncoderImpl::fast_set_pipeline_ = v8::CFunction::Make(
        GPURenderPassEncoderImpl::FastSetPipeline);
v8::CFunction GPURenderPassEncoderImpl::fast_set_vertex_buffer_ = v8::CFunction::Make(
        GPURenderPassEncoderImpl::FastSetVertexBuffer);

v8::CFunction GPURenderPassEncoderImpl::fast_set_bind_group_[2] = {
        v8::CFunction::Make(GPURenderPassEncoderImpl::FastSetBindGroupNoOffsets),
        v8::CFunction::Make(GPURenderPassEncoderImpl::FastSetBindGroup),
};

v8::CFunction GPURenderPassEncoderImpl::fast_set_scissor_rect_ = v8::CFunction::Make(
        GPURenderPassEncoderImpl::FastSetScissorRect);
v8::CFunction GPURenderPassEncoderImpl::fast_set_viewport_ = v8::CFunction::Make(
        GPURenderPassEncoderImpl::FastSetViewport);
v8::CFunction GPURenderPassEncoderImpl::fast_set_stencil_reference_ = v8::CFunction::Make(
        GPURenderPassEncoderImpl::FastSetStencilReference);
v8::CFunction GPURenderPassEncoderImpl::fast_begin_occlusion_query_ = v8::CFunction::Make(
        GPURenderPassEncoderImpl::FastBeginOcclusionQuery);
v8::CFunction GPURenderPassEncoderImpl::fast_end_occlusion_query_ = v8::CFunction::Make(
        GPURenderPassEncoderImpl::FastEndOcclusionQuery);
v8::CFunction GPURenderPassEncoderImpl::fast_draw_indirect_ = v8::CFunction::Make(
        GPURenderPassEncoderImpl::FastDrawIndirect);
v8::CFunction GPURenderPassEncoderImpl::fast_draw_indexed_indirect_ = v8::CFunction::Make(
        GPURenderPassEncoderImpl::FastDrawIndexedIndirect);
v8::CFunction GPURenderPassEncoderImpl::fast_end_ = v8::CFunction::Make(
        GPURenderPassEncoderImpl::FastEnd);
v8::CFunction GPURenderPassEncoderImpl::fast_destroy_ = v8::CFunction::Make(
        GPURenderPassEncoderImpl::FastDestroy);

void GPURenderPassEncoderImpl::FastEnd(v8::Local<v8::Object> receiver_obj) {
    auto *ptr = GetPointer(receiver_obj);
    if (ptr == nullptr) {
        return;
    }
    canvas_native_webgpu_render_pass_encoder_end(ptr->GetPass());
}

void GPURenderPassEncoderImpl::FastDestroy(v8::Local<v8::Object> receiver_obj) {
    auto *ptr = GetPointer(receiver_obj);
    if (ptr == nullptr) {
        return;
    }
    ptr->Release();
}

void GPURenderPassEncoderImpl::FastSetScissorRect(v8::Local<v8::Object> receiver_obj, uint32_t x,
                                                  uint32_t y, uint32_t width, uint32_t height) {
    auto *ptr = GetPointer(receiver_obj);
    if (ptr == nullptr) {
        return;
    }
    canvas_native_webgpu_render_pass_encoder_set_scissor_rect(ptr->GetPass(), x, y, width, height);
}

void GPURenderPassEncoderImpl::FastSetViewport(v8::Local<v8::Object> receiver_obj, double x,
                                               double y, double width, double height,
                                               double minDepth, double maxDepth) {
    auto *ptr = GetPointer(receiver_obj);
    if (ptr == nullptr) {
        return;
    }
    canvas_native_webgpu_render_pass_encoder_set_viewport(ptr->GetPass(), (float) x, (float) y,
                                                          (float) width, (float) height,
                                                          (float) minDepth, (float) maxDepth);
}

void GPURenderPassEncoderImpl::FastSetStencilReference(v8::Local<v8::Object> receiver_obj,
                                                       uint32_t reference) {
    auto *ptr = GetPointer(receiver_obj);
    if (ptr == nullptr) {
        return;
    }
    canvas_native_webgpu_render_pass_encoder_set_stencil_reference(ptr->GetPass(), reference);
}

void GPURenderPassEncoderImpl::FastBeginOcclusionQuery(v8::Local<v8::Object> receiver_obj,
                                                       uint32_t queryIndex) {
    auto *ptr = GetPointer(receiver_obj);
    if (ptr == nullptr) {
        return;
    }
    canvas_native_webgpu_render_pass_encoder_begin_occlusion_query(ptr->GetPass(), queryIndex);
}

void GPURenderPassEncoderImpl::FastEndOcclusionQuery(v8::Local<v8::Object> receiver_obj) {
    auto *ptr = GetPointer(receiver_obj);
    if (ptr == nullptr) {
        return;
    }
    canvas_native_webgpu_render_pass_encoder_end_occlusion_query(ptr->GetPass());
}

void GPURenderPassEncoderImpl::FastDrawIndirect(v8::Local<v8::Object> receiver_obj,
                                                v8::Local<v8::Object> buffer_obj, double offset) {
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
    canvas_native_webgpu_render_pass_encoder_draw_indirect(ptr->GetPass(), buffer->GetGPUBuffer(),
                                                           (uint64_t) offset);
}

void GPURenderPassEncoderImpl::FastDrawIndexedIndirect(v8::Local<v8::Object> receiver_obj,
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
    canvas_native_webgpu_render_pass_encoder_draw_indexed_indirect(ptr->GetPass(),
                                                                   buffer->GetGPUBuffer(),
                                                                   (uint64_t) offset);
}

void GPURenderPassEncoderImpl::FastDraw(v8::Local<v8::Object> receiver_obj, uint32_t vertexCount,
                                        uint32_t instanceCount, uint32_t firstVertex,
                                        uint32_t firstInstance) {
    auto *ptr = GetPointer(receiver_obj);
    if (ptr == nullptr) {
        return;
    }
    canvas_native_webgpu_render_pass_encoder_draw(ptr->GetPass(), vertexCount, instanceCount,
                                                  firstVertex, firstInstance);
}

void GPURenderPassEncoderImpl::FastDrawIndexed(v8::Local<v8::Object> receiver_obj,
                                               uint32_t indexCount, uint32_t instanceCount,
                                               uint32_t firstIndex, int32_t baseVertex,
                                               uint32_t firstInstance) {
    auto *ptr = GetPointer(receiver_obj);
    if (ptr == nullptr) {
        return;
    }
    canvas_native_webgpu_render_pass_encoder_draw_indexed(ptr->GetPass(), indexCount, instanceCount,
                                                          firstIndex, baseVertex, firstInstance);
}

v8::CFunction GPURenderPassEncoderImpl::fast_set_index_buffer_ = v8::CFunction::Make(
        GPURenderPassEncoderImpl::FastSetIndexBuffer);

void GPURenderPassEncoderImpl::FastSetIndexBuffer(v8::Local<v8::Object> receiver_obj,
                               v8::Local<v8::Object> buffer_obj, uint32_t indexFormat,
                               double offset, double size) {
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
    auto fmt = indexFormat == 0 ? CanvasIndexFormatUint16 : CanvasIndexFormatUint32;
    canvas_native_webgpu_render_pass_encoder_set_index_buffer(ptr->GetPass(), buffer->GetGPUBuffer(), fmt,
                                 (int64_t) offset, (int64_t) size);
}

void GPURenderPassEncoderImpl::FastSetPipeline(v8::Local<v8::Object> receiver_obj,
                                               v8::Local<v8::Object> pipeline_obj) {
    auto *ptr = GetPointer(receiver_obj);
    if (ptr == nullptr) {
        return;
    }
    if (GetNativeType(pipeline_obj) != NativeType::GPURenderPipeline) {
        return;
    }
    auto pipeline = GPURenderPipelineImpl::GetPointer(pipeline_obj);
    if (pipeline == nullptr) {
        return;
    }
    canvas_native_webgpu_render_pass_encoder_set_pipeline(ptr->GetPass(),
                                                          pipeline->GetGPUPipeline());
}

// offset/size are int64_t on the Rust side, -1 meaning unspecified.
void GPURenderPassEncoderImpl::FastSetVertexBuffer(v8::Local<v8::Object> receiver_obj,
                                                   uint32_t slot,
                                                   v8::Local<v8::Object> buffer_obj, double offset,
                                                   double size) {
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
    canvas_native_webgpu_render_pass_encoder_set_vertex_buffer(ptr->GetPass(), slot,
                                                               buffer->GetGPUBuffer(),
                                                               (int64_t) offset, (int64_t) size);
}

void GPURenderPassEncoderImpl::FastSetBindGroupNoOffsets(v8::Local<v8::Object> receiver_obj,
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
    canvas_native_webgpu_render_pass_encoder_set_bind_group(ptr->GetPass(), index, bindGroup,
                                                            nullptr, 0, 0, 0);
}

void GPURenderPassEncoderImpl::FastSetBindGroup(v8::Local<v8::Object> receiver_obj, uint32_t index,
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
            canvas_native_webgpu_render_pass_encoder_set_bind_group(
                    ptr->GetPass(), index, bindGroup,
                    data, count,
                    static_cast<size_t>(start), static_cast<size_t>(length));
        });
        return;
    }

    canvas_native_webgpu_render_pass_encoder_set_bind_group(ptr->GetPass(), index, bindGroup,
                                                            nullptr, 0, 0, 0);
}

const CanvasGPURenderPassEncoder *GPURenderPassEncoderImpl::GetPass() {
    return this->pass_.get();
}


void GPURenderPassEncoderImpl::Init(v8::Local<v8::Object> canvasModule, v8::Isolate *isolate) {
    v8::Locker locker(isolate);
    v8::Isolate::Scope isolate_scope(isolate);
    v8::HandleScope handle_scope(isolate);

    auto ctor = GetCtor(isolate);
    auto context = isolate->GetCurrentContext();
    auto func = ctor->GetFunction(context).ToLocalChecked();

    canvasModule->Set(context, ConvertToV8String(isolate, "GPURenderPassEncoder"),
                      func).FromJust();
}

GPURenderPassEncoderImpl *
GPURenderPassEncoderImpl::GetPointer(const v8::Local<v8::Object> &object) {
    auto ptr = object->GetAlignedPointerFromInternalField(0, ObjectWrapperImpl::kInternalFieldTag);
    if (ptr == nullptr) {
        return nullptr;
    }
    return static_cast<GPURenderPassEncoderImpl *>(ptr);
}

v8::Local<v8::FunctionTemplate> GPURenderPassEncoderImpl::GetCtor(v8::Isolate *isolate) {
    auto cache = Caches::Get(isolate);
    auto ctor = cache->GPURenderPassEncoderTmpl.get();
    if (ctor != nullptr) {
        return ctor->Get(isolate);
    }

    v8::Local<v8::FunctionTemplate> ctorTmpl = v8::FunctionTemplate::New(isolate);
    ctorTmpl->InstanceTemplate()->SetInternalFieldCount(2);
    ctorTmpl->SetClassName(ConvertToV8String(isolate, "GPURenderPassEncoder"));

    auto tmpl = ctorTmpl->InstanceTemplate();
    tmpl->SetInternalFieldCount(2);

    tmpl->SetLazyDataProperty(
            ConvertToV8String(isolate, "label"),
            GetLabel
    );
    SetFastMethod(isolate, tmpl, "beginOcclusionQuery", BeginOcclusionQuery, &fast_begin_occlusion_query_,
                  v8::Local<v8::Value>());

    SetFastMethod(isolate, tmpl, "draw", Draw, &fast_draw_, v8::Local<v8::Value>());

    SetFastMethod(isolate, tmpl, "drawIndexed", DrawIndexed, &fast_draw_indexed_,
                  v8::Local<v8::Value>());
    SetFastMethod(isolate, tmpl, "drawIndexedIndirect", DrawIndexedIndirect, &fast_draw_indexed_indirect_,
                  v8::Local<v8::Value>());
    SetFastMethod(isolate, tmpl, "drawIndirect", DrawIndirect, &fast_draw_indirect_,
                  v8::Local<v8::Value>());

    tmpl->Set(
            ConvertToV8String(isolate, "multiDrawIndexedIndirect"),
            v8::FunctionTemplate::New(isolate, &MultiDrawIndexedIndirect));

    tmpl->Set(
            ConvertToV8String(isolate, "multiDrawIndirect"),
            v8::FunctionTemplate::New(isolate, &MultiDrawIndirect));

    SetFastMethod(isolate, tmpl, "end", End, &fast_end_, v8::Local<v8::Value>());
    SetFastMethod(isolate, tmpl, "endOcclusionQuery", EndOcclusionQuery, &fast_end_occlusion_query_,
                  v8::Local<v8::Value>());

    tmpl->Set(
            ConvertToV8String(isolate, "executeBundles"),
            v8::FunctionTemplate::New(isolate, &ExecuteBundles));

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

    tmpl->Set(
            ConvertToV8String(isolate, "setBlendConstant"),
            v8::FunctionTemplate::New(isolate, &SetBlendConstant));
    SetFastMethod(isolate, tmpl, "setIndexBuffer", SetIndexBuffer, &fast_set_index_buffer_,
                  v8::Local<v8::Value>());

    SetFastMethod(isolate, tmpl, "setImmediates", SetImmediates, &fast_set_immediates_,
                  v8::Local<v8::Value>());
    SetFastMethod(isolate, tmpl, "setPipeline", SetPipeline, &fast_set_pipeline_,
                  v8::Local<v8::Value>());
    SetFastMethod(isolate, tmpl, "setScissorRect", SetScissorRect, &fast_set_scissor_rect_,
                  v8::Local<v8::Value>());
    SetFastMethod(isolate, tmpl, "setStencilReference", SetStencilReference, &fast_set_stencil_reference_,
                  v8::Local<v8::Value>());

    SetFastMethod(isolate, tmpl, "setVertexBuffer", SetVertexBuffer, &fast_set_vertex_buffer_,
                  v8::Local<v8::Value>());
    SetFastMethod(isolate, tmpl, "setViewport", SetViewport, &fast_set_viewport_,
                  v8::Local<v8::Value>());

    SetFastMethod(isolate, tmpl, "destroy", Destroy, &fast_destroy_, v8::Local<v8::Value>());

    cache->GPURenderPassEncoderTmpl =
            std::make_unique<v8::Persistent<v8::FunctionTemplate>>(isolate, ctorTmpl);
    return ctorTmpl;
}


void GPURenderPassEncoderImpl::Destroy(const v8::FunctionCallbackInfo<v8::Value> &args) {
    auto ptr = GetPointer(args.This());
    if (ptr != nullptr) {
        ptr->Release();
    }
}

void
GPURenderPassEncoderImpl::GetLabel(v8::Local<v8::Name> name,
                                   const v8::PropertyCallbackInfo<v8::Value> &info) {
    auto ptr = GetPointer(info.Holder());
    if (ptr != nullptr) {
        auto label = canvas_native_webgpu_render_pass_encoder_get_label(ptr->pass_.get());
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
GPURenderPassEncoderImpl::BeginOcclusionQuery(const v8::FunctionCallbackInfo<v8::Value> &args) {
    auto *ptr = GetPointer(args.This());
    if (ptr == nullptr) {
        return;
    }
    auto isolate = args.GetIsolate();
    auto context = isolate->GetCurrentContext();

    auto queryIndexVal = args[0];
    if (queryIndexVal->IsUint32()) {
        auto queryIndex = queryIndexVal->Uint32Value(context).FromJust();
        canvas_native_webgpu_render_pass_encoder_begin_occlusion_query(ptr->GetPass(), queryIndex);
    }
}


void GPURenderPassEncoderImpl::Draw(const v8::FunctionCallbackInfo<v8::Value> &args) {
    auto *ptr = GetPointer(args.This());
    if (ptr == nullptr) {
        return;
    }

    auto vertexCountVal = args[0];
    auto instanceCountVal = args[1];
    uint32_t instanceCount = 1;
    uint32_t firstVertex = 0;
    uint32_t firstInstance = 0;
    auto firstVertexVal = args[2];
    auto firstInstanceVal = args[3];

    if (vertexCountVal->IsUint32()) {
        auto vertexCount = vertexCountVal.As<v8::Uint32>()->Value();

        if (instanceCountVal->IsUint32()) {
            instanceCount = instanceCountVal.As<v8::Uint32>()->Value();
        }

        if (firstVertexVal->IsUint32()) {
            firstVertex = firstVertexVal.As<v8::Uint32>()->Value();
        }

        if (firstInstanceVal->IsUint32()) {
            firstInstance = firstInstanceVal.As<v8::Uint32>()->Value();
        }

        canvas_native_webgpu_render_pass_encoder_draw(ptr->GetPass(), vertexCount, instanceCount,
                                                      firstVertex, firstInstance);

    }
}

void GPURenderPassEncoderImpl::DrawIndexed(const v8::FunctionCallbackInfo<v8::Value> &args) {
    auto *ptr = GetPointer(args.This());
    if (ptr == nullptr) {
        return;
    }

    auto isolate = args.GetIsolate();
    auto context = isolate->GetCurrentContext();


    uint32_t instanceCount = 1;
    uint32_t firstIndex = 0;
    int32_t baseVertex = 0;
    uint32_t firstInstance = 0;


    auto indexCountVal = args[0];
    auto instanceCountVal = args[1];
    auto firstIndexVal = args[2];
    auto baseVertexVal = args[3];
    auto firstInstanceVal = args[4];

    if (indexCountVal->IsUint32()) {

        if (instanceCountVal->IsUint32()) {
            instanceCount = instanceCountVal.As<v8::Uint32>()->Value();
        }

        if (firstIndexVal->IsUint32()) {
            firstIndex = firstIndexVal.As<v8::Uint32>()->Value();
        }

        if (baseVertexVal->IsInt32()) {
            baseVertex = baseVertexVal.As<v8::Int32>()->Value();
        }

        if (firstInstanceVal->IsUint32()) {
            firstInstance = firstInstanceVal.As<v8::Uint32>()->Value();
        }

        auto indexCount = indexCountVal->Uint32Value(
                context).FromJust();
        canvas_native_webgpu_render_pass_encoder_draw_indexed(ptr->GetPass(),
                                                              indexCount,
                                                              instanceCount, firstIndex,
                                                              baseVertex,
                                                              firstInstance);
    }


}

void
GPURenderPassEncoderImpl::DrawIndexedIndirect(const v8::FunctionCallbackInfo<v8::Value> &args) {
    auto *ptr = GetPointer(args.This());
    if (ptr == nullptr) {
        return;
    }

    auto isolate = args.GetIsolate();
    auto context = isolate->GetCurrentContext();

    auto indirectBufferVal = args[0];
    auto indirectOffsetVal = args[1];


    auto indirectBufferType = GetNativeType(indirectBufferVal);

    if (indirectBufferType == NativeType::GPUBuffer) {
        auto indirectBuffer = GPUBufferImpl::GetPointer(indirectBufferVal.As<v8::Object>());
        uint64_t offset = (uint64_t) indirectOffsetVal->NumberValue(context).FromJust();
        canvas_native_webgpu_render_pass_encoder_draw_indexed_indirect(ptr->GetPass(),
                                                                       indirectBuffer->GetGPUBuffer(),
                                                                       offset);
    }


}

void
GPURenderPassEncoderImpl::MultiDrawIndexedIndirect(
        const v8::FunctionCallbackInfo<v8::Value> &args) {
    auto *ptr = GetPointer(args.This());
    if (ptr == nullptr) {
        return;
    }

    auto isolate = args.GetIsolate();
    auto context = isolate->GetCurrentContext();

    auto indirectBufferVal = args[0];
    auto indirectOffsetVal = args[1];
    auto countVal = args[2];


    auto indirectBufferType = GetNativeType(indirectBufferVal);

    if (indirectBufferType == NativeType::GPUBuffer) {
        auto indirectBuffer = GPUBufferImpl::GetPointer(indirectBufferVal.As<v8::Object>());
        uint64_t offset = (uint64_t) indirectOffsetVal->NumberValue(context).FromJust();
        uint32_t count = countVal->Uint32Value(context).FromJust();
        if (GetNativeType(args[3]) == NativeType::GPUBuffer) {
            auto countBuffer = GPUBufferImpl::GetPointer(args[3].As<v8::Object>());
            canvas_native_webgpu_render_pass_encoder_multi_draw_indexed_indirect_count(
                    ptr->GetPass(), indirectBuffer->GetGPUBuffer(), offset,
                    countBuffer->GetGPUBuffer(),
                    (uint64_t) args[4]->NumberValue(context).FromMaybe(0), count);
        } else {
            canvas_native_webgpu_render_pass_encoder_multi_draw_indexed_indirect(
                    ptr->GetPass(), indirectBuffer->GetGPUBuffer(), offset, count);
        }
    }


}

void
GPURenderPassEncoderImpl::DrawIndirect(const v8::FunctionCallbackInfo<v8::Value> &args) {
    auto *ptr = GetPointer(args.This());
    if (ptr == nullptr) {
        return;
    }

    auto isolate = args.GetIsolate();
    auto context = isolate->GetCurrentContext();

    auto indirectBufferVal = args[0];
    auto indirectOffsetVal = args[1];


    auto indirectBufferType = GetNativeType(indirectBufferVal);

    if (indirectBufferType == NativeType::GPUBuffer) {
        auto indirectBuffer = GPUBufferImpl::GetPointer(indirectBufferVal.As<v8::Object>());
        uint64_t offset = (uint64_t) indirectOffsetVal->NumberValue(context).FromJust();
        canvas_native_webgpu_render_pass_encoder_draw_indirect(ptr->GetPass(),
                                                               indirectBuffer->GetGPUBuffer(),
                                                               offset);
    }


}

void
GPURenderPassEncoderImpl::MultiDrawIndirect(const v8::FunctionCallbackInfo<v8::Value> &args) {
    auto *ptr = GetPointer(args.This());
    if (ptr == nullptr) {
        return;
    }

    auto isolate = args.GetIsolate();
    auto context = isolate->GetCurrentContext();

    auto indirectBufferVal = args[0];
    auto indirectOffsetVal = args[1];
    auto countVal = args[2];


    auto indirectBufferType = GetNativeType(indirectBufferVal);

    if (indirectBufferType == NativeType::GPUBuffer) {
        auto indirectBuffer = GPUBufferImpl::GetPointer(indirectBufferVal.As<v8::Object>());
        uint64_t offset = (uint64_t) indirectOffsetVal->NumberValue(context).FromJust();
        uint32_t count = countVal->Uint32Value(context).FromJust();
        if (GetNativeType(args[3]) == NativeType::GPUBuffer) {
            auto countBuffer = GPUBufferImpl::GetPointer(args[3].As<v8::Object>());
            canvas_native_webgpu_render_pass_encoder_multi_draw_indirect_count(
                    ptr->GetPass(), indirectBuffer->GetGPUBuffer(), offset,
                    countBuffer->GetGPUBuffer(),
                    (uint64_t) args[4]->NumberValue(context).FromMaybe(0), count);
        } else {
            canvas_native_webgpu_render_pass_encoder_multi_draw_indirect(
                    ptr->GetPass(), indirectBuffer->GetGPUBuffer(), offset, count);
        }
    }


}

void GPURenderPassEncoderImpl::End(const v8::FunctionCallbackInfo<v8::Value> &args) {
    auto *ptr = GetPointer(args.This());
    if (ptr == nullptr) {
        return;
    }

    canvas_native_webgpu_render_pass_encoder_end(ptr->GetPass());
}

void GPURenderPassEncoderImpl::EndOcclusionQuery(const v8::FunctionCallbackInfo<v8::Value> &args) {
    auto *ptr = GetPointer(args.This());
    if (ptr == nullptr) {
        return;
    }

    canvas_native_webgpu_render_pass_encoder_end_occlusion_query(ptr->GetPass());
}

void GPURenderPassEncoderImpl::ExecuteBundles(const v8::FunctionCallbackInfo<v8::Value> &args) {
    auto *ptr = GetPointer(args.This());
    if (ptr == nullptr) {
        return;
    }

    auto isolate = args.GetIsolate();
    auto context = isolate->GetCurrentContext();

    auto bundlesVal = args[0];
    if (bundlesVal->IsArray()) {
        auto bundlesArray = bundlesVal.As<v8::Array>();
        auto len = bundlesArray->Length();
        std::vector<const CanvasGPURenderBundle *> bundles;
        for (int i = 0; i < len; i++) {
            v8::Local<v8::Value> bundleVal;
            bundlesArray->Get(context, i).ToLocal(&bundleVal);
            auto type = GetNativeType(bundleVal);
            if (type == NativeType::GPURenderBundle) {
                auto bundle = GPURenderBundleImpl::GetPointer(bundleVal.As<v8::Object>());
                bundles.emplace_back(bundle->GetBundle());
            }
        }

        if (!bundles.empty()) {
            canvas_native_webgpu_render_pass_encoder_execute_bundles(ptr->GetPass(), bundles.data(),
                                                                     bundles.size());
        }


    }
}

void
GPURenderPassEncoderImpl::InsertDebugMarker(const v8::FunctionCallbackInfo<v8::Value> &args) {
    auto *ptr = GetPointer(args.This());
    if (ptr == nullptr) {
        return;
    }

    auto isolate = args.GetIsolate();

    auto markerLabelVal = args[0];
    if (markerLabelVal->IsString()) {
        auto markerLabel = ConvertFromV8String(isolate, markerLabelVal);
        canvas_native_webgpu_render_pass_encoder_insert_debug_marker(ptr->GetPass(),
                                                                     markerLabel.c_str());
    }
}

void GPURenderPassEncoderImpl::PopDebugGroup(const v8::FunctionCallbackInfo<v8::Value> &args) {
    auto *ptr = GetPointer(args.This());
    if (ptr == nullptr) {
        return;
    }

    canvas_native_webgpu_render_pass_encoder_pop_debug_group(ptr->GetPass());
}

void GPURenderPassEncoderImpl::PushDebugGroup(const v8::FunctionCallbackInfo<v8::Value> &args) {
    auto *ptr = GetPointer(args.This());
    if (ptr == nullptr) {
        return;
    }

    auto isolate = args.GetIsolate();

    auto groupLabelVal = args[0];
    if (groupLabelVal->IsString()) {
        auto groupLabel = ConvertFromV8String(isolate, groupLabelVal);
        canvas_native_webgpu_render_pass_encoder_push_debug_group(ptr->GetPass(),
                                                                  groupLabel.c_str());
    }
}

void GPURenderPassEncoderImpl::SetBindGroup(const v8::FunctionCallbackInfo<v8::Value> &args) {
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

    auto index = indexVal->Uint32Value(context).FromJust();

    if (type == NativeType::GPUBindGroup) {
        auto group = GPUBindGroupImpl::GetPointer(bindGroupVal.As<v8::Object>());
        bindGroup = group->GetBindGroup();
    }

    if (dynamicOffsets->IsUint32Array()) {
        auto buf = dynamicOffsets.As<v8::Uint32Array>();
        auto start = dynamicOffsetsStart->IsNumber()
                     ? static_cast<size_t>(dynamicOffsetsStart.As<v8::Number>()->Value())
                     : 0;
        auto offset_length = dynamicOffsetsLength->IsNumber()
                             ? static_cast<size_t>(dynamicOffsetsLength.As<v8::Number>()->Value())
                             : buf->Length();
        WithTypedArrayData<uint32_t>(buf, [&](const uint32_t *data, size_t count) {
            canvas_native_webgpu_render_pass_encoder_set_bind_group(ptr->GetPass(), index,
                                                                    bindGroup,
                                                                    data, count, start, offset_length);
        });
    } else {
        canvas_native_webgpu_render_pass_encoder_set_bind_group(ptr->GetPass(), index,
                                                                bindGroup,
                                                                nullptr, 0, 0, 0);
    }
}

void GPURenderPassEncoderImpl::SetIndexBuffer(const v8::FunctionCallbackInfo<v8::Value> &args) {
    auto *ptr = GetPointer(args.This());
    if (ptr == nullptr) {
        return;
    }

    auto isolate = args.GetIsolate();

    auto bufferVal = args[0];
    auto indexFormatVal = args[1];
    int64_t offset = -1;
    int64_t size = -1;
    auto offsetVal = args[2];
    auto sizeVal = args[3];

    auto type = GetNativeType(bufferVal);

    if (type == NativeType::GPUBuffer) {
        auto buffer = GPUBufferImpl::GetPointer(bufferVal.As<v8::Object>());
        // 0 = uint16, 1 = uint32; the string form stays for direct callers.
        if (indexFormatVal->IsUint32()) {
            auto fmt = indexFormatVal.As<v8::Uint32>()->Value() == 0 ? CanvasIndexFormatUint16
                                                                    : CanvasIndexFormatUint32;
            if (offsetVal->IsNumber()) {
                offset = (int64_t) offsetVal.As<v8::Number>()->Value();
            }
            if (sizeVal->IsNumber()) {
                size = (int64_t) sizeVal.As<v8::Number>()->Value();
            }
            canvas_native_webgpu_render_pass_encoder_set_index_buffer(ptr->GetPass(), buffer->GetGPUBuffer(), fmt, offset, size);
            return;
        }

        auto indexFormat = ConvertFromV8String(isolate, indexFormatVal);
        if (offsetVal->IsNumber()) {
            offset = (int64_t) offsetVal.As<v8::Number>()->Value();
        }

        if (sizeVal->IsNumber()) {
            size = (int64_t) sizeVal.As<v8::Number>()->Value();
        }

        if (indexFormat == "uint16") {
            canvas_native_webgpu_render_pass_encoder_set_index_buffer(ptr->GetPass(),
                                                                      buffer->GetGPUBuffer(),
                                                                      CanvasIndexFormatUint16,
                                                                      offset,
                                                                      size);
        } else if (indexFormat == "uint32") {
            canvas_native_webgpu_render_pass_encoder_set_index_buffer(ptr->GetPass(),
                                                                      buffer->GetGPUBuffer(),
                                                                      CanvasIndexFormatUint32,
                                                                      offset,
                                                                      size);
        }


    }
}

void GPURenderPassEncoderImpl::SetBlendConstant(const v8::FunctionCallbackInfo<v8::Value> &args) {
    auto *ptr = GetPointer(args.This());
    if (ptr == nullptr) {
        return;
    }

    auto isolate = args.GetIsolate();

    auto colorVal = args[0];

    if (colorVal->IsObject() || colorVal->IsArray()) {

        auto color = ParseColor(isolate, colorVal);

        if (color.tag == CanvasOptionalColorSome) {
            canvas_native_webgpu_render_pass_encoder_set_blend_constant(ptr->GetPass(),
                                                                        &color.some);
        }
    }

}

void GPURenderPassEncoderImpl::SetPipeline(const v8::FunctionCallbackInfo<v8::Value> &args) {
    auto *ptr = GetPointer(args.This());
    if (ptr == nullptr) {
        return;
    }

    auto pipelineVal = args[0];
    if (GetNativeType(pipelineVal) == NativeType::GPURenderPipeline) {
        auto pipeline = GPURenderPipelineImpl::GetPointer(pipelineVal.As<v8::Object>());
        canvas_native_webgpu_render_pass_encoder_set_pipeline(ptr->GetPass(),
                                                              pipeline->GetGPUPipeline());
    }
}

void GPURenderPassEncoderImpl::SetScissorRect(const v8::FunctionCallbackInfo<v8::Value> &args) {
    auto *ptr = GetPointer(args.This());
    if (ptr == nullptr) {
        return;
    }

    auto x = args[0];
    auto y = args[1];
    auto width = args[2];
    auto height = args[3];

    auto isolate = args.GetIsolate();
    auto context = isolate->GetCurrentContext();

    canvas_native_webgpu_render_pass_encoder_set_scissor_rect(ptr->GetPass(),
                                                              x->Uint32Value(context).FromJust(),
                                                              y->Uint32Value(context).FromJust(),
                                                              width->Uint32Value(
                                                                      context).FromJust(),
                                                              height->Uint32Value(
                                                                      context).FromJust());
}

void
GPURenderPassEncoderImpl::SetStencilReference(const v8::FunctionCallbackInfo<v8::Value> &args) {
    auto *ptr = GetPointer(args.This());
    if (ptr == nullptr) {
        return;
    }
    auto isolate = args.GetIsolate();
    auto context = isolate->GetCurrentContext();

    auto reference = args[0];

    if (reference->IsUint32()) {
        canvas_native_webgpu_render_pass_encoder_set_stencil_reference(ptr->GetPass(),
                                                                       reference->Uint32Value(
                                                                               context).FromJust());
    }


}


void GPURenderPassEncoderImpl::SetVertexBuffer(const v8::FunctionCallbackInfo<v8::Value> &args) {
    auto *ptr = GetPointer(args.This());
    if (ptr == nullptr) {
        return;
    }

    auto slotVal = args[0];
    auto bufferVal = args[1];
    int64_t offset = -1;
    int64_t size = -1;
    auto offsetVal = args[2];
    auto sizeVal = args[3];
    auto type = GetNativeType(bufferVal);
    auto isolate = args.GetIsolate();
    if (type == NativeType::GPUBuffer) {
        auto context = isolate->GetCurrentContext();
        auto slot = slotVal->ToUint32(context).ToLocalChecked();


        auto buffer = GPUBufferImpl::GetPointer(bufferVal.As<v8::Object>());

        if (offsetVal->IsNumber()) {
            offset = (int64_t) offsetVal.As<v8::Number>()->Value();
        }

        if (sizeVal->IsNumber()) {
            size = (int64_t) sizeVal.As<v8::Number>()->Value();
        }

        canvas_native_webgpu_render_pass_encoder_set_vertex_buffer(ptr->GetPass(), slot->Value(),
                                                                   buffer->GetGPUBuffer(), offset,
                                                                   size);

    }
}

void GPURenderPassEncoderImpl::SetViewport(const v8::FunctionCallbackInfo<v8::Value> &args) {
    auto *ptr = GetPointer(args.This());
    if (ptr == nullptr) {
        return;
    }

    auto xVal = args[0];
    auto yVal = args[1];
    auto widthVal = args[2];
    auto heightVal = args[3];

    auto minDepthVal = args[4];
    auto maxDepthVal = args[5];

    auto isolate = args.GetIsolate();
    auto context = isolate->GetCurrentContext();


    auto x = (float) xVal->NumberValue(
            context).FromJust();
    auto y = (float) yVal->NumberValue(
            context).FromJust();
    auto width = (float) widthVal->NumberValue(
            context).FromJust();
    auto height = (float) heightVal->NumberValue(
            context).FromJust();

    auto minDepth = (float) minDepthVal->NumberValue(
            context).FromJust();
    auto maxDepth = (float) maxDepthVal->NumberValue(
            context).FromJust();

    canvas_native_webgpu_render_pass_encoder_set_viewport(ptr->GetPass(), x, y, width, height,
                                                          minDepth, maxDepth);

}
