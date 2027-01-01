//
// Created by Osei Fortune on 25/02/2023.
//

#include "CanvasJSIModule.h"
#include "JSICallback.h"
#include "JSIRuntime.h"
#include "JSIReadFileCallback.h"
#include "Helpers.h"
#include "WorkerPool.h"
#include "V8BufferHelper.h"
#include "CanvasSnapshot.h"
#include "webxr/WebXRImpl.h"
#include "webgpu/GPUShare.h"

struct GLOptions {
	int32_t version;
	bool alpha;
	bool antialias;
	bool depth;
	bool failIfMajorPerformanceCaveat;
	int32_t powerPreference;
	bool premultipliedAlpha;
	bool preserveDrawingBuffer;
	bool stencil;
	bool desynchronized;
	bool xrCompatible;
	
public:
	GLOptions() {
		this->version = 0;
		this->alpha = true;
		this->antialias = true;
		this->depth = true;
		this->failIfMajorPerformanceCaveat = false;
		this->powerPreference = 0;
		this->premultipliedAlpha = true;
		this->preserveDrawingBuffer = false;
		this->stencil = false;
		this->desynchronized = false;
		this->xrCompatible = false;
	}
	
	void parseGLOptions(const v8::FunctionCallbackInfo<v8::Value> &args) {
		auto configValue = args[0];
		
		if (!(!configValue->IsNullOrUndefined() && configValue->IsObject())) {
			return;
		}
		
		auto isolate = args.GetIsolate();
		auto context = isolate->GetCurrentContext();
		auto config = configValue.As<v8::Object>();
		
		v8::Local<v8::Value> versionValue;
		
		
		if (config->Get(context, ConvertToV8String(isolate, "version")).ToLocal(&versionValue) && versionValue->IsInt32()) {
			this->version = versionValue->Int32Value(context).FromJust();
		}
		
		v8::Local<v8::Value> alphaValue;
		
		
		if (config->Get(context, ConvertToV8String(isolate, "alpha")).ToLocal(&alphaValue) && alphaValue->IsBoolean()) {
			this->alpha = alphaValue->BooleanValue(isolate);
		}
		
		v8::Local<v8::Value> antialiasValue;
		if (config->Get(context, ConvertToV8String(isolate, "antialias")).ToLocal(
																																							&antialiasValue) && antialiasValue->IsBoolean()) {
																																								this->antialias = antialiasValue->BooleanValue(isolate);
																																							}
		
		v8::Local<v8::Value> failIfMajorPerformanceCaveatValue;
		if (config->Get(context, ConvertToV8String(isolate, "failIfMajorPerformanceCaveat")).ToLocal(
																																																 &failIfMajorPerformanceCaveatValue) &&
				failIfMajorPerformanceCaveatValue->IsBoolean()) {
			this->failIfMajorPerformanceCaveat = failIfMajorPerformanceCaveatValue->BooleanValue(
																																													 isolate);
		}
		
		v8::Local<v8::Value> powerPreferenceValue;
		if (!config->Get(context, ConvertToV8String(isolate, "powerPreference")).ToLocal(
																																										 &powerPreferenceValue) && powerPreferenceValue->IsInt32()) {
																																											 this->powerPreference =		 powerPreferenceValue->Int32Value(context).FromJust();
																																										 }
		
		v8::Local<v8::Value> premultipliedAlphaValue;
		if (config->Get(context,
										ConvertToV8String(isolate, "premultipliedAlpha")).ToLocal(
																																							&premultipliedAlphaValue) && premultipliedAlphaValue->IsBoolean()) {
																																								this->premultipliedAlpha = premultipliedAlphaValue->BooleanValue(isolate);
																																							}
		
		v8::Local<v8::Value> preserveDrawingBufferValue;
		if ( config->Get(context,
										 ConvertToV8String(isolate, "preserveDrawingBuffer")).ToLocal(
																																									&preserveDrawingBufferValue) && preserveDrawingBufferValue->IsBoolean()) {
																																										this->preserveDrawingBuffer = preserveDrawingBufferValue->BooleanValue(isolate);
																																									}
		
		v8::Local<v8::Value> stencilValue;
		if ( config->Get(context, ConvertToV8String(isolate, "stencil")).ToLocal(&stencilValue) && stencilValue->IsBoolean()) {
			this->stencil = stencilValue->BooleanValue(isolate);
		}
		
		v8::Local<v8::Value> desynchronizedValue;
		if (config->Get(context, ConvertToV8String(isolate, "desynchronized")).ToLocal(
																																									 &desynchronizedValue) && desynchronizedValue->IsBoolean()) {
																																										 this->desynchronized = desynchronizedValue->BooleanValue(isolate);
																																									 }
		
		v8::Local<v8::Value> xrCompatibleValue;
		if (config->Get(context, ConvertToV8String(isolate, "xrCompatible")).ToLocal(
																																								 &xrCompatibleValue) && xrCompatibleValue->IsBoolean()) {
																																									 this->xrCompatible = xrCompatibleValue->BooleanValue(isolate);
																																								 }
	}
};

