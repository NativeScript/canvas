#include "GPUAccelerationStructureImpl.h"
#include "Caches.h"
#include "GPUBufferImpl.h"
#include "GPULabel.h"

namespace {
    v8::Local<v8::Value> Field(v8::Local<v8::Context> context, v8::Local<v8::Object> object,
                               const char *name) {
        auto isolate = v8::Isolate::GetCurrent();
        v8::Local<v8::Value> value;
        if (!object->Get(context, ConvertToV8String(isolate, name)).ToLocal(&value)) {
            return v8::Undefined(isolate);
        }
        return value;
    }

    uint32_t Uint32Field(v8::Local<v8::Context> context, v8::Local<v8::Object> object,
                         const char *name, uint32_t fallback) {
        auto value = Field(context, object, name);
        if (!value->IsNumber()) {
            return fallback;
        }
        auto number = value.As<v8::Number>()->Value();
        return number > 0 ? (uint32_t) number : 0;
    }

    uint64_t Uint64Field(v8::Local<v8::Context> context, v8::Local<v8::Object> object,
                         const char *name, uint64_t fallback) {
        auto value = Field(context, object, name);
        if (!value->IsNumber()) {
            return fallback;
        }
        auto number = value.As<v8::Number>()->Value();
        return number > 0 ? (uint64_t) number : 0;
    }

    CanvasAccelerationStructureUpdateMode UpdateMode(v8::Isolate *isolate,
                                                     v8::Local<v8::Value> value) {
        if (value->IsString() && ConvertFromV8String(isolate, value) == "prefer-update") {
            return CanvasAccelerationStructureUpdateModePreferUpdate;
        }
        return CanvasAccelerationStructureUpdateModeBuild;
    }

    CanvasVertexFormat VertexFormat(v8::Isolate *isolate, v8::Local<v8::Value> value) {
        if (value->IsString()) {
            auto format = ConvertFromV8String(isolate, value);
            if (format == "float32x2") return CanvasVertexFormatFloat32x2;
            if (format == "float16x2") return CanvasVertexFormatFloat16x2;
            if (format == "float16x4") return CanvasVertexFormatFloat16x4;
            if (format == "snorm16x2") return CanvasVertexFormatSnorm16x2;
            if (format == "snorm16x4") return CanvasVertexFormatSnorm16x4;
        }
        return CanvasVertexFormatFloat32x3;
    }

    const CanvasGPUBuffer *Buffer(v8::Local<v8::Value> value) {
        if (ObjectWrapperImpl::GetNativeType(value) != NativeType::GPUBuffer) {
            return nullptr;
        }
        auto buffer = GPUBufferImpl::GetPointer(value.As<v8::Object>());
        return buffer != nullptr ? buffer->GetGPUBuffer() : nullptr;
    }

    const CanvasGPUBlas *Blas(v8::Local<v8::Value> value) {
        if (ObjectWrapperImpl::GetNativeType(value) != NativeType::GPUBlas) {
            return nullptr;
        }
        auto blas = GPUBlasImpl::GetPointer(value.As<v8::Object>());
        return blas != nullptr ? blas->GetBlas() : nullptr;
    }

    template<typename T>
    std::vector<T> Elements(v8::Local<v8::Value> value) {
        std::vector<T> out;
        if (value.IsEmpty() || !value->IsArrayBufferView()) {
            return out;
        }
        auto view = value.As<v8::ArrayBufferView>();
        out.resize(view->ByteLength() / sizeof(T));
        view->CopyContents(out.data(), out.size() * sizeof(T));
        return out;
    }

    template<typename T>
    T ElementOr(const std::vector<T> &values, size_t i, T fallback) {
        return i < values.size() ? values[i] : fallback;
    }
}

GPUBlasImpl::GPUBlasImpl(const CanvasGPUBlas *blas) : blas_(blas) {}

const CanvasGPUBlas *GPUBlasImpl::GetBlas() {
    return this->blas_.get();
}

GPUBlasImpl *GPUBlasImpl::GetPointer(const v8::Local<v8::Object> &object) {
    auto ptr = object->GetAlignedPointerFromInternalField(0, ObjectWrapperImpl::kInternalFieldTag);
    if (ptr == nullptr) {
        return nullptr;
    }
    return static_cast<GPUBlasImpl *>(ptr);
}

