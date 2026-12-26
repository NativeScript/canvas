#import "NSCWebXRManager.h"

#import <TargetConditionals.h>
#import <QuartzCore/QuartzCore.h>
#import <CoreVideo/CoreVideo.h>
#import <UIKit/UIKit.h>
#import <simd/simd.h>
#import <math.h>
#import <stdlib.h>
#import <string.h>

#if __has_include(<CoreMotion/CoreMotion.h>) && !TARGET_OS_TV
#define NSC_WEBXR_HAS_COREMOTION 1
#import <CoreMotion/CoreMotion.h>
#else
#define NSC_WEBXR_HAS_COREMOTION 0
#endif

#if __has_include(<ARKit/ARKit.h>) && !TARGET_OS_MACCATALYST && !TARGET_OS_TV && !TARGET_OS_OSX
#define NSC_WEBXR_HAS_ARKIT 1
#import <ARKit/ARKit.h>
#else
#define NSC_WEBXR_HAS_ARKIT 0
#endif

#if __has_include(<OpenGLES/EAGL.h>) && TARGET_OS_IOS && !TARGET_OS_SIMULATOR && !TARGET_OS_MACCATALYST
#define NSC_WEBXR_HAS_EAGL_TEXTURE_CACHE 1
#pragma clang diagnostic push
#pragma clang diagnostic ignored "-Wdeprecated-declarations"
#import <OpenGLES/EAGL.h>
#import <OpenGLES/ES2/gl.h>
#import <OpenGLES/ES2/glext.h>
#pragma clang diagnostic pop
#else
#define NSC_WEBXR_HAS_EAGL_TEXTURE_CACHE 0
#endif

static const double kDefaultDepthNear = 0.1;
static const double kDefaultDepthFar = 1000.0;
static const double kDefaultInlineFov = M_PI_2;
static const double kEmulatedIPD = 0.064;
static const double kEmulatedFloorOffsetY = 1.6;
static const NSInteger kDefaultInlineWidth = 1280;
static const NSInteger kDefaultInlineHeight = 720;
static const NSInteger kEmulatedEyeWidth = 1440;
static const NSInteger kEmulatedEyeHeight = 1440;

static inline NSNumber *NSCFiniteNum(double value) {
    return isfinite(value) ? @(value) : @(0.0);
}

static inline void NSCNormalizeQuat(double q[4]) {
    double len = sqrt(q[0] * q[0] + q[1] * q[1] + q[2] * q[2] + q[3] * q[3]);
    if (isfinite(len) && len > 1e-12) {
        q[0] /= len;
        q[1] /= len;
        q[2] /= len;
        q[3] /= len;
    } else {
        q[0] = 0.0;
        q[1] = 0.0;
        q[2] = 0.0;
        q[3] = 1.0;
    }
}

static inline void NSCQuatMul(const double a[4], const double b[4], double out[4]) {
    double x = a[3] * b[0] + a[0] * b[3] + a[1] * b[2] - a[2] * b[1];
    double y = a[3] * b[1] - a[0] * b[2] + a[1] * b[3] + a[2] * b[0];
    double z = a[3] * b[2] + a[0] * b[1] - a[1] * b[0] + a[2] * b[3];
    double w = a[3] * b[3] - a[0] * b[0] - a[1] * b[1] - a[2] * b[2];
    out[0] = x;
    out[1] = y;
    out[2] = z;
    out[3] = w;
    NSCNormalizeQuat(out);
}

static inline void NSCRotateVecByQuat(const double q[4], const double v[3], double out[3]) {
    double tx = 2.0 * (q[1] * v[2] - q[2] * v[1]);
    double ty = 2.0 * (q[2] * v[0] - q[0] * v[2]);
    double tz = 2.0 * (q[0] * v[1] - q[1] * v[0]);
    out[0] = v[0] + q[3] * tx + (q[1] * tz - q[2] * ty);
    out[1] = v[1] + q[3] * ty + (q[2] * tx - q[0] * tz);
    out[2] = v[2] + q[3] * tz + (q[0] * ty - q[1] * tx);
}

static inline void NSCQuatFromForwardRay(double dx, double dy, double dz, double out[4]) {
    double len = sqrt(dx * dx + dy * dy + dz * dz);
    if (!isfinite(len) || len < 1e-12) {
        out[0] = 0.0;
        out[1] = 0.0;
        out[2] = 0.0;
        out[3] = 1.0;
        return;
    }
    dx /= len;
    dy /= len;
    dz /= len;

    // Rotation from canonical WebXR forward (0, 0, -1) to (dx, dy, dz).
    double dot = -dz;
    if (dot > 0.999999) {
        out[0] = 0.0;
        out[1] = 0.0;
        out[2] = 0.0;
        out[3] = 1.0;
        return;
    }
    if (dot < -0.999999) {
        out[0] = 0.0;
        out[1] = 1.0;
        out[2] = 0.0;
        out[3] = 0.0;
        return;
    }
    // cross((0, 0, -1), (dx, dy, dz)) = (dy, -dx, 0)
    out[0] = dy;
    out[1] = -dx;
    out[2] = 0.0;
    out[3] = 1.0 + dot;
    NSCNormalizeQuat(out);
}

static void NSCBuildPerspectiveMatrix(double fovY, double aspect, double nearZ, double farZ, double out[16]) {
    memset(out, 0, sizeof(double) * 16);
    double fov = (isfinite(fovY) && fovY > 0.0 && fovY < M_PI) ? fovY : kDefaultInlineFov;
    double asp = (isfinite(aspect) && aspect > 0.0) ? aspect : (16.0 / 9.0);
    double n = (isfinite(nearZ) && nearZ > 0.0) ? nearZ : kDefaultDepthNear;
    double f = 1.0 / tan(fov * 0.5);
    out[0] = f / asp;
    out[5] = f;
    out[11] = -1.0;
    if (!isfinite(farZ) || farZ <= n) {
        out[10] = -1.0;
        out[14] = -2.0 * n;
    } else {
        double nf = 1.0 / (n - farZ);
        out[10] = (farZ + n) * nf;
        out[14] = 2.0 * farZ * n * nf;
    }
}

static void NSCBuildAsymmetricPerspective(
    double angleLeft,
    double angleRight,
    double angleUp,
    double angleDown,
    double nearZ,
    double farZ,
    double out[16]
) {
    memset(out, 0, sizeof(double) * 16);
    double n = (isfinite(nearZ) && nearZ > 0.0) ? nearZ : kDefaultDepthNear;
    double tanL = tan(angleLeft);
    double tanR = tan(angleRight);
    double tanU = tan(angleUp);
    double tanD = tan(angleDown);
    double tanW = tanR - tanL;
    double tanH = tanU - tanD;
    if (fabs(tanW) < 1e-9 || fabs(tanH) < 1e-9) {
        NSCBuildPerspectiveMatrix(kDefaultInlineFov, 1.0, n, farZ, out);
        return;
    }
    out[0] = 2.0 / tanW;
    out[5] = 2.0 / tanH;
    out[8] = (tanR + tanL) / tanW;
    out[9] = (tanU + tanD) / tanH;
    out[11] = -1.0;
    if (!isfinite(farZ) || farZ <= n) {
        out[10] = -1.0;
        out[14] = -2.0 * n;
    } else {
        double nf = 1.0 / (n - farZ);
        out[10] = (farZ + n) * nf;
        out[14] = 2.0 * farZ * n * nf;
    }
}

static NSString *NSCSerializeJsonObject(id obj, NSString *fallback) {
    if (obj == nil || ![NSJSONSerialization isValidJSONObject:obj]) {
        return fallback;
    }
    NSError *error = nil;
    NSData *data = [NSJSONSerialization dataWithJSONObject:obj options:0 error:&error];
    if (error != nil || data == nil) {
        return fallback;
    }
    NSString *str = [[NSString alloc] initWithData:data encoding:NSUTF8StringEncoding];
    return str ?: fallback;
}

