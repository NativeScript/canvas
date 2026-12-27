#import "NSCCanvasRapier2D.h"
#import "cpp/Rapier2DRuntime.h"

@implementation NSCCanvasRapier2D

+ (void)install {
    rapier2d::Install(v8::Isolate::GetCurrent());
}

@end
