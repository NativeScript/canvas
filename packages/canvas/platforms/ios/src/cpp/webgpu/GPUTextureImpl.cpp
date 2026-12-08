//
// Created by Osei Fortune on 21/06/2024.
//

#include "GPUTextureImpl.h"
#include <algorithm>
#include <initializer_list>
#include <limits>
#include <string_view>
#include "Caches.h"
#include "GPUTextureViewImpl.h"
#include "GPULabel.h"

namespace {

int64_t FormatBytesPerPixelTimes2(const CanvasGPUTextureFormat &fmt) {
    switch (fmt.tag) {
        case CanvasGPUTextureFormatBc1RgbaUnorm:
        case CanvasGPUTextureFormatBc1RgbaUnormSrgb:
        case CanvasGPUTextureFormatBc4RUnorm:
        case CanvasGPUTextureFormatBc4RSnorm:
        case CanvasGPUTextureFormatEtc2Rgb8Unorm:
        case CanvasGPUTextureFormatEtc2Rgb8UnormSrgb:
        case CanvasGPUTextureFormatEtc2Rgb8A1Unorm:
        case CanvasGPUTextureFormatEtc2Rgb8A1UnormSrgb:
        case CanvasGPUTextureFormatEacR11Unorm:
        case CanvasGPUTextureFormatEacR11Snorm:
            return 1;
        case CanvasGPUTextureFormatR8Unorm:
        case CanvasGPUTextureFormatR8Snorm:
        case CanvasGPUTextureFormatR8Uint:
        case CanvasGPUTextureFormatR8Sint:
        case CanvasGPUTextureFormatStencil8:
        case CanvasGPUTextureFormatBc2RgbaUnorm:
        case CanvasGPUTextureFormatBc2RgbaUnormSrgb:
        case CanvasGPUTextureFormatBc3RgbaUnorm:
        case CanvasGPUTextureFormatBc3RgbaUnormSrgb:
        case CanvasGPUTextureFormatBc5RgUnorm:
        case CanvasGPUTextureFormatBc5RgSnorm:
        case CanvasGPUTextureFormatBc6hRgbUfloat:
        case CanvasGPUTextureFormatBc6hRgbFloat:
        case CanvasGPUTextureFormatBc7RgbaUnorm:
        case CanvasGPUTextureFormatBc7RgbaUnormSrgb:
        case CanvasGPUTextureFormatEtc2Rgba8Unorm:
        case CanvasGPUTextureFormatEtc2Rgba8UnormSrgb:
        case CanvasGPUTextureFormatEacRg11Unorm:
        case CanvasGPUTextureFormatEacRg11Snorm:
        case CanvasGPUTextureFormatAstc:
            return 2;
        case CanvasGPUTextureFormatNV12:
            return 3;
        case CanvasGPUTextureFormatR16Uint:
        case CanvasGPUTextureFormatR16Sint:
        case CanvasGPUTextureFormatR16Unorm:
        case CanvasGPUTextureFormatR16Snorm:
        case CanvasGPUTextureFormatR16Float:
        case CanvasGPUTextureFormatRg8Unorm:
        case CanvasGPUTextureFormatRg8Snorm:
        case CanvasGPUTextureFormatRg8Uint:
        case CanvasGPUTextureFormatRg8Sint:
        case CanvasGPUTextureFormatDepth16Unorm:
            return 4;
        case CanvasGPUTextureFormatP010:
            return 6;
        case CanvasGPUTextureFormatR32Uint:
        case CanvasGPUTextureFormatR32Sint:
        case CanvasGPUTextureFormatR32Float:
        case CanvasGPUTextureFormatRg16Uint:
        case CanvasGPUTextureFormatRg16Sint:
        case CanvasGPUTextureFormatRg16Unorm:
        case CanvasGPUTextureFormatRg16Snorm:
        case CanvasGPUTextureFormatRg16Float:
        case CanvasGPUTextureFormatRgba8Unorm:
        case CanvasGPUTextureFormatRgba8UnormSrgb:
        case CanvasGPUTextureFormatRgba8Snorm:
        case CanvasGPUTextureFormatRgba8Uint:
        case CanvasGPUTextureFormatRgba8Sint:
        case CanvasGPUTextureFormatBgra8Unorm:
        case CanvasGPUTextureFormatBgra8UnormSrgb:
        case CanvasGPUTextureFormatRgb9e5Ufloat:
        case CanvasGPUTextureFormatRgb10a2Uint:
        case CanvasGPUTextureFormatRgb10a2Unorm:
        case CanvasGPUTextureFormatRg11b10UFloat:
        case CanvasGPUTextureFormatDepth24Plus:
        case CanvasGPUTextureFormatDepth24PlusStencil8:
        case CanvasGPUTextureFormatDepth32Float:
            return 8;
        case CanvasGPUTextureFormatR64Uint:
        case CanvasGPUTextureFormatRg32Uint:
        case CanvasGPUTextureFormatRg32Sint:
        case CanvasGPUTextureFormatRg32Float:
        case CanvasGPUTextureFormatRgba16Uint:
        case CanvasGPUTextureFormatRgba16Sint:
        case CanvasGPUTextureFormatRgba16Unorm:
        case CanvasGPUTextureFormatRgba16Snorm:
        case CanvasGPUTextureFormatRgba16Float:
        case CanvasGPUTextureFormatDepth32FloatStencil8:
            return 16;
        case CanvasGPUTextureFormatRgba32Uint:
        case CanvasGPUTextureFormatRgba32Sint:
        case CanvasGPUTextureFormatRgba32Float:
            return 32;
    }
    return 8;
}

}

