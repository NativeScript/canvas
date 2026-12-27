#import "NSCCanvasWebXR.h"
#import <TargetConditionals.h>

extern "C" {
#import <CanvasNative/canvas_native.h>
}

#if !TARGET_OS_TV
#import <CoreMotion/CoreMotion.h>
#endif

// ARKit has a world tracking API like this one on iOS only.
#if TARGET_OS_IOS && !TARGET_OS_MACCATALYST
#define CANVAS_WEBXR_ARKIT 1
#import <ARKit/ARKit.h>
#import <SceneKit/SceneKit.h>
#endif

#if TARGET_OS_IOS
static UIInterfaceOrientation InterfaceOrientation() {
    for (UIScene *scene in UIApplication.sharedApplication.connectedScenes) {
        if ([scene isKindOfClass:UIWindowScene.class] && scene.activationState != UISceneActivationStateUnattached) {
            return ((UIWindowScene *)scene).interfaceOrientation;
        }
    }
    return UIInterfaceOrientationPortrait;
}
#endif

static double ScreenAngle() {
#if TARGET_OS_IOS
    switch (InterfaceOrientation()) {
        case UIInterfaceOrientationLandscapeRight:
            return 90;
        case UIInterfaceOrientationPortraitUpsideDown:
            return 180;
        case UIInterfaceOrientationLandscapeLeft:
            return -90;
        default:
            return 0;
    }
#else
    return 0;
#endif
}

#if TARGET_OS_TV

static bool StartMotion() { return false; }
static void StopMotion() {}
static bool Motion(double *, double *) { return false; }

#else

static CMMotionManager *motionManager;
static NSInteger motionUsers;

static bool StartMotion() {
    if (motionManager == nil) {
        motionManager = [CMMotionManager new];
    }
    if (!motionManager.deviceMotionAvailable) {
        return false;
    }
    if (motionUsers++ == 0) {
        motionManager.deviceMotionUpdateInterval = 1.0 / 100;
        [motionManager startDeviceMotionUpdatesUsingReferenceFrame:CMAttitudeReferenceFrameXArbitraryZVertical];
    }
    return true;
}

static void StopMotion() {
    if (--motionUsers == 0) {
        [motionManager stopDeviceMotionUpdates];
    }
}

static bool Motion(double *orientation, double *screenAngle) {
    CMDeviceMotion *motion = motionManager.deviceMotion;
    if (motion == nil) {
        return false;
    }
    CMQuaternion q = motion.attitude.quaternion;
    orientation[0] = q.x;
    orientation[1] = q.y;
    orientation[2] = q.z;
    orientation[3] = q.w;
    *screenAngle = ScreenAngle();
    return true;
}

#endif

#if CANVAS_WEBXR_ARKIT

static ARSession *arSession;
static ARSCNView *cameraView;

static bool ArSupported() {
    // Without the usage string, iOS ends the app the moment the camera is asked for.
    return ARWorldTrackingConfiguration.isSupported &&
           [NSBundle.mainBundle objectForInfoDictionaryKey:@"NSCameraUsageDescription"] != nil;
}

static bool StartAr() {
    if (!ArSupported()) {
        return false;
    }
    ARWorldTrackingConfiguration *configuration = [ARWorldTrackingConfiguration new];
    configuration.worldAlignment = ARWorldAlignmentGravity;
    configuration.planeDetection = ARPlaneDetectionHorizontal;
    arSession = [ARSession new];
    [arSession runWithConfiguration:configuration];
    return true;
}

static void StopAr() {
    [arSession pause];
    arSession = nil;
    [cameraView removeFromSuperview];
    cameraView = nil;
}

/// The lowest horizontal surface below the camera that is far enough down to stand on.
static double FloorOffset(ARFrame *frame) {
    double floor = NAN;
    double camera = frame.camera.transform.columns[3].y;
    for (ARAnchor *anchor in frame.anchors) {
        if ([anchor isKindOfClass:ARPlaneAnchor.class]) {
            double y = anchor.transform.columns[3].y;
            if (camera - y > 0.5 && !(y >= -floor)) {
                floor = -y;
            }
        }
    }
    return floor;
}

static bool ArFrame(uint32_t width, uint32_t height, double nearZ, double farZ, CanvasXRArFrame *out) {
    ARFrame *frame = arSession.currentFrame;
    if (frame == nil) {
        return false;
    }
    ARCamera *camera = frame.camera;
    UIInterfaceOrientation orientation = InterfaceOrientation();
    simd_float4x4 pose = simd_inverse([camera viewMatrixForOrientation:orientation]);
    simd_quatf rotation = simd_normalize(simd_quaternion(pose));
    for (int i = 0; i < 3; i++) {
        out->position[i] = pose.columns[3][i];
    }
    for (int i = 0; i < 4; i++) {
        out->orientation[i] = rotation.vector[i];
    }
    simd_float4x4 projection = [camera projectionMatrixForOrientation:orientation
                                                         viewportSize:CGSizeMake(width, height)
                                                                zNear:nearZ
                                                                 zFar:isfinite(farZ) ? farZ : 0];
    for (int i = 0; i < 16; i++) {
        out->projection[i] = projection.columns[i / 4][i % 4];
    }
    out->time = frame.timestamp * 1000;
    out->floor_offset = FloorOffset(frame);
    switch (camera.trackingState) {
        case ARTrackingStateNormal:
            out->tracking = 2;
            break;
        case ARTrackingStateLimited:
            out->tracking = 1;
            break;
        case ARTrackingStateNotAvailable:
            out->tracking = 0;
            break;
    }
    return true;
}

#else

static bool ArSupported() { return false; }
static bool StartAr() { return false; }
static void StopAr() {}
static bool ArFrame(uint32_t, uint32_t, double, double, CanvasXRArFrame *) { return false; }

#endif

@implementation NSCCanvasWebXR

+ (void)install {
    static dispatch_once_t once;
    dispatch_once(&once, ^{
        canvas_native_webxr_set_platform({
            .ar_supported = ArSupported,
            .start_ar = StartAr,
            .stop_ar = StopAr,
            .ar_frame = ArFrame,
            .start_motion = StartMotion,
            .stop_motion = StopMotion,
            .motion = Motion,
        });
    });
}

+ (void)showCameraUnder:(UIView *)canvas {
#if CANVAS_WEBXR_ARKIT
    if (arSession == nil || canvas.superview == nil) {
        return;
    }
    [cameraView removeFromSuperview];
    cameraView = [[ARSCNView alloc] initWithFrame:canvas.frame];
    cameraView.userInteractionEnabled = NO;
    cameraView.session = arSession;
    [canvas.superview insertSubview:cameraView belowSubview:canvas];
    // Follows the canvas through rotations and layout.
    cameraView.translatesAutoresizingMaskIntoConstraints = NO;
    [NSLayoutConstraint activateConstraints:@[
        [cameraView.leadingAnchor constraintEqualToAnchor:canvas.leadingAnchor],
        [cameraView.trailingAnchor constraintEqualToAnchor:canvas.trailingAnchor],
        [cameraView.topAnchor constraintEqualToAnchor:canvas.topAnchor],
        [cameraView.bottomAnchor constraintEqualToAnchor:canvas.bottomAnchor],
    ]];
#endif
}

@end