static NSArray<NSString *> *NSCParseStringArrayJson(NSString *_Nullable json) {
    if (json == nil || json.length == 0) {
        return @[];
    }
    NSData *data = [json dataUsingEncoding:NSUTF8StringEncoding];
    if (data == nil) {
        return @[];
    }
    NSError *error = nil;
    id parsed = [NSJSONSerialization JSONObjectWithData:data options:0 error:&error];
    if (error != nil || ![parsed isKindOfClass:[NSArray class]]) {
        return @[];
    }
    NSMutableArray<NSString *> *result = [NSMutableArray array];
    for (id item in (NSArray *)parsed) {
        if ([item isKindOfClass:[NSString class]]) {
            [result addObject:(NSString *)item];
        }
    }
    return result;
}

static BOOL NSCParseDoubleArrayJson(NSString *_Nullable json, double *outBuf, NSUInteger count) {
    if (json == nil || json.length == 0) {
        return NO;
    }
    NSData *data = [json dataUsingEncoding:NSUTF8StringEncoding];
    if (data == nil) {
        return NO;
    }
    NSError *error = nil;
    id parsed = [NSJSONSerialization JSONObjectWithData:data options:0 error:&error];
    if (error != nil || ![parsed isKindOfClass:[NSArray class]]) {
        return NO;
    }
    NSArray *arr = (NSArray *)parsed;
    if (arr.count < count) {
        return NO;
    }
    for (NSUInteger i = 0; i < count; i++) {
        id item = arr[i];
        if (![item isKindOfClass:[NSNumber class]]) {
            return NO;
        }
        double v = [(NSNumber *)item doubleValue];
        outBuf[i] = isfinite(v) ? v : 0.0;
    }
    return YES;
}

static NSString *NSCErrorJson(NSString *name, NSString *message) {
    NSDictionary *payload = @{
        @"error": @{
            @"name": name ?: @"InvalidStateError",
            @"message": message ?: @"",
        }
    };
    return NSCSerializeJsonObject(payload, @"{\"error\":{\"name\":\"InvalidStateError\",\"message\":\"JSON error\"}}");
}

static NSArray<NSNumber *> *NSCDoubleArrayToNumbers(const double *vals, NSUInteger count) {
    NSMutableArray<NSNumber *> *arr = [NSMutableArray arrayWithCapacity:count];
    for (NSUInteger i = 0; i < count; i++) {
        [arr addObject:NSCFiniteNum(vals[i])];
    }
    return arr;
}

@interface NSCWebXRInputSourceRecord : NSObject
@property (nonatomic, assign) NSInteger sourceId;
@property (nonatomic, copy) NSString *handedness;
@property (nonatomic, copy) NSString *targetRayMode;
@property (nonatomic, copy) NSArray<NSString *> *profiles;
@property (nonatomic, assign) BOOL hasGripPose;
@property (nonatomic, assign) BOOL hasGamepad;
@property (nonatomic, assign) BOOL selectPressed;
@property (nonatomic, assign) BOOL squeezePressed;
@property (nonatomic, assign) BOOL isTransientTouch;
@property (nonatomic, assign) BOOL snapshottedInFrame;
@property (nonatomic, assign) BOOL pendingRemovalAfterSnapshot;
- (void)setTargetRayPosition:(const double[3])pos orientation:(const double[4])ori;
- (void)setGripPosition:(const double[3])pos orientation:(const double[4])ori;
- (NSDictionary *)toJsonDictionary;
@end

@implementation NSCWebXRInputSourceRecord {
    double _rayPos[3];
    double _rayOri[4];
    double _gripPos[3];
    double _gripOri[4];
}

- (instancetype)init {
    if (self = [super init]) {
        _handedness = @"none";
        _targetRayMode = @"tracked-pointer";
        _profiles = @[];
        _rayOri[3] = 1.0;
        _gripOri[3] = 1.0;
    }
    return self;
}

- (void)setTargetRayPosition:(const double[3])pos orientation:(const double[4])ori {
    memcpy(_rayPos, pos, sizeof(double) * 3);
    memcpy(_rayOri, ori, sizeof(double) * 4);
    NSCNormalizeQuat(_rayOri);
}

- (void)setGripPosition:(const double[3])pos orientation:(const double[4])ori {
    memcpy(_gripPos, pos, sizeof(double) * 3);
    memcpy(_gripOri, ori, sizeof(double) * 4);
    NSCNormalizeQuat(_gripOri);
}

- (NSDictionary *)toJsonDictionary {
    NSDictionary *rayPose = @{
        @"position": NSCDoubleArrayToNumbers(_rayPos, 3),
        @"orientation": NSCDoubleArrayToNumbers(_rayOri, 4),
        @"emulatedPosition": @NO,
        @"linearVelocity": NSNull.null,
        @"angularVelocity": NSNull.null,
    };

    id gripPoseObj = NSNull.null;
    if (_hasGripPose) {
        gripPoseObj = @{
            @"position": NSCDoubleArrayToNumbers(_gripPos, 3),
            @"orientation": NSCDoubleArrayToNumbers(_gripOri, 4),
            @"emulatedPosition": @NO,
            @"linearVelocity": NSNull.null,
            @"angularVelocity": NSNull.null,
        };
    }

    id gamepadObj = NSNull.null;
    if (_hasGamepad) {
        gamepadObj = @{
            @"connected": @YES,
            @"buttons": @[
                @{ @"pressed": @(_selectPressed), @"touched": @(_selectPressed), @"value": @(_selectPressed ? 1.0 : 0.0) },
                @{ @"pressed": @(_squeezePressed), @"touched": @(_squeezePressed), @"value": @(_squeezePressed ? 1.0 : 0.0) },
                @{ @"pressed": @NO, @"touched": @NO, @"value": @(0.0) },
                @{ @"pressed": @NO, @"touched": @NO, @"value": @(0.0) },
            ],
            @"axes": @[ @(0.0), @(0.0), @(0.0), @(0.0) ],
        };
    }

    return @{
        @"id": @(_sourceId),
        @"handedness": _handedness ?: @"none",
        @"targetRayMode": _targetRayMode ?: @"tracked-pointer",
        @"profiles": _profiles ?: @[],
        @"targetRayPose": rayPose,
        @"gripPose": gripPoseObj,
        @"gamepad": gamepadObj,
    };
}

@end

@interface NSCWebXRSessionRecord : NSObject {
@public
    double viewerPos[3];
    double viewerOri[4];
}
@property (nonatomic, assign) NSInteger sessionId;
@property (nonatomic, copy) NSString *mode;
@property (nonatomic, assign) BOOL isImmersive;
@property (nonatomic, assign) BOOL usesARKit;
@property (nonatomic, assign) BOOL usesEmulated;
@property (nonatomic, copy) NSString *environmentBlendMode;
@property (nonatomic, copy) NSString *interactionMode;
@property (nonatomic, copy) NSString *visibilityState;
@property (nonatomic, copy) NSArray<NSString *> *enabledFeatures;
@property (nonatomic, assign) NSInteger recommendedWidth;
@property (nonatomic, assign) NSInteger recommendedHeight;
@property (nonatomic, assign) NSInteger activeSwapchainId;
@property (nonatomic, assign) NSInteger swapchainWidth;
@property (nonatomic, assign) NSInteger swapchainHeight;
@property (nonatomic, assign) double depthNear;
@property (nonatomic, assign) double depthFar;
@property (nonatomic, assign) double inlineVerticalFov;
@property (nonatomic, assign) BOOL hasCustomInlineOrientation;
@property (nonatomic, assign) double frameRate;
@property (nonatomic, copy, nullable) NSArray<NSNumber *> *supportedFrameRates;
@property (nonatomic, assign) NSInteger nextInputSourceId;
@property (nonatomic, assign) NSInteger activeTransientTouchId;
@property (nonatomic, strong) NSMutableArray<NSCWebXRInputSourceRecord *> *inputSources;
@property (nonatomic, strong) NSMutableArray<NSDictionary *> *pendingEvents;
@end

@implementation NSCWebXRSessionRecord

