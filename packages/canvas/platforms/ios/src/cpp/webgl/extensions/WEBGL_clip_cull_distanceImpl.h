#pragma once

#include "gl.h"
#include "Helpers.h"
#include "Common.h"
#include "Caches.h"
#include "ObjectWrapperImpl.h"

class WEBGL_clip_cull_distanceImpl : ObjectWrapperImpl {
public:
    static v8::Local<v8::FunctionTemplate> GetCtor(v8::Isolate *isolate) {
        auto cache = Caches::Get(isolate);
        auto ctor = cache->WEBGL_clip_cull_distanceTmpl.get();
        if (ctor != nullptr) {
            return ctor->Get(isolate);
        }

        v8::Local<v8::FunctionTemplate> ctorTmpl = v8::FunctionTemplate::New(isolate);
        ctorTmpl->InstanceTemplate()->SetInternalFieldCount(2);
        ctorTmpl->SetClassName(ConvertToV8String(isolate, "WEBGL_clip_cull_distance"));

        auto tmpl = ctorTmpl->InstanceTemplate();
        tmpl->SetInternalFieldCount(2);

        tmpl->Set(ConvertToV8String(isolate, "MAX_CLIP_DISTANCES_WEBGL"),
                  v8::Integer::NewFromUnsigned(isolate, 0x0D32));
        tmpl->Set(ConvertToV8String(isolate, "MAX_CULL_DISTANCES_WEBGL"),
                  v8::Integer::NewFromUnsigned(isolate, 0x82F9));
        tmpl->Set(ConvertToV8String(isolate, "MAX_COMBINED_CLIP_AND_CULL_DISTANCES_WEBGL"),
                  v8::Integer::NewFromUnsigned(isolate, 0x82FA));
        tmpl->Set(ConvertToV8String(isolate, "CLIP_DISTANCE0_WEBGL"),
                  v8::Integer::NewFromUnsigned(isolate, 0x3000));
        tmpl->Set(ConvertToV8String(isolate, "CLIP_DISTANCE1_WEBGL"),
                  v8::Integer::NewFromUnsigned(isolate, 0x3001));
        tmpl->Set(ConvertToV8String(isolate, "CLIP_DISTANCE2_WEBGL"),
                  v8::Integer::NewFromUnsigned(isolate, 0x3002));
        tmpl->Set(ConvertToV8String(isolate, "CLIP_DISTANCE3_WEBGL"),
                  v8::Integer::NewFromUnsigned(isolate, 0x3003));
        tmpl->Set(ConvertToV8String(isolate, "CLIP_DISTANCE4_WEBGL"),
                  v8::Integer::NewFromUnsigned(isolate, 0x3004));
        tmpl->Set(ConvertToV8String(isolate, "CLIP_DISTANCE5_WEBGL"),
                  v8::Integer::NewFromUnsigned(isolate, 0x3005));
        tmpl->Set(ConvertToV8String(isolate, "CLIP_DISTANCE6_WEBGL"),
                  v8::Integer::NewFromUnsigned(isolate, 0x3006));
        tmpl->Set(ConvertToV8String(isolate, "CLIP_DISTANCE7_WEBGL"),
                  v8::Integer::NewFromUnsigned(isolate, 0x3007));

        tmpl->Set(ConvertToV8String(isolate, "ext_name"),
                  ConvertToV8String(isolate, "WEBGL_clip_cull_distance"));

        cache->WEBGL_clip_cull_distanceTmpl =
                std::make_unique<v8::Persistent<v8::FunctionTemplate>>(isolate, ctorTmpl);
        return ctorTmpl;
    }

    static v8::Local<v8::Object>
    NewInstance(v8::Isolate *isolate, WEBGL_clip_cull_distanceImpl *info) {
        auto context = isolate->GetCurrentContext();
        v8::EscapableHandleScope scope(isolate);
        auto object = WEBGL_clip_cull_distanceImpl::GetCtor(isolate)->GetFunction(
                context).ToLocalChecked()->NewInstance(context).ToLocalChecked();
        SetNativeType(info, NativeType::WEBGL_clip_cull_distance);
        object->SetAlignedPointerInInternalField(0, info, ObjectWrapperImpl::kInternalFieldTag);
        info->BindFinalizer(isolate, object);
        return scope.Escape(object);
    }
};