void CanvasJSIModule::install(v8::Isolate *isolate) {
	
	auto context = isolate->GetCurrentContext();
	auto global = context->Global();
	
	// Not the CanvasModule global: on iOS that is the ObjC class first.
	auto installed = v8::Private::ForApi(isolate, ConvertToV8String(isolate, "nsc:CanvasModule"));
	if (!global->HasPrivate(context, installed).FromMaybe(false)) {
		global->SetPrivate(context, installed, v8::True(isolate)).FromJust();
		// A new isolate may reuse a dead Worker's address.
		Caches::Remove(isolate);
																																												 
																																												 
																																												 v8::Locker locker(isolate);
																																												 v8::Isolate::Scope isolate_scope(isolate);
																																												 v8::HandleScope handle_scope(isolate);
																																												 
																																												 auto v8Global = context->Global();
																																												 
																																												 auto canvasMod = v8::Object::New(isolate);
																																												 TextDecoderImpl::Init(canvasMod, isolate);
																																												 TextEncoderImpl::Init(canvasMod, isolate);
																																												 Path2D::Init(canvasMod, isolate);
																																												 ImageDataImpl::Init(canvasMod, isolate);
																																												 ImageAssetImpl::Init(canvasMod, isolate);
																																												 ImageBitmapImpl::Init(canvasMod, isolate);
		OffscreenSurfaceImpl::Init(canvasMod, isolate);
		WebXRImpl::Init(canvasMod, isolate);
																																												 CanvasGradient::Init(canvasMod, isolate);
																																												 CanvasPattern::Init(canvasMod, isolate);
																																												 MatrixImpl::Init(canvasMod, isolate);
																																												 TextMetricsImpl::Init(canvasMod, isolate);
																																												 
																																												 
																																												 GPUImpl::Init(canvasMod, isolate);
																																												 GPUSupportedLimitsImpl::Init(canvasMod, isolate);
																																												 GPUDeviceImpl::Init(canvasMod, isolate);
																																												 GPUQueueImpl::Init(canvasMod, isolate);
																																												 InitGPUShare(canvasMod, isolate);

																																												 // The count of canvases behind (canvas_native_canvases_behind), as memory JS reads every
																																												 // frame without a call. The counter is static, so nothing frees it.
																																												 {
																																												     auto store = v8::ArrayBuffer::NewBackingStore(
																																												             (void *) canvas_native_canvases_behind_address(), sizeof(uint32_t),
																																												             [](void *, size_t, void *) {}, nullptr);
																																												     canvasMod->Set(context, ConvertToV8String(isolate, "__canvasesBehind"),
																																												                    v8::ArrayBuffer::New(isolate, std::move(store))).FromJust();
																																												 }
																																												 
																																												 v8Global->Set(context, ConvertToV8String(isolate, "CanvasModule"), canvasMod).FromJust();
																																												 canvasMod->Set(context, ConvertToV8String(isolate, "create2DContext"),
																																																				v8::FunctionTemplate::New(isolate, &Create2DContext)->GetFunction(
																																																																																					context).ToLocalChecked()).FromJust();
																																												 canvasMod->Set(context, ConvertToV8String(isolate, "createImageBitmap"),
																																																				v8::FunctionTemplate::New(isolate, &CreateImageBitmap)->GetFunction(
																																																																																						context).ToLocalChecked()).FromJust();
																																												 canvasMod->Set(context, ConvertToV8String(isolate, "create2DContextWithPointer"),
																																																				v8::FunctionTemplate::New(isolate, &Create2DContextWithPointer)->GetFunction(
																																																																																										 context).ToLocalChecked()).FromJust();
																																												 
																																												 canvasMod->Set(context, ConvertToV8String(isolate, "createWebGPUContextWithPointer"),
																																																				v8::FunctionTemplate::New(isolate,
																																																																	&CreateWebGPUContextWithPointer)->GetFunction(
																																																																																								context).ToLocalChecked()).FromJust();
																																												 
																																												 
																																												 canvasMod->Set(context, ConvertToV8String(isolate, "readFile"),
																																																				v8::FunctionTemplate::New(isolate, &ReadFile)->GetFunction(
																																																																																	 context).ToLocalChecked()).FromJust();
																																												 
																																												 canvasMod->Set(context, ConvertToV8String(isolate, "getMime"),
																																																				v8::FunctionTemplate::New(isolate, &GetMime)->GetFunction(
																																																																																	context).ToLocalChecked()).FromJust();
																																												 
																																												 canvasMod->Set(context, ConvertToV8String(isolate, "createWebGLContext"),
																																																				v8::FunctionTemplate::New(isolate, &CreateWebGLContext)->GetFunction(
																																																																																						 context).ToLocalChecked()).FromJust();
																																												 
																																												 canvasMod->Set(context, ConvertToV8String(isolate, "createWebGL2Context"),
																																																				v8::FunctionTemplate::New(isolate, &CreateWebGL2Context)->GetFunction(
																																																																																							context).ToLocalChecked()).FromJust();
																																												 
																																												 
																																												 canvasMod->Set(context, ConvertToV8String(isolate, "__addFontFamily"),
																																																				v8::FunctionTemplate::New(isolate, &AddFontFamily)->GetFunction(
																																																																																				context).ToLocalChecked()).FromJust();
																																												 
																																												 canvasMod->Set(context, ConvertToV8String(isolate, "__addFontData"),
																																																				v8::FunctionTemplate::New(isolate, &AddFontData)->GetFunction(
																																																																																			context).ToLocalChecked()).FromJust();
																																												 
																																												 canvasMod->Set(context, ConvertToV8String(isolate, "__base64Encode"),
																																																				v8::FunctionTemplate::New(isolate, &Base64Encode)->GetFunction(
																																																																																			 context).ToLocalChecked()).FromJust();
																																												 
																																												 canvasMod->Set(context, ConvertToV8String(isolate, "__base64Decode"),
																																																				v8::FunctionTemplate::New(isolate, &Base64Decode)->GetFunction(
																																																																																			 context).ToLocalChecked()).FromJust();
																																												 
																																												 canvasMod->Set(context, ConvertToV8String(isolate, "__base64DecodeAsync"),
																																																				v8::FunctionTemplate::New(isolate, &Base64DecodeAsync)->GetFunction(
																																																																																						context).ToLocalChecked()).FromJust();
																																												 
																																												 canvasMod->Set(context, ConvertToV8String(isolate, "__devtoolsStart"),
																																																				v8::FunctionTemplate::New(isolate, &DevtoolsStart)->GetFunction(
																																																																																						context).ToLocalChecked()).FromJust();
																																												 
																																												 canvasMod->Set(context, ConvertToV8String(isolate, "__devtoolsStop"),
																																																				v8::FunctionTemplate::New(isolate, &DevtoolsStop)->GetFunction(
																																																																																						context).ToLocalChecked()).FromJust();
																																												 
																																												 canvasMod->Set(context, ConvertToV8String(isolate, "__devtoolsSend"),
																																																				v8::FunctionTemplate::New(isolate, &DevtoolsSend)->GetFunction(
																																																																																						context).ToLocalChecked()).FromJust();
																																												 
																																												 canvasMod->Set(context, ConvertToV8String(isolate, "__devtoolsPoll"),
																																																				v8::FunctionTemplate::New(isolate, &DevtoolsPoll)->GetFunction(
																																																																																						context).ToLocalChecked()).FromJust();
																																												 
																																												 global->Set(context,
																																																		 ConvertToV8String(isolate, "CanvasModule"), canvasMod).FromJust();
																																												 
																																											 }
}

void CanvasJSIModule::AddFontFamily(const v8::FunctionCallbackInfo<v8::Value> &args) {
	auto isolate = args.GetIsolate();
	auto context = isolate->GetCurrentContext();
	auto aliasValue = args[0];
	auto familyValue = args[1];
	
	// todo improve
	if (familyValue->IsArray()) {
		auto family = familyValue.As<v8::Array>();
		auto len = family->Length();
		std::vector<std::string> buf;
		buf.reserve(len);

		for (uint32_t i = 0; i < len; i++) {
			v8::Local<v8::Value> v;
			if (family->Get(context, i).ToLocal(&v) && v->IsString()) {
				buf.emplace_back(ConvertFromV8String(isolate, v));
			}
		}

		std::vector<const char *> cstrs;
		cstrs.reserve(buf.size());
		for (auto &s: buf) cstrs.push_back(s.c_str());

		if (aliasValue->IsString()) {
			auto alias = ConvertFromV8String(isolate, aliasValue);
			canvas_native_font_add_family(alias.c_str(), cstrs.data(), cstrs.size());
		} else {
			canvas_native_font_add_family(nullptr, cstrs.data(), cstrs.size());
		}
	}
	
}

