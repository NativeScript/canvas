import { InlineFallbackBackend, mapNativeError, normalizeEvents, normalizeFrame, normalizeNumberArray, normalizeRuntimeInfo, normalizeSessionInfo, normalizeSwapchainInfo, parseJsonChecked, type XRBackend, type XRHandedness, type XRSessionMode, type XRTargetRayMode, type XRVisibilityState } from './common';

function getManager(): NSCWebXRManager | null {
	try {
		if (typeof NSCWebXRManager !== 'undefined' && NSCWebXRManager.shared) {
			return NSCWebXRManager.shared;
		}
	} catch {
		// Fall through to inline fallback
	}
	return null;
}

export function createBackend(): XRBackend {
	const fallback = new InlineFallbackBackend();

	return {
		runtimeInfo() {
			const mgr = getManager();
			if (!mgr) return fallback.runtimeInfo();
			return normalizeRuntimeInfo(parseJsonChecked(mgr.runtimeInfoJson()));
		},
		setEmulated(enabled: boolean) {
			getManager()?.setEmulated(Boolean(enabled));
		},
		isSessionSupported(mode: XRSessionMode) {
			const mgr = getManager();
			if (!mgr) return fallback.isSessionSupported(mode);
			return Boolean(mgr.isSessionSupported(mode));
		},
		requestSession(mode: XRSessionMode, requiredFeatures: string[], optionalFeatures: string[]) {
			const mgr = getManager();
			if (!mgr) return fallback.requestSession(mode, requiredFeatures, optionalFeatures);
			try {
				const json = mgr.requestSessionWithModeRequiredFeaturesJsonOptionalFeaturesJson(mode, JSON.stringify(requiredFeatures), JSON.stringify(optionalFeatures));
				return normalizeSessionInfo(parseJsonChecked(json));
			} catch (err) {
				throw mapNativeError(err, 'NotSupportedError');
			}
		},
		endSession(sessionId: number) {
			const mgr = getManager();
			if (!mgr) {
				fallback.endSession(sessionId);
				return;
			}
			mgr.endSession(sessionId);
		},
		updateRenderState(sessionId: number, depthNear: number, depthFar: number, inlineVerticalFov: number | null) {
			const mgr = getManager();
			if (!mgr) {
				fallback.updateRenderState(sessionId, depthNear, depthFar, inlineVerticalFov);
				return;
			}
			mgr.updateRenderStateForSessionDepthNearDepthFarInlineVerticalFov(sessionId, depthNear, depthFar, inlineVerticalFov === null ? Number.NaN : inlineVerticalFov);
		},
		updateTargetFrameRate(sessionId: number, rate: number) {
			const mgr = getManager();
			if (!mgr || typeof mgr.updateTargetFrameRateForSessionRate !== 'function') return 0;
			try {
				return Number(mgr.updateTargetFrameRateForSessionRate(sessionId, rate));
			} catch (err) {
				throw mapNativeError(err, 'InvalidStateError');
			}
		},
		getBoundsGeometry(sessionId: number) {
			const mgr = getManager();
			if (!mgr || typeof mgr.boundsGeometryJsonForSession !== 'function') return null;
			return normalizeNumberArray(mgr.boundsGeometryJsonForSession(sessionId));
		},
		createSwapchain(sessionId: number, width: number, height: number, sampleCount: number, depth: boolean, stencil: boolean, alpha: boolean) {
			const mgr = getManager();
			if (!mgr || typeof mgr.createSwapchainForSessionWidthHeightSampleCountDepthStencilAlpha !== 'function') {
				return fallback.createSwapchain(sessionId, width, height, sampleCount);
			}
			try {
				const json = mgr.createSwapchainForSessionWidthHeightSampleCountDepthStencilAlpha(sessionId, width, height, sampleCount, depth, stencil, alpha);
				return normalizeSwapchainInfo(parseJsonChecked(json));
			} catch (err) {
				throw mapNativeError(err, 'OperationError');
			}
		},
		destroySwapchain(sessionId: number, swapchainId: number) {
			const mgr = getManager();
			if (!mgr || typeof mgr.destroySwapchainForSessionSwapchainId !== 'function') {
				fallback.destroySwapchain();
				return;
			}
			mgr.destroySwapchainForSessionSwapchainId(sessionId, swapchainId);
		},
		beginFrame(sessionId: number) {
			const mgr = getManager();
			if (!mgr) return fallback.beginFrame(sessionId);
			const json = mgr.beginFrameJsonForSession(sessionId);
			return normalizeFrame(parseJsonChecked(json));
		},
		endFrame(sessionId: number, swapchainId: number) {
			const mgr = getManager();
			if (!mgr) {
				fallback.endFrame();
				return;
			}
			mgr.endFrameForSessionSwapchainId(sessionId, swapchainId);
		},
		pollEvents(sessionId: number) {
			const mgr = getManager();
			if (!mgr) return fallback.pollEvents();
			const json = mgr.pollEventsJsonForSession(sessionId);
			return normalizeEvents(parseJsonChecked(json));
		},
		setInlineOrientation(sessionId: number, x: number, y: number, z: number, w: number) {
			const mgr = getManager();
			if (!mgr || typeof mgr.setInlineOrientationForSessionXYZW !== 'function') {
				fallback.setInlineOrientation(sessionId, x, y, z, w);
				return;
			}
			mgr.setInlineOrientationForSessionXYZW(sessionId, x, y, z, w);
		},
		emulatedSetViewerPose(sessionId: number, pos: number[], ori: number[]) {
			getManager()?.emulatedSetViewerPoseForSessionPosJsonOriJson?.(sessionId, JSON.stringify(pos), JSON.stringify(ori));
		},
		emulatedAddInputSource(sessionId: number, handedness: XRHandedness, targetRayMode: XRTargetRayMode, profiles: string[]) {
			const mgr = getManager();
			if (!mgr || typeof mgr.emulatedAddInputSourceForSessionHandednessTargetRayModeProfilesJson !== 'function') return 0;
			return Number(mgr.emulatedAddInputSourceForSessionHandednessTargetRayModeProfilesJson(sessionId, handedness, targetRayMode, JSON.stringify(profiles)));
		},
		emulatedRemoveInputSource(sessionId: number, sourceId: number) {
			getManager()?.emulatedRemoveInputSourceForSessionSourceId?.(sessionId, sourceId);
		},
		emulatedTriggerSelect(sessionId: number, sourceId: number, cancelled: boolean) {
			getManager()?.emulatedTriggerSelectForSessionSourceIdCancelled?.(sessionId, sourceId, cancelled);
		},
		emulatedTriggerSqueeze(sessionId: number, sourceId: number, cancelled: boolean) {
			getManager()?.emulatedTriggerSqueezeForSessionSourceIdCancelled?.(sessionId, sourceId, cancelled);
		},
		emulatedSetVisibility(sessionId: number, state: XRVisibilityState) {
			getManager()?.emulatedSetVisibilityForSessionState?.(sessionId, state);
		},
		emulatedTriggerReset(sessionId: number) {
			getManager()?.emulatedTriggerResetForSession?.(sessionId);
		},
	};
}
