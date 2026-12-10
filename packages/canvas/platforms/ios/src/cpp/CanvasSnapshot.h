#pragma once

#include "Common.h"
#include "NativeType.h"
#include "WebGLRenderingContextBase.h"
#include "GPUCanvasContextImpl.h"

// A WebGL or WebGPU canvas read into an image asset for one call, released when it goes out of scope.
class CanvasSnapshot {
public:
	CanvasSnapshot(NativeType type, v8::Local<v8::Object> object) {
		if (type == NativeType::GPUCanvasContext) {
			auto gpu = GPUCanvasContextImpl::GetPointer(object);
			if (gpu != nullptr) {
				asset_ = canvas_native_image_asset_create_from_webgpu(gpu->GetContext());
			}
		} else if (type == NativeType::WebGLRenderingContextBase) {
			auto gl = WebGLRenderingContextBase::GetPointer(object);
			if (gl != nullptr) {
				asset_ = canvas_native_image_asset_create_from_webgl(gl->GetState());
			}
		}
	}

	~CanvasSnapshot() {
		if (asset_ != nullptr) {
			canvas_native_image_asset_release(asset_);
		}
	}

	CanvasSnapshot(const CanvasSnapshot &) = delete;

	CanvasSnapshot &operator=(const CanvasSnapshot &) = delete;

	const ImageAsset *get() const {
		return asset_;
	}

private:
	const ImageAsset *asset_ = nullptr;
};