void CanvasJSIModule::AddFontData(const v8::FunctionCallbackInfo<v8::Value> &args) {
	auto isolate = args.GetIsolate();
	auto aliasValue = args[0];
	auto dataValue = args[1];
	
	// todo improve
	if (dataValue->IsArrayBuffer()) {
		
		if (aliasValue->IsString()) {
			auto alias = ConvertFromV8String(isolate, aliasValue);
			auto data = dataValue.As<v8::ArrayBuffer>();
			auto store = data->GetBackingStore();
			canvas_native_font_add_family_with_bytes(alias.c_str(), (uint8_t *) store->Data(),
																							 store->ByteLength());
		} else {
			auto data = dataValue.As<v8::ArrayBuffer>();
			auto store = data->GetBackingStore();
			canvas_native_font_add_family_with_bytes(nullptr, (uint8_t *) store->Data(),
																							 store->ByteLength());
		}
		
	} else if (dataValue->IsArrayBufferView()) {
		// Only the view's bytes: it can sit inside a larger buffer.
		auto view = dataValue.As<v8::ArrayBufferView>();
		auto store = view->Buffer()->GetBackingStore();
		auto data = static_cast<uint8_t *>(store->Data()) + view->ByteOffset();
		if (aliasValue->IsString()) {
			auto alias = ConvertFromV8String(isolate, aliasValue);
			canvas_native_font_add_family_with_bytes(alias.c_str(), data, view->ByteLength());
		} else {
			canvas_native_font_add_family_with_bytes(nullptr, data, view->ByteLength());
		}
	}
	
}

void CanvasJSIModule::Base64Encode(const v8::FunctionCallbackInfo<v8::Value> &args) {
	auto isolate = args.GetIsolate();
	auto dataValue = args[0];
	
	auto data = ConvertFromV8StringView(isolate, dataValue);
	
	if (data.empty()) {
		args.GetReturnValue().SetEmptyString();
	} else {
		auto encoded = canvas_native_helper_base64_encode((const uint8_t *) data.data(),
																											data.size());
		if (encoded == nullptr) {
			args.GetReturnValue().SetEmptyString();
			return;
		}
		auto returnValue = new OneByteStringResource(encoded);
		auto ret = v8::String::NewExternalOneByte(isolate, returnValue);
		v8::Local<v8::Value> value;
		if (ret.ToLocal(&value)) {
			args.GetReturnValue().Set(value);
		} else {
			args.GetReturnValue().SetEmptyString();
		}
		
	}
}

void CanvasJSIModule::Base64Decode(const v8::FunctionCallbackInfo<v8::Value> &args) {
	auto isolate = args.GetIsolate();
	auto dataValue = args[0];
	
	auto data = ConvertFromV8StringView(isolate, dataValue);
	
	if (data.empty()) {
		args.GetReturnValue().SetEmptyString();
	} else {
		auto decoded = canvas_native_helper_base64_decode((const uint8_t *) data.data(),
																											data.size());
		if (decoded == nullptr) {
			args.GetReturnValue().SetEmptyString();
			return;
		}
		auto returnValue = new OneByteStringResource(decoded);
		auto ret = v8::String::NewExternalOneByte(isolate, returnValue);
		v8::Local<v8::Value> value;
		auto arr = v8_helpers::ArrayBufferFromU8Buffer(isolate, decoded, true);

		if (ret.ToLocal(&value)) {
			v8::Local<v8::Value> retArgs[2] = {value, arr};
			args.GetReturnValue().Set(v8::Array::New(isolate, retArgs, 2));
		} else {
			args.GetReturnValue().Set(v8::Array::New(isolate));
		}
		
	}
}

// Devtools: the JS agent polls once a frame, so nothing here calls into JS from another thread.
void CanvasJSIModule::DevtoolsStart(const v8::FunctionCallbackInfo<v8::Value> &args) {
	auto isolate = args.GetIsolate();
	auto context = isolate->GetCurrentContext();
	int32_t port = 0;
	if (args[0]->IsNumber()) {
		port = args[0]->Int32Value(context).FromMaybe(-1);
	}
	if (port < 0 || port > 65535) {
		args.GetReturnValue().Set(-1);
		return;
	}
	auto bindAll = args[1]->BooleanValue(isolate);
	args.GetReturnValue().Set(canvas_native_devtools_start((uint16_t) port, bindAll));
}

void CanvasJSIModule::DevtoolsStop(const v8::FunctionCallbackInfo<v8::Value> &args) {
	canvas_native_devtools_stop();
}

void CanvasJSIModule::DevtoolsSend(const v8::FunctionCallbackInfo<v8::Value> &args) {
	if (!args[0]->IsString()) {
		return;
	}
	v8::String::Utf8Value text(args.GetIsolate(), args[0]);
	if (*text != nullptr) {
		canvas_native_devtools_send(*text);
	}
}

void CanvasJSIModule::DevtoolsPoll(const v8::FunctionCallbackInfo<v8::Value> &args) {
	auto isolate = args.GetIsolate();
	auto json = canvas_native_devtools_poll();
	if (json == nullptr) {
		args.GetReturnValue().SetNull();
		return;
	}
	v8::Local<v8::String> value;
	if (v8::String::NewFromUtf8(isolate, json).ToLocal(&value)) {
		args.GetReturnValue().Set(value);
	} else {
		args.GetReturnValue().SetNull();
	}
	canvas_native_string_destroy(json);
}

