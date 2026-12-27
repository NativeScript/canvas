export type XRSessionMode = 'inline' | 'immersive-vr' | 'immersive-ar';
export type XRReferenceSpaceType = 'viewer' | 'local' | 'local-floor' | 'bounded-floor' | 'unbounded';
export type XRVisibilityState = 'visible' | 'visible-blurred' | 'hidden';
export type XREye = 'none' | 'left' | 'right';
export type XRHandedness = 'none' | 'left' | 'right';
export type XRTargetRayMode = 'gaze' | 'tracked-pointer' | 'screen' | 'transient-pointer';
export type XREnvironmentBlendMode = 'opaque' | 'alpha-blend' | 'additive';
export type XRInteractionMode = 'screen-space' | 'world-space';

export interface XRSessionInit {
	requiredFeatures?: string[];
	optionalFeatures?: string[];
}

export interface XRRenderStateInit {
	depthNear?: number;
	depthFar?: number;
	inlineVerticalFieldOfView?: number | null;
	baseLayer?: XRWebGLLayerLike | null;
	layers?: XRLayerLike[];
}

export interface XRWebGLLayerInit {
	antialias?: boolean;
	depth?: boolean;
	stencil?: boolean;
	alpha?: boolean;
	ignoreDepthValues?: boolean;
	framebufferScaleFactor?: number;
}

export interface XRDOMPointInit {
	x?: number;
	y?: number;
	z?: number;
	w?: number;
}

export interface XRDOMPointReadOnlyLike {
	readonly x: number;
	readonly y: number;
	readonly z: number;
	readonly w: number;
	toJSON(): { x: number; y: number; z: number; w: number };
}

export interface XRLayerLike {
	readonly __xrLayer?: boolean;
}

export interface XRWebGLLayerLike extends XRLayerLike {
	readonly antialias: boolean;
	readonly ignoreDepthValues: boolean;
	fixedFoveation: number | null;
	readonly framebuffer: any;
	readonly framebufferWidth: number;
	readonly framebufferHeight: number;
}

export interface XRWebGLContextAttributesLike {
	alpha?: boolean;
	antialias?: boolean;
	depth?: boolean;
	stencil?: boolean;
	xrCompatible?: boolean;
	[key: string]: any;
}

export interface XRWebGLRenderingContextLike {
	readonly drawingBufferWidth?: number;
	readonly drawingBufferHeight?: number;
	isContextLost?(): boolean;
	getContextAttributes?(): XRWebGLContextAttributesLike | null;
	makeXRCompatible?(): Promise<void>;
	__createXROpaqueFramebuffer?(width: number, height: number, depth: boolean, stencil: boolean, antialias: boolean): any;
	__setXROpaqueFramebufferActive?(framebuffer: any, active: boolean): void;
	__attachXRColorTexture?(framebuffer: any, texture: number): void;
	__attachXRD3D11Texture?(framebuffer: any, texture: number): void;
	__destroyXROpaqueFramebuffer?(framebuffer: any): void;
	[key: string]: any;
}

export interface XRGPUProjectionLayerInit {
	colorFormat: string;
	depthStencilFormat?: string;
	textureUsage?: number;
	scaleFactor?: number;
}

export interface XRGPUDeviceLike {
	readonly native: any;
	readonly limits?: any;
	readonly __xrCompatible: boolean;
	readonly __destroyed?: boolean;
	readonly __canvasContext?: any;
	__wrapTexture(texture: any): any;
	createTexture(descriptor: any): any;
}

export interface XRGamepadButton {
	readonly pressed: boolean;
	readonly touched: boolean;
	readonly value: number;
}

export interface XRGamepad {
	readonly id: string;
	readonly index: number;
	readonly connected: boolean;
	readonly timestamp: number;
	readonly mapping: string;
	readonly axes: ReadonlyArray<number>;
	readonly buttons: ReadonlyArray<XRGamepadButton>;
	readonly vibrationActuator: null;
}

export type XRFrameRequestCallback = (time: number, frame: any) => void;

export interface XRRuntimeInfo {
	backend: string;
	/** The OpenXR runtime's, when there is one. */
	runtimeName: string | null;
}

export interface XRSessionInfo {
	sessionId: number;
	mode: XRSessionMode;
	environmentBlendMode: XREnvironmentBlendMode;
	interactionMode: XRInteractionMode;
	visibilityState: XRVisibilityState;
	enabledFeatures: string[];
	recommendedWidth: number;
	recommendedHeight: number;
	/** The layer is the canvas itself, over the camera, and has no framebuffer of its own. */
	rendersToCanvas?: boolean;
	frameRate?: number | null;
	supportedFrameRates?: number[] | null;
}

export interface XRSwapchainInfo {
	swapchainId: number;
	width: number;
	height: number;
	/** In the texture's array. */
	layers: number;
}

