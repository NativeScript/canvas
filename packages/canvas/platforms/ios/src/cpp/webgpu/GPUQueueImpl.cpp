//
// Created by Osei Fortune on 18/06/2024.
//

#include "GPUQueueImpl.h"
#include <string_view>
#include "Caches.h"
#include "GPUBufferImpl.h"
#include "GPUCommandBufferImpl.h"
#include "JSICallback.h"
#include "GPUTextureImpl.h"
#include "ImageAssetImpl.h"
#include "ImageBitmapImpl.h"
#include "ImageDataImpl.h"
#include "CanvasRenderingContext2DImpl.h"
#include "WebGLRenderingContextBase.h"
#include "GPUCanvasContextImpl.h"

GPUQueueImpl::GPUQueueImpl(const CanvasGPUQueue *queue) : queue_(queue) {}

const CanvasGPUQueue *GPUQueueImpl::GetGPUQueue() {
    return this->queue_.get();
}


void GPUQueueImpl::Init(v8::Local<v8::Object> canvasModule, v8::Isolate *isolate) {
    v8::Locker locker(isolate);
    v8::Isolate::Scope isolate_scope(isolate);
    v8::HandleScope handle_scope(isolate);

    auto ctor = GetCtor(isolate);
    auto context = isolate->GetCurrentContext();
    auto func = ctor->GetFunction(context).ToLocalChecked();

    canvasModule->Set(context, ConvertToV8String(isolate, "GPUQueue"), func).FromJust();
}

GPUQueueImpl *GPUQueueImpl::GetPointer(const v8::Local<v8::Object> &object) {
    auto ptr = object->GetAlignedPointerFromInternalField(0, ObjectWrapperImpl::kInternalFieldTag);
    if (ptr == nullptr) {
        return nullptr;
    }
    return static_cast<GPUQueueImpl *>(ptr);
}

v8::Local<v8::FunctionTemplate> GPUQueueImpl::GetCtor(v8::Isolate *isolate) {
    auto cache = Caches::Get(isolate);
    auto ctor = cache->GPUQueueTmpl.get();
    if (ctor != nullptr) {
        return ctor->Get(isolate);
    }

    v8::Local<v8::FunctionTemplate> ctorTmpl = v8::FunctionTemplate::New(isolate);
    ctorTmpl->InstanceTemplate()->SetInternalFieldCount(2);
    ctorTmpl->SetClassName(ConvertToV8String(isolate, "GPUQueue"));

    auto tmpl = ctorTmpl->InstanceTemplate();
    tmpl->SetInternalFieldCount(2);

    tmpl->SetLazyDataProperty(
            ConvertToV8String(isolate, "label"),
            GetLabel
    );

    tmpl->Set(
            ConvertToV8String(isolate, "copyExternalImageToTexture"),
            v8::FunctionTemplate::New(isolate, &CopyExternalImageToTexture));

    tmpl->Set(
            ConvertToV8String(isolate, "submit"),
            v8::FunctionTemplate::New(isolate, &Submit));

    tmpl->Set(
            ConvertToV8String(isolate, "onSubmittedWorkDone"),
            v8::FunctionTemplate::New(isolate, &SubmitWorkDone));


    SetFastMethod(isolate, tmpl, "writeBuffer", WriteBuffer, &fast_write_buffer_,
                  v8::Local<v8::Value>());


    tmpl->Set(
            ConvertToV8String(isolate, "writeTexture"),
            v8::FunctionTemplate::New(isolate, &WriteTexture));


    cache->GPUQueueTmpl =
            std::make_unique<v8::Persistent<v8::FunctionTemplate>>(isolate, ctorTmpl);
    return ctorTmpl;
}