- (instancetype)init {
    if (self = [super init]) {
        viewerOri[3] = 1.0;
        _depthNear = kDefaultDepthNear;
        _depthFar = kDefaultDepthFar;
        _inlineVerticalFov = kDefaultInlineFov;
        _visibilityState = @"visible";
        _environmentBlendMode = @"opaque";
        _interactionMode = @"screen-space";
        _enabledFeatures = @[];
        _recommendedWidth = kDefaultInlineWidth;
        _recommendedHeight = kDefaultInlineHeight;
        _frameRate = NAN;
        _nextInputSourceId = 1;
        _activeTransientTouchId = 0;
        _inputSources = [NSMutableArray array];
        _pendingEvents = [NSMutableArray array];
    }
    return self;
}

@end

#if NSC_WEBXR_HAS_ARKIT
@interface NSCWebXRManager () <ARSessionDelegate>
#else
@interface NSCWebXRManager ()
#endif
#if NSC_WEBXR_HAS_EAGL_TEXTURE_CACHE
- (void)releaseCameraTexturesLocked;
#endif
@end

@implementation NSCWebXRManager {
    NSLock *_lock;
    NSMutableDictionary<NSNumber *, NSCWebXRSessionRecord *> *_sessions;
    NSInteger _nextSessionId;
    NSInteger _nextSwapchainId;
    NSInteger _activeImmersiveSessionId;
    BOOL _emulated;

    // Cached UI layout metrics (refreshed safely on main thread).
    CGSize _cachedViewportSize;
#if !TARGET_OS_TV
    UIInterfaceOrientation _cachedInterfaceOrientation;
#endif

#if NSC_WEBXR_HAS_COREMOTION
    CMMotionManager *_motionManager;
    BOOL _motionActive;
#endif

#if NSC_WEBXR_HAS_ARKIT
    id _arSession;
    id _latestARFrame;
    BOOL _arTrackingNormal;
    BOOL _arTrackingAvailable;
    dispatch_queue_t _arDelegateQueue;
#endif

#if NSC_WEBXR_HAS_EAGL_TEXTURE_CACHE
    __weak EAGLContext *_cachedEAGLContext;
    CVOpenGLESTextureCacheRef _textureCache;
    CVOpenGLESTextureRef _cameraTexture;
#endif
}

+ (NSCWebXRManager *)shared {
    static NSCWebXRManager *shared;
    static dispatch_once_t once;
    dispatch_once(&once, ^{
        shared = [[NSCWebXRManager alloc] init];
    });
    return shared;
}

- (instancetype)init {
    if (self = [super init]) {
        _lock = [[NSLock alloc] init];
        _sessions = [NSMutableDictionary dictionary];
        _nextSessionId = 1;
        _nextSwapchainId = 1;
        _activeImmersiveSessionId = 0;
        _cachedViewportSize = CGSizeMake((CGFloat)kDefaultInlineWidth, (CGFloat)kDefaultInlineHeight);
#if !TARGET_OS_TV
        _cachedInterfaceOrientation = UIInterfaceOrientationPortrait;
#endif

        const char *envVal = getenv("NSC_WEBXR_EMULATED");
        _emulated = (envVal != NULL && strcmp(envVal, "1") == 0);

#if NSC_WEBXR_HAS_ARKIT
        _arDelegateQueue = dispatch_queue_create("org.nativescript.canvas.webxr.arkit", DISPATCH_QUEUE_SERIAL);
#endif
    }
    return self;
}

- (void)dealloc {
#if NSC_WEBXR_HAS_COREMOTION
    if (_motionActive && _motionManager != nil) {
        [_motionManager stopDeviceMotionUpdates];
        _motionActive = NO;
    }
#endif
#if NSC_WEBXR_HAS_ARKIT
    if (@available(iOS 11.0, *)) {
        ARSession *session = (ARSession *)_arSession;
        [session pause];
    }
#endif
#if NSC_WEBXR_HAS_EAGL_TEXTURE_CACHE
    [self releaseCameraTexturesLocked];
#endif
}

- (BOOL)isARKitHardwareSupported {
#if NSC_WEBXR_HAS_ARKIT && !TARGET_OS_SIMULATOR
    if (@available(iOS 11.0, *)) {
        return [ARWorldTrackingConfiguration isSupported];
    }
#endif
    return NO;
}

- (void)refreshDisplayMetricsIfOnMainThread {
    if (![NSThread isMainThread]) {
        return;
    }
    CGSize bounds = UIScreen.mainScreen.nativeBounds.size;
    if (bounds.width > 0 && bounds.height > 0) {
        _cachedViewportSize = bounds;
    }
#if !TARGET_OS_TV
    if (@available(iOS 13.0, *)) {
        for (UIScene *scene in UIApplication.sharedApplication.connectedScenes) {
            if ([scene isKindOfClass:[UIWindowScene class]] && scene.activationState == UISceneActivationStateForegroundActive) {
                _cachedInterfaceOrientation = ((UIWindowScene *)scene).interfaceOrientation;
                break;
            }
        }
    }
#endif
}

- (void)updateCoreMotionStateLocked {
#if NSC_WEBXR_HAS_COREMOTION
    BOOL needsMotion = NO;
    for (NSCWebXRSessionRecord *rec in _sessions.allValues) {
        if ([rec.mode isEqualToString:@"inline"]) {
            needsMotion = YES;
            break;
        }
    }
    if (needsMotion && !_motionActive) {
        if (_motionManager == nil) {
            _motionManager = [[CMMotionManager alloc] init];
            _motionManager.deviceMotionUpdateInterval = 1.0 / 60.0;
        }
        if (_motionManager.isDeviceMotionAvailable) {
            [_motionManager startDeviceMotionUpdatesUsingReferenceFrame:CMAttitudeReferenceFrameXArbitraryZVertical];
            _motionActive = YES;
        }
    } else if (!needsMotion && _motionActive) {
        [_motionManager stopDeviceMotionUpdates];
        _motionActive = NO;
    }
#endif
}

- (void)startARKitSession {
#if NSC_WEBXR_HAS_ARKIT && !TARGET_OS_SIMULATOR
    if (@available(iOS 11.0, *)) {
        ARSession *session = (ARSession *)_arSession;
        if (session == nil) {
            session = [[ARSession alloc] init];
            session.delegate = self;
            session.delegateQueue = _arDelegateQueue;
            _arSession = session;
        }
        ARWorldTrackingConfiguration *config = [[ARWorldTrackingConfiguration alloc] init];
        config.worldAlignment = ARWorldAlignmentGravity;
        if (@available(iOS 11.3, *)) {
            config.autoFocusEnabled = YES;
        }
        [session runWithConfiguration:config options:ARSessionRunOptionResetTracking | ARSessionRunOptionRemoveExistingAnchors];
    }
#endif
}

- (void)stopARKitSession {
#if NSC_WEBXR_HAS_ARKIT && !TARGET_OS_SIMULATOR
    if (@available(iOS 11.0, *)) {
        ARSession *session = (ARSession *)_arSession;
        if (session != nil) {
            [session pause];
        }
    }
#endif
}

#pragma mark - Public API

- (NSString *)runtimeInfoJson {
    [_lock lock];
    BOOL emulated = _emulated;
    [_lock unlock];

    BOOL arkit = [self isARKitHardwareSupported];
    NSString *backend = emulated ? @"emulated-ios" : (arkit ? @"arkit" : @"inline-ios");
    NSDictionary *info = @{
        @"backend": backend,
        @"openxrAvailable": @NO,
        @"openxrRuntimeName": arkit ? @"Apple ARKit" : NSNull.null,
        @"emulated": @(emulated),
    };
    return NSCSerializeJsonObject(info, @"{\"backend\":\"inline-ios\",\"openxrAvailable\":false,\"openxrRuntimeName\":null,\"emulated\":false}");
}

- (void)setEmulated:(BOOL)enabled {
    [_lock lock];
    _emulated = enabled;
    [_lock unlock];
}

- (BOOL)isSessionSupported:(NSString *)mode {
    if (mode == nil) {
        return NO;
    }
    if ([mode isEqualToString:@"inline"]) {
        return YES;
    }
    [_lock lock];
    BOOL emulated = _emulated;
    [_lock unlock];

    if (emulated) {
        return [mode isEqualToString:@"immersive-vr"] || [mode isEqualToString:@"immersive-ar"];
    }
    if ([mode isEqualToString:@"immersive-ar"]) {
        return [self isARKitHardwareSupported];
    }
    return NO;
}

