#import "NSCCanvasGltf.h"
#import "cpp/GltfModule.h"

@implementation NSCCanvasGltf

+ (void)install {
    canvasgltf::Install(v8::Isolate::GetCurrent());
}

@end
