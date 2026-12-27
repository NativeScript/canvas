#include "WebXRImpl.h"

#include <algorithm>
#include <limits>
#include <vector>

#include "../Helpers.h"
#include "../ObjectWrapperImpl.h"
#include "../webgl/WebGLRenderingContextBase.h"
#include "../webgpu/GPUDeviceImpl.h"
#include "../webgpu/GPUTextureImpl.h"

namespace {

using Info = v8::FunctionCallbackInfo<v8::Value>;

v8::Local<v8::String> TakeText(v8::Isolate *isolate, char *text) {
    auto result = v8::String::NewFromUtf8(isolate, text).ToLocalChecked();
    canvas_native_string_destroy(text);
    return result;
}

double Number(const Info &info, int index) {
    return info[index]->NumberValue(info.GetIsolate()->GetCurrentContext()).FromMaybe(std::numeric_limits<double>::quiet_NaN());
}

uint32_t Uint(const Info &info, int index) {
    return info[index]->Uint32Value(info.GetIsolate()->GetCurrentContext()).FromMaybe(0);
}

bool Bool(const Info &info, int index) {
    return info[index]->BooleanValue(info.GetIsolate());
}

/// JS makes a DOMException of the message.
void ThrowLastError(v8::Isolate *isolate) {
    if (char *message = canvas_native_webxr_take_error()) {
        isolate->ThrowException(v8::Exception::Error(TakeText(isolate, message)));
    }
}

v8::Local<v8::Float64Array> Doubles(v8::Isolate *isolate, const std::vector<double> &values) {
    auto buffer = v8::ArrayBuffer::New(isolate, values.size() * sizeof(double));
    std::copy(values.begin(), values.end(), static_cast<double *>(buffer->Data()));
    return v8::Float64Array::New(buffer, 0, values.size());
}

struct DoubleSpan {
    double *data = nullptr;
    size_t size = 0;
};

DoubleSpan Span(v8::Local<v8::Value> value) {
    if (!value->IsFloat64Array()) {
        return {};
    }
    auto array = value.As<v8::Float64Array>();
    auto *bytes = static_cast<uint8_t *>(array->Buffer()->Data());
    return {reinterpret_cast<double *>(bytes + array->ByteOffset()), array->Length()};
}

void RuntimeInfo(const Info &info) {
    info.GetReturnValue().Set(TakeText(info.GetIsolate(), canvas_native_webxr_runtime_info()));
}

void SetEmulated(const Info &info) {
    canvas_native_webxr_set_emulated(Bool(info, 0));
}

void SetScreenAngle(const Info &info) {
    canvas_native_webxr_set_screen_angle(Number(info, 0));
}

void IsSessionSupported(const Info &info) {
    info.GetReturnValue().Set(canvas_native_webxr_is_session_supported(Uint(info, 0)));
}

void RequestSession(const Info &info) {
    // A session is made once, so there is no second call: 32 values hold any frame rate list.
    double out[32];
    size_t size = canvas_native_webxr_request_session(Uint(info, 0), Uint(info, 1), Uint(info, 2), out, std::size(out));
    if (size == 0) {
        ThrowLastError(info.GetIsolate());
        return;
    }
    info.GetReturnValue().Set(Doubles(info.GetIsolate(), {out, out + std::min(size, std::size(out))}));
}

void EndSession(const Info &info) {
    canvas_native_webxr_end_session(Uint(info, 0));
}

void UpdateRenderState(const Info &info) {
    if (!canvas_native_webxr_update_render_state(Uint(info, 0), Number(info, 1), Number(info, 2), Number(info, 3))) {
        ThrowLastError(info.GetIsolate());
    }
}

void UpdateTargetFrameRate(const Info &info) {
    double rate = canvas_native_webxr_update_target_frame_rate(Uint(info, 0), Number(info, 1));
    info.GetReturnValue().Set(rate);
    ThrowLastError(info.GetIsolate());
}

void BoundsGeometry(const Info &info) {
    auto session = Uint(info, 0);
    std::vector<double> bounds(canvas_native_webxr_bounds_geometry(session, nullptr, 0));
    canvas_native_webxr_bounds_geometry(session, bounds.data(), bounds.size());
    if (bounds.empty()) {
        info.GetReturnValue().SetNull();
    } else {
        info.GetReturnValue().Set(Doubles(info.GetIsolate(), bounds));
    }
}

void CreateSwapchain(const Info &info) {
    WebGLState *state = nullptr;
    if (ObjectWrapperImpl::GetNativeType(info[3]) == NativeType::WebGLRenderingContextBase) {
        state = WebGLRenderingContextBase::GetPointer(info[3].As<v8::Object>())->GetState();
    }
    std::vector<double> out(3);
    if (canvas_native_webxr_create_swapchain(Uint(info, 0), Uint(info, 1), Uint(info, 2), state, out.data())) {
        info.GetReturnValue().Set(Doubles(info.GetIsolate(), out));
    } else {
        ThrowLastError(info.GetIsolate());
    }
}

void CreateGPUSwapchain(const Info &info) {
    const CanvasGPUDevice *device = nullptr;
    if (ObjectWrapperImpl::GetNativeType(info[3]) == NativeType::GPUDevice) {
        device = GPUDeviceImpl::GetPointer(info[3].As<v8::Object>())->GetGPUDevice();
    }
    std::vector<double> out(3);
    if (canvas_native_webxr_create_gpu_swapchain(Uint(info, 0), Uint(info, 1), Uint(info, 2), device, Uint(info, 4), Uint(info, 5), out.data())) {
        info.GetReturnValue().Set(Doubles(info.GetIsolate(), out));
    } else {
        ThrowLastError(info.GetIsolate());
    }
}

/// The memory is the headset's, not V8's to count.
void SwapchainTexture(const Info &info) {
    if (auto *texture = canvas_native_webxr_swapchain_texture(Uint(info, 0), Uint(info, 1))) {
        info.GetReturnValue().Set(GPUTextureImpl::NewInstance(info.GetIsolate(), new GPUTextureImpl(texture), false));
    } else {
        info.GetReturnValue().SetNull();
    }
}

void DestroySwapchain(const Info &info) {
    canvas_native_webxr_destroy_swapchain(Uint(info, 0), Uint(info, 1));
}

void BeginFrame(const Info &info) {
    auto out = Span(info[1]);
    info.GetReturnValue().Set(static_cast<double>(canvas_native_webxr_begin_frame(Uint(info, 0), out.data, out.size)));
}

void ReadFrame(const Info &info) {
    auto out = Span(info[0]);
    info.GetReturnValue().Set(static_cast<double>(canvas_native_webxr_read_frame(out.data, out.size)));
}

void EndFrame(const Info &info) {
    canvas_native_webxr_end_frame(Uint(info, 0), Bool(info, 1));
}

double FastBeginFrame(v8::Local<v8::Object>, uint32_t session, v8::Local<v8::Value> out) {
    auto span = Span(out);
    return static_cast<double>(canvas_native_webxr_begin_frame(session, span.data, span.size));
}

double FastReadFrame(v8::Local<v8::Object>, v8::Local<v8::Value> out) {
    auto span = Span(out);
    return static_cast<double>(canvas_native_webxr_read_frame(span.data, span.size));
}

void FastEndFrame(v8::Local<v8::Object>, uint32_t session, bool rendered) {
    canvas_native_webxr_end_frame(session, rendered);
}

void InputProfiles(const Info &info) {
    info.GetReturnValue().Set(TakeText(info.GetIsolate(), canvas_native_webxr_input_profiles(Uint(info, 0), Uint(info, 1))));
}

void SetInlineOrientation(const Info &info) {
    canvas_native_webxr_set_inline_orientation(Uint(info, 0), Number(info, 1), Number(info, 2), Number(info, 3), Number(info, 4));
}

void Touch(const Info &info) {
    canvas_native_webxr_touch(Uint(info, 0), static_cast<int32_t>(Uint(info, 1)), Uint(info, 2), Number(info, 3), Number(info, 4));
}

void EmulatedSetViewerPose(const Info &info) {
    double pose[7];
    for (int i = 0; i < 7; i++) {
        pose[i] = Number(info, i + 1);
    }
    if (!canvas_native_webxr_emulated_set_viewer_pose(Uint(info, 0), pose)) {
        ThrowLastError(info.GetIsolate());
    }
}

void EmulatedAddInputSource(const Info &info) {
    v8::String::Utf8Value profiles(info.GetIsolate(), info[3]);
    info.GetReturnValue().Set(canvas_native_webxr_emulated_add_input_source(Uint(info, 0), Uint(info, 1), Uint(info, 2), *profiles,
                                                                    *profiles ? profiles.length() : 0));
    ThrowLastError(info.GetIsolate());
}

void EmulatedRemoveInputSource(const Info &info) {
    canvas_native_webxr_emulated_remove_input_source(Uint(info, 0), Uint(info, 1));
}

void EmulatedTriggerSelect(const Info &info) {
    canvas_native_webxr_emulated_trigger_select(Uint(info, 0), Uint(info, 1), Bool(info, 2));
}

void EmulatedTriggerSqueeze(const Info &info) {
    canvas_native_webxr_emulated_trigger_squeeze(Uint(info, 0), Uint(info, 1), Bool(info, 2));
}

void EmulatedSetVisibility(const Info &info) {
    canvas_native_webxr_emulated_set_visibility(Uint(info, 0), Uint(info, 1));
}

void EmulatedTriggerReset(const Info &info) {
    canvas_native_webxr_emulated_trigger_reset(Uint(info, 0));
}

const v8::CFunction kFastBeginFrame(v8::CFunction::Make(FastBeginFrame));
const v8::CFunction kFastReadFrame(v8::CFunction::Make(FastReadFrame));
const v8::CFunction kFastEndFrame(v8::CFunction::Make(FastEndFrame));

const struct {
    const char *name;
    v8::FunctionCallback callback;
    const v8::CFunction *fast = nullptr;
} kFunctions[] = {
    {"runtimeInfo", RuntimeInfo},
    {"setEmulated", SetEmulated},
    {"setScreenAngle", SetScreenAngle},
    {"isSessionSupported", IsSessionSupported},
    {"requestSession", RequestSession},
    {"endSession", EndSession},
    {"updateRenderState", UpdateRenderState},
    {"updateTargetFrameRate", UpdateTargetFrameRate},
    {"boundsGeometry", BoundsGeometry},
    {"createSwapchain", CreateSwapchain},
    {"createGPUSwapchain", CreateGPUSwapchain},
    {"swapchainTexture", SwapchainTexture},
    {"destroySwapchain", DestroySwapchain},
    {"beginFrame", BeginFrame, &kFastBeginFrame},
    {"readFrame", ReadFrame, &kFastReadFrame},
    {"endFrame", EndFrame, &kFastEndFrame},
    {"inputProfiles", InputProfiles},
    {"setInlineOrientation", SetInlineOrientation},
    {"touch", Touch},
    {"emulatedSetViewerPose", EmulatedSetViewerPose},
    {"emulatedAddInputSource", EmulatedAddInputSource},
    {"emulatedRemoveInputSource", EmulatedRemoveInputSource},
    {"emulatedTriggerSelect", EmulatedTriggerSelect},
    {"emulatedTriggerSqueeze", EmulatedTriggerSqueeze},
    {"emulatedSetVisibility", EmulatedSetVisibility},
    {"emulatedTriggerReset", EmulatedTriggerReset},
};

}  // namespace

void WebXRImpl::Init(v8::Local<v8::Object> canvasModule, v8::Isolate *isolate) {
    v8::HandleScope scope(isolate);
    auto context = isolate->GetCurrentContext();
    auto module = v8::Object::New(isolate);
    for (const auto &function: kFunctions) {
        SetFastMethod(context, module, function.name, function.callback, function.fast);
    }
    canvasModule->Set(context, ConvertToV8String(isolate, "webxr"), module).Check();
}
