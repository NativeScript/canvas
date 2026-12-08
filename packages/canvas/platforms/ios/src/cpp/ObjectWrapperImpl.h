//
//  ObjectWrapperImpl.h
//
//  Created by Osei Fortune on 10/01/2024.
//  Copyright © 2024 NativeScript. All rights reserved.
//

#ifndef ObjectWrapperImpl_h
#define ObjectWrapperImpl_h

#include "Common.h"
#include "NativeType.h"
#include "include/v8-external-memory-accounter.h"

class ObjectWrapperImpl {
public:
    NativeType type_ = NativeType::None;

    // V8 14+ requires an explicit EmbedderDataTypeTag on internal-field pointer
    // accessors. Canvas already discriminates wrapper types itself via `type_`
    // above, so every wrapper class shares this one tag rather than needing a
    // distinct V8-level tag per class.
    static constexpr v8::EmbedderDataTypeTag kInternalFieldTag = v8::kEmbedderDataTypeTagDefault;

    virtual ~ObjectWrapperImpl() {
        ReleaseExternalMemory();
    }

    static void Finalizer(const v8::WeakCallbackInfo<ObjectWrapperImpl> &data) {
        auto *pThis = data.GetParameter();
        pThis->weakHandle_.Reset();
        pThis->SetExternalMemory(data.GetIsolate(), 0);
        delete pThis;
    }

    // Native bytes V8 should count against this wrapper.
    void SetExternalMemory(v8::Isolate *isolate, int64_t bytes) {
        if (bytes < 0) {
            bytes = 0;
        }
        if (isolate == nullptr || isolate->IsDead()) {
            externalBytes_ = 0;
            externalIsolate_ = nullptr;
            return;
        }
        auto delta = bytes - externalBytes_;
        if (delta == 0) {
            return;
        }
        externalMemory_.Update(isolate, delta);
        externalBytes_ = bytes;
        externalIsolate_ = bytes > 0 ? isolate : nullptr;
    }

    void BindFinalizer(v8::Isolate *isolate, const v8::Local<v8::Object> &object) {
        v8::HandleScope scopedHandle(isolate);
        weakHandle_.Reset(isolate, object);
        weakHandle_.SetWeak(this, Finalizer, v8::WeakCallbackType::kParameter);
    }


    /*
    static void SetNativeType(const v8::Local<v8::Object> &obj, NativeType type) {
        if (!obj.IsEmpty() && !obj->IsNullOrUndefined() && obj->IsObject() &&
            obj.As<v8::Object>()->InternalFieldCount() > 1) {
            auto wrapper = obj.As<v8::Object>()->GetAlignedPointerFromInternalField(0, ObjectWrapperImpl::kInternalFieldTag);
            if (wrapper != nullptr) {
                ((ObjectWrapperImpl *) wrapper)->type_ = type;
            }
        }
    }
     */

    inline static NativeType GetNativeType(const v8::Local<v8::Value> &obj) {
        if (!obj.IsEmpty() && !obj->IsNullOrUndefined() && obj->IsObject() &&
            obj.As<v8::Object>()->InternalFieldCount() > 1) {
            auto info = obj.As<v8::Object>()->GetAlignedPointerFromInternalField(0, kInternalFieldTag);

            if (info != nullptr) {
                auto value = static_cast<ObjectWrapperImpl *>(info);
                return value->type_;
            }
        }

        return NativeType::None;
    }

    /// A null (or 0) framebuffer attachment, meaning detach.
    inline static bool IsDetach(const v8::Local<v8::Value> &value) {
        return value.IsEmpty() || value->IsNullOrUndefined() || (value->IsNumber() && value.As<v8::Number>()->Value() == 0);
    }

    static void SetNativeType(ObjectWrapperImpl *obj, NativeType type) {
        if (obj != nullptr) {
            obj->type_ = type;
        }
    }

    static NativeType GetNativeType(const ObjectWrapperImpl *obj) {
        if (obj != nullptr) {
            return obj->type_;
        }
        return NativeType::None;
    }

    static void SetNativeType(ObjectWrapperImpl &obj, NativeType type) {
        obj.type_ = type;
    }

    static NativeType GetNativeType(const ObjectWrapperImpl &obj) {
        return obj.type_;
    }

protected:
    void ReleaseExternalMemory() {
        if (externalBytes_ == 0) {
            return;
        }
        v8::Isolate *isolate = v8::Isolate::TryGetCurrent();
        if (isolate != nullptr && isolate == externalIsolate_ && !isolate->IsDead()) {
            SetExternalMemory(isolate, 0);
        } else {
            externalBytes_ = 0;
            externalIsolate_ = nullptr;
        }
    }

private:
    v8::Global<v8::Object> weakHandle_;
    v8::ExternalMemoryAccounter externalMemory_;
    int64_t externalBytes_ = 0;
    v8::Isolate *externalIsolate_ = nullptr;

};

#endif /* ObjectWrapperImpl_h */
