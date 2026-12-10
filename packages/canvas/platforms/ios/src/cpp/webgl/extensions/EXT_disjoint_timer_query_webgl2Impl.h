#pragma once

#include "Helpers.h"
#include "Common.h"
#include "Caches.h"
#include "WebGLQuery.h"
#include "ObjectWrapperImpl.h"

// WebGL 2's timer queries use the context's own query calls; this adds the constants and
// queryCounterEXT.
class EXT_disjoint_timer_query_webgl2Impl : ObjectWrapperImpl {
public:
    explicit EXT_disjoint_timer_query_webgl2Impl(EXT_disjoint_timer_query_webgl2 *query)
            : query_(query) {}

    ~EXT_disjoint_timer_query_webgl2Impl() {
        canvas_native_webgl_EXT_disjoint_timer_query_webgl2_destroy(query_);
        query_ = nullptr;
    }

    static v8::Local<v8::FunctionTemplate> GetCtor(v8::Isolate *isolate) {
        auto cache = Caches::Get(isolate);
        auto ctor = cache->EXT_disjoint_timer_query_webgl2Tmpl.get();
        if (ctor != nullptr) {
            return ctor->Get(isolate);
        }

        v8::Local<v8::FunctionTemplate> ctorTmpl = v8::FunctionTemplate::New(isolate);
        ctorTmpl->InstanceTemplate()->SetInternalFieldCount(2);
        ctorTmpl->SetClassName(ConvertToV8String(isolate, "EXT_disjoint_timer_query_webgl2"));

        auto tmpl = ctorTmpl->InstanceTemplate();
        tmpl->SetInternalFieldCount(2);

        tmpl->Set(ConvertToV8String(isolate, "QUERY_COUNTER_BITS_EXT"),
                  v8::Integer::NewFromUnsigned(isolate, 0x8864));
        tmpl->Set(ConvertToV8String(isolate, "TIME_ELAPSED_EXT"),
                  v8::Integer::NewFromUnsigned(isolate, 0x88BF));
        tmpl->Set(ConvertToV8String(isolate, "TIMESTAMP_EXT"),
                  v8::Integer::NewFromUnsigned(isolate, 0x8E28));
        tmpl->Set(ConvertToV8String(isolate, "GPU_DISJOINT_EXT"),
                  v8::Integer::NewFromUnsigned(isolate, 0x8FBB));
        tmpl->Set(ConvertToV8String(isolate, "queryCounterEXT"),
                  v8::FunctionTemplate::New(isolate, &QueryCounterEXT));
        tmpl->Set(ConvertToV8String(isolate, "ext_name"),
                  ConvertToV8String(isolate, "EXT_disjoint_timer_query_webgl2"));

        cache->EXT_disjoint_timer_query_webgl2Tmpl =
                std::make_unique<v8::Persistent<v8::FunctionTemplate>>(isolate, ctorTmpl);
        return ctorTmpl;
    }

    static v8::Local<v8::Object>
    NewInstance(v8::Isolate *isolate, EXT_disjoint_timer_query_webgl2Impl *query) {
        auto context = isolate->GetCurrentContext();
        v8::EscapableHandleScope scope(isolate);
        auto object = EXT_disjoint_timer_query_webgl2Impl::GetCtor(isolate)->GetFunction(
                context).ToLocalChecked()->NewInstance(context).ToLocalChecked();
        SetNativeType(query, NativeType::EXT_disjoint_timer_query_webgl2);
        object->SetAlignedPointerInInternalField(0, query, ObjectWrapperImpl::kInternalFieldTag);
        query->BindFinalizer(isolate, object);
        return scope.Escape(object);
    }

    static EXT_disjoint_timer_query_webgl2Impl *GetPointer(const v8::Local<v8::Object> &object) {
        auto ptr = object->GetAlignedPointerFromInternalField(0, ObjectWrapperImpl::kInternalFieldTag);
        if (ptr == nullptr) {
            return nullptr;
        }
        return static_cast<EXT_disjoint_timer_query_webgl2Impl *>(ptr);
    }

    static void QueryCounterEXT(const v8::FunctionCallbackInfo<v8::Value> &args) {
        auto ptr = GetPointer(args.This());
        if (ptr == nullptr) {
            return;
        }
        auto context = args.GetIsolate()->GetCurrentContext();
        auto queryValue = args[0];
        if (GetNativeType(queryValue) != NativeType::WebGLQuery) {
            return;
        }
        auto query = WebGLQuery::GetPointer(queryValue.As<v8::Object>());
        if (query == nullptr) {
            return;
        }
        auto target = args[1]->Uint32Value(context).FromMaybe(0);
        canvas_native_webgl_ext_disjoint_timer_query_webgl2_query_counter_ext(
                query->GetQuery(), target, ptr->query_);
    }

private:
    EXT_disjoint_timer_query_webgl2 *query_;
};
