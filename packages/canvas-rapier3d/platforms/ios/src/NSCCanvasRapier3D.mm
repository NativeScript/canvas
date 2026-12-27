#import "NSCCanvasRapier3D.h"
#import "cpp/Rapier3DRuntime.h"

@implementation NSCCanvasRapier3D

+ (void)install {
    rapier3d::Install(v8::Isolate::GetCurrent());
}

@end
