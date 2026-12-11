#pragma once

#include "gl.h"
#include "Helpers.h"
#include "Common.h"
#include "Caches.h"
#include "ObjectWrapperImpl.h"

class WEBGL_compressed_texture_astcImpl : ObjectWrapperImpl {
public:
    explicit WEBGL_compressed_texture_astcImpl(bool hdr) : hdr_(hdr) {}

    static v8::Local<v8::FunctionTemplate> GetCtor(v8::Isolate *isolate) {
        auto cache = Caches::Get(isolate);
        auto ctor = cache->WEBGL_compressed_texture_astcTmpl.get();
        if (ctor != nullptr) {
            return ctor->Get(isolate);
        }

        v8::Local<v8::FunctionTemplate> ctorTmpl = v8::FunctionTemplate::New(isolate);
        ctorTmpl->InstanceTemplate()->SetInternalFieldCount(2);
        ctorTmpl->SetClassName(ConvertToV8String(isolate, "WEBGL_compressed_texture_astc"));

        auto tmpl = ctorTmpl->InstanceTemplate();
        tmpl->SetInternalFieldCount(2);

        tmpl->Set(ConvertToV8String(isolate, "COMPRESSED_RGBA_ASTC_4x4_KHR"),
                  v8::Integer::NewFromUnsigned(isolate, 0x93B0));
        tmpl->Set(ConvertToV8String(isolate, "COMPRESSED_RGBA_ASTC_5x4_KHR"),
                  v8::Integer::NewFromUnsigned(isolate, 0x93B1));
        tmpl->Set(ConvertToV8String(isolate, "COMPRESSED_RGBA_ASTC_5x5_KHR"),
                  v8::Integer::NewFromUnsigned(isolate, 0x93B2));
        tmpl->Set(ConvertToV8String(isolate, "COMPRESSED_RGBA_ASTC_6x5_KHR"),
                  v8::Integer::NewFromUnsigned(isolate, 0x93B3));
        tmpl->Set(ConvertToV8String(isolate, "COMPRESSED_RGBA_ASTC_6x6_KHR"),
                  v8::Integer::NewFromUnsigned(isolate, 0x93B4));
        tmpl->Set(ConvertToV8String(isolate, "COMPRESSED_RGBA_ASTC_8x5_KHR"),
                  v8::Integer::NewFromUnsigned(isolate, 0x93B5));
        tmpl->Set(ConvertToV8String(isolate, "COMPRESSED_RGBA_ASTC_8x6_KHR"),
                  v8::Integer::NewFromUnsigned(isolate, 0x93B6));
        tmpl->Set(ConvertToV8String(isolate, "COMPRESSED_RGBA_ASTC_8x8_KHR"),
                  v8::Integer::NewFromUnsigned(isolate, 0x93B7));
        tmpl->Set(ConvertToV8String(isolate, "COMPRESSED_RGBA_ASTC_10x5_KHR"),
                  v8::Integer::NewFromUnsigned(isolate, 0x93B8));
        tmpl->Set(ConvertToV8String(isolate, "COMPRESSED_RGBA_ASTC_10x6_KHR"),
                  v8::Integer::NewFromUnsigned(isolate, 0x93B9));
        tmpl->Set(ConvertToV8String(isolate, "COMPRESSED_RGBA_ASTC_10x8_KHR"),
                  v8::Integer::NewFromUnsigned(isolate, 0x93BA));
        tmpl->Set(ConvertToV8String(isolate, "COMPRESSED_RGBA_ASTC_10x10_KHR"),
                  v8::Integer::NewFromUnsigned(isolate, 0x93BB));
        tmpl->Set(ConvertToV8String(isolate, "COMPRESSED_RGBA_ASTC_12x10_KHR"),
                  v8::Integer::NewFromUnsigned(isolate, 0x93BC));
        tmpl->Set(ConvertToV8String(isolate, "COMPRESSED_RGBA_ASTC_12x12_KHR"),
                  v8::Integer::NewFromUnsigned(isolate, 0x93BD));
        tmpl->Set(ConvertToV8String(isolate, "COMPRESSED_SRGB8_ALPHA8_ASTC_4x4_KHR"),
                  v8::Integer::NewFromUnsigned(isolate, 0x93D0));
        tmpl->Set(ConvertToV8String(isolate, "COMPRESSED_SRGB8_ALPHA8_ASTC_5x4_KHR"),
                  v8::Integer::NewFromUnsigned(isolate, 0x93D1));
        tmpl->Set(ConvertToV8String(isolate, "COMPRESSED_SRGB8_ALPHA8_ASTC_5x5_KHR"),
                  v8::Integer::NewFromUnsigned(isolate, 0x93D2));
        tmpl->Set(ConvertToV8String(isolate, "COMPRESSED_SRGB8_ALPHA8_ASTC_6x5_KHR"),
                  v8::Integer::NewFromUnsigned(isolate, 0x93D3));
        tmpl->Set(ConvertToV8String(isolate, "COMPRESSED_SRGB8_ALPHA8_ASTC_6x6_KHR"),
                  v8::Integer::NewFromUnsigned(isolate, 0x93D4));
        tmpl->Set(ConvertToV8String(isolate, "COMPRESSED_SRGB8_ALPHA8_ASTC_8x5_KHR"),
                  v8::Integer::NewFromUnsigned(isolate, 0x93D5));
        tmpl->Set(ConvertToV8String(isolate, "COMPRESSED_SRGB8_ALPHA8_ASTC_8x6_KHR"),
                  v8::Integer::NewFromUnsigned(isolate, 0x93D6));
        tmpl->Set(ConvertToV8String(isolate, "COMPRESSED_SRGB8_ALPHA8_ASTC_8x8_KHR"),
                  v8::Integer::NewFromUnsigned(isolate, 0x93D7));
        tmpl->Set(ConvertToV8String(isolate, "COMPRESSED_SRGB8_ALPHA8_ASTC_10x5_KHR"),
                  v8::Integer::NewFromUnsigned(isolate, 0x93D8));
        tmpl->Set(ConvertToV8String(isolate, "COMPRESSED_SRGB8_ALPHA8_ASTC_10x6_KHR"),
                  v8::Integer::NewFromUnsigned(isolate, 0x93D9));
        tmpl->Set(ConvertToV8String(isolate, "COMPRESSED_SRGB8_ALPHA8_ASTC_10x8_KHR"),
                  v8::Integer::NewFromUnsigned(isolate, 0x93DA));
        tmpl->Set(ConvertToV8String(isolate, "COMPRESSED_SRGB8_ALPHA8_ASTC_10x10_KHR"),
                  v8::Integer::NewFromUnsigned(isolate, 0x93DB));
        tmpl->Set(ConvertToV8String(isolate, "COMPRESSED_SRGB8_ALPHA8_ASTC_12x10_KHR"),
                  v8::Integer::NewFromUnsigned(isolate, 0x93DC));
        tmpl->Set(ConvertToV8String(isolate, "COMPRESSED_SRGB8_ALPHA8_ASTC_12x12_KHR"),
                  v8::Integer::NewFromUnsigned(isolate, 0x93DD));

        tmpl->Set(ConvertToV8String(isolate, "getSupportedProfiles"),
                  v8::FunctionTemplate::New(isolate, &GetSupportedProfiles));

        tmpl->Set(ConvertToV8String(isolate, "ext_name"),
                  ConvertToV8String(isolate, "WEBGL_compressed_texture_astc"));

        cache->WEBGL_compressed_texture_astcTmpl =
                std::make_unique<v8::Persistent<v8::FunctionTemplate>>(isolate, ctorTmpl);
        return ctorTmpl;
    }

