#import <UIKit/UIKit.h>

@interface NSCCanvasWebXR : NSObject

/// Gives the runtime ARKit and CoreMotion.
+ (void)install;

/// Shows the AR session's camera under `canvas`, which must have a context with alpha.
+ (void)showCameraUnder:(UIView *)canvas;

@end