v8::Local<v8::FunctionTemplate> GPUBlasImpl::GetCtor(v8::Isolate *isolate) {
    auto cache = Caches::Get(isolate);
    auto ctor = cache->GPUBlasTmpl.get();
    if (ctor != nullptr) {
        return ctor->Get(isolate);
    }

    v8::Local<v8::FunctionTemplate> ctorTmpl = v8::FunctionTemplate::New(isolate);
    ctorTmpl->InstanceTemplate()->SetInternalFieldCount(2);
    ctorTmpl->SetClassName(ConvertToV8String(isolate, "GPUBlas"));

    auto tmpl = ctorTmpl->InstanceTemplate();
    tmpl->SetInternalFieldCount(2);
    tmpl->SetLazyDataProperty(ConvertToV8String(isolate, "label"), GetLabel);
    tmpl->Set(ConvertToV8String(isolate, "destroy"), v8::FunctionTemplate::New(isolate, &Destroy));

    cache->GPUBlasTmpl = std::make_unique<v8::Persistent<v8::FunctionTemplate>>(isolate, ctorTmpl);
    return ctorTmpl;
}

void GPUBlasImpl::GetLabel(v8::Local<v8::Name> name,
                           const v8::PropertyCallbackInfo<v8::Value> &info) {
    auto ptr = GetPointer(info.Holder());
    if (ptr != nullptr) {
        auto label = canvas_native_webgpu_blas_get_label(ptr->GetBlas());
        if (label != nullptr) {
            info.GetReturnValue().Set(ConvertToV8String(info.GetIsolate(), label));
            canvas_native_string_destroy(label);
            return;
        }
    }
    info.GetReturnValue().SetEmptyString();
}

void GPUBlasImpl::Destroy(const v8::FunctionCallbackInfo<v8::Value> &args) {
    auto ptr = GetPointer(args.This());
    if (ptr != nullptr) {
        canvas_native_webgpu_blas_destroy(ptr->GetBlas());
    }
}

void GPUBlasImpl::Create(const v8::FunctionCallbackInfo<v8::Value> &args,
                         const CanvasGPUDevice *device) {
    auto isolate = args.GetIsolate();
    auto context = isolate->GetCurrentContext();
    if (!args[0]->IsObject()) {
        args.GetReturnValue().SetUndefined();
        return;
    }
    auto descriptor = args[0].As<v8::Object>();

    std::vector<CanvasBlasTriangleGeometrySize> sizes;
    auto geometriesVal = Field(context, descriptor, "geometries");
    if (geometriesVal->IsArray()) {
        auto geometries = geometriesVal.As<v8::Array>();
        for (uint32_t i = 0; i < geometries->Length(); i++) {
            v8::Local<v8::Value> geometryVal;
            if (!geometries->Get(context, i).ToLocal(&geometryVal) || !geometryVal->IsObject()) {
                continue;
            }
            auto geometry = geometryVal.As<v8::Object>();
            CanvasBlasTriangleGeometrySize size{};
            size.vertex_format = VertexFormat(isolate, Field(context, geometry, "vertexFormat"));
            size.vertex_count = Uint32Field(context, geometry, "vertexCount", 0);
            size.index_format.tag = CanvasOptionalIndexFormatNone;
            auto indexFormat = Field(context, geometry, "indexFormat");
            if (indexFormat->IsString()) {
                auto format = ConvertFromV8String(isolate, indexFormat);
                if (format == "uint16" || format == "uint32") {
                    size.index_format.tag = CanvasOptionalIndexFormatSome;
                    size.index_format.some =
                            format == "uint16" ? CanvasIndexFormatUint16 : CanvasIndexFormatUint32;
                }
            }
            size.index_count = Uint32Field(context, geometry, "indexCount", 0);
            size.flags = Uint32Field(context, geometry, "flags", 0);
            sizes.push_back(size);
        }
    }

    auto label = GPULabel(isolate, Field(context, descriptor, "label"));
    CanvasCreateBlasDescriptor desc{
            *label,
            Uint32Field(context, descriptor, "flags", 0),
            UpdateMode(isolate, Field(context, descriptor, "updateMode")),
            sizes.data(),
            sizes.size()
    };

    auto blas = canvas_native_webgpu_device_create_blas(device, &desc);
    if (blas == nullptr) {
        args.GetReturnValue().SetUndefined();
        return;
    }
    args.GetReturnValue().Set(GPUBlasImpl::NewInstance(isolate, new GPUBlasImpl(blas)));
}

GPUTlasImpl::GPUTlasImpl(const CanvasGPUTlas *tlas) : tlas_(tlas) {}

const CanvasGPUTlas *GPUTlasImpl::GetTlas() {
    return this->tlas_.get();
}

GPUTlasImpl *GPUTlasImpl::GetPointer(const v8::Local<v8::Object> &object) {
    auto ptr = object->GetAlignedPointerFromInternalField(0, ObjectWrapperImpl::kInternalFieldTag);
    if (ptr == nullptr) {
        return nullptr;
    }
    return static_cast<GPUTlasImpl *>(ptr);
}