void CanvasJSIModule::Base64DecodeAsync(const v8::FunctionCallbackInfo<v8::Value> &args) {
	auto isolate = args.GetIsolate();
	auto dataValue = args[0];
	
	auto resolver = v8::Promise::Resolver::New(isolate->GetCurrentContext()).ToLocalChecked();
	args.GetReturnValue().Set(resolver->GetPromise());
	
	v8::String::Utf8Value utf8(isolate, dataValue);
	std::string data(*utf8);
	
	auto callback = new PromiseCallback{
		isolate,
		resolver,
		[](bool done, void *data) {
			auto async_data = static_cast<PromiseCallback *>(data);
			auto func = async_data->inner_;
			if (func != nullptr && func->isolate_ != nullptr) {
				v8::Isolate *isolate = func->isolate_;
				v8::Locker locker(isolate);
				v8::Isolate::Scope isolate_scope(
																				 isolate);
				v8::HandleScope handle_scope(
																		 isolate);
				v8::Local<v8::Promise::Resolver> callback = func->callback_.Get(
																																				isolate);
				v8::Local<v8::Context> context = callback->GetCreationContextChecked();
				v8::Context::Scope context_scope(
																				 context);
				
				auto funcData = func->getData();
				
				if (funcData == nullptr) {
					callback->Resolve(context, v8::String::Empty(isolate)).IsJust();
				} else {
					auto decoded = static_cast<U8Buffer *>(funcData);
					
					auto returnValue = new OneByteStringResource(decoded);
					auto ret = v8::String::NewExternalOneByte(isolate, returnValue);
					v8::Local<v8::Value> value;
					func->setData(nullptr);
					auto arr = v8_helpers::ArrayBufferFromU8Buffer(isolate, decoded, true);
					if (ret.ToLocal(&value)) {
						v8::Local<v8::Value> retArgs[2] = {value, arr};
						callback->Resolve(context, v8::Array::New(isolate, retArgs, 2)).IsJust();
					} else {
						callback->Resolve(context, v8::Array::New(isolate)).IsJust();
					}
				}
			}
			
			delete static_cast<PromiseCallback *>(data);
		}
	};
	callback->prepare();
	
	WorkerPool::Instance().Enqueue([callback, data = std::move(data)]() mutable {
		if (callback->inner_ != nullptr) {
			auto decoded = canvas_native_helper_base64_decode((const uint8_t *) data.data(), data.size());
			callback->inner_->setData(decoded);
			callback->inner_->execute(true, callback);
		}
	});
	
}

void CanvasJSIModule::Create2DContext(const v8::FunctionCallbackInfo<v8::Value> &args) {
	auto isolate = args.GetIsolate();
	auto ptr = args[0].As<v8::BigInt>()->Int64Value();
	
	auto context_2d = static_cast<CanvasRenderingContext2D *>((void *) ptr);
	
	auto ret = CanvasRenderingContext2DImpl::NewInstance(isolate, new CanvasRenderingContext2DImpl(
																				 context_2d, true));
	
	args.GetReturnValue().Set(ret);
}


struct Rect {
	float x;
	float y;
	float width;
	float height;
};

/// Work handed to the decode thread for an already-decoded source.
struct ImageBitmapDecode {
	/// Owned reference for an ImageAsset/ImageBitmap source.
	const ImageAsset *source = nullptr;
	ImageData *image_data = nullptr;
	/// An ImageData's pixels belong to its JS wrapper, which has to outlive the work.
	v8::Global<v8::Object> keep_alive;
	const ImageAsset *output = nullptr;

	~ImageBitmapDecode() {
		if (source != nullptr) {
			canvas_native_image_asset_release(source);
			source = nullptr;
		}
		keep_alive.Reset();
	}
};

struct ImageBitmapData {
	// zero-initialised. error_ was left indeterminate, and the
	// destructor frees it when non-null.
	char *error_ = nullptr;
	const ImageAsset *asset_ = nullptr;
	bool done_ = false;
	v8::Isolate *isolate_ = nullptr;
	std::shared_ptr<v8::Persistent<v8::ArrayBufferView>> data_;
	
	~ImageBitmapData() {
		if (error_ != nullptr) {
			canvas_native_string_destroy(error_);
			error_ = nullptr;
		}
		
		data_->Reset();
	}
};