- (NSString *)requestSessionWithMode:(NSString *)mode
                requiredFeaturesJson:(NSString *)requiredJson
                optionalFeaturesJson:(NSString *)optionalJson {
    if (mode == nil || (![mode isEqualToString:@"inline"] && ![mode isEqualToString:@"immersive-vr"] && ![mode isEqualToString:@"immersive-ar"])) {
        return NSCErrorJson(@"NotSupportedError", [NSString stringWithFormat:@"Unsupported XRSessionMode '%@'", mode ?: @""]);
    }

    [self refreshDisplayMetricsIfOnMainThread];

    BOOL isImmersive = ![mode isEqualToString:@"inline"];
    NSArray<NSString *> *required = NSCParseStringArrayJson(requiredJson);
    NSArray<NSString *> *optional = NSCParseStringArrayJson(optionalJson);

    BOOL shouldStartARKit = NO;
    NSCWebXRSessionRecord *record = nil;

    [_lock lock];
    BOOL emulated = _emulated;
    BOOL arkitAvailable = !emulated && [mode isEqualToString:@"immersive-ar"] && [self isARKitHardwareSupported];

    if (isImmersive) {
        if (!emulated && !arkitAvailable) {
            [_lock unlock];
            return NSCErrorJson(@"NotSupportedError", [NSString stringWithFormat:@"Session mode '%@' is not supported on this device", mode]);
        }
        if (_activeImmersiveSessionId != 0) {
            [_lock unlock];
            return NSCErrorJson(@"InvalidStateError", @"An immersive XRSession is already active");
        }
    }

    NSSet<NSString *> *supportedFeatures;
    if (emulated && isImmersive) {
        supportedFeatures = [NSSet setWithArray:@[@"viewer", @"local", @"local-floor", @"bounded-floor", @"unbounded"]];
    } else if (arkitAvailable) {
        supportedFeatures = [NSSet setWithArray:@[@"viewer", @"local", @"local-floor", @"unbounded"]];
    } else {
        supportedFeatures = [NSSet setWithArray:@[@"viewer", @"local"]];
    }

    NSMutableSet<NSString *> *enabledSet = [NSMutableSet setWithObject:@"viewer"];
    if (isImmersive) {
        [enabledSet addObject:@"local"];
    }
    for (NSString *feat in required) {
        if (![supportedFeatures containsObject:feat]) {
            [_lock unlock];
            return NSCErrorJson(@"NotSupportedError", [NSString stringWithFormat:@"Required feature '%@' is not supported", feat]);
        }
        [enabledSet addObject:feat];
    }
    for (NSString *feat in optional) {
        if ([supportedFeatures containsObject:feat]) {
            [enabledSet addObject:feat];
        }
    }

    record = [[NSCWebXRSessionRecord alloc] init];
    record.sessionId = _nextSessionId++;
    record.mode = mode;
    record.isImmersive = isImmersive;
    record.usesARKit = arkitAvailable;
    record.usesEmulated = emulated && isImmersive;
    record.enabledFeatures = enabledSet.allObjects;

    if (arkitAvailable) {
        record.environmentBlendMode = @"alpha-blend";
        record.interactionMode = @"screen-space";
        record.recommendedWidth = MAX((NSInteger)llround(_cachedViewportSize.width), 1);
        record.recommendedHeight = MAX((NSInteger)llround(_cachedViewportSize.height), 1);
        record.frameRate = 60.0;
        record.supportedFrameRates = @[@(60.0)];
        shouldStartARKit = YES;
        _activeImmersiveSessionId = record.sessionId;
    } else if (record.usesEmulated) {
        BOOL isAR = [mode isEqualToString:@"immersive-ar"];
        record.environmentBlendMode = isAR ? @"alpha-blend" : @"opaque";
        record.interactionMode = isAR ? @"screen-space" : @"world-space";
        record.recommendedWidth = kEmulatedEyeWidth * 2;
        record.recommendedHeight = kEmulatedEyeHeight;
        record.frameRate = 90.0;
        record.supportedFrameRates = @[@(72.0), @(90.0), @(120.0)];
        _activeImmersiveSessionId = record.sessionId;
    } else {
        record.environmentBlendMode = @"opaque";
        record.interactionMode = @"screen-space";
        record.recommendedWidth = kDefaultInlineWidth;
        record.recommendedHeight = kDefaultInlineHeight;
        record.frameRate = NAN;
        record.supportedFrameRates = nil;
    }

    _sessions[@(record.sessionId)] = record;
    [self updateCoreMotionStateLocked];
    [_lock unlock];

    if (shouldStartARKit) {
        [self startARKitSession];
    }

    NSDictionary *info = @{
        @"sessionId": @(record.sessionId),
        @"mode": record.mode,
        @"environmentBlendMode": record.environmentBlendMode,
        @"interactionMode": record.interactionMode,
        @"visibilityState": record.visibilityState,
        @"enabledFeatures": record.enabledFeatures,
        @"recommendedWidth": @(record.recommendedWidth),
        @"recommendedHeight": @(record.recommendedHeight),
        @"frameRate": isfinite(record.frameRate) ? @(record.frameRate) : NSNull.null,
        @"supportedFrameRates": record.supportedFrameRates ?: NSNull.null,
    };
    return NSCSerializeJsonObject(info, NSCErrorJson(@"InvalidStateError", @"Failed to serialize session info"));
}

- (void)endSession:(NSInteger)sessionId {
    BOOL shouldStopARKit = NO;

    [_lock lock];
    NSCWebXRSessionRecord *rec = _sessions[@(sessionId)];
    if (rec != nil) {
        if (rec.usesARKit) {
            shouldStopARKit = YES;
        }
        if (_activeImmersiveSessionId == sessionId) {
            _activeImmersiveSessionId = 0;
        }
        [_sessions removeObjectForKey:@(sessionId)];
        [self updateCoreMotionStateLocked];
    }
    if (shouldStopARKit) {
#if NSC_WEBXR_HAS_ARKIT
        _latestARFrame = nil;
        _arTrackingAvailable = NO;
        _arTrackingNormal = NO;
#endif
#if NSC_WEBXR_HAS_EAGL_TEXTURE_CACHE
        [self releaseCameraTexturesLocked];
#endif
    }
    [_lock unlock];

    if (shouldStopARKit) {
        [self stopARKitSession];
    }
}

- (void)updateRenderStateForSession:(NSInteger)sessionId
                          depthNear:(double)depthNear
                           depthFar:(double)depthFar
                  inlineVerticalFov:(double)inlineVerticalFov {
    [_lock lock];
    NSCWebXRSessionRecord *rec = _sessions[@(sessionId)];
    if (rec != nil) {
        if (isfinite(depthNear) && depthNear > 0.0) {
            rec.depthNear = depthNear;
        }
        if (!isnan(depthFar) && depthFar > 0.0) {
            rec.depthFar = depthFar;
        }
        if (isfinite(inlineVerticalFov) && inlineVerticalFov > 0.0 && inlineVerticalFov < M_PI) {
            rec.inlineVerticalFov = inlineVerticalFov;
        }
    }
    [_lock unlock];
}

- (double)updateTargetFrameRateForSession:(NSInteger)sessionId rate:(double)rate {
    double applied = NAN;
    [_lock lock];
    NSCWebXRSessionRecord *rec = _sessions[@(sessionId)];
    if (rec != nil && rec.supportedFrameRates != nil) {
        for (NSNumber *supported in rec.supportedFrameRates) {
            if (fabs(supported.doubleValue - rate) < 1e-3) {
                if (fabs(rec.frameRate - supported.doubleValue) > 1e-3) {
                    rec.frameRate = supported.doubleValue;
                    [rec.pendingEvents addObject:@{
                        @"kind": @"frameratechange",
                        @"frameRate": supported,
                    }];
                }
                applied = rec.frameRate;
                break;
            }
        }
    }
    [_lock unlock];
    return applied;
}

