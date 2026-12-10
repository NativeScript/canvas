#pragma once

#include <vector>
#include "Helpers.h"
#include "Common.h"
#include "Caches.h"
#include "ObjectWrapperImpl.h"

class WEBGL_multi_drawImpl : ObjectWrapperImpl {
public:
    explicit WEBGL_multi_drawImpl(WEBGL_multi_draw *draw) : draw_(draw) {}

    ~WEBGL_multi_drawImpl() {
        canvas_native_webgl_WEBGL_multi_draw_destroy(draw_);
        draw_ = nullptr;
    }

    static v8::Local<v8::FunctionTemplate> GetCtor(v8::Isolate *isolate) {
        auto cache = Caches::Get(isolate);
        auto ctor = cache->WEBGL_multi_drawTmpl.get();
        if (ctor != nullptr) {
            return ctor->Get(isolate);
        }

        v8::Local<v8::FunctionTemplate> ctorTmpl = v8::FunctionTemplate::New(isolate);
        ctorTmpl->InstanceTemplate()->SetInternalFieldCount(2);
        ctorTmpl->SetClassName(ConvertToV8String(isolate, "WEBGL_multi_draw"));

        auto tmpl = ctorTmpl->InstanceTemplate();
        tmpl->SetInternalFieldCount(2);

        tmpl->Set(ConvertToV8String(isolate, "multiDrawArraysWEBGL"),
                  v8::FunctionTemplate::New(isolate, &MultiDrawArraysWEBGL));
        tmpl->Set(ConvertToV8String(isolate, "multiDrawElementsWEBGL"),
                  v8::FunctionTemplate::New(isolate, &MultiDrawElementsWEBGL));
        tmpl->Set(ConvertToV8String(isolate, "multiDrawArraysInstancedWEBGL"),
                  v8::FunctionTemplate::New(isolate, &MultiDrawArraysInstancedWEBGL));
        tmpl->Set(ConvertToV8String(isolate, "multiDrawElementsInstancedWEBGL"),
                  v8::FunctionTemplate::New(isolate, &MultiDrawElementsInstancedWEBGL));
        tmpl->Set(ConvertToV8String(isolate, "ext_name"),
                  ConvertToV8String(isolate, "WEBGL_multi_draw"));

        cache->WEBGL_multi_drawTmpl =
                std::make_unique<v8::Persistent<v8::FunctionTemplate>>(isolate, ctorTmpl);
        return ctorTmpl;
    }

    static v8::Local<v8::Object> NewInstance(v8::Isolate *isolate, WEBGL_multi_drawImpl *draw) {
        auto context = isolate->GetCurrentContext();
        v8::EscapableHandleScope scope(isolate);
        auto object = WEBGL_multi_drawImpl::GetCtor(isolate)->GetFunction(
                context).ToLocalChecked()->NewInstance(context).ToLocalChecked();
        SetNativeType(draw, NativeType::WEBGL_multi_draw);
        object->SetAlignedPointerInInternalField(0, draw, ObjectWrapperImpl::kInternalFieldTag);
        draw->BindFinalizer(isolate, object);
        return scope.Escape(object);
    }

    static WEBGL_multi_drawImpl *GetPointer(const v8::Local<v8::Object> &object) {
        auto ptr = object->GetAlignedPointerFromInternalField(0, ObjectWrapperImpl::kInternalFieldTag);
        if (ptr == nullptr) {
            return nullptr;
        }
        return static_cast<WEBGL_multi_drawImpl *>(ptr);
    }

    // Calls fn(data, length) with an Int32Array's elements or a number array's; anything else
    // is an empty list, which fails the native range check.
    template<typename Fn>
    static void WithList(v8::Local<v8::Context> context, v8::Local<v8::Value> value, Fn &&fn) {
        if (value->IsInt32Array()) {
            WithTypedArrayData<int32_t>(value.As<v8::ArrayBufferView>(), fn);
            return;
        }
        std::vector<int32_t> list;
        if (value->IsArray()) {
            auto array = value.As<v8::Array>();
            auto len = array->Length();
            list.reserve(len);
            for (uint32_t i = 0; i < len; i++) {
                v8::Local<v8::Value> item;
                double number = 0;
                if (array->Get(context, i).ToLocal(&item)) {
                    number = item->NumberValue(context).FromMaybe(0);
                }
                list.push_back(static_cast<int32_t>(number));
            }
        }
        fn(list.data(), list.size());
    }

