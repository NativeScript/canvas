#import <Foundation/Foundation.h>

NS_ASSUME_NONNULL_BEGIN

@interface NSCWebXRManager : NSObject

@property (class, nonatomic, readonly, strong) NSCWebXRManager *shared;

- (NSString *)runtimeInfoJson;

- (void)setEmulated:(BOOL)enabled;

- (BOOL)isSessionSupported:(NSString *)mode;

- (NSString *)requestSessionWithMode:(NSString *)mode
                requiredFeaturesJson:(NSString *)requiredJson
                optionalFeaturesJson:(NSString *)optionalJson;

- (void)endSession:(NSInteger)sessionId;

- (void)updateRenderStateForSession:(NSInteger)sessionId
                          depthNear:(double)depthNear
                           depthFar:(double)depthFar
                  inlineVerticalFov:(double)inlineVerticalFov;

- (double)updateTargetFrameRateForSession:(NSInteger)sessionId rate:(double)rate;

- (nullable NSString *)boundsGeometryJsonForSession:(NSInteger)sessionId;

- (NSString *)createSwapchainForSession:(NSInteger)sessionId
                                  width:(NSInteger)width
                                 height:(NSInteger)height
                            sampleCount:(NSInteger)sampleCount
                                  depth:(BOOL)depth
                                stencil:(BOOL)stencil
                                  alpha:(BOOL)alpha;

- (void)destroySwapchainForSession:(NSInteger)sessionId swapchainId:(NSInteger)swapchainId;

- (nullable NSString *)beginFrameJsonForSession:(NSInteger)sessionId;

- (void)endFrameForSession:(NSInteger)sessionId swapchainId:(NSInteger)swapchainId;

- (NSString *)pollEventsJsonForSession:(NSInteger)sessionId;

- (void)setInlineOrientationForSession:(NSInteger)sessionId
                                     x:(double)x
                                     y:(double)y
                                     z:(double)z
                                     w:(double)w;

- (void)dispatchScreenTapAtX:(double)x
                           y:(double)y
               viewportWidth:(double)viewportWidth
              viewportHeight:(double)viewportHeight
                       phase:(NSString *)phase;

- (uint32_t)updateCameraTextureForCurrentEAGLContext:(nullable id)eaglContext;

// Emulated test helpers (for deterministic simulator / CI testing when emulated mode is enabled).
- (void)emulatedSetViewerPoseForSession:(NSInteger)sessionId
                                posJson:(NSString *)posJson
                                oriJson:(NSString *)oriJson;

- (NSInteger)emulatedAddInputSourceForSession:(NSInteger)sessionId
                                   handedness:(NSString *)handedness
                                targetRayMode:(NSString *)targetRayMode
                                 profilesJson:(NSString *)profilesJson;

- (void)emulatedRemoveInputSourceForSession:(NSInteger)sessionId sourceId:(NSInteger)sourceId;

- (void)emulatedTriggerSelectForSession:(NSInteger)sessionId
                               sourceId:(NSInteger)sourceId
                              cancelled:(BOOL)cancelled;

- (void)emulatedTriggerSqueezeForSession:(NSInteger)sessionId
                                sourceId:(NSInteger)sourceId
                               cancelled:(BOOL)cancelled;

- (void)emulatedSetVisibilityForSession:(NSInteger)sessionId state:(NSString *)state;

- (void)emulatedTriggerResetForSession:(NSInteger)sessionId;

@end

NS_ASSUME_NONNULL_END
