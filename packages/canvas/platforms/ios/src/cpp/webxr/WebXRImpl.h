#pragma once

#include "../Common.h"

/// `CanvasModule.webxr`, which @nativescript/canvas-webxr is written against. canvas-napi has the
/// same functions in src/webxr.rs.
class WebXRImpl {
public:
    static void Init(v8::Local<v8::Object> canvasModule, v8::Isolate *isolate);
};
