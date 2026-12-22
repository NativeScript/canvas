#import "NSCCanvasRapier3D.h"
#import <NativeScript/runtime/Runtime.h>
#import "cpp/Rapier3DRuntime.h"

@implementation NSCCanvasRapier3D

+ (void)install {
    rapier3d::Install(tns::Runtime::GetCurrentRuntime()->GetIsolate());
}

@end
