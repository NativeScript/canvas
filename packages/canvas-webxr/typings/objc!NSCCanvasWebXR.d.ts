declare class NSCWebXRManager extends NSObject {
	static alloc(): NSCWebXRManager;
	static new(): NSCWebXRManager;
	static readonly shared: NSCWebXRManager;

	runtimeInfoJson(): string;
	setEmulated(enabled: boolean): void;
	isSessionSupported(mode: string): boolean;
	requestSessionWithModeRequiredFeaturesJsonOptionalFeaturesJson(mode: string, requiredFeaturesJson: string, optionalFeaturesJson: string): string;
	endSession(sessionId: number): void;
	updateRenderStateForSessionDepthNearDepthFarInlineVerticalFov(sessionId: number, depthNear: number, depthFar: number, inlineVerticalFov: number): void;
	updateTargetFrameRateForSessionRate?(sessionId: number, rate: number): number;
	boundsGeometryJsonForSession?(sessionId: number): string | null;
	createSwapchainForSessionWidthHeightSampleCountDepthStencilAlpha?(sessionId: number, width: number, height: number, sampleCount: number, depth: boolean, stencil: boolean, alpha: boolean): string;
	destroySwapchainForSessionSwapchainId?(sessionId: number, swapchainId: number): void;
	beginFrameJsonForSession(sessionId: number): string | null;
	endFrameForSessionSwapchainId(sessionId: number, swapchainId: number): void;
	pollEventsJsonForSession(sessionId: number): string | null;
	setInlineOrientationForSessionXYZW?(sessionId: number, x: number, y: number, z: number, w: number): void;
	dispatchScreenTapAtXYViewportWidthViewportHeightPhase?(x: number, y: number, viewportWidth: number, viewportHeight: number, phase: string): void;
	updateCameraTextureForCurrentEAGLContext?(context: any): number;
	emulatedSetViewerPoseForSessionPosJsonOriJson?(sessionId: number, posJson: string, oriJson: string): void;
	emulatedAddInputSourceForSessionHandednessTargetRayModeProfilesJson?(sessionId: number, handedness: string, targetRayMode: string, profilesJson: string): number;
	emulatedRemoveInputSourceForSessionSourceId?(sessionId: number, sourceId: number): void;
	emulatedTriggerSelectForSessionSourceIdCancelled?(sessionId: number, sourceId: number, cancelled: boolean): void;
	emulatedTriggerSqueezeForSessionSourceIdCancelled?(sessionId: number, sourceId: number, cancelled: boolean): void;
	emulatedSetVisibilityForSessionState?(sessionId: number, state: string): void;
	emulatedTriggerResetForSession?(sessionId: number): void;
}