    static int32_t Int(v8::Local<v8::Context> context, v8::Local<v8::Value> value) {
        return value->Int32Value(context).FromMaybe(0);
    }

    static void MultiDrawArraysWEBGL(const v8::FunctionCallbackInfo<v8::Value> &args) {
        auto ptr = GetPointer(args.This());
        if (ptr == nullptr) {
            return;
        }
        auto context = args.GetIsolate()->GetCurrentContext();
        auto mode = args[0]->Uint32Value(context).FromMaybe(0);
        auto firstsOffset = Int(context, args[2]);
        auto countsOffset = Int(context, args[4]);
        auto drawcount = Int(context, args[5]);
        WithList(context, args[1], [&](const int32_t *firsts, size_t firstsLen) {
            WithList(context, args[3], [&](const int32_t *counts, size_t countsLen) {
                canvas_native_webgl_multi_draw_arrays(mode, firsts, firstsLen, firstsOffset,
                                                      counts, countsLen, countsOffset,
                                                      drawcount, ptr->draw_);
            });
        });
    }

    static void MultiDrawElementsWEBGL(const v8::FunctionCallbackInfo<v8::Value> &args) {
        auto ptr = GetPointer(args.This());
        if (ptr == nullptr) {
            return;
        }
        auto context = args.GetIsolate()->GetCurrentContext();
        auto mode = args[0]->Uint32Value(context).FromMaybe(0);
        auto countsOffset = Int(context, args[2]);
        auto type = args[3]->Uint32Value(context).FromMaybe(0);
        auto offsetsOffset = Int(context, args[5]);
        auto drawcount = Int(context, args[6]);
        WithList(context, args[1], [&](const int32_t *counts, size_t countsLen) {
            WithList(context, args[4], [&](const int32_t *offsets, size_t offsetsLen) {
                canvas_native_webgl_multi_draw_elements(mode, counts, countsLen, countsOffset,
                                                        type, offsets, offsetsLen, offsetsOffset,
                                                        drawcount, ptr->draw_);
            });
        });
    }

    static void MultiDrawArraysInstancedWEBGL(const v8::FunctionCallbackInfo<v8::Value> &args) {
        auto ptr = GetPointer(args.This());
        if (ptr == nullptr) {
            return;
        }
        auto context = args.GetIsolate()->GetCurrentContext();
        auto mode = args[0]->Uint32Value(context).FromMaybe(0);
        auto firstsOffset = Int(context, args[2]);
        auto countsOffset = Int(context, args[4]);
        auto instancesOffset = Int(context, args[6]);
        auto drawcount = Int(context, args[7]);
        WithList(context, args[1], [&](const int32_t *firsts, size_t firstsLen) {
            WithList(context, args[3], [&](const int32_t *counts, size_t countsLen) {
                WithList(context, args[5], [&](const int32_t *instances, size_t instancesLen) {
                    canvas_native_webgl_multi_draw_arrays_instanced(
                            mode, firsts, firstsLen, firstsOffset, counts, countsLen,
                            countsOffset, instances, instancesLen, instancesOffset, drawcount,
                            ptr->draw_);
                });
            });
        });
    }

    static void MultiDrawElementsInstancedWEBGL(const v8::FunctionCallbackInfo<v8::Value> &args) {
        auto ptr = GetPointer(args.This());
        if (ptr == nullptr) {
            return;
        }
        auto context = args.GetIsolate()->GetCurrentContext();
        auto mode = args[0]->Uint32Value(context).FromMaybe(0);
        auto countsOffset = Int(context, args[2]);
        auto type = args[3]->Uint32Value(context).FromMaybe(0);
        auto offsetsOffset = Int(context, args[5]);
        auto instancesOffset = Int(context, args[7]);
        auto drawcount = Int(context, args[8]);
        WithList(context, args[1], [&](const int32_t *counts, size_t countsLen) {
            WithList(context, args[4], [&](const int32_t *offsets, size_t offsetsLen) {
                WithList(context, args[6], [&](const int32_t *instances, size_t instancesLen) {
                    canvas_native_webgl_multi_draw_elements_instanced(
                            mode, counts, countsLen, countsOffset, type, offsets, offsetsLen,
                            offsetsOffset, instances, instancesLen, instancesOffset, drawcount,
                            ptr->draw_);
                });
            });
        });
    }

private:
    WEBGL_multi_draw *draw_;
};
