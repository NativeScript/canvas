#pragma once

#include "gl.h"
#include "Helpers.h"
#include "Common.h"
#include "Caches.h"
#include "ObjectWrapperImpl.h"

class WEBGL_debug_renderer_infoImpl : ObjectWrapperImpl {
public:
    static v8::Local<v8::FunctionTemplate> GetCtor(v8::Isolate *isolate) {
        auto cache = Caches::Get(isolate);
        auto ctor = cache->WEBGL_debug_renderer_infoTmpl.get();
        if (ctor != nullptr) {
            return ctor->Get(isolate);
        }

        v8::Local<v8::FunctionTemplate> ctorTmpl = v8::FunctionTemplate::New(isolate);
        ctorTmpl->InstanceTemplate()->SetInternalFieldCount(2);
        ctorTmpl->SetClassName(ConvertToV8String(isolate, "WEBGL_debug_renderer_info"));

        auto tmpl = ctorTmpl->InstanceTemplate();
        tmpl->SetInternalFieldCount(2);

        tmpl->Set(ConvertToV8String(isolate, "UNMASKED_VENDOR_WEBGL"),
                  v8::Integer::NewFromUnsigned(isolate, 0x9245));
        tmpl->Set(ConvertToV8String(isolate, "UNMASKED_RENDERER_WEBGL"),
                  v8::Integer::NewFromUnsigned(isolate, 0x9246));

        tmpl->Set(ConvertToV8String(isolate, "ext_name"),
                  ConvertToV8String(isolate, "WEBGL_debug_renderer_info"));

        cache->WEBGL_debug_renderer_infoTmpl =
                std::make_unique<v8::Persistent<v8::FunctionTemplate>>(isolate, ctorTmpl);
        return ctorTmpl;
    }

    static v8::Local<v8::Object>
    NewInstance(v8::Isolate *isolate, WEBGL_debug_renderer_infoImpl *info) {
        auto context = isolate->GetCurrentContext();
        v8::EscapableHandleScope scope(isolate);
        auto object = WEBGL_debug_renderer_infoImpl::GetCtor(isolate)->GetFunction(
                context).ToLocalChecked()->NewInstance(context).ToLocalChecked();
        SetNativeType(info, NativeType::WEBGL_debug_renderer_info);
        object->SetAlignedPointerInInternalField(0, info, ObjectWrapperImpl::kInternalFieldTag);
        info->BindFinalizer(isolate, object);
        return scope.Escape(object);
    }
};
