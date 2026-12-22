#import "NSCCanvasJolt.h"
#import <NativeScript/runtime/Runtime.h>
#import "cpp/JoltRuntime.h"

@implementation NSCCanvasJolt

+ (void)install {
    jolt::Install(tns::Runtime::GetCurrentRuntime()->GetIsolate());
}

@end