- (nullable NSString *)boundsGeometryJsonForSession:(NSInteger)sessionId {
    BOOL hasBounds = NO;
    [_lock lock];
    NSCWebXRSessionRecord *rec = _sessions[@(sessionId)];
    if (rec != nil && rec.usesEmulated && [rec.enabledFeatures containsObject:@"bounded-floor"]) {
        hasBounds = YES;
    }
    [_lock unlock];

    if (!hasBounds) {
        return nil;
    }
    // 2m x 2m clockwise polygon on Y=0 plane: [x0,y0,z0,w0, ...].
    NSArray<NSNumber *> *bounds = @[
        @(-1.0), @(0.0), @(-1.0), @(1.0),
        @(1.0), @(0.0), @(-1.0), @(1.0),
        @(1.0), @(0.0), @(1.0), @(1.0),
        @(-1.0), @(0.0), @(1.0), @(1.0),
    ];
    return NSCSerializeJsonObject(bounds, nil);
}

- (NSString *)createSwapchainForSession:(NSInteger)sessionId
                                  width:(NSInteger)width
                                 height:(NSInteger)height
                            sampleCount:(NSInteger)sampleCount
                                  depth:(BOOL)depth
                                stencil:(BOOL)stencil
                                  alpha:(BOOL)alpha {
    (void)depth;
    (void)stencil;
    (void)alpha;
    NSInteger clampedW = MAX(width, 1);
    NSInteger clampedH = MAX(height, 1);
    [_lock lock];
    NSInteger swapchainId = _nextSwapchainId++;
    NSCWebXRSessionRecord *rec = _sessions[@(sessionId)];
    if (rec != nil) {
        rec.activeSwapchainId = swapchainId;
        rec.swapchainWidth = clampedW;
        rec.swapchainHeight = clampedH;
    }
    [_lock unlock];

    NSDictionary *info = @{
        @"swapchainId": @(swapchainId),
        @"width": @(clampedW),
        @"height": @(clampedH),
        @"sampleCount": @(MAX(sampleCount, 1)),
        @"colorTexture": @(0),
        @"depthTexture": @(0),
        @"nativeHandle": @(0),
    };
    return NSCSerializeJsonObject(info, NSCErrorJson(@"InvalidStateError", @"Failed to serialize swapchain"));
}

- (void)destroySwapchainForSession:(NSInteger)sessionId swapchainId:(NSInteger)swapchainId {
    [_lock lock];
    NSCWebXRSessionRecord *rec = _sessions[@(sessionId)];
    if (rec != nil && rec.activeSwapchainId == swapchainId) {
        rec.activeSwapchainId = 0;
        rec.swapchainWidth = 0;
        rec.swapchainHeight = 0;
    }
    [_lock unlock];
}

