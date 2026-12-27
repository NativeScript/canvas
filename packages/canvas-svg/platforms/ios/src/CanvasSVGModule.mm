#import "CanvasSVGModule.h"
#import "cpp/SVGJSIModule.h"

@implementation CanvasSVGModule

- (void)install {
    v8::Isolate* isolate = v8::Isolate::GetCurrent();
    SVGJSIModule::install(isolate);
}

@end
