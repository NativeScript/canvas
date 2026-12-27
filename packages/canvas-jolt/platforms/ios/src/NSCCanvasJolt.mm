#import "NSCCanvasJolt.h"
#import "cpp/JoltRuntime.h"

@implementation NSCCanvasJolt

+ (void)install {
    jolt::Install(v8::Isolate::GetCurrent());
}

@end