void
GPUQueueImpl::GetLabel(v8::Local<v8::Name> name,
                       const v8::PropertyCallbackInfo<v8::Value> &info) {
    auto ptr = GetPointer(info.Holder());
    if (ptr != nullptr) {
        auto label = canvas_native_webgpu_queue_get_label(ptr->queue_.get());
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


void GPUQueueImpl::CopyExternalImageToTexture(const v8::FunctionCallbackInfo<v8::Value> &args) {
    auto *ptr = GetPointer(args.This());
    if (ptr == nullptr) {
        return;
    }

    auto isolate = args.GetIsolate();
    auto context = isolate->GetCurrentContext();

    auto sourceVal = args[0];
    auto destinationVal = args[1];
    auto sizeVal = args[2];

    if (sourceVal->IsObject() && destinationVal->IsObject() &&
        sizeVal->IsObject()) {

        auto sourceObj = sourceVal.As<v8::Object>();

        v8::Local<v8::Value> sourceSourceValue;
        sourceObj->Get(context, ConvertToV8String(isolate, "source")).ToLocal(&sourceSourceValue);

        auto sourceType = GetNativeType(sourceSourceValue);

        U8Buffer *buffer = nullptr;
        uint32_t width = 0;
        uint32_t height = 0;
        const ImageAsset *imageAsset = nullptr;
        const WebGLState *gl = nullptr;
        const CanvasRenderingContext2D *c2d = nullptr;
        const CanvasGPUCanvasContext *gpuContext = nullptr;
        if (sourceType == NativeType::ImageBitmap) {
            auto bitmap = ImageBitmapImpl::GetPointer(sourceSourceValue.As<v8::Object>());
            imageAsset = bitmap->GetImageAsset();
        } else if (sourceType == NativeType::ImageAsset) {
            auto asset = ImageAssetImpl::GetPointer(sourceSourceValue.As<v8::Object>());
            imageAsset = asset->GetImageAsset();
        } else if (sourceType == NativeType::ImageData) {
            auto imageData = ImageDataImpl::GetPointer(sourceSourceValue.As<v8::Object>());
            buffer = canvas_native_image_data_get_data(imageData->GetImageData());
            width = canvas_native_image_data_get_width(imageData->GetImageData());
            height = canvas_native_image_data_get_height(imageData->GetImageData());
        } else if (sourceType == NativeType::CanvasRenderingContext2D) {
            auto ctx = CanvasRenderingContext2DImpl::GetPointer(sourceSourceValue.As<v8::Object>());
            c2d = ctx->GetContext();
        } else if (sourceType == NativeType::WebGLRenderingContextBase) {
            auto webgl = WebGLRenderingContextBase::GetPointer(sourceSourceValue.As<v8::Object>());
            gl = webgl->GetState();
        } else if (sourceType == NativeType::GPUCanvasContext) {
            auto gpu = GPUCanvasContextImpl::GetPointer(sourceSourceValue.As<v8::Object>());
            if (gpu != nullptr) {
                gpuContext = gpu->GetContext();
            }
        }

        // A decoded video frame that is already on the GPU: the source object carries a
        // texture handle instead of pixels, so there is nothing to upload.
        void *nativeTexture = nullptr;
        v8::Local<v8::Value> nativeTextureVal;
        if (sourceObj->Get(context, ConvertToV8String(isolate, "nativeTexture")).ToLocal(
                &nativeTextureVal) && nativeTextureVal->IsNumber()) {
            nativeTexture = reinterpret_cast<void *>(
                    (uintptr_t) nativeTextureVal->NumberValue(context).FromJust());

            v8::Local<v8::Value> widthVal;
            if (sourceObj->Get(context, ConvertToV8String(isolate, "width")).ToLocal(&widthVal) &&
                widthVal->IsUint32()) {
                width = widthVal->Uint32Value(context).FromJust();
            }

            v8::Local<v8::Value> heightVal;
            if (sourceObj->Get(context, ConvertToV8String(isolate, "height")).ToLocal(&heightVal) &&
                heightVal->IsUint32()) {
                height = heightVal->Uint32Value(context).FromJust();
            }
        }

        if (buffer == nullptr && imageAsset == nullptr && gl == nullptr && c2d == nullptr &&
            gpuContext == nullptr && nativeTexture == nullptr) {
            // todo error ??
            return;
        }

        CanvasOrigin2d sourceOrigin{0, 0};


        v8::Local<v8::Value> sourceOriginVal;
        if (sourceObj->Get(context, ConvertToV8String(isolate, "origin")).ToLocal(
                &sourceOriginVal) &&
            sourceOriginVal->IsObject()) {
            auto sourceOriginObj = sourceOriginVal.As<v8::Object>();

            v8::Local<v8::Value> xVal;
            if (sourceOriginObj->Get(context, ConvertToV8String(isolate, "x")).ToLocal(&xVal) &&
                xVal->IsUint32()) {
                sourceOrigin.x = xVal->Uint32Value(context).FromJust();
            }

            v8::Local<v8::Value> yVal;
            if (sourceOriginObj->Get(context, ConvertToV8String(isolate, "y")).ToLocal(&yVal) &&
                yVal->IsUint32()) {
                sourceOrigin.y = yVal->Uint32Value(context).FromJust();
            }

        }

        bool flipY = false;

        v8::Local<v8::Value> flipYVal;
        if (sourceObj->Get(context, ConvertToV8String(isolate, "flipY")).ToLocal(&flipYVal) &&
            flipYVal->IsBoolean()) {
            flipY = flipYVal->BooleanValue(isolate);
        }

        auto destinationObj = destinationVal.As<v8::Object>();

        auto textureVal = destinationObj->Get(context, ConvertToV8String(isolate,
                                                                         "texture")).ToLocalChecked();
        auto texture = GPUTextureImpl::GetPointer(textureVal.As<v8::Object>())->GetTexture();


        uint32_t mipLevel = 0;
        CanvasOrigin3d origin{0, 0, 0};
        CanvasTextureAspect aspect = CanvasTextureAspectAll;

        v8::Local<v8::Value> mipLevelVal;
        if (destinationObj->Get(context, ConvertToV8String(isolate, "mipLevel")).ToLocal(
                &mipLevelVal) &&
            mipLevelVal->IsUint32()) {
            mipLevel = mipLevelVal->Uint32Value(context).FromJust();
        }


        v8::Local<v8::Value> originVal;
        if (destinationObj->Get(context, ConvertToV8String(isolate, "origin")).ToLocal(
                &originVal) &&
            originVal->IsObject()) {
            auto originObj = originVal.As<v8::Object>();

            v8::Local<v8::Value> xVal;
            if (originObj->Get(context, ConvertToV8String(isolate, "x")).ToLocal(&xVal) &&
                xVal->IsUint32()) {
                origin.x = xVal->Uint32Value(context).FromJust();
            }

            v8::Local<v8::Value> yVal;
            if (originObj->Get(context, ConvertToV8String(isolate, "y")).ToLocal(&yVal) &&
                yVal->IsUint32()) {
                origin.y = yVal->Uint32Value(context).FromJust();
            }

            v8::Local<v8::Value> zVal;
            if (originObj->Get(context, ConvertToV8String(isolate, "z")).ToLocal(&zVal) &&
                zVal->IsUint32()) {
                origin.z = zVal->Uint32Value(context).FromJust();
            }

        }


        v8::Local<v8::Value> aspectVal;
        if (destinationObj->Get(context, ConvertToV8String(isolate, "aspect")).ToLocal(
                &aspectVal)) {
            if (aspectVal->IsString()) {
                auto aspectStr = ConvertFromV8String(isolate, aspectVal);
                if (aspectStr == "depth-only") {
                    aspect = CanvasTextureAspectDepthOnly;
                } else if (aspectStr == "stencil-only") {
                    aspect = CanvasTextureAspectStencilOnly;
                } else if (aspectStr == "all") {
                    aspect = CanvasTextureAspectAll;
                }
            }
        }

        CanvasImageCopyTexture destination{
                texture,
                mipLevel,
                origin,
                aspect
        };


        CanvasExtent3d extent3D = ParseExtent3d(isolate, sizeVal);

        if (nativeTexture != nullptr) {
            // Nothing else to fall back on — the caller gave us a handle, not pixels — so
            // a failed import drops this frame rather than uploading a stale one.
            canvas_native_webgpu_queue_copy_native_texture_to_texture(
                    ptr->GetGPUQueue(), nativeTexture, width, height,
                    sourceOrigin.x, sourceOrigin.y, flipY, &destination, &extent3D);
            return;
        }

        if (imageAsset != nullptr) {
            CanvasImageCopyImageAsset source{
                    imageAsset,
                    sourceOrigin,
                    flipY,
            };


            canvas_native_webgpu_queue_copy_image_asset_to_texture(ptr->GetGPUQueue(), &source,
                                                                   &destination,
                                                                   &extent3D);
            return;
        }


        if (c2d != nullptr) {
            bool premultipliedAlpha = false;
            v8::Local<v8::Value> premultipliedVal;
            if (destinationObj->Get(context, ConvertToV8String(isolate, "premultipliedAlpha")).ToLocal(
                    &premultipliedVal) && premultipliedVal->IsBoolean()) {
                premultipliedAlpha = premultipliedVal->BooleanValue(isolate);
            }

            CanvasImageCopyCanvasRenderingContext2D source{
                    c2d,
                    sourceOrigin,
                    flipY,
                    premultipliedAlpha,
            };


            canvas_native_webgpu_queue_copy_context_to_texture(ptr->GetGPUQueue(), &source,
                                                               &destination,
                                                               &extent3D);
            return;
        }

        if (gpuContext != nullptr) {
            CanvasImageCopyGPUContext source{
                    gpuContext,
                    sourceOrigin,
                    flipY,
            };
            canvas_native_webgpu_queue_copy_gpu_context_to_texture(ptr->GetGPUQueue(), &source,
                                                                   &destination,
                                                                   &extent3D);
            return;
        }

        if (gl != nullptr) {
            CanvasImageCopyWebGL source{
                    gl,
                    sourceOrigin,
                    flipY,
            };


            canvas_native_webgpu_queue_copy_webgl_to_texture(ptr->GetGPUQueue(), &source,
                                                             &destination,
                                                             &extent3D);
            return;
        }


        auto data = canvas_native_u8_buffer_get_bytes(buffer);
        auto size = canvas_native_u8_buffer_get_length(buffer);


        if (data == nullptr || size == 0) {
            // todo error
            return;
        }

        CanvasImageCopyExternalImage source{
                data,
                size,
                sourceOrigin,
                flipY,
                width,
                height,
        };


        canvas_native_webgpu_queue_copy_external_image_to_texture(ptr->GetGPUQueue(), &source,
                                                                  &destination,
                                                                  &extent3D);

    }
}

void GPUQueueImpl::Submit(const v8::FunctionCallbackInfo<v8::Value> &args) {
    auto *ptr = GetPointer(args.This());
    if (ptr == nullptr) {
        return;
    }

    auto isolate = args.GetIsolate();
    auto context = isolate->GetCurrentContext();

    auto commandBuffersVal = args[0];

    if (!commandBuffersVal.IsEmpty() && commandBuffersVal->IsArray()) {
        auto commandBuffersArray = commandBuffersVal.As<v8::Array>();
        auto len = commandBuffersArray->Length();
        if (len == 0) {
            return;
        }

        static constexpr uint32_t kStackBuffers = 4;
        const CanvasGPUCommandBuffer *stackBufs[kStackBuffers];
        GPUCommandBufferImpl *stackWrappers[kStackBuffers];
        std::vector<const CanvasGPUCommandBuffer *> heapBufs;
        std::vector<GPUCommandBufferImpl *> heapWrappers;

        const CanvasGPUCommandBuffer **bufsPtr = stackBufs;
        GPUCommandBufferImpl **wrappersPtr = stackWrappers;
        size_t count = 0;

        if (len > kStackBuffers) {
            heapBufs.reserve(len);
            heapWrappers.reserve(len);
        }

        for (uint32_t i = 0; i < len; i++) {
            v8::Local<v8::Value> item;
            commandBuffersArray->Get(context, i).ToLocal(&item);
            if (GetNativeType(item) == NativeType::GPUCommandBuffer) {
                auto buffer = GPUCommandBufferImpl::GetPointer(item.As<v8::Object>());
                if (buffer != nullptr) {
                    if (len > kStackBuffers) {
                        heapBufs.push_back(buffer->GetGPUCommandBuffer());
                        heapWrappers.push_back(buffer);
                    } else {
                        stackBufs[count] = buffer->GetGPUCommandBuffer();
                        stackWrappers[count] = buffer;
                        count++;
                    }
                }
            }
        }

        if (len > kStackBuffers) {
            bufsPtr = heapBufs.data();
            wrappersPtr = heapWrappers.data();
            count = heapBufs.size();
        }

        if (count > 0) {
            canvas_native_webgpu_queue_submit(ptr->GetGPUQueue(), bufsPtr, count);
            for (size_t i = 0; i < count; i++) {
                wrappersPtr[i]->ClearExternalMemory(isolate);
            }
        }
    }
}

void GPUQueueImpl::SubmitWorkDone(const v8::FunctionCallbackInfo<v8::Value> &args) {
    auto *ptr = GetPointer(args.This());
    if (ptr == nullptr) {
        return;
    }

    auto isolate = args.GetIsolate();
    auto cb = args[0].As<v8::Function>();
    auto callback = new AsyncCallback(isolate, cb, [](bool done, void *data) {
        if (data != nullptr) {
            auto async_data = static_cast<AsyncCallback *>(data);
            auto func = async_data->inner_.get();
            if (func != nullptr && func->isolate_ != nullptr) {
                v8::Isolate *isolate = func->isolate_;
                v8::Locker locker(isolate);
                v8::Isolate::Scope isolate_scope(
                        isolate);
                v8::HandleScope handle_scope(
                        isolate);
                v8::Local<v8::Function> callback = func->callback_.Get(
                        isolate);
                v8::Local<v8::Context> context = callback->GetCreationContextChecked();
                v8::Context::Scope context_scope(
                        context);

                if (func->data != nullptr) {
                    // todo handle error
                    canvas_native_string_destroy(static_cast<char *>(func->data));
                    func->data = nullptr;
                }

                callback->Call(context,
                               context->Global(),
                               0, nullptr);

                delete static_cast<AsyncCallback *>(data);
            }

        }
    });

    callback->prepare();

    canvas_native_webgpu_queue_on_submitted_work_done(ptr->GetGPUQueue(),
                                                      [](char *error, void *data) {
                                                          if (data != nullptr) {
                                                              auto async_data = static_cast<AsyncCallback *>(data);
                                                              async_data->inner_->data = error;
                                                              async_data->execute(true);
                                                          }
                                                      },
                                                      callback);


}

v8::CFunction GPUQueueImpl::fast_write_buffer_(v8::CFunction::Make(GPUQueueImpl::FastWriteBuffer));

// `data_offset` and `size` are bytes and are clamped to `data`; a negative size means the rest.
static void WriteBufferBytes(GPUQueueImpl *queue, GPUBufferImpl *buffer, double buffer_offset,
                             v8::Local<v8::Value> data, double data_offset, double size) {
    auto write = [&](const uint8_t *bytes, size_t len) {
        size_t offset = 0;
        if (data_offset > 0) {
            offset = data_offset >= static_cast<double>(len) ? len : static_cast<size_t>(data_offset);
        }
        size_t count = len - offset;
        if (size >= 0 && size < static_cast<double>(count)) {
            count = static_cast<size_t>(size);
        }
        if (count == 0) {
            return;
        }
        canvas_native_webgpu_queue_write_buffer_size(
                queue->GetGPUQueue(), buffer->GetGPUBuffer(),
                buffer_offset > 0 ? static_cast<uint64_t>(buffer_offset) : 0,
                bytes, len, offset, count);
    };
    if (data->IsArrayBufferView()) {
        WithArrayBufferViewBytes(data.As<v8::ArrayBufferView>(), write);
    } else if (data->IsArrayBuffer()) {
        WithArrayBufferBytes(data.As<v8::ArrayBuffer>(), write);
    }
}

void GPUQueueImpl::FastWriteBuffer(v8::Local<v8::Object> receiver_obj,
                                   v8::Local<v8::Object> buffer_obj, double buffer_offset,
                                   v8::Local<v8::Value> data, double data_offset, double size) {
    auto *ptr = GetPointer(receiver_obj);
    if (ptr == nullptr || GetNativeType(buffer_obj) != NativeType::GPUBuffer) {
        return;
    }
    auto buffer = GPUBufferImpl::GetPointer(buffer_obj);
    if (buffer == nullptr) {
        return;
    }
    WriteBufferBytes(ptr, buffer, buffer_offset, data, data_offset, size);
}

void GPUQueueImpl::WriteBuffer(const v8::FunctionCallbackInfo<v8::Value> &args) {
    auto *ptr = GetPointer(args.This());
    if (ptr == nullptr || !args[0]->IsObject()) {
        return;
    }
    auto buffer = GPUBufferImpl::GetPointer(args[0].As<v8::Object>());
    if (buffer == nullptr) {
        return;
    }
    auto number = [&](int index, double fallback) {
        return args[index]->IsNumber() ? args[index].As<v8::Number>()->Value() : fallback;
    };
    WriteBufferBytes(ptr, buffer, number(1, 0), args[2], number(3, 0), number(4, -1));
}

void GPUQueueImpl::WriteTexture(const v8::FunctionCallbackInfo<v8::Value> &args) {
    auto *ptr = GetPointer(args.This());
    if (ptr == nullptr) {
        return;
    }

    auto isolate = args.GetIsolate();
    auto context = isolate->GetCurrentContext();

    auto destinationVal = args[0];
    auto dataVal = args[1];
    auto dataLayoutVal = args[2];
    auto sizeVal = args[3];

    if (destinationVal->IsObject() && dataVal->IsObject() && dataLayoutVal->IsObject() &&
        sizeVal->IsObject()) {
        auto cache = Caches::Get(isolate);
        auto &keys = cache->webgpu_keys_;
        auto destinationObj = destinationVal.As<v8::Object>();

        v8::Local<v8::Value> textureVal;
        if (!destinationObj->Get(context, Caches::GetKey(isolate, keys.texture, "texture")).ToLocal(&textureVal) ||
            textureVal.IsEmpty() || !textureVal->IsObject()) {
            return;
        }
        auto textureImpl = GPUTextureImpl::GetPointer(textureVal.As<v8::Object>());
        if (textureImpl == nullptr) {
            return;
        }
        auto texture = textureImpl->GetTexture();

        uint32_t mipLevel = 0;
        CanvasOrigin3d origin{0, 0, 0};
        CanvasTextureAspect aspect = CanvasTextureAspectAll;

        v8::Local<v8::Value> mipLevelVal;
        if (destinationObj->Get(context, Caches::GetKey(isolate, keys.mipLevel, "mipLevel")).ToLocal(
                &mipLevelVal) && !mipLevelVal.IsEmpty() && mipLevelVal->IsUint32()) {
            mipLevel = mipLevelVal.As<v8::Uint32>()->Value();
        }

        v8::Local<v8::Value> originVal;
        if (destinationObj->Get(context, Caches::GetKey(isolate, keys.origin, "origin")).ToLocal(
                &originVal) && !originVal.IsEmpty() && originVal->IsObject()) {
            auto originObj = originVal.As<v8::Object>();

            v8::Local<v8::Value> xVal;
            if (originObj->Get(context, Caches::GetKey(isolate, keys.x, "x")).ToLocal(&xVal) &&
                !xVal.IsEmpty() && xVal->IsUint32()) {
                origin.x = xVal.As<v8::Uint32>()->Value();
            }

            v8::Local<v8::Value> yVal;
            if (originObj->Get(context, Caches::GetKey(isolate, keys.y, "y")).ToLocal(&yVal) &&
                !yVal.IsEmpty() && yVal->IsUint32()) {
                origin.y = yVal.As<v8::Uint32>()->Value();
            }

            v8::Local<v8::Value> zVal;
            if (originObj->Get(context, Caches::GetKey(isolate, keys.z, "z")).ToLocal(&zVal) &&
                !zVal.IsEmpty() && zVal->IsUint32()) {
                origin.z = zVal.As<v8::Uint32>()->Value();
            }
        }

        v8::Local<v8::Value> aspectVal;
        if (destinationObj->Get(context, Caches::GetKey(isolate, keys.aspect, "aspect")).ToLocal(
                &aspectVal) && !aspectVal.IsEmpty() && aspectVal->IsString()) {
            v8::String::Utf8Value utf8(isolate, aspectVal);
            if (*utf8 != nullptr) {
                std::string_view aspectStr(*utf8, static_cast<size_t>(utf8.length()));
                if (aspectStr == "depth-only") {
                    aspect = CanvasTextureAspectDepthOnly;
                } else if (aspectStr == "stencil-only") {
                    aspect = CanvasTextureAspectStencilOnly;
                } else if (aspectStr == "all") {
                    aspect = CanvasTextureAspectAll;
                }
            }
        }

        CanvasImageCopyTexture destination{
                texture,
                mipLevel,
                origin,
                aspect
        };

        auto dataLayoutObj = dataLayoutVal.As<v8::Object>();

        CanvasImageDataLayout layout{
                0, -1, -1
        };

        v8::Local<v8::Value> offsetVal;
        if (dataLayoutObj->Get(context, Caches::GetKey(isolate, keys.offset, "offset")).ToLocal(&offsetVal) &&
            !offsetVal.IsEmpty() && offsetVal->IsNumber()) {
            layout.offset = static_cast<uint64_t>(offsetVal.As<v8::Number>()->Value());
        }

        v8::Local<v8::Value> bytesPerRowVal;
        if (dataLayoutObj->Get(context, Caches::GetKey(isolate, keys.bytesPerRow, "bytesPerRow")).ToLocal(
                &bytesPerRowVal) && !bytesPerRowVal.IsEmpty() && bytesPerRowVal->IsInt32()) {
            layout.bytes_per_row = bytesPerRowVal.As<v8::Int32>()->Value();
        }

        v8::Local<v8::Value> rowsPerImageVal;
        if (dataLayoutObj->Get(context, Caches::GetKey(isolate, keys.rowsPerImage, "rowsPerImage")).ToLocal(
                &rowsPerImageVal) && !rowsPerImageVal.IsEmpty() && rowsPerImageVal->IsInt32()) {
            layout.rows_per_image = rowsPerImageVal.As<v8::Int32>()->Value();
        }

        CanvasExtent3d extent3D = ParseExtent3d(isolate, sizeVal);

        auto dispatchTexture = [&](const uint8_t *data, size_t size) {
            canvas_native_webgpu_queue_write_texture(ptr->GetGPUQueue(), &destination, &layout,
                                                     &extent3D, data, size);
        };

        if (dataVal->IsArrayBufferView()) {
            WithArrayBufferViewBytes(dataVal.As<v8::ArrayBufferView>(), dispatchTexture);
        } else if (dataVal->IsArrayBuffer()) {
            WithArrayBufferBytes(dataVal.As<v8::ArrayBuffer>(), dispatchTexture);
        }
    }
}



