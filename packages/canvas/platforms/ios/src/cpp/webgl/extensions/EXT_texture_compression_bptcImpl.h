#pragma once

#include "gl.h"
#include "Helpers.h"
#include "Common.h"
#include "Caches.h"
#include "ObjectWrapperImpl.h"

class EXT_texture_compression_bptcImpl : ObjectWrapperImpl {
public:
    static v8::Local<v8::FunctionTemplate> GetCtor(v8::Isolate *isolate) {
        auto cache = Caches::Get(isolate);
        auto ctor = cache->EXT_texture_compression_bptcTmpl.get();
        if (ctor != nullptr) {
            return ctor->Get(isolate);
        }

        v8::Local<v8::FunctionTemplate> ctorTmpl = v8::FunctionTemplate::New(isolate);
        ctorTmpl->InstanceTemplate()->SetInternalFieldCount(2);
        ctorTmpl->SetClassName(ConvertToV8String(isolate, "EXT_texture_compression_bptc"));

        auto tmpl = ctorTmpl->InstanceTemplate();
        tmpl->SetInternalFieldCount(2);

        tmpl->Set(ConvertToV8String(isolate, "COMPRESSED_RGBA_BPTC_UNORM_EXT"),
                  v8::Integer::NewFromUnsigned(isolate, 0x8E8C));
        tmpl->Set(ConvertToV8String(isolate, "COMPRESSED_SRGB_ALPHA_BPTC_UNORM_EXT"),
                  v8::Integer::NewFromUnsigned(isolate, 0x8E8D));
        tmpl->Set(ConvertToV8String(isolate, "COMPRESSED_RGB_BPTC_SIGNED_FLOAT_EXT"),
                  v8::Integer::NewFromUnsigned(isolate, 0x8E8E));
        tmpl->Set(ConvertToV8String(isolate, "COMPRESSED_RGB_BPTC_UNSIGNED_FLOAT_EXT"),
                  v8::Integer::NewFromUnsigned(isolate, 0x8E8F));

        tmpl->Set(ConvertToV8String(isolate, "ext_name"),
                  ConvertToV8String(isolate, "EXT_texture_compression_bptc"));

        cache->EXT_texture_compression_bptcTmpl =
                std::make_unique<v8::Persistent<v8::FunctionTemplate>>(isolate, ctorTmpl);
        return ctorTmpl;
    }

    static v8::Local<v8::Object>
    NewInstance(v8::Isolate *isolate, EXT_texture_compression_bptcImpl *bptc) {
        auto context = isolate->GetCurrentContext();
        v8::EscapableHandleScope scope(isolate);
        auto object = EXT_texture_compression_bptcImpl::GetCtor(isolate)->GetFunction(
                context).ToLocalChecked()->NewInstance(context).ToLocalChecked();
        SetNativeType(bptc, NativeType::EXT_texture_compression_bptc);
        object->SetAlignedPointerInInternalField(0, bptc, ObjectWrapperImpl::kInternalFieldTag);
        bptc->BindFinalizer(isolate, object);
        return scope.Escape(object);
    }
};