int64_t GPUTextureImpl::EstimateByteSize(const CanvasGPUTexture *texture) {
    if (texture == nullptr) {
        return 0;
    }
    uint64_t width = canvas_native_webgpu_texture_get_width(texture);
    uint64_t height = canvas_native_webgpu_texture_get_height(texture);
    if (width == 0 || height == 0) {
        return 0;
    }
    uint64_t depth = std::max<uint32_t>(1, canvas_native_webgpu_texture_get_depth_or_array_layers(texture));
    uint64_t samples = std::max<uint32_t>(1, canvas_native_webgpu_texture_get_sample_count(texture));
    uint32_t mips = canvas_native_webgpu_texture_get_mip_level_count(texture);
    auto fmt = canvas_native_webgpu_texture_get_format(texture);
    uint64_t bpp2 = static_cast<uint64_t>(FormatBytesPerPixelTimes2(fmt));
    constexpr int64_t kMax = std::numeric_limits<int64_t>::max();
    uint64_t total = bpp2;
    for (uint64_t factor : {width, height, depth, samples}) {
        if (__builtin_mul_overflow(total, factor, &total)) {
            return kMax;
        }
    }
    total /= 2;
    if (mips > 1) {
        if (__builtin_mul_overflow(total, uint64_t{4}, &total)) {
            return kMax;
        }
        total /= 3;
    }
    return total > static_cast<uint64_t>(kMax) ? kMax : static_cast<int64_t>(total);
}

GPUTextureImpl::GPUTextureImpl(const CanvasGPUTexture *texture) : texture_(texture) {}

const CanvasGPUTexture *GPUTextureImpl::GetTexture() {
    return this->texture_.get();
}


void GPUTextureImpl::Init(v8::Local<v8::Object> canvasModule, v8::Isolate *isolate) {
    v8::Locker locker(isolate);
    v8::Isolate::Scope isolate_scope(isolate);
    v8::HandleScope handle_scope(isolate);

    auto ctor = GetCtor(isolate);
    auto context = isolate->GetCurrentContext();
    auto func = ctor->GetFunction(context).ToLocalChecked();

    canvasModule->Set(context, ConvertToV8String(isolate, "GPUTexture"), func).FromJust();
}

GPUTextureImpl *GPUTextureImpl::GetPointer(const v8::Local<v8::Object> &object) {
    auto ptr = object->GetAlignedPointerFromInternalField(0, ObjectWrapperImpl::kInternalFieldTag);
    if (ptr == nullptr) {
        return nullptr;
    }
    return static_cast<GPUTextureImpl *>(ptr);
}

