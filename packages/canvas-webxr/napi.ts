import { InlineFallbackBackend, mapNativeError, normalizeEvents, normalizeFrame, normalizeNumberArray, normalizeRuntimeInfo, normalizeSessionInfo, normalizeSwapchainInfo, type XRBackend, type XRHandedness, type XRSessionMode, type XRTargetRayMode, type XRVisibilityState } from './common';

declare const __non_webpack_require__: ((specifier: string) => any) | undefined;

export interface NativeWebXRAddon {
	xrRuntimeInfo(): any;
	xrSetEmulated?(enabled: boolean): void;
	xrIsSessionSupported(mode: string): boolean;
	xrRequestSession(mode: string, requiredFeatures: string[], optionalFeatures: string[], graphicsBindingJson?: string | null): any;
	xrEndSession(sessionId: number): void;
	xrUpdateRenderState(sessionId: number, depthNear: number, depthFar: number, inlineVerticalFov?: number | null): void;
	xrUpdateTargetFrameRate?(sessionId: number, rate: number): number;
	xrGetBoundsGeometry?(sessionId: number): number[] | null;
	xrCreateSwapchain(sessionId: number, width: number, height: number, sampleCount: number, depth: boolean, stencil: boolean, alpha: boolean): any;
	xrDestroySwapchain(sessionId: number, swapchainId: number): void;
	xrBeginFrame(sessionId: number): any;
	xrEndFrame(sessionId: number, swapchainId: number): void;
	xrPollEvents(sessionId: number): any[];
	xrSetInlineOrientation?(sessionId: number, x: number, y: number, z: number, w: number): void;
	xrEmulatedSetViewerPose?(sessionId: number, pos: number[], ori: number[]): void;
	xrEmulatedAddInputSource?(sessionId: number, handedness: string, targetRayMode: string, profiles: string[]): number;
	xrEmulatedRemoveInputSource?(sessionId: number, sourceId: number): void;
	xrEmulatedTriggerSelect?(sessionId: number, sourceId: number, cancelled: boolean): void;
	xrEmulatedTriggerSqueeze?(sessionId: number, sourceId: number, cancelled: boolean): void;
	xrEmulatedSetVisibility?(sessionId: number, state: string): void;
	xrEmulatedTriggerReset?(sessionId: number): void;
}

/**
 * Wraps a loaded `canvaswebxr.node` N-API addon object as an `XRBackend`.
 * Usable both in NativeScript desktop runtimes and directly from Node integration tests.
 */
export function loadNativeNapiBackend(addon: NativeWebXRAddon): XRBackend {
	if (!addon || typeof addon.xrRequestSession !== 'function') {
		throw new TypeError('Invalid canvaswebxr native N-API addon');
	}

	return {
		runtimeInfo() {
			return normalizeRuntimeInfo(addon.xrRuntimeInfo());
		},
		setEmulated(enabled: boolean) {
			addon.xrSetEmulated?.(Boolean(enabled));
		},
		isSessionSupported(mode: XRSessionMode) {
			return Boolean(addon.xrIsSessionSupported(mode));
		},
		requestSession(mode: XRSessionMode, requiredFeatures: string[], optionalFeatures: string[], graphicsBindingJson?: string | null) {
			try {
				const raw = addon.xrRequestSession(mode, requiredFeatures, optionalFeatures, graphicsBindingJson ?? null);
				return normalizeSessionInfo(raw);
			} catch (err) {
				throw mapNativeError(err, 'NotSupportedError');
			}
		},
		endSession(sessionId: number) {
			addon.xrEndSession(sessionId);
		},
		updateRenderState(sessionId: number, depthNear: number, depthFar: number, inlineVerticalFov: number | null) {
			addon.xrUpdateRenderState(sessionId, depthNear, depthFar, inlineVerticalFov);
		},
		updateTargetFrameRate(sessionId: number, rate: number) {
			if (typeof addon.xrUpdateTargetFrameRate !== 'function') {
				return 0;
			}
			try {
				return Number(addon.xrUpdateTargetFrameRate(sessionId, rate));
			} catch (err) {
				throw mapNativeError(err, 'InvalidStateError');
			}
		},
		getBoundsGeometry(sessionId: number) {
			if (typeof addon.xrGetBoundsGeometry !== 'function') {
				return null;
			}
			return normalizeNumberArray(addon.xrGetBoundsGeometry(sessionId));
		},
		createSwapchain(sessionId: number, width: number, height: number, sampleCount: number, depth: boolean, stencil: boolean, alpha: boolean) {
			try {
				return normalizeSwapchainInfo(addon.xrCreateSwapchain(sessionId, width, height, sampleCount, depth, stencil, alpha));
			} catch (err) {
				throw mapNativeError(err, 'OperationError');
			}
		},
		destroySwapchain(sessionId: number, swapchainId: number) {
			addon.xrDestroySwapchain(sessionId, swapchainId);
		},
		beginFrame(sessionId: number) {
			return normalizeFrame(addon.xrBeginFrame(sessionId));
		},
		endFrame(sessionId: number, swapchainId: number) {
			addon.xrEndFrame(sessionId, swapchainId);
		},
		pollEvents(sessionId: number) {
			return normalizeEvents(addon.xrPollEvents(sessionId));
		},
		setInlineOrientation(sessionId: number, x: number, y: number, z: number, w: number) {
			addon.xrSetInlineOrientation?.(sessionId, x, y, z, w);
		},
		emulatedSetViewerPose(sessionId: number, pos: number[], ori: number[]) {
			addon.xrEmulatedSetViewerPose?.(sessionId, pos, ori);
		},
		emulatedAddInputSource(sessionId: number, handedness: XRHandedness, targetRayMode: XRTargetRayMode, profiles: string[]) {
			return addon.xrEmulatedAddInputSource ? Number(addon.xrEmulatedAddInputSource(sessionId, handedness, targetRayMode, profiles)) : 0;
		},
		emulatedRemoveInputSource(sessionId: number, sourceId: number) {
			addon.xrEmulatedRemoveInputSource?.(sessionId, sourceId);
		},
		emulatedTriggerSelect(sessionId: number, sourceId: number, cancelled: boolean) {
			addon.xrEmulatedTriggerSelect?.(sessionId, sourceId, cancelled);
		},
		emulatedTriggerSqueeze(sessionId: number, sourceId: number, cancelled: boolean) {
			addon.xrEmulatedTriggerSqueeze?.(sessionId, sourceId, cancelled);
		},
		emulatedSetVisibility(sessionId: number, state: XRVisibilityState) {
			addon.xrEmulatedSetVisibility?.(sessionId, state);
		},
		emulatedTriggerReset(sessionId: number) {
			addon.xrEmulatedTriggerReset?.(sessionId);
		},
	};
}

let cachedAddon: NativeWebXRAddon | null | undefined;

function tryLoadNativeAddon(): NativeWebXRAddon | null {
	if (cachedAddon !== undefined) {
		return cachedAddon;
	}
	try {
		if (typeof __non_webpack_require__ === 'function') {
			cachedAddon = __non_webpack_require__('system_lib://canvaswebxr.node') as NativeWebXRAddon;
			return cachedAddon;
		}
	} catch {
		// Native addon unavailable; gracefully fall back to inline-only backend
	}
	cachedAddon = null;
	return null;
}

export function createBackend(): XRBackend {
	const addon = tryLoadNativeAddon();
	if (addon) {
		return loadNativeNapiBackend(addon);
	}
	return new InlineFallbackBackend();
}