void CanvasJSIModule::CreateImageBitmap(const v8::FunctionCallbackInfo<v8::Value> &args) {
	auto count = args.Length();
	auto isolate = args.GetIsolate();
	auto context = isolate->GetCurrentContext();
	
	auto image = args[0];
	auto sx_or_options = args[1];
	auto sy = args[2];
	auto sw = args[3];
	auto sh = args[4];
	
	auto len = count - 1;
	auto cb = args[count - 1];
	
	if ((len == 1 && !image->IsObject()) || image->IsFunction()) {
		isolate->ThrowError("Illegal constructor");
		return;
	}
	
	Options options;
	
	if (len == 0) {
		isolate->ThrowError("Illegal constructor");
		return;
	}
	
	if (!cb->IsObject() && !cb->IsFunction()) {
		isolate->ThrowError("Illegal constructor");
		return;
	}
	
	
	if (image->IsNullOrUndefined()) {
		v8::Local<v8::Value> ret[2] = {ConvertToV8String(isolate, "Failed to load image"),
			v8::Null(isolate)};
		
		cb.As<v8::Function>()->Call(context, context->Global(), 2, ret);
		return;
	}
	
	if (len >= 4 && (sw->IsNumber() && sw->IsNumber() == 0)) {
		
		v8::Local<v8::Value> ret[2] = {ConvertToV8String(isolate,
																										 "Failed to execute 'createImageBitmap' : The crop rect width is 0"),
			v8::Null(isolate)};
		
		cb.As<v8::Function>()->Call(context, context->Global(), 2, ret);
		
		return;
	}
	if (len >= 5 && (sh->IsNumber() && sh->IsNumber() == 0)) {
		v8::Local<v8::Value> ret[2] = {ConvertToV8String(isolate,
																										 "Failed to execute 'createImageBitmap' : The crop rect height is 0"),
			v8::Null(isolate)};
		
		cb.As<v8::Function>()->Call(context, context->Global(), 2, ret);
		return;
	}
	
	if (image->IsObject()) {
		auto imageObject = image.As<v8::Object>();
		auto isArrayBuffer = imageObject->IsArrayBuffer();
		auto IsArrayBufferView = imageObject->IsArrayBufferView();
		std::optional<Rect> rect = std::nullopt;
		
		if (isArrayBuffer || IsArrayBufferView) {
			if ((len == 1 || len == 2) || (len == 5 || len == 6)) {
				if (len == 2) {
					options = ImageBitmapImpl::HandleOptions(isolate, args[1]);
				}
				
				if (len == 6) {
					options = ImageBitmapImpl::HandleOptions(isolate, args[5]);
				}
				
				if (len == 5 || len == 6) {
					rect = Rect{(float) sx_or_options->NumberValue(context).ToChecked(),
								(float) sy->NumberValue(context).ToChecked(),
								(float) sw->NumberValue(context).ToChecked(),
								(float) sh->NumberValue(context).ToChecked()};
				}

				auto cbFunc = args[count - 1].As<v8::Function>();
				
				if (isArrayBuffer) {
					auto arrayBuffer = imageObject.As<v8::ArrayBuffer>();
					auto size = arrayBuffer->ByteLength();
					imageObject = v8::Uint8Array::New(arrayBuffer, 0, size);
				}
				
				auto ta = imageObject.As<v8::ArrayBufferView>();
				
				auto image_bitmap_async_data = new ImageBitmapData();
				image_bitmap_async_data->isolate_ = isolate;
				image_bitmap_async_data->data_ = std::make_shared<v8::Persistent<v8::ArrayBufferView>>(
																																															 isolate, ta);
				
				auto callback = new AsyncCallback(isolate, cbFunc, [](bool done, void *data) {
					if (data == nullptr) { return; }
					auto async_data = static_cast<AsyncCallback *>(data);
					auto func = async_data->inner_.get();
					if (func != nullptr && func->isolate_ != nullptr) {
						v8::Isolate *isolate = func->isolate_;
						v8::Locker locker(isolate);
						v8::Isolate::Scope isolate_scope(isolate);
						v8::HandleScope handle_scope(isolate);
						v8::Local<v8::Function> callback = func->callback_.Get(
																																	 isolate);
						v8::Local<v8::Context> context = callback->GetCreationContextChecked();
						v8::Context::Scope context_scope(context);
						
						if (func->data != nullptr && !done) {
							// the decode failed. This resolved an
							// empty (0x0) bitmap, which uploads as nothing: a
							// blank card that never retries. Reject instead, so
							// the renderer's retry gets it back.
							auto asset_data = static_cast<ImageBitmapData *>(func->data);
							if (asset_data->asset_ != nullptr) {
								canvas_native_image_asset_release(asset_data->asset_);
								asset_data->asset_ = nullptr;
							}
							delete asset_data;
							func->data = nullptr;
							v8::Local<v8::Value> args[2] = {
								ConvertToV8String(isolate,
												  "Failed to execute 'createImageBitmap' : The provided source could not be decoded"),
								v8::Null(isolate)};
							callback->Call(context, context->Global(), 2, args);
						} else if (func->data != nullptr) {
							auto asset_data = static_cast<ImageBitmapData *>(func->data);
							
							auto bitmap = new ImageBitmapImpl(asset_data->asset_);
							auto external = v8::External::New(isolate, bitmap, v8::kExternalPointerTypeTagDefault);
							
							auto ret = ImageBitmapImpl::NewInstance(isolate, external);
							
							v8::Local<v8::Value> args[2] = {
								v8::Null(isolate), ret};
							
							
							callback->Call(context, context->Global(),
														 2,
														 args);  // ignore JS return value
							
							delete asset_data;
							
						} else {
							v8::Local<v8::Value> args[1] = {
								v8::Null(isolate)};
							
							callback->Call(context, context->Global(),
														 1,
														 args);  // ignore JS return value
						}
						
					}
					delete static_cast<AsyncCallback *>(data);
				});
				
				callback->inner_->data = image_bitmap_async_data;
				callback->prepare();
				auto store = ta->Buffer()->GetBackingStore();
				auto offset = ta->ByteOffset();
				// The view's own length: the store can be a much larger buffer (a GLB, a bundle).
				auto size = ta->ByteLength();
				
				WorkerPool::Instance().Enqueue([
					callback,
					image_bitmap_async_data,
					offset,
					size,
					options,
					rect,
					store = std::move(store)
				]() mutable {
					auto data = static_cast<uint8_t *>(store->Data()) + offset;

					auto asset = canvas_native_image_asset_create();
					// a decode that throws used to leave the task
					// without calling back (the pool swallows the exception), so
					// the JS promise never settled. Fail it instead.
					bool done = false;
					try {
					if (rect.has_value()) {
						done = canvas_native_image_bitmap_create_from_encoded_bytes_src_rect_with_output(
								data, size,
								rect.value().x,
								rect.value().y,
								rect.value().width,
								rect.value().height,
								options.flipY,
								options.premultiplyAlpha,
								options.colorSpaceConversion,
								options.resizeQuality,
								options.resizeWidth,
								options.resizeHeight, asset);
					} else {
						done = canvas_native_image_bitmap_create_from_encoded_bytes_with_output(
								data, size,
								options.flipY,
								options.premultiplyAlpha,
								options.colorSpaceConversion,
								options.resizeQuality,
								options.resizeWidth,
								options.resizeHeight, asset);
					}
					} catch (...) {
						done = false;
					}
					if (callback != nullptr) {
						image_bitmap_async_data->asset_ = asset;
						callback->execute(done);
					}
				});
				
				return;
			}
		}
	}
	
	// Every non-encoded source funnels through here. args[1] must always be a
	// real handle: the previous `default: break;` left it empty and
	// v8::Function::Call aborts on an empty handle, so createImageBitmap of an
	// ImageData or a canvas crashed instead of rejecting.
	auto type = ObjectWrapperImpl::GetNativeType(image);
	auto cbFunc = cb.As<v8::Function>();

	auto finish = [&](const ImageAsset *result, const char *error) {
		v8::Local<v8::Value> retArgs[2];
		if (result != nullptr) {
			retArgs[0] = v8::Null(isolate);
			auto bitmap = new ImageBitmapImpl(result);
			auto data = v8::External::New(isolate, bitmap, v8::kExternalPointerTypeTagDefault);
			retArgs[1] = ImageBitmapImpl::NewInstance(isolate, data);
		} else {
			retArgs[0] = ConvertToV8String(isolate, error);
			retArgs[1] = v8::Null(isolate);
		}
		cbFunc->Call(context, context->Global(), 2, retArgs);
	};

	std::optional<Rect> rect = std::nullopt;

	if (len == 2) {
		options = ImageBitmapImpl::HandleOptions(isolate, args[1]);
	} else if (len == 5 || len == 6) {
		if (len == 6) {
			options = ImageBitmapImpl::HandleOptions(isolate, args[5]);
		}
		rect = Rect{(float) sx_or_options->NumberValue(context).ToChecked(),
					(float) sy->NumberValue(context).ToChecked(),
					(float) sw->NumberValue(context).ToChecked(),
					(float) sh->NumberValue(context).ToChecked()};
	} else if (len != 1) {
		finish(nullptr, "Failed to execute 'createImageBitmap' : Invalid argument count");
		return;
	}

	// Created up front so every source can share the `_with_output` entry points.
	auto output = canvas_native_image_asset_create();

	if (type == NativeType::ImageAsset || type == NativeType::ImageBitmap ||
		type == NativeType::ImageData) {
		// These decode off the JS thread, like the encoded-bytes path above. Only
		// a canvas has to stay here: its snapshot needs the thread that owns the
		// GL context.
		auto work = new ImageBitmapDecode();
		work->output = output;

		if (type == NativeType::ImageData) {
			auto source = ImageDataImpl::GetPointer(image.As<v8::Object>());
			if (source == nullptr) {
				delete work;
				canvas_native_image_asset_release(output);
				finish(nullptr, "Failed to execute 'createImageBitmap' : The provided source could not be decoded");
				return;
			}
			work->image_data = source->GetImageData();
			work->keep_alive.Reset(isolate, image.As<v8::Object>());
		} else {
			const ImageAsset *source =
					type == NativeType::ImageAsset
							? ImageAssetImpl::GetPointer(image.As<v8::Object>())->GetImageAsset()
							: ImageBitmapImpl::GetPointer(image.As<v8::Object>())->GetImageAsset();
			if (source == nullptr) {
				delete work;
				canvas_native_image_asset_release(output);
				finish(nullptr, "Failed to execute 'createImageBitmap' : The provided source could not be decoded");
				return;
			}
			work->source = canvas_native_image_asset_reference(source);
		}

		auto callback = new AsyncCallback(isolate, cbFunc, [](bool done, void *data) {
			if (data == nullptr) { return; }
			auto async_data = static_cast<AsyncCallback *>(data);
			auto func = async_data->inner_.get();
			if (func != nullptr && func->isolate_ != nullptr) {
				v8::Isolate *isolate = func->isolate_;
				v8::Locker locker(isolate);
				v8::Isolate::Scope isolate_scope(isolate);
				v8::HandleScope handle_scope(isolate);
				auto callback = func->callback_.Get(isolate);
				auto context = callback->GetCreationContextChecked();
				v8::Context::Scope context_scope(context);

				auto work = static_cast<ImageBitmapDecode *>(func->data);
				v8::Local<v8::Value> args[2];
				if (done && work != nullptr) {
					args[0] = v8::Null(isolate);
					auto bitmap = new ImageBitmapImpl(work->output);
					auto external = v8::External::New(isolate, bitmap, v8::kExternalPointerTypeTagDefault);
					args[1] = ImageBitmapImpl::NewInstance(isolate, external);
				} else {
					if (work != nullptr && work->output != nullptr) {
						canvas_native_image_asset_release(work->output);
					}
					args[0] = ConvertToV8String(isolate,
												"Failed to execute 'createImageBitmap' : The provided source could not be decoded");
					args[1] = v8::Null(isolate);
				}
				callback->Call(context, context->Global(), 2, args);
				delete work;
				func->data = nullptr;
			}
			delete static_cast<AsyncCallback *>(data);
		});

		callback->inner_->data = work;
		callback->prepare();

		WorkerPool::Instance().Enqueue([callback, work, options, rect]() mutable {
			bool done;
			if (work->image_data != nullptr) {
				done = rect.has_value()
						   ? canvas_native_image_bitmap_create_from_image_data_src_rect_with_output(
									 work->image_data, rect->x, rect->y, rect->width, rect->height,
									 options.flipY, options.premultiplyAlpha,
									 options.colorSpaceConversion, options.resizeQuality,
									 options.resizeWidth, options.resizeHeight, work->output)
						   : canvas_native_image_bitmap_create_from_image_data_with_output(
									 work->image_data, options.flipY, options.premultiplyAlpha,
									 options.colorSpaceConversion, options.resizeQuality,
									 options.resizeWidth, options.resizeHeight, work->output);
			} else {
				done = rect.has_value()
						   ? canvas_native_image_bitmap_create_from_asset_src_rect_with_output(
									 work->source, rect->x, rect->y, rect->width, rect->height,
									 options.flipY, options.premultiplyAlpha,
									 options.colorSpaceConversion, options.resizeQuality,
									 options.resizeWidth, options.resizeHeight, work->output)
						   : canvas_native_image_bitmap_create_from_asset_with_output(
									 work->source, options.flipY, options.premultiplyAlpha,
									 options.colorSpaceConversion, options.resizeQuality,
									 options.resizeWidth, options.resizeHeight, work->output);
			}
			callback->execute(done);
		});

		return;
	}

	bool done = false;

	if (type == NativeType::CanvasRenderingContext2D) {
		auto source = CanvasRenderingContext2DImpl::GetPointer(image.As<v8::Object>());
		if (source != nullptr) {
			done = canvas_native_image_bitmap_create_from_context_with_output(
					source->GetContext(),
					rect.has_value() ? rect->x : 0.f,
					rect.has_value() ? rect->y : 0.f,
					rect.has_value() ? rect->width : 0.f,
					rect.has_value() ? rect->height : 0.f,
					rect.has_value(),
					options.flipY, options.premultiplyAlpha,
					options.colorSpaceConversion, options.resizeQuality,
					options.resizeWidth, options.resizeHeight, output);
		}
	} else if (type == NativeType::WebGLRenderingContextBase || type == NativeType::GPUCanvasContext) {
		// Read here, like a 2D canvas, so transferToImageBitmap can stay synchronous.
		CanvasSnapshot snapshot(type, image.As<v8::Object>());
		if (snapshot.get() != nullptr) {
			done = rect.has_value()
					   ? canvas_native_image_bitmap_create_from_asset_src_rect_with_output(
								 snapshot.get(), rect->x, rect->y, rect->width, rect->height,
								 options.flipY, options.premultiplyAlpha,
								 options.colorSpaceConversion, options.resizeQuality,
								 options.resizeWidth, options.resizeHeight, output)
					   : canvas_native_image_bitmap_create_from_asset_with_output(
								 snapshot.get(), options.flipY, options.premultiplyAlpha,
								 options.colorSpaceConversion, options.resizeQuality,
								 options.resizeWidth, options.resizeHeight, output);
		}
	}

	if (done) {
		finish(output, nullptr);
	} else {
		canvas_native_image_asset_release(output);
		finish(nullptr, "Failed to execute 'createImageBitmap' : The provided source could not be decoded");
	}
	return;
	
	
	args.GetReturnValue().SetUndefined();
	
}