- (nullable NSString *)beginFrameJsonForSession:(NSInteger)sessionId {
    [self refreshDisplayMetricsIfOnMainThread];

    [_lock lock];
    NSCWebXRSessionRecord *rec = _sessions[@(sessionId)];
    if (rec == nil) {
        [_lock unlock];
        return nil;
    }

    double depthNear = rec.depthNear;
    double depthFar = rec.depthFar;
    double fov = rec.inlineVerticalFov;
    NSString *visibility = [rec.visibilityState copy];
    BOOL usesARKit = rec.usesARKit;
    BOOL usesEmulated = rec.usesEmulated;
    NSInteger swapchainW = rec.swapchainWidth;
    NSInteger swapchainH = rec.swapchainHeight;
    CGSize viewportSize = _cachedViewportSize;
#if !TARGET_OS_TV
    UIInterfaceOrientation orientation = _cachedInterfaceOrientation;
#endif
    double viewerPos[3] = { rec->viewerPos[0], rec->viewerPos[1], rec->viewerPos[2] };
    double viewerOri[4] = { rec->viewerOri[0], rec->viewerOri[1], rec->viewerOri[2], rec->viewerOri[3] };
    BOOL customInlineOri = rec.hasCustomInlineOrientation;

    NSMutableArray<NSDictionary *> *inputSourcesJson = [NSMutableArray arrayWithCapacity:rec.inputSources.count];
    NSMutableIndexSet *expiredInputIndices = nil;
    for (NSUInteger i = 0; i < rec.inputSources.count; i++) {
        NSCWebXRInputSourceRecord *src = rec.inputSources[i];
        [inputSourcesJson addObject:[src toJsonDictionary]];
        src.snapshottedInFrame = YES;
        if (src.pendingRemovalAfterSnapshot) {
            if (expiredInputIndices == nil) {
                expiredInputIndices = [NSMutableIndexSet indexSet];
            }
            [expiredInputIndices addIndex:i];
        }
    }
    if (expiredInputIndices != nil) {
        [rec.inputSources removeObjectsAtIndexes:expiredInputIndices];
    }

#if NSC_WEBXR_HAS_ARKIT && !TARGET_OS_SIMULATOR
    id latestFrame = usesARKit ? _latestARFrame : nil;
    BOOL arTrackingNormal = _arTrackingNormal;
#endif
    [_lock unlock];

    double predictedDisplayTime = CACurrentMediaTime() * 1000.0;
    BOOL emulatedPosition = !usesEmulated;
    double floorOffsetY = 0.0;
    NSMutableArray<NSDictionary *> *views = [NSMutableArray array];
    BOOL hasViewerPose = YES;

    if (usesARKit) {
        NSInteger vpW = swapchainW > 0 ? swapchainW : MAX((NSInteger)llround(viewportSize.width), 1);
        NSInteger vpH = swapchainH > 0 ? swapchainH : MAX((NSInteger)llround(viewportSize.height), 1);
        double proj[16];
        NSCBuildPerspectiveMatrix(kDefaultInlineFov, (double)vpW / (double)vpH, depthNear, depthFar, proj);
        emulatedPosition = YES;

#if NSC_WEBXR_HAS_ARKIT && !TARGET_OS_SIMULATOR
        if (@available(iOS 11.0, *)) {
            ARFrame *arFrame = (ARFrame *)latestFrame;
            if (arFrame != nil && arFrame.camera != nil) {
                ARCamera *camera = arFrame.camera;
                simd_float4x4 viewMat = [camera viewMatrixForOrientation:orientation];
                simd_float4x4 poseMat = simd_inverse(viewMat);

                viewerPos[0] = (double)poseMat.columns[3].x;
                viewerPos[1] = (double)poseMat.columns[3].y;
                viewerPos[2] = (double)poseMat.columns[3].z;

                simd_float3x3 rotMat = simd_matrix(
                    poseMat.columns[0].xyz,
                    poseMat.columns[1].xyz,
                    poseMat.columns[2].xyz
                );
                simd_quatf q = simd_normalize(simd_quaternion(rotMat));
                viewerOri[0] = (double)q.vector.x;
                viewerOri[1] = (double)q.vector.y;
                viewerOri[2] = (double)q.vector.z;
                viewerOri[3] = (double)q.vector.w;
                NSCNormalizeQuat(viewerOri);

                simd_float4x4 arProj = [camera projectionMatrixForOrientation:orientation
                                                                 viewportSize:CGSizeMake((CGFloat)vpW, (CGFloat)vpH)
                                                                        zNear:(CGFloat)depthNear
                                                                         zFar:(CGFloat)depthFar];
                for (int col = 0; col < 4; col++) {
                    simd_float4 c = arProj.columns[col];
                    proj[col * 4 + 0] = (double)c.x;
                    proj[col * 4 + 1] = (double)c.y;
                    proj[col * 4 + 2] = (double)c.z;
                    proj[col * 4 + 3] = (double)c.w;
                }

                emulatedPosition = !arTrackingNormal;
                if (camera.trackingState == ARTrackingStateNotAvailable) {
                    hasViewerPose = NO;
                }

                // Persist latest viewer pose for screen-tap ray casting.
                [_lock lock];
                NSCWebXRSessionRecord *liveRec = _sessions[@(sessionId)];
                if (liveRec != nil) {
                    memcpy(liveRec->viewerPos, viewerPos, sizeof(double) * 3);
                    memcpy(liveRec->viewerOri, viewerOri, sizeof(double) * 4);
                }
                [_lock unlock];
            }
        }
#else
#if !TARGET_OS_TV
        (void)orientation;
#endif
#endif

        [views addObject:@{
            @"eye": @"none",
            @"position": NSCDoubleArrayToNumbers(viewerPos, 3),
            @"orientation": NSCDoubleArrayToNumbers(viewerOri, 4),
            @"projectionMatrix": NSCDoubleArrayToNumbers(proj, 16),
            @"viewport": @{ @"x": @(0), @"y": @(0), @"width": @(vpW), @"height": @(vpH) },
            @"recommendedViewportScale": NSNull.null,
        }];
    } else if (usesEmulated) {
        emulatedPosition = NO;
        floorOffsetY = kEmulatedFloorOffsetY;
        double halfIpd = kEmulatedIPD * 0.5;
        double leftOffsetLocal[3] = { -halfIpd, 0.0, 0.0 };
        double rightOffsetLocal[3] = { halfIpd, 0.0, 0.0 };
        double leftOffsetWorld[3];
        double rightOffsetWorld[3];
        NSCRotateVecByQuat(viewerOri, leftOffsetLocal, leftOffsetWorld);
        NSCRotateVecByQuat(viewerOri, rightOffsetLocal, rightOffsetWorld);

        double leftPos[3] = {
            viewerPos[0] + leftOffsetWorld[0],
            viewerPos[1] + leftOffsetWorld[1],
            viewerPos[2] + leftOffsetWorld[2],
        };
        double rightPos[3] = {
            viewerPos[0] + rightOffsetWorld[0],
            viewerPos[1] + rightOffsetWorld[1],
            viewerPos[2] + rightOffsetWorld[2],
        };

        double leftProj[16];
        double rightProj[16];
        NSCBuildAsymmetricPerspective(-0.85, 0.75, 0.80, -0.80, depthNear, depthFar, leftProj);
        NSCBuildAsymmetricPerspective(-0.75, 0.85, 0.80, -0.80, depthNear, depthFar, rightProj);

        NSInteger totalW = swapchainW > 0 ? swapchainW : (kEmulatedEyeWidth * 2);
        NSInteger eyeH = swapchainH > 0 ? swapchainH : kEmulatedEyeHeight;
        NSInteger leftW = MAX(totalW / 2, 1);
        NSInteger rightW = MAX(totalW - leftW, 1);

        [views addObject:@{
            @"eye": @"left",
            @"position": NSCDoubleArrayToNumbers(leftPos, 3),
            @"orientation": NSCDoubleArrayToNumbers(viewerOri, 4),
            @"projectionMatrix": NSCDoubleArrayToNumbers(leftProj, 16),
            @"viewport": @{ @"x": @(0), @"y": @(0), @"width": @(leftW), @"height": @(eyeH) },
            @"recommendedViewportScale": @(1.0),
        }];
        [views addObject:@{
            @"eye": @"right",
            @"position": NSCDoubleArrayToNumbers(rightPos, 3),
            @"orientation": NSCDoubleArrayToNumbers(viewerOri, 4),
            @"projectionMatrix": NSCDoubleArrayToNumbers(rightProj, 16),
            @"viewport": @{ @"x": @(leftW), @"y": @(0), @"width": @(rightW), @"height": @(eyeH) },
            @"recommendedViewportScale": @(1.0),
        }];
    } else {
        // Inline session: optional CoreMotion 3DoF orientation unless overridden.
        emulatedPosition = YES;
#if NSC_WEBXR_HAS_COREMOTION
        if (!customInlineOri) {
            [_lock lock];
            CMDeviceMotion *motion = _motionActive ? _motionManager.deviceMotion : nil;
            [_lock unlock];
            if (motion != nil) {
                CMQuaternion mq = motion.attitude.quaternion;
                viewerOri[0] = mq.x;
                viewerOri[1] = mq.y;
                viewerOri[2] = mq.z;
                viewerOri[3] = mq.w;
                NSCNormalizeQuat(viewerOri);
            }
        }
#else
        (void)customInlineOri;
#endif
        double proj[16];
        NSCBuildPerspectiveMatrix(fov, (double)kDefaultInlineWidth / (double)kDefaultInlineHeight, depthNear, depthFar, proj);
        [views addObject:@{
            @"eye": @"none",
            @"position": NSCDoubleArrayToNumbers(viewerPos, 3),
            @"orientation": NSCDoubleArrayToNumbers(viewerOri, 4),
            @"projectionMatrix": NSCDoubleArrayToNumbers(proj, 16),
            @"viewport": @{ @"x": @(0), @"y": @(0), @"width": @(kDefaultInlineWidth), @"height": @(kDefaultInlineHeight) },
            @"recommendedViewportScale": NSNull.null,
        }];
    }

    id viewerPoseObj = NSNull.null;
    if (hasViewerPose && ![visibility isEqualToString:@"hidden"]) {
        viewerPoseObj = @{
            @"position": NSCDoubleArrayToNumbers(viewerPos, 3),
            @"orientation": NSCDoubleArrayToNumbers(viewerOri, 4),
            @"emulatedPosition": @(emulatedPosition),
            @"linearVelocity": NSNull.null,
            @"angularVelocity": NSNull.null,
        };
    }

    NSDictionary *frame = @{
        @"predictedDisplayTime": NSCFiniteNum(predictedDisplayTime),
        @"shouldRender": @(![visibility isEqualToString:@"hidden"]),
        @"visibilityState": visibility ?: @"visible",
        @"viewerPose": viewerPoseObj,
        @"floorOffsetY": NSCFiniteNum(floorOffsetY),
        @"views": views,
        @"inputSources": inputSourcesJson,
        @"swapchainImageIndex": usesEmulated ? @(0) : NSNull.null,
        @"colorTexture": @(0),
    };
    return NSCSerializeJsonObject(frame, nil);
}

- (void)endFrameForSession:(NSInteger)sessionId swapchainId:(NSInteger)swapchainId {
    (void)sessionId;
    (void)swapchainId;
}

- (NSString *)pollEventsJsonForSession:(NSInteger)sessionId {
    NSArray<NSDictionary *> *events = nil;
    [_lock lock];
    NSCWebXRSessionRecord *rec = _sessions[@(sessionId)];
    if (rec != nil && rec.pendingEvents.count > 0) {
        events = [rec.pendingEvents copy];
        [rec.pendingEvents removeAllObjects];
    }
    [_lock unlock];
    if (events == nil || events.count == 0) {
        return @"[]";
    }
    return NSCSerializeJsonObject(events, @"[]");
}

- (void)setInlineOrientationForSession:(NSInteger)sessionId
                                     x:(double)x
                                     y:(double)y
                                     z:(double)z
                                     w:(double)w {
    double q[4] = { x, y, z, w };
    NSCNormalizeQuat(q);
    [_lock lock];
    NSCWebXRSessionRecord *rec = _sessions[@(sessionId)];
    if (rec != nil) {
        memcpy(rec->viewerOri, q, sizeof(double) * 4);
        rec.hasCustomInlineOrientation = YES;
    }
    [_lock unlock];
}