    static v8::Local<v8::Object>
    NewInstance(v8::Isolate *isolate, WEBGL_compressed_texture_astcImpl *astc) {
        auto context = isolate->GetCurrentContext();
        v8::EscapableHandleScope scope(isolate);
        auto object = WEBGL_compressed_texture_astcImpl::GetCtor(isolate)->GetFunction(
                context).ToLocalChecked()->NewInstance(context).ToLocalChecked();
        SetNativeType(astc, NativeType::WEBGL_compressed_texture_astc);
        object->SetAlignedPointerInInternalField(0, astc, ObjectWrapperImpl::kInternalFieldTag);
        astc->BindFinalizer(isolate, object);
        return scope.Escape(object);
    }

    static void GetSupportedProfiles(const v8::FunctionCallbackInfo<v8::Value> &args) {
        auto isolate = args.GetIsolate();
        auto context = isolate->GetCurrentContext();
        auto ptr = args.This()->GetAlignedPointerFromInternalField(0, ObjectWrapperImpl::kInternalFieldTag);
        auto hdr = ptr != nullptr && static_cast<WEBGL_compressed_texture_astcImpl *>(ptr)->hdr_;
        auto profiles = v8::Array::New(isolate, hdr ? 2 : 1);
        profiles->Set(context, 0, ConvertToV8String(isolate, "ldr")).FromJust();
        if (hdr) {
            profiles->Set(context, 1, ConvertToV8String(isolate, "hdr")).FromJust();
        }
        args.GetReturnValue().Set(profiles);
    }

private:
    bool hdr_;
};
