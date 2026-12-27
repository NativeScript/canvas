#import "CanvasModule.h"
#import "CanvasJSIModule.h"

using namespace std;

@implementation CanvasModule

- (void )install {
    v8::Isolate* isolate = v8::Isolate::GetCurrent();
    CanvasJSIModule::install(isolate);
}

@end