void CanvasJSIModule::Create2DContextWithPointer(const v8::FunctionCallbackInfo<v8::Value> &args) {
	auto isolate = args.GetIsolate();
	auto context = isolate->GetCurrentContext();
	auto ptr = args[0]->ToBigInt(context).ToLocalChecked()->Int64Value();
	
	auto context_2d = canvas_native_context_create_with_pointer(ptr);
	canvas_native_context_reference(context_2d);
	
	auto ret = CanvasRenderingContext2DImpl::NewInstance(isolate, new CanvasRenderingContext2DImpl(
																				 context_2d, true));
	args.GetReturnValue().Set(ret);
}

struct FileData {
	char *error_;
	U8Buffer *data;
	
	~FileData() {
		if (error_ != nullptr) {
			canvas_native_string_destroy(error_);
			error_ = nullptr;
		}
	}
};

void CanvasJSIModule::ReadFile(const v8::FunctionCallbackInfo<v8::Value> &args) {
	auto isolate = args.GetIsolate();
	auto file = ConvertFromV8String(isolate, args[0]);
	auto cbFunc = args[1].As<v8::Function>();
	
	auto callback = new AsyncCallback(isolate, cbFunc, [](bool done, void *data) {
		if (data == nullptr) { return; }
		auto async_data = static_cast<AsyncCallback *>(data);
		auto func = async_data->inner_.get();
		if (func != nullptr && func->isolate_ != nullptr) {
			v8::Isolate *isolate = func->isolate_;
			v8::Locker locker(isolate);
			v8::Isolate::Scope isolate_scope(isolate);
			v8::HandleScope handle_scope(isolate);
			v8::Local<v8::Function> callback = func->callback_.Get(
																														 isolate);
			v8::Local<v8::Context> context = callback->GetCreationContextChecked();
			v8::Context::Scope context_scope(context);
			
			if (func->data != nullptr) {
				auto file_data = static_cast<FileData *>(func->data);
				
				v8::Local<v8::Value> args[2];
				
				if (done) {
					args[0] = v8::Null(isolate);
					
					auto buf = canvas_native_u8_buffer_get_bytes_mut(file_data->data);
					auto size = (size_t) canvas_native_u8_buffer_get_length(file_data->data);
					
					auto store = v8::ArrayBuffer::NewBackingStore((void *) buf, size,
																												[](void *data,
																													 size_t length,
																													 void *deleter_data) {
						if (deleter_data !=
								nullptr) {
							delete static_cast<FileData *>(deleter_data);
							
						}
					},
																												func->data);
					
					auto ret = v8::Object::New(isolate);
					auto buffer = v8::ArrayBuffer::New(isolate, std::move(store));
					ret->Set(context, ConvertToV8String(isolate, "buffer"), buffer);
					auto mime = canvas_native_helper_get_mime(buf, size);
					if (mime != nullptr) {
						if (mime->mime_type != nullptr) {
							ret->Set(context, ConvertToV8String(isolate, "mime"),
											 ConvertToV8String(isolate, mime->mime_type));
						}
						if (mime->extension != nullptr) {
							ret->Set(context, ConvertToV8String(isolate, "extension"),
											 ConvertToV8String(isolate, mime->extension));
						}
						canvas_native_helper_release_mime(mime);
					}
					
					args[1] = ret;
				} else {
					auto error = file_data->error_;
					args[0] = v8::Exception::Error(ConvertToV8String(isolate, error));
					args[1] = v8::Null(isolate);
					delete file_data;
				}
				
				v8::TryCatch tc(isolate);
				v8::Local<v8::Value> result;
				if (!callback->Call(context, context->Global(), 2, args).ToLocal(
																																				 &result)) {
																																					 if (tc.HasCaught()) {
																																						 
																																						 //                        v8::Local<v8::Value> stack;
																																						 //                        bool success = tc.StackTrace(context).ToLocal(&stack);
																																						 //                        if (!success || stack.IsEmpty()) {
																																						 //                            if (!done) {
																																						 //                                delete async_data;
																																						 //                            }
																																						 //                            return;
																																						 //                        }
																																						 //
																																						 //                        v8::Local<v8::String> stackV8Str;
																																						 //                        success = stack->ToDetailString(context).ToLocal(&stackV8Str);
																																						 //                        if (!success || stackV8Str.IsEmpty()) {
																																						 //                            if (!done) {
																																						 //                                delete async_data;
																																						 //                            }
																																						 //                            return;
																																						 //                        }
																																						 
																																					 }
																																				 }
				
				delete async_data;
				
			}
		}
	});
	
	callback->prepare();
	
	WorkerPool::Instance().Enqueue([callback, file]() {
		bool done = false;
		auto ret = canvas_native_helper_read_file(file.c_str());

		if (!canvas_native_helper_read_file_has_error(ret)) {
			auto buf = canvas_native_helper_read_file_take_data(ret);
			callback->inner_->data = new FileData{nullptr, buf};
			done = true;
		} else {
			auto error = canvas_native_helper_read_file_get_error(ret);
			callback->inner_->data = new FileData{const_cast<char *>(error), nullptr};
		}
		canvas_native_helper_release(ret);
		callback->execute(done);
	});
	
	
}