v8::Local<v8::FunctionTemplate> GPUTlasImpl::GetCtor(v8::Isolate *isolate) {
    auto cache = Caches::Get(isolate);
    auto ctor = cache->GPUTlasTmpl.get();
    if (ctor != nullptr) {
        return ctor->Get(isolate);
    }

    v8::Local<v8::FunctionTemplate> ctorTmpl = v8::FunctionTemplate::New(isolate);
    ctorTmpl->InstanceTemplate()->SetInternalFieldCount(2);
    ctorTmpl->SetClassName(ConvertToV8String(isolate, "GPUTlas"));

    auto tmpl = ctorTmpl->InstanceTemplate();
    tmpl->SetInternalFieldCount(2);
    tmpl->SetLazyDataProperty(ConvertToV8String(isolate, "label"), GetLabel);
    tmpl->SetLazyDataProperty(ConvertToV8String(isolate, "maxInstances"), GetMaxInstances);
    tmpl->Set(ConvertToV8String(isolate, "setInstances"),
              v8::FunctionTemplate::New(isolate, &SetInstances));
    tmpl->Set(ConvertToV8String(isolate, "clearInstances"),
              v8::FunctionTemplate::New(isolate, &ClearInstances));
    tmpl->Set(ConvertToV8String(isolate, "destroy"), v8::FunctionTemplate::New(isolate, &Destroy));

    cache->GPUTlasTmpl = std::make_unique<v8::Persistent<v8::FunctionTemplate>>(isolate, ctorTmpl);
    return ctorTmpl;
}

void GPUTlasImpl::GetLabel(v8::Local<v8::Name> name,
                           const v8::PropertyCallbackInfo<v8::Value> &info) {
    auto ptr = GetPointer(info.Holder());
    if (ptr != nullptr) {
        auto label = canvas_native_webgpu_tlas_get_label(ptr->GetTlas());
        if (label != nullptr) {
            info.GetReturnValue().Set(ConvertToV8String(info.GetIsolate(), label));
            canvas_native_string_destroy(label);
            return;
        }
    }
    info.GetReturnValue().SetEmptyString();
}

void GPUTlasImpl::GetMaxInstances(v8::Local<v8::Name> name,
                                  const v8::PropertyCallbackInfo<v8::Value> &info) {
    auto ptr = GetPointer(info.Holder());
    info.GetReturnValue().Set(
            ptr != nullptr ? canvas_native_webgpu_tlas_get_max_instances(ptr->GetTlas()) : 0);
}

void GPUTlasImpl::SetInstances(const v8::FunctionCallbackInfo<v8::Value> &args) {
    auto ptr = GetPointer(args.This());
    if (ptr == nullptr) {
        return;
    }
    auto isolate = args.GetIsolate();
    auto context = isolate->GetCurrentContext();

    auto start = args[0]->IsNumber() ? args[0]->Uint32Value(context).FromMaybe(0) : 0;
    auto transforms = Elements<float>(args[2]);
    auto customData = Elements<uint32_t>(args[3]);
    auto mask = Elements<uint8_t>(args[4]);
    auto flags = Elements<uint8_t>(args[5]);
    auto count = transforms.size() / 12;

    auto single = Blas(args[1]);
    std::vector<const CanvasGPUBlas *> perInstance;
    if (single == nullptr && args[1]->IsArray()) {
        auto array = args[1].As<v8::Array>();
        for (uint32_t i = 0; i < array->Length(); i++) {
            v8::Local<v8::Value> item;
            perInstance.push_back(array->Get(context, i).ToLocal(&item) ? Blas(item) : nullptr);
        }
    }

    std::vector<CanvasTlasInstance> instances(count);
    for (size_t i = 0; i < count; i++) {
        auto &instance = instances[i];
        instance.blas = single != nullptr ? single : ElementOr<const CanvasGPUBlas *>(perInstance, i, nullptr);
        std::copy(transforms.begin() + i * 12, transforms.begin() + i * 12 + 12, instance.transform);
        instance.custom_data = ElementOr<uint32_t>(customData, i, 0);
        instance.mask = ElementOr<uint8_t>(mask, i, 0xff);
        instance.flags = ElementOr<uint8_t>(flags, i, 0);
    }

    args.GetReturnValue().Set(canvas_native_webgpu_tlas_set_instances(
            ptr->GetTlas(), start, instances.data(), instances.size()));
}

void GPUTlasImpl::ClearInstances(const v8::FunctionCallbackInfo<v8::Value> &args) {
    auto ptr = GetPointer(args.This());
    if (ptr == nullptr) {
        return;
    }
    auto context = args.GetIsolate()->GetCurrentContext();
    auto start = args[0]->IsNumber() ? args[0]->Uint32Value(context).FromMaybe(0) : 0;
    auto count = args[1]->IsNumber() ? args[1]->Uint32Value(context).FromMaybe(0) : 0;
    canvas_native_webgpu_tlas_clear_instances(ptr->GetTlas(), start, count);
}