v8::Local<v8::FunctionTemplate> GPUTextureImpl::GetCtor(v8::Isolate *isolate) {
    auto cache = Caches::Get(isolate);
    auto ctor = cache->GPUTextureTmpl.get();
    if (ctor != nullptr) {
        return ctor->Get(isolate);
    }

    v8::Local<v8::FunctionTemplate> ctorTmpl = v8::FunctionTemplate::New(isolate);
    ctorTmpl->InstanceTemplate()->SetInternalFieldCount(2);
    ctorTmpl->SetClassName(ConvertToV8String(isolate, "GPUTexture"));

    auto tmpl = ctorTmpl->InstanceTemplate();
    tmpl->SetInternalFieldCount(2);

    tmpl->SetLazyDataProperty(
            ConvertToV8String(isolate, "label"),
            GetLabel
    );

    tmpl->Set(
            ConvertToV8String(isolate, "destroy"),
            v8::FunctionTemplate::New(isolate, &Destroy));

    tmpl->Set(
            ConvertToV8String(isolate, "__releaseHandle"),
            v8::FunctionTemplate::New(isolate, &ReleaseHandle));


    tmpl->SetLazyDataProperty(
            ConvertToV8String(isolate, "width"),
            GetWidth
    );


    tmpl->SetLazyDataProperty(
            ConvertToV8String(isolate, "height"),
            GetHeight
    );

    tmpl->SetLazyDataProperty(
            ConvertToV8String(isolate, "format"),
            GetFormat
    );

    tmpl->SetLazyDataProperty(
            ConvertToV8String(isolate, "usage"),
            GetUsage
    );


    tmpl->SetLazyDataProperty(
            ConvertToV8String(isolate, "depthOrArrayLayers"),
            GetDepthOrArrayLayers
    );


    tmpl->SetLazyDataProperty(
            ConvertToV8String(isolate, "dimension"),
            GetDimension
    );


    tmpl->SetLazyDataProperty(
            ConvertToV8String(isolate, "sampleCount"),
            GetSampleCount
    );


    tmpl->SetLazyDataProperty(
            ConvertToV8String(isolate, "mipLevelCount"),
            GetMipLevelCount
    );

    tmpl->Set(
            ConvertToV8String(isolate, "createView"),
            v8::FunctionTemplate::New(isolate, &CreateView));

    cache->GPUTextureTmpl =
            std::make_unique<v8::Persistent<v8::FunctionTemplate>>(isolate, ctorTmpl);
    return ctorTmpl;
}