void CanvasJSIModule::GetMime(const v8::FunctionCallbackInfo<v8::Value> &args) {
	auto isolate = args.GetIsolate();
	auto file = ConvertFromV8String(isolate, args[0]);
	auto cbFunc = args[1].As<v8::Function>();
	
	
	auto callback = new AsyncCallback(isolate, cbFunc, [](bool done, void *data) {
		if (data == nullptr) { return; }
		auto async_data = static_cast<AsyncCallback *>(data);
		auto func = async_data->inner_.get();
		if (func != nullptr && func->isolate_ != nullptr) {
			v8::Isolate *isolate = func->isolate_;
			v8::Locker locker(isolate);
			v8::Isolate::Scope isolate_scope(isolate);
			v8::HandleScope handle_scope(isolate);
			v8::Local<v8::Function> callback = func->callback_.Get(
																														 isolate);
			v8::Local<v8::Context> context = callback->GetCreationContextChecked();
			v8::Context::Scope context_scope(context);
			
			if (func->data != nullptr) {
				auto file_data = static_cast<FileData *>(func->data);
				
				v8::Local<v8::Value> args[2];
				
				if (done) {
					args[0] = v8::Null(isolate);
					
					auto buf = (void *) canvas_native_u8_buffer_get_bytes_mut(file_data->data);
					auto size = (size_t) canvas_native_u8_buffer_get_length(file_data->data);
					
					auto store = v8::ArrayBuffer::NewBackingStore(buf, size,
																												[](void *data,
																													 size_t length,
																													 void *deleter_data) {
						if (deleter_data !=
								nullptr) {
							delete static_cast<FileData *>(deleter_data);
							
						}
					},
																												func->data);
					
					args[1] = v8::ArrayBuffer::New(isolate, std::move(store));
				} else {
					auto error = file_data->error_;
					args[0] = v8::Exception::Error(ConvertToV8String(isolate, error));
					args[1] = v8::Null(isolate);
					delete file_data;
				}
				
				v8::TryCatch tc(isolate);
				v8::Local<v8::Value> result;
				if (!callback->Call(context, context->Global(), 2, args).ToLocal(
																																				 &result)) {
																																					 if (tc.HasCaught()) {
																																						 
																																						 //                        v8::Local<v8::Value> stack;
																																						 //                        bool success = tc.StackTrace(context).ToLocal(&stack);
																																						 //                        if (!success || stack.IsEmpty()) {
																																						 //                            if (!done) {
																																						 //                                delete async_data;
																																						 //                            }
																																						 //                            return;
																																						 //                        }
																																						 //
																																						 //                        v8::Local<v8::String> stackV8Str;
																																						 //                        success = stack->ToDetailString(context).ToLocal(&stackV8Str);
																																						 //                        if (!success || stackV8Str.IsEmpty()) {
																																						 //                            if (!done) {
																																						 //                                delete async_data;
																																						 //                            }
																																						 //                            return;
																																						 //                        }
																																						 
																																					 }
																																				 }
				
				delete async_data;
				
			}
		}
	});
	
	callback->prepare();
	
	WorkerPool::Instance().Enqueue([callback, file]() {
		bool done = false;
		auto ret = canvas_native_helper_read_file(file.c_str());

		if (!canvas_native_helper_read_file_has_error(ret)) {
			auto buf = canvas_native_helper_read_file_take_data(ret);
			callback->inner_->data = new FileData{nullptr, buf};
			done = true;
		} else {
			auto error = canvas_native_helper_read_file_get_error(ret);
			callback->inner_->data = new FileData{const_cast<char *>(error), nullptr};
		}
		canvas_native_helper_release(ret);
		callback->execute(done);
	});
	
	
}