- (void)dispatchScreenTapAtX:(double)x
                           y:(double)y
               viewportWidth:(double)viewportWidth
              viewportHeight:(double)viewportHeight
                       phase:(NSString *)phase {
    if (viewportWidth <= 0.0 || viewportHeight <= 0.0 || phase == nil) {
        return;
    }

    [_lock lock];
    NSCWebXRSessionRecord *rec = nil;
    if (_activeImmersiveSessionId != 0) {
        rec = _sessions[@(_activeImmersiveSessionId)];
    }
    if (rec == nil && _sessions.count > 0) {
        rec = _sessions.allValues.firstObject;
    }
    if (rec == nil) {
        [_lock unlock];
        return;
    }

    double ndcX = (2.0 * x / viewportWidth) - 1.0;
    double ndcY = 1.0 - (2.0 * y / viewportHeight);
    double aspect = viewportWidth / viewportHeight;
    double tanHalfFovY = tan(rec.inlineVerticalFov * 0.5);
    double tanHalfFovX = tanHalfFovY * aspect;

    double localRayQuat[4];
    NSCQuatFromForwardRay(ndcX * tanHalfFovX, ndcY * tanHalfFovY, -1.0, localRayQuat);

    double worldRayQuat[4];
    NSCQuatMul(rec->viewerOri, localRayQuat, worldRayQuat);

    NSString *lower = [phase lowercaseString];
    BOOL isStart = [lower isEqualToString:@"start"] || [lower isEqualToString:@"began"];
    BOOL isMove = [lower isEqualToString:@"move"] || [lower isEqualToString:@"moved"];
    BOOL isEnd = [lower isEqualToString:@"end"] || [lower isEqualToString:@"ended"];
    BOOL isCancel = [lower isEqualToString:@"cancel"] || [lower isEqualToString:@"cancelled"];

    if (isStart) {
        NSCWebXRInputSourceRecord *src = [[NSCWebXRInputSourceRecord alloc] init];
        src.sourceId = rec.nextInputSourceId++;
        src.handedness = @"none";
        src.targetRayMode = @"transient-pointer";
        src.profiles = @[@"generic-touchscreen"];
        src.isTransientTouch = YES;
        src.selectPressed = YES;
        [src setTargetRayPosition:rec->viewerPos orientation:worldRayQuat];
        [rec.inputSources addObject:src];
        rec.activeTransientTouchId = src.sourceId;

        [rec.pendingEvents addObject:@{
            @"kind": @"inputsourceschange",
            @"added": @[@(src.sourceId)],
            @"removed": @[],
        }];
        [rec.pendingEvents addObject:@{
            @"kind": @"selectstart",
            @"inputSourceId": @(src.sourceId),
        }];
    } else if (rec.activeTransientTouchId != 0) {
        NSInteger tid = rec.activeTransientTouchId;
        NSCWebXRInputSourceRecord *target = nil;
        NSUInteger targetIdx = NSNotFound;
        for (NSUInteger i = 0; i < rec.inputSources.count; i++) {
            if (rec.inputSources[i].sourceId == tid) {
                target = rec.inputSources[i];
                targetIdx = i;
                break;
            }
        }
        if (target != nil) {
            [target setTargetRayPosition:rec->viewerPos orientation:worldRayQuat];
            if (isEnd || isCancel) {
                target.selectPressed = NO;
                if (isEnd) {
                    [rec.pendingEvents addObject:@{
                        @"kind": @"select",
                        @"inputSourceId": @(tid),
                    }];
                }
                [rec.pendingEvents addObject:@{
                    @"kind": @"selectend",
                    @"inputSourceId": @(tid),
                }];
                if (target.snapshottedInFrame) {
                    if (targetIdx != NSNotFound) {
                        [rec.inputSources removeObjectAtIndex:targetIdx];
                    }
                } else {
                    // Single-frame tap: keep transient source visible for the next beginFrame snapshot
                    // so JS sees it and resolves selectstart/select/selectend before removal.
                    target.pendingRemovalAfterSnapshot = YES;
                }
                rec.activeTransientTouchId = 0;
                [rec.pendingEvents addObject:@{
                    @"kind": @"inputsourceschange",
                    @"added": @[],
                    @"removed": @[@(tid)],
                }];
            } else if (!isMove) {
                // Unknown phase ignored cleanly.
            }
        }
    }
    [_lock unlock];
}

#pragma mark - EAGL Camera Passthrough Texture

#if NSC_WEBXR_HAS_EAGL_TEXTURE_CACHE
- (void)releaseCameraTexturesLocked {
    if (_cameraTexture != NULL) {
        CFRelease(_cameraTexture);
        _cameraTexture = NULL;
    }
    if (_textureCache != NULL) {
        CVOpenGLESTextureCacheFlush(_textureCache, 0);
        CFRelease(_textureCache);
        _textureCache = NULL;
    }
    _cachedEAGLContext = nil;
}
#endif

- (uint32_t)updateCameraTextureForCurrentEAGLContext:(nullable id)eaglContext {
#if NSC_WEBXR_HAS_EAGL_TEXTURE_CACHE && NSC_WEBXR_HAS_ARKIT
#pragma clang diagnostic push
#pragma clang diagnostic ignored "-Wdeprecated-declarations"
    if (@available(iOS 11.0, *)) {
        EAGLContext *ctx = [eaglContext isKindOfClass:[EAGLContext class]]
            ? (EAGLContext *)eaglContext
            : [EAGLContext currentContext];
        if (ctx == nil) {
            return 0;
        }

        [_lock lock];
        ARFrame *frame = (ARFrame *)_latestARFrame;
        if (frame == nil) {
            [_lock unlock];
            return 0;
        }
        CVPixelBufferRef pixelBuffer = frame.capturedImage;
        if (pixelBuffer == NULL) {
            [_lock unlock];
            return 0;
        }
        CVPixelBufferRetain(pixelBuffer);

        if (_cachedEAGLContext != ctx || _textureCache == NULL) {
            [self releaseCameraTexturesLocked];
            CVReturn cacheStatus = CVOpenGLESTextureCacheCreate(
                kCFAllocatorDefault,
                NULL,
                ctx,
                NULL,
                &_textureCache
            );
            if (cacheStatus != kCVReturnSuccess || _textureCache == NULL) {
                CVPixelBufferRelease(pixelBuffer);
                [_lock unlock];
                return 0;
            }
            _cachedEAGLContext = ctx;
        }

        if (_cameraTexture != NULL) {
            CFRelease(_cameraTexture);
            _cameraTexture = NULL;
        }
        CVOpenGLESTextureCacheFlush(_textureCache, 0);

        size_t planeCount = CVPixelBufferGetPlaneCount(pixelBuffer);
        GLsizei width = (GLsizei)(planeCount > 0
            ? CVPixelBufferGetWidthOfPlane(pixelBuffer, 0)
            : CVPixelBufferGetWidth(pixelBuffer));
        GLsizei height = (GLsizei)(planeCount > 0
            ? CVPixelBufferGetHeightOfPlane(pixelBuffer, 0)
            : CVPixelBufferGetHeight(pixelBuffer));
        GLint internalFormat = planeCount > 0 ? GL_LUMINANCE : GL_RGBA;
        GLenum format = planeCount > 0 ? GL_LUMINANCE : GL_BGRA_EXT;

        CVReturn texStatus = CVOpenGLESTextureCacheCreateTextureFromImage(
            kCFAllocatorDefault,
            _textureCache,
            pixelBuffer,
            NULL,
            GL_TEXTURE_2D,
            internalFormat,
            width,
            height,
            format,
            GL_UNSIGNED_BYTE,
            0,
            &_cameraTexture
        );
        CVPixelBufferRelease(pixelBuffer);

        uint32_t texName = 0;
        if (texStatus == kCVReturnSuccess && _cameraTexture != NULL) {
            texName = (uint32_t)CVOpenGLESTextureGetName(_cameraTexture);
            GLenum target = CVOpenGLESTextureGetTarget(_cameraTexture);
            GLint prevTexture2D = 0;
            if (target == GL_TEXTURE_2D) {
                glGetIntegerv(GL_TEXTURE_BINDING_2D, &prevTexture2D);
            }
            glBindTexture(target, texName);
            glTexParameteri(target, GL_TEXTURE_MIN_FILTER, GL_LINEAR);
            glTexParameteri(target, GL_TEXTURE_MAG_FILTER, GL_LINEAR);
            glTexParameteri(target, GL_TEXTURE_WRAP_S, GL_CLAMP_TO_EDGE);
            glTexParameteri(target, GL_TEXTURE_WRAP_T, GL_CLAMP_TO_EDGE);
            if (target == GL_TEXTURE_2D) {
                glBindTexture(GL_TEXTURE_2D, (GLuint)prevTexture2D);
            }
        }
        [_lock unlock];
        return texName;
    }
#pragma clang diagnostic pop
#else
    (void)eaglContext;
#endif
    return 0;
}

#pragma mark - ARSessionDelegate

