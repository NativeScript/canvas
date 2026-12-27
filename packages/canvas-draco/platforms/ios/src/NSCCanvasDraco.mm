#import "NSCCanvasDraco.h"
#import "cpp/DracoRuntime.h"

@implementation NSCCanvasDraco

+ (void)install {
    canvasdraco::Install(v8::Isolate::GetCurrent());
}

@end