void
GPUTextureImpl::GetLabel(v8::Local<v8::Name> name,
                         const v8::PropertyCallbackInfo<v8::Value> &info) {
    auto ptr = GetPointer(info.Holder());
    if (ptr != nullptr) {
        auto label = canvas_native_webgpu_texture_get_label(ptr->texture_.get());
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
GPUTextureImpl::GetDimension(v8::Local<v8::Name> name,
                             const v8::PropertyCallbackInfo<v8::Value> &info) {
    auto ptr = GetPointer(info.Holder());
    if (ptr != nullptr) {
        auto width = canvas_native_webgpu_texture_get_dimension(ptr->GetTexture());
        auto isolate = info.GetIsolate();
        switch (width) {
            case CanvasTextureDimensionD1:
                info.GetReturnValue().Set(ConvertToV8String(isolate, "1d"));
                break;
            case CanvasTextureDimensionD2:
                info.GetReturnValue().Set(ConvertToV8String(isolate, "2d"));
                break;
            case CanvasTextureDimensionD3:
                info.GetReturnValue().Set(ConvertToV8String(isolate, "3d"));
                break;
        }

        return;
    }
}


void
GPUTextureImpl::GetWidth(v8::Local<v8::Name> name,
                         const v8::PropertyCallbackInfo<v8::Value> &info) {
    auto ptr = GetPointer(info.Holder());
    if (ptr != nullptr) {
        auto width = canvas_native_webgpu_texture_get_width(ptr->GetTexture());
        info.GetReturnValue().Set(width);
        return;
    }
    info.GetReturnValue().Set(0);
}


void
GPUTextureImpl::GetHeight(v8::Local<v8::Name> name,
                          const v8::PropertyCallbackInfo<v8::Value> &info) {
    auto ptr = GetPointer(info.Holder());
    if (ptr != nullptr) {
        auto value = canvas_native_webgpu_texture_get_height(ptr->GetTexture());
        info.GetReturnValue().Set(value);
        return;
    }
    info.GetReturnValue().Set(0);
}

void
GPUTextureImpl::GetDepthOrArrayLayers(v8::Local<v8::Name> name,
                                      const v8::PropertyCallbackInfo<v8::Value> &info) {
    auto ptr = GetPointer(info.Holder());
    if (ptr != nullptr) {
        auto value = canvas_native_webgpu_texture_get_depth_or_array_layers(ptr->GetTexture());
        info.GetReturnValue().Set(value);
        return;
    }
    info.GetReturnValue().Set(0);
}


void
GPUTextureImpl::GetUsage(v8::Local<v8::Name> name,
                         const v8::PropertyCallbackInfo<v8::Value> &info) {
    auto ptr = GetPointer(info.Holder());
    if (ptr != nullptr) {
        auto value = canvas_native_webgpu_texture_get_usage(ptr->GetTexture());
        info.GetReturnValue().Set(value);
        return;
    }
    info.GetReturnValue().Set(0);
}


void
GPUTextureImpl::GetFormat(v8::Local<v8::Name> name,
                          const v8::PropertyCallbackInfo<v8::Value> &info) {
    auto ptr = GetPointer(info.Holder());
    if (ptr != nullptr) {
        auto isolate = info.GetIsolate();
        auto value = canvas_native_webgpu_texture_get_format(ptr->GetTexture());
        auto str = canvas_native_webgpu_enum_gpu_texture_to_string(value);
        info.GetReturnValue().Set(ConvertToV8String(isolate, str));
        return;
    }
    info.GetReturnValue().Set(0);
}

void
GPUTextureImpl::GetSampleCount(v8::Local<v8::Name> name,
                               const v8::PropertyCallbackInfo<v8::Value> &info) {
    auto ptr = GetPointer(info.Holder());
    if (ptr != nullptr) {
        auto value = canvas_native_webgpu_texture_get_sample_count(ptr->GetTexture());
        info.GetReturnValue().Set(value);
        return;
    }
    info.GetReturnValue().Set(0);
}

void
GPUTextureImpl::GetMipLevelCount(v8::Local<v8::Name> name,
                                 const v8::PropertyCallbackInfo<v8::Value> &info) {
    auto ptr = GetPointer(info.Holder());
    if (ptr != nullptr) {
        auto value = canvas_native_webgpu_texture_get_mip_level_count(ptr->GetTexture());
        info.GetReturnValue().Set(value);
        return;
    }
    info.GetReturnValue().Set(0);
}


void GPUTextureImpl::Destroy(const v8::FunctionCallbackInfo<v8::Value> &args) {
    GPUTextureImpl *ptr = GetPointer(args.This());
    if (ptr == nullptr) {
        return;
    }
    canvas_native_webgpu_texture_destroy(ptr->GetTexture());
    ptr->SetExternalMemory(args.GetIsolate(), 0);
}


void GPUTextureImpl::ReleaseHandle(const v8::FunctionCallbackInfo<v8::Value> &args) {
    GPUTextureImpl *ptr = GetPointer(args.This());
    if (ptr != nullptr) {
        ptr->Release();
        ptr->SetExternalMemory(args.GetIsolate(), 0);
    }
}


void GPUTextureImpl::CreateView(const v8::FunctionCallbackInfo<v8::Value> &args) {
    GPUTextureImpl *ptr = GetPointer(args.This());
    if (ptr == nullptr) {
        args.GetReturnValue().SetUndefined();
        return;
    }
    auto isolate = args.GetIsolate();
    auto context = isolate->GetCurrentContext();

    auto descVal = args[0];

    CanvasCreateTextureViewDescriptor descriptorStorage{};
    CanvasCreateTextureViewDescriptor *descriptor = nullptr;

    CanvasTextureAspect aspect = CanvasTextureAspectAll;

    CanvasImageSubresourceRange range = {
            aspect, 0, -1, 0, -1
    };

    GPULabel label;

    if (descVal->IsObject()) {
        auto cache = Caches::Get(isolate);
        auto &keys = cache->webgpu_keys_;
        descriptor = &descriptorStorage;
        descriptor->label = nullptr;
        auto descObj = descVal.As<v8::Object>();

        v8::Local<v8::Value> aspectVal;
        if (descObj->Get(context, Caches::GetKey(isolate, keys.aspect, "aspect")).ToLocal(&aspectVal) &&
            !aspectVal.IsEmpty() && aspectVal->IsString()) {
            v8::String::Utf8Value utf8(isolate, aspectVal);
            if (*utf8 != nullptr) {
                std::string_view aspectStr(*utf8, static_cast<size_t>(utf8.length()));
                if (aspectStr == "all") {
                    aspect = CanvasTextureAspectAll;
                } else if (aspectStr == "stencil-only") {
                    aspect = CanvasTextureAspectStencilOnly;
                } else if (aspectStr == "depth-only") {
                    aspect = CanvasTextureAspectDepthOnly;
                }
                range.aspect = aspect;
            }
        }

        v8::Local<v8::Value> arrayLayerCountVal;
        if (descObj->Get(context, Caches::GetKey(isolate, keys.arrayLayerCount, "arrayLayerCount")).ToLocal(
                &arrayLayerCountVal) && !arrayLayerCountVal.IsEmpty() && arrayLayerCountVal->IsInt32()) {
            range.array_layer_count = arrayLayerCountVal.As<v8::Int32>()->Value();
        }

        v8::Local<v8::Value> mipLevelCountVal;
        if (descObj->Get(context, Caches::GetKey(isolate, keys.mipLevelCount, "mipLevelCount")).ToLocal(
                &mipLevelCountVal) && !mipLevelCountVal.IsEmpty() && mipLevelCountVal->IsInt32()) {
            range.mip_level_count = mipLevelCountVal.As<v8::Int32>()->Value();
        }

        v8::Local<v8::Value> baseArrayLayerVal;
        if (descObj->Get(context, Caches::GetKey(isolate, keys.baseArrayLayer, "baseArrayLayer")).ToLocal(
                &baseArrayLayerVal) && !baseArrayLayerVal.IsEmpty() && baseArrayLayerVal->IsUint32()) {
            range.base_array_layer = baseArrayLayerVal.As<v8::Uint32>()->Value();
        }

        v8::Local<v8::Value> baseMipLevelVal;
        if (descObj->Get(context, Caches::GetKey(isolate, keys.baseMipLevel, "baseMipLevel")).ToLocal(
                &baseMipLevelVal) && !baseMipLevelVal.IsEmpty() && baseMipLevelVal->IsUint32()) {
            range.base_mip_level = baseMipLevelVal.As<v8::Uint32>()->Value();
        }

        descriptor->range = &range;

        descriptor->format = CanvasOptionalGPUTextureFormat{
                CanvasOptionalGPUTextureFormatNone
        };

        v8::Local<v8::Value> formatVal;
        if (descObj->Get(context, Caches::GetKey(isolate, keys.format, "format")).ToLocal(&formatVal) &&
            !formatVal.IsEmpty() && formatVal->IsString()) {
            v8::String::Utf8Value utf8(isolate, formatVal);
            if (*utf8 != nullptr && utf8.length() > 0) {
                descriptor->format = canvas_native_webgpu_enum_string_to_gpu_texture(*utf8);
            }
        }

        auto dimension = CanvasOptionalTextureViewDimensionNone;

        v8::Local<v8::Value> labelVal;
        descObj->Get(context, Caches::GetKey(isolate, keys.label, "label")).ToLocal(&labelVal);

        label = GPULabel(isolate, labelVal);

        descriptor->label = *label;

        v8::Local<v8::Value> dimensionVal;
        if (descObj->Get(context, Caches::GetKey(isolate, keys.dimension, "dimension")).ToLocal(&dimensionVal) &&
            !dimensionVal.IsEmpty() && dimensionVal->IsString()) {
            v8::String::Utf8Value utf8(isolate, dimensionVal);
            if (*utf8 != nullptr) {
                std::string_view dimensionStr(*utf8, static_cast<size_t>(utf8.length()));
                if (dimensionStr == "1d") {
                    dimension = CanvasOptionalTextureViewDimensionD1;
                } else if (dimensionStr == "2d") {
                    dimension = CanvasOptionalTextureViewDimensionD2;
                } else if (dimensionStr == "2d-array") {
                    dimension = CanvasOptionalTextureViewDimensionD2Array;
                } else if (dimensionStr == "cube") {
                    dimension = CanvasOptionalTextureViewDimensionCube;
                } else if (dimensionStr == "cube-array") {
                    dimension = CanvasOptionalTextureViewDimensionCubeArray;
                } else if (dimensionStr == "3d") {
                    dimension = CanvasOptionalTextureViewDimensionD3;
                }
            }
        }

        v8::Local<v8::Value> usageVal;
        uint32_t usage = 0;
        if (descObj->Get(context, Caches::GetKey(isolate, keys.usage, "usage")).ToLocal(
                &usageVal) && !usageVal.IsEmpty() && usageVal->IsUint32()) {
            usage = usageVal.As<v8::Uint32>()->Value();
        }

        descriptor->usage = usage;
        descriptor->dimension = dimension;
    }
    auto view = canvas_native_webgpu_texture_create_texture_view(ptr->GetTexture(), descriptor);

    if (view != nullptr) {
        auto ret = GPUTextureViewImpl::NewInstance(isolate, new GPUTextureViewImpl(view));
        args.GetReturnValue().Set(ret);
        return;
    }

    args.GetReturnValue().SetUndefined();

}