#if NSC_WEBXR_HAS_ARKIT
- (void)session:(ARSession *)session didUpdateFrame:(ARFrame *)frame API_AVAILABLE(ios(11.0)) {
    (void)session;
    [_lock lock];
    _latestARFrame = frame;
    if (frame.camera != nil) {
        _arTrackingAvailable = (frame.camera.trackingState != ARTrackingStateNotAvailable);
        _arTrackingNormal = (frame.camera.trackingState == ARTrackingStateNormal);
    }
    [_lock unlock];
}

- (void)session:(ARSession *)session cameraDidChangeTrackingState:(ARCamera *)camera API_AVAILABLE(ios(11.0)) {
    (void)session;
    [_lock lock];
    _arTrackingAvailable = (camera.trackingState != ARTrackingStateNotAvailable);
    _arTrackingNormal = (camera.trackingState == ARTrackingStateNormal);
    [_lock unlock];
}

- (void)sessionWasInterrupted:(ARSession *)session API_AVAILABLE(ios(11.0)) {
    (void)session;
    [_lock lock];
    NSCWebXRSessionRecord *rec = _activeImmersiveSessionId != 0 ? _sessions[@(_activeImmersiveSessionId)] : nil;
    if (rec != nil && rec.usesARKit && ![rec.visibilityState isEqualToString:@"hidden"]) {
        rec.visibilityState = @"hidden";
        [rec.pendingEvents addObject:@{
            @"kind": @"visibilitychange",
            @"visibilityState": @"hidden",
        }];
    }
    [_lock unlock];
}

- (void)sessionInterruptionEnded:(ARSession *)session API_AVAILABLE(ios(11.0)) {
    (void)session;
    [_lock lock];
    NSCWebXRSessionRecord *rec = _activeImmersiveSessionId != 0 ? _sessions[@(_activeImmersiveSessionId)] : nil;
    if (rec != nil && rec.usesARKit && ![rec.visibilityState isEqualToString:@"visible"]) {
        rec.visibilityState = @"visible";
        [rec.pendingEvents addObject:@{
            @"kind": @"visibilitychange",
            @"visibilityState": @"visible",
        }];
    }
    [_lock unlock];
}

- (void)session:(ARSession *)session didFailWithError:(NSError *)error API_AVAILABLE(ios(11.0)) {
    (void)session;
    (void)error;
    [_lock lock];
    NSCWebXRSessionRecord *rec = _activeImmersiveSessionId != 0 ? _sessions[@(_activeImmersiveSessionId)] : nil;
    if (rec != nil && rec.usesARKit) {
        [rec.pendingEvents addObject:@{ @"kind": @"end" }];
    }
    [_lock unlock];
}
#endif

#pragma mark - Emulated Test Helpers

- (void)emulatedSetViewerPoseForSession:(NSInteger)sessionId
                                posJson:(NSString *)posJson
                                oriJson:(NSString *)oriJson {
    double pos[3];
    double ori[4];
    BOOL hasPos = NSCParseDoubleArrayJson(posJson, pos, 3);
    BOOL hasOri = NSCParseDoubleArrayJson(oriJson, ori, 4);
    if (hasOri) {
        NSCNormalizeQuat(ori);
    }

    [_lock lock];
    NSCWebXRSessionRecord *rec = _sessions[@(sessionId)];
    if (rec != nil) {
        if (hasPos) {
            memcpy(rec->viewerPos, pos, sizeof(double) * 3);
        }
        if (hasOri) {
            memcpy(rec->viewerOri, ori, sizeof(double) * 4);
        }
    }
    [_lock unlock];
}

- (NSInteger)emulatedAddInputSourceForSession:(NSInteger)sessionId
                                   handedness:(NSString *)handedness
                                targetRayMode:(NSString *)targetRayMode
                                 profilesJson:(NSString *)profilesJson {
    NSArray<NSString *> *profiles = NSCParseStringArrayJson(profilesJson);
    NSInteger createdId = -1;

    [_lock lock];
    NSCWebXRSessionRecord *rec = _sessions[@(sessionId)];
    if (rec != nil) {
        NSCWebXRInputSourceRecord *src = [[NSCWebXRInputSourceRecord alloc] init];
        src.sourceId = rec.nextInputSourceId++;
        src.handedness = handedness ?: @"none";
        src.targetRayMode = targetRayMode ?: @"tracked-pointer";
        src.profiles = profiles;
        src.hasGripPose = [src.targetRayMode isEqualToString:@"tracked-pointer"];
        src.hasGamepad = src.hasGripPose;
        double xOffset = [src.handedness isEqualToString:@"left"] ? -0.25 : ([src.handedness isEqualToString:@"right"] ? 0.25 : 0.0);
        double defaultPos[3] = { xOffset, 1.2, -0.4 };
        double identityOri[4] = { 0.0, 0.0, 0.0, 1.0 };
        [src setTargetRayPosition:defaultPos orientation:identityOri];
        [src setGripPosition:defaultPos orientation:identityOri];
        [rec.inputSources addObject:src];
        [rec.pendingEvents addObject:@{
            @"kind": @"inputsourceschange",
            @"added": @[@(src.sourceId)],
            @"removed": @[],
        }];
        createdId = src.sourceId;
    }
    [_lock unlock];
    return createdId;
}

- (void)emulatedRemoveInputSourceForSession:(NSInteger)sessionId sourceId:(NSInteger)sourceId {
    [_lock lock];
    NSCWebXRSessionRecord *rec = _sessions[@(sessionId)];
    if (rec != nil) {
        for (NSUInteger i = 0; i < rec.inputSources.count; i++) {
            if (rec.inputSources[i].sourceId == sourceId) {
                [rec.inputSources removeObjectAtIndex:i];
                [rec.pendingEvents addObject:@{
                    @"kind": @"inputsourceschange",
                    @"added": @[],
                    @"removed": @[@(sourceId)],
                }];
                break;
            }
        }
    }
    [_lock unlock];
}

- (void)emulatedTriggerSelectForSession:(NSInteger)sessionId
                               sourceId:(NSInteger)sourceId
                              cancelled:(BOOL)cancelled {
    [_lock lock];
    NSCWebXRSessionRecord *rec = _sessions[@(sessionId)];
    if (rec != nil) {
        [rec.pendingEvents addObject:@{ @"kind": @"selectstart", @"inputSourceId": @(sourceId) }];
        if (!cancelled) {
            [rec.pendingEvents addObject:@{ @"kind": @"select", @"inputSourceId": @(sourceId) }];
        }
        [rec.pendingEvents addObject:@{ @"kind": @"selectend", @"inputSourceId": @(sourceId) }];
    }
    [_lock unlock];
}

- (void)emulatedTriggerSqueezeForSession:(NSInteger)sessionId
                                sourceId:(NSInteger)sourceId
                               cancelled:(BOOL)cancelled {
    [_lock lock];
    NSCWebXRSessionRecord *rec = _sessions[@(sessionId)];
    if (rec != nil) {
        [rec.pendingEvents addObject:@{ @"kind": @"squeezestart", @"inputSourceId": @(sourceId) }];
        if (!cancelled) {
            [rec.pendingEvents addObject:@{ @"kind": @"squeeze", @"inputSourceId": @(sourceId) }];
        }
        [rec.pendingEvents addObject:@{ @"kind": @"squeezeend", @"inputSourceId": @(sourceId) }];
    }
    [_lock unlock];
}

- (void)emulatedSetVisibilityForSession:(NSInteger)sessionId state:(NSString *)state {
    if (state == nil) {
        return;
    }
    [_lock lock];
    NSCWebXRSessionRecord *rec = _sessions[@(sessionId)];
    if (rec != nil) {
        rec.visibilityState = state;
        [rec.pendingEvents addObject:@{
            @"kind": @"visibilitychange",
            @"visibilityState": state,
        }];
    }
    [_lock unlock];
}

- (void)emulatedTriggerResetForSession:(NSInteger)sessionId {
    [_lock lock];
    NSCWebXRSessionRecord *rec = _sessions[@(sessionId)];
    if (rec != nil) {
        [rec.pendingEvents addObject:@{
            @"kind": @"reset",
            @"referenceSpaceType": @"local",
        }];
    }
    [_lock unlock];
}

@end
