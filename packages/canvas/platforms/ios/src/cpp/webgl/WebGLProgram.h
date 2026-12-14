//
// Created by Osei Fortune on 27/04/2022.
//

#pragma

#include "Common.h"
#include "ObjectWrapperImpl.h"

class WebGLProgram:ObjectWrapperImpl  {
public:
    explicit WebGLProgram(uint32_t program) : program_(program) {}

    uint32_t GetProgram() const {
        return this->program_;
    }

    static v8::Local<v8::FunctionTemplate> GetCtor(v8::Isolate *isolate) {
        auto cache = Caches::Get(isolate);
        auto ctor = cache->WebGLProgramTmpl.get();
        if (ctor != nullptr) {
            return ctor->Get(isolate);
        }

        v8::Local<v8::FunctionTemplate> ctorTmpl = v8::FunctionTemplate::New(isolate);
        ctorTmpl->InstanceTemplate()->SetInternalFieldCount(2);
        ctorTmpl->SetClassName(ConvertToV8String(isolate, "WebGLProgram"));

        auto tmpl = ctorTmpl->InstanceTemplate();
        tmpl->SetInternalFieldCount(2);
        // The id batched commands refer to it by.
        tmpl->SetNativeDataProperty(ConvertToV8String(isolate, "__id"), GetId);

        cache->WebGLProgramTmpl =
                std::make_unique<v8::Persistent<v8::FunctionTemplate>>(isolate, ctorTmpl);
        return ctorTmpl;
    }

    static v8::Local<v8::Object> NewInstance(v8::Isolate *isolate, WebGLProgram *program) {
        auto context = isolate->GetCurrentContext();
        v8::EscapableHandleScope scope(isolate);
        auto object = WebGLProgram::GetCtor(isolate)->GetFunction(
                context).ToLocalChecked()->NewInstance(context).ToLocalChecked();
        SetNativeType( program, NativeType::WebGLProgram);
        object->SetAlignedPointerInInternalField(0, program, ObjectWrapperImpl::kInternalFieldTag);
        program->BindFinalizer(isolate, object);
        return scope.Escape(object);
    }

    static WebGLProgram *GetPointer(const v8::Local<v8::Object> &object) {
        auto ptr = object->GetAlignedPointerFromInternalField(0, ObjectWrapperImpl::kInternalFieldTag);
        if (ptr == nullptr) {
            return nullptr;
        }
        return static_cast<WebGLProgram *>(ptr);
    }

    static void GetId(v8::Local<v8::Name> property, const v8::PropertyCallbackInfo<v8::Value> &info) {
        auto ptr = GetPointer(info.Holder());
        if (ptr != nullptr) {
            info.GetReturnValue().Set(ptr->GetProgram());
        }
    }

private:
    uint32_t program_;
};

