/** `CanvasModule.webxr`: canvas's V8 bindings (cpp/webxr/WebXRImpl.cpp) or canvas-napi. Enums cross as indexes into `CODES`. */
export interface NativeXRModule {
	/** Backend and OpenXR runtime name, one per line. */
	runtimeInfo(): string;
	setEmulated(enabled: boolean): void;
	/** Android only. */
	setScreenAngle?(degrees: number): void;
	isSessionSupported(mode: number): boolean;
	requestSession(mode: number, required: number, optional: number): Float64Array;
	endSession(session: number): void;
	updateRenderState(session: number, depthNear: number, depthFar: number, inlineVerticalFov: number): void;
	updateTargetFrameRate(session: number, rate: number): number;
	boundsGeometry(session: number): Float64Array | null;
	createSwapchain(session: number, width: number, height: number, context: any): Float64Array;
	/** A swapchain with a texture layer per eye. */
	createGPUSwapchain(session: number, width: number, height: number, device: any, format: number, usage: number): Float64Array;
	/** The native GPUTexture of this frame, destroyed when the frame ends. */
	swapchainTexture(swapchain: number, image: number): any;
	destroySwapchain(session: number, swapchain: number): void;
	/** How many values the frame takes; what fits goes into `out`. */
	beginFrame(session: number, out: Float64Array): number;
	readFrame(out: Float64Array): number;
	endFrame(session: number, rendered: boolean): void;
	/** One per line. */
	inputProfiles(session: number, source: number): string;
	setInlineOrientation(session: number, x: number, y: number, z: number, w: number): void;
	touch(session: number, pointer: number, phase: number, x: number, y: number): void;
	emulatedSetViewerPose(session: number, px: number, py: number, pz: number, x: number, y: number, z: number, w: number): void;
	emulatedAddInputSource(session: number, handedness: number, targetRayMode: number, profiles: string): number;
	emulatedRemoveInputSource(session: number, source: number): void;
	emulatedTriggerSelect(session: number, source: number, cancelled: boolean): void;
	emulatedTriggerSqueeze(session: number, source: number, cancelled: boolean): void;
	emulatedSetVisibility(session: number, state: number): void;
	emulatedTriggerReset(session: number): void;
}
