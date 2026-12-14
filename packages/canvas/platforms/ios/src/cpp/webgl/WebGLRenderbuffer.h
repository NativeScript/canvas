//
// Created by Osei Fortune on 27/04/2022.
//

#pragma once

#include "Helpers.h"
#include "ObjectWrapperImpl.h"
class WebGLRenderbuffer: ObjectWrapperImpl {
public:
    explicit WebGLRenderbuffer(uint32_t renderbuffer) : renderbuffer_(renderbuffer) {}

    static v8::Local<v8::FunctionTemplate> GetCtor(v8::Isolate *isolate) {
        auto cache = Caches::Get(isolate);
        auto ctor = cache->WebGLRenderbufferTmpl.get();
        if (ctor != nullptr) {
            return ctor->Get(isolate);
        }

        v8::Local<v8::FunctionTemplate> ctorTmpl = v8::FunctionTemplate::New(isolate);
        ctorTmpl->InstanceTemplate()->SetInternalFieldCount(2);
        ctorTmpl->SetClassName(ConvertToV8String(isolate, "WebGLRenderbuffer"));

        auto tmpl = ctorTmpl->InstanceTemplate();
        tmpl->SetInternalFieldCount(2);
        // The id batched commands refer to it by.
        tmpl->SetNativeDataProperty(ConvertToV8String(isolate, "__id"), GetId);

        cache->WebGLRenderbufferTmpl =
                std::make_unique<v8::Persistent<v8::FunctionTemplate>>(isolate, ctorTmpl);
        return ctorTmpl;
    }

    static v8::Local<v8::Object> NewInstance(v8::Isolate *isolate, WebGLRenderbuffer *buffer) {
        auto context = isolate->GetCurrentContext();
        v8::EscapableHandleScope scope(isolate);
        auto object = WebGLRenderbuffer::GetCtor(isolate)->GetFunction(
                context).ToLocalChecked()->NewInstance(context).ToLocalChecked();
        SetNativeType( buffer, NativeType::WebGLRenderbuffer);
        object->SetAlignedPointerInInternalField(0, buffer, ObjectWrapperImpl::kInternalFieldTag);
        buffer->BindFinalizer(isolate, object);
        return scope.Escape(object);
    }

    static WebGLRenderbuffer *GetPointer(const v8::Local<v8::Object> &object) {
        auto ptr = object->GetAlignedPointerFromInternalField(0, ObjectWrapperImpl::kInternalFieldTag);
        if (ptr == nullptr) {
            return nullptr;
        }
        return static_cast<WebGLRenderbuffer *>(ptr);
    }

    uint32_t GetRenderBuffer() const {
        return this->renderbuffer_;
    }

    static void GetId(v8::Local<v8::Name> property, const v8::PropertyCallbackInfo<v8::Value> &info) {
        auto ptr = GetPointer(info.Holder());
        if (ptr != nullptr) {
            info.GetReturnValue().Set(ptr->GetRenderBuffer());
        }
    }

private:
    uint32_t renderbuffer_;
};