void GPUTlasImpl::Destroy(const v8::FunctionCallbackInfo<v8::Value> &args) {
    auto ptr = GetPointer(args.This());
    if (ptr != nullptr) {
        canvas_native_webgpu_tlas_destroy(ptr->GetTlas());
    }
}

void GPUTlasImpl::Create(const v8::FunctionCallbackInfo<v8::Value> &args,
                         const CanvasGPUDevice *device) {
    auto isolate = args.GetIsolate();
    auto context = isolate->GetCurrentContext();
    if (!args[0]->IsObject()) {
        args.GetReturnValue().SetUndefined();
        return;
    }
    auto descriptor = args[0].As<v8::Object>();
    auto label = GPULabel(isolate, Field(context, descriptor, "label"));
    CanvasCreateTlasDescriptor desc{
            *label,
            Uint32Field(context, descriptor, "maxInstances", 0),
            Uint32Field(context, descriptor, "flags", 0),
            UpdateMode(isolate, Field(context, descriptor, "updateMode"))
    };

    auto tlas = canvas_native_webgpu_device_create_tlas(device, &desc);
    if (tlas == nullptr) {
        args.GetReturnValue().SetUndefined();
        return;
    }
    args.GetReturnValue().Set(GPUTlasImpl::NewInstance(isolate, new GPUTlasImpl(tlas)));
}

void GPUTlasImpl::Build(const v8::FunctionCallbackInfo<v8::Value> &args,
                        const CanvasGPUCommandEncoder *encoder) {
    auto isolate = args.GetIsolate();
    auto context = isolate->GetCurrentContext();

    std::vector<const CanvasGPUBlas *> blases;
    std::vector<std::vector<CanvasBlasTriangleGeometry>> geometries;
    if (args[0]->IsArray()) {
        auto entries = args[0].As<v8::Array>();
        for (uint32_t i = 0; i < entries->Length(); i++) {
            v8::Local<v8::Value> entryVal;
            if (!entries->Get(context, i).ToLocal(&entryVal) || !entryVal->IsObject()) {
                continue;
            }
            auto entry = entryVal.As<v8::Object>();
            blases.push_back(Blas(Field(context, entry, "blas")));
            std::vector<CanvasBlasTriangleGeometry> entryGeometries;
            auto geometriesVal = Field(context, entry, "geometries");
            if (geometriesVal->IsArray()) {
                auto array = geometriesVal.As<v8::Array>();
                for (uint32_t j = 0; j < array->Length(); j++) {
                    v8::Local<v8::Value> geometryVal;
                    if (!array->Get(context, j).ToLocal(&geometryVal) || !geometryVal->IsObject()) {
                        continue;
                    }
                    auto geometry = geometryVal.As<v8::Object>();
                    entryGeometries.push_back(CanvasBlasTriangleGeometry{
                            Buffer(Field(context, geometry, "vertexBuffer")),
                            Uint32Field(context, geometry, "firstVertex", 0),
                            Uint64Field(context, geometry, "vertexStride", 12),
                            Buffer(Field(context, geometry, "indexBuffer")),
                            Uint32Field(context, geometry, "firstIndex", 0),
                            Buffer(Field(context, geometry, "transformBuffer")),
                            Uint64Field(context, geometry, "transformBufferOffset", 0)
                    });
                }
            }
            geometries.push_back(std::move(entryGeometries));
        }
    }

    std::vector<CanvasBlasBuildEntry> buildEntries;
    for (size_t i = 0; i < blases.size(); i++) {
        buildEntries.push_back(CanvasBlasBuildEntry{
                blases[i], geometries[i].data(), geometries[i].size()
        });
    }

    std::vector<const CanvasGPUTlas *> tlases;
    if (args[1]->IsArray()) {
        auto array = args[1].As<v8::Array>();
        for (uint32_t i = 0; i < array->Length(); i++) {
            v8::Local<v8::Value> item;
            const CanvasGPUTlas *tlas = nullptr;
            if (array->Get(context, i).ToLocal(&item) &&
                GetNativeType(item) == NativeType::GPUTlas) {
                auto tlasPtr = GPUTlasImpl::GetPointer(item.As<v8::Object>());
                tlas = tlasPtr != nullptr ? tlasPtr->GetTlas() : nullptr;
            }
            tlases.push_back(tlas);
        }
    }

    canvas_native_webgpu_command_encoder_build_acceleration_structures(
            encoder, buildEntries.data(), buildEntries.size(), tlases.data(), tlases.size());
}