void CanvasJSIModule::CreateWebGLContext(const v8::FunctionCallbackInfo<v8::Value> &args) {
	
	auto options = GLOptions();
	options.parseGLOptions(args);
	
	if (options.version != 1) {
		args.GetReturnValue().SetNull();
		return;
	}
	
	auto isolate = args.GetIsolate();
	auto context = isolate->GetCurrentContext();
	
	
	auto count = args.Length();
	if (count == 6) {
		auto ctx = args[1].As<v8::BigInt>()->Int64Value();
		auto webgl = (WebGLState *) ctx;
		canvas_native_webgl_state_reference(webgl);
		
		auto renderingContext = WebGLRenderingContext::NewInstance(isolate,
																															 new WebGLRenderingContext(
																																												 webgl));
		
		args.GetReturnValue().Set(renderingContext);
		return;
	} else if (count == 7) {
		auto width = args[1]->NumberValue(context).ToChecked();
		auto height = args[2]->NumberValue(context).ToChecked();
		auto ctx = canvas_native_webgl_create_no_window(
																										(int32_t) width,
																										(int32_t) height,
																										options.version,
																										options.alpha,
																										options.antialias,
																										options.depth,
																										options.failIfMajorPerformanceCaveat,
																										options.powerPreference,
																										options.premultipliedAlpha,
																										options.preserveDrawingBuffer,
																										options.stencil,
																										options.desynchronized,
																										options.xrCompatible,
																										false
																										);
		if (ctx == nullptr) {
			args.GetReturnValue().SetNull();
			return;
		}
		auto renderingContext = WebGLRenderingContext::NewInstance(isolate,
																															 new WebGLRenderingContext(
																																												 ctx));
		
		args.GetReturnValue().Set(renderingContext);
		return;
		
	} else {
		auto width = (int32_t) args[1]->NumberValue(context).ToChecked();
		auto height = (int32_t) args[2]->NumberValue(context).ToChecked();
		
		auto ctx = canvas_native_webgl_create_no_window(
																										width,
																										height,
																										options.version,
																										options.alpha,
																										options.antialias,
																										options.depth,
																										options.failIfMajorPerformanceCaveat,
																										options.powerPreference,
																										options.premultipliedAlpha,
																										options.preserveDrawingBuffer,
																										options.stencil,
																										options.desynchronized,
																										options.xrCompatible,
																										false
																										);
		if (ctx == nullptr) {
			args.GetReturnValue().SetNull();
			return;
		}
		auto renderingContext = WebGLRenderingContext::NewInstance(isolate,
																															 new WebGLRenderingContext(
																																												 ctx));
		
		args.GetReturnValue().Set(renderingContext);
		return;
	}
}

void CanvasJSIModule::CreateWebGL2Context(const v8::FunctionCallbackInfo<v8::Value> &args) {
	
	
	auto options = GLOptions();
	options.parseGLOptions(args);
	
	if (options.version != 2) {
		args.GetReturnValue().SetNull();
		return;
	}
	
	
	auto isolate = args.GetIsolate();
	auto context = isolate->GetCurrentContext();
	
	
	auto count = args.Length();
	if (count == 6) {
		auto ctx = args[1].As<v8::BigInt>()->Int64Value();
		auto webgl = (WebGLState *) ctx;
		canvas_native_webgl_state_reference(webgl);
		auto renderingContext = WebGL2RenderingContext::NewInstance(isolate,
																																new WebGL2RenderingContext(
																																													 webgl,
																																													 WebGLRenderingVersion::V2));
		
		args.GetReturnValue().Set(renderingContext);
		return;
		
	} else if (count ==
						 7) {
		auto width = args[1]->NumberValue(context).ToChecked();
		auto height = args[2]->NumberValue(context).ToChecked();
		auto ctx = canvas_native_webgl_create_no_window(
																										(int32_t) width,
																										(int32_t) height,
																										options.version,
																										options.alpha,
																										options.antialias,
																										options.depth,
																										options.failIfMajorPerformanceCaveat,
																										options.powerPreference,
																										options.premultipliedAlpha,
																										options.preserveDrawingBuffer,
																										options.stencil,
																										options.desynchronized,
																										options.xrCompatible,
																										false
																										);
		if (ctx == nullptr) {
			args.GetReturnValue().SetNull();
			return;
		}
		auto renderingContext = WebGL2RenderingContext::NewInstance(isolate,
																																new WebGL2RenderingContext(
																																													 ctx,
																																													 WebGLRenderingVersion::V2));
		
		args.GetReturnValue().Set(renderingContext);
		return;
		
	} else {
		auto width = (int32_t) args[1]->NumberValue(context).ToChecked();
		auto height = (int32_t) args[2]->NumberValue(context).ToChecked();
		auto ctx = canvas_native_webgl_create_no_window(
																										width,
																										height,
																										options.version,
																										options.alpha,
																										options.antialias,
																										options.depth,
																										options.failIfMajorPerformanceCaveat,
																										options.powerPreference,
																										options.premultipliedAlpha,
																										options.preserveDrawingBuffer,
																										options.stencil,
																										options.desynchronized,
																										options.xrCompatible,
																										false
																										);
		if (ctx == nullptr) {
			args.GetReturnValue().SetNull();
			return;
		}
		auto renderingContext = WebGL2RenderingContext::NewInstance(isolate,
																																new WebGL2RenderingContext(
																																													 ctx,
																																													 WebGLRenderingVersion::V2));
		
		args.GetReturnValue().Set(renderingContext);
		return;
	}
}

void
CanvasJSIModule::CreateWebGPUContextWithPointer(const v8::FunctionCallbackInfo<v8::Value> &args) {
	auto isolate = args.GetIsolate();
	auto context = isolate->GetCurrentContext();
	auto ptr = args[0]->ToBigInt(context).ToLocalChecked()->Int64Value();
	
	auto wgpu = static_cast<CanvasGPUCanvasContext *>((void *) ptr);

	canvas_native_webgpu_context_reference(wgpu);

	auto ret = GPUCanvasContextImpl::NewInstance(isolate, new GPUCanvasContextImpl(
																																								 wgpu));
	args.GetReturnValue().Set(ret);
}