export interface XRNativePose {
	position: [number, number, number];
	orientation: [number, number, number, number];
	emulatedPosition: boolean;
	linearVelocity?: [number, number, number] | null;
	angularVelocity?: [number, number, number] | null;
}

export interface XRNativeViewport {
	x: number;
	y: number;
	width: number;
	height: number;
}

export interface XRNativeView {
	eye: XREye;
	position: [number, number, number];
	orientation: [number, number, number, number];
	projectionMatrix: number[];
	viewport: XRNativeViewport;
	recommendedViewportScale?: number | null;
}

export interface XRNativeGamepadButton {
	pressed: boolean;
	touched: boolean;
	value: number;
}

export interface XRNativeGamepad {
	connected: boolean;
	buttons: XRNativeGamepadButton[];
	axes: number[];
}

export interface XRNativeInputSource {
	id: number;
	handedness: XRHandedness;
	targetRayMode: XRTargetRayMode;
	profiles: string[];
	targetRayPose?: XRNativePose | null;
	gripPose?: XRNativePose | null;
	gamepad?: XRNativeGamepad | null;
}

export interface XRNativeFrame {
	predictedDisplayTime: number;
	shouldRender: boolean;
	visibilityState: XRVisibilityState;
	viewerPose?: XRNativePose | null;
	floorOffsetY: number;
	views: XRNativeView[];
	inputSources: XRNativeInputSource[];
	/** The runtime's GL name for the image to draw into, or its number from 1 for WebGPU; 0 for none. */
	colorTexture: number;
	/** Windows: an `ID3D11Texture2D` instead. */
	colorTextureD3D11?: number;
}

export type XRNativeEventKind = 'visibilitychange' | 'end' | 'reset' | 'frameratechange' | 'selectstart' | 'select' | 'selectend' | 'squeezestart' | 'squeeze' | 'squeezeend';

export interface XRNativeEvent {
	kind: XRNativeEventKind;
	visibilityState?: XRVisibilityState | null;
	referenceSpaceType?: XRReferenceSpaceType | null;
	frameRate?: number | null;
	inputSourceId?: number | null;
}

export interface XRBackend {
	runtimeInfo(): XRRuntimeInfo;
	setEmulated?(enabled: boolean): void;
	isSessionSupported(mode: XRSessionMode): boolean;
	/** Of WebGPU layers. */
	readonly preferredColorFormat?: string;
	/** Awaited before `requestSession`. */
	prepareSession?(mode: XRSessionMode, features: string[]): Promise<void>;
	requestSession(mode: XRSessionMode, requiredFeatures: string[], optionalFeatures: string[]): XRSessionInfo;
	endSession(sessionId: number): void;
	updateRenderState(sessionId: number, depthNear: number, depthFar: number, inlineVerticalFov: number | null): void;
	updateTargetFrameRate?(sessionId: number, rate: number): number;
	getBoundsGeometry?(sessionId: number): number[] | null;
	/** `context` is what renders into it. */
	createSwapchain(sessionId: number, width: number, height: number, context: XRWebGLRenderingContextLike | null): XRSwapchainInfo;
	/** The size is an eye's. */
	createGPUSwapchain?(sessionId: number, width: number, height: number, device: XRGPUDeviceLike, format: string, usage: number): XRSwapchainInfo;
	swapchainTexture?(swapchainId: number, image: number): any;
	destroySwapchain(sessionId: number, swapchainId: number): void;
	/** Null when there is no frame to draw now: ask again. */
	beginFrame(sessionId: number): XRNativeFrame | null;
	endFrame(sessionId: number, rendered: boolean): void;
	pollEvents(sessionId: number): XRNativeEvent[];
	setInlineOrientation?(sessionId: number, x: number, y: number, z: number, w: number): void;
	/** `x` and `y` go from -1 to 1, right and up. `phase` is 0 down, 1 move, 2 up, 3 cancel. */
	touch?(sessionId: number, pointer: number, phase: number, x: number, y: number): void;
	/** Shows the AR camera under `canvas`. */
	showCamera?(canvas: any): void;
	emulatedSetViewerPose?(sessionId: number, pos: number[], ori: number[]): void;
	emulatedAddInputSource?(sessionId: number, handedness: XRHandedness, targetRayMode: XRTargetRayMode, profiles: string[]): number;
	emulatedRemoveInputSource?(sessionId: number, sourceId: number): void;
	emulatedTriggerSelect?(sessionId: number, sourceId: number, cancelled: boolean): void;
	emulatedTriggerSqueeze?(sessionId: number, sourceId: number, cancelled: boolean): void;
	emulatedSetVisibility?(sessionId: number, state: XRVisibilityState): void;
	emulatedTriggerReset?(sessionId: number): void;
}
