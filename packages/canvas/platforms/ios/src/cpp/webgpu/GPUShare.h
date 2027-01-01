#ifndef CANVAS_GPUSHARE_H
#define CANVAS_GPUSHARE_H

#include "Common.h"

/// `CanvasModule.shareGPUObject` and friends: a device and its objects on several JS threads.
void InitGPUShare(const v8::Local<v8::Object> &canvasModule, v8::Isolate *isolate);

#endif //CANVAS_GPUSHARE_H
