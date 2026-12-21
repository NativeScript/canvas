#import "NSCCanvasRapier2D.h"
#import <NativeScript/runtime/Runtime.h>
#import "cpp/Rapier2DRuntime.h"

@implementation NSCCanvasRapier2D

+ (void)install {
    rapier2d::Install(tns::Runtime::GetCurrentRuntime()->GetIsolate());
}

@end
