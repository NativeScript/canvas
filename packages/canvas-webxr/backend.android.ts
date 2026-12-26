import { Application } from '@nativescript/core';
import { InlineFallbackBackend, mapNativeError, normalizeEvents, normalizeFrame, normalizeNumberArray, normalizeRuntimeInfo, normalizeSessionInfo, normalizeSwapchainInfo, parseJsonChecked, type XRBackend, type XRHandedness, type XRSessionMode, type XRTargetRayMode, type XRVisibilityState } from './common';

function getManager(): org.nativescript.canvas.webxr.NSCWebXRManager | null {
	try {
		const mgr = org?.nativescript?.canvas?.webxr?.NSCWebXRManager?.getInstance?.();
		if (!mgr) {
			return null;
		}
		const activity = Application?.android?.foregroundActivity || Application?.android?.startActivity || null;
		if (activity) {
			mgr.initActivity(activity);
		}
		return mgr;
	} catch {
		return null;
	}
}

export function createBackend(): XRBackend {
	const fallback = new InlineFallbackBackend();

	const withManager = (): org.nativescript.canvas.webxr.NSCWebXRManager | null => getManager();

	return {
		runtimeInfo() {
			const mgr = withManager();
			if (!mgr) return fallback.runtimeInfo();
			return normalizeRuntimeInfo(parseJsonChecked(mgr.runtimeInfoJson()));
		},
		setEmulated(enabled: boolean) {
			const mgr = withManager();
			mgr?.setEmulated(Boolean(enabled));
		},
		isSessionSupported(mode: XRSessionMode) {
			const mgr = withManager();
			if (!mgr) return fallback.isSessionSupported(mode);
			return Boolean(mgr.isSessionSupported(mode));
		},
		requestSession(mode: XRSessionMode, requiredFeatures: string[], optionalFeatures: string[], graphicsBindingJson?: string | null) {
			const mgr = withManager();
			if (!mgr) return fallback.requestSession(mode, requiredFeatures, optionalFeatures);
			try {
				const json = mgr.requestSessionJson(mode, JSON.stringify(requiredFeatures), JSON.stringify(optionalFeatures), graphicsBindingJson ?? null);
				return normalizeSessionInfo(parseJsonChecked(json));
			} catch (err) {
				throw mapNativeError(err, 'NotSupportedError');
			}
		},
		endSession(sessionId: number) {
			const mgr = withManager();
			if (!mgr) {
				fallback.endSession(sessionId);
				return;
			}
			mgr.endSession(sessionId);
		},
		updateRenderState(sessionId: number, depthNear: number, depthFar: number, inlineVerticalFov: number | null) {
			const mgr = withManager();
			if (!mgr) {
				fallback.updateRenderState(sessionId, depthNear, depthFar, inlineVerticalFov);
				return;
			}
			mgr.updateRenderState(sessionId, depthNear, depthFar, inlineVerticalFov === null ? Number.NaN : inlineVerticalFov);
		},
		updateTargetFrameRate(sessionId: number, rate: number) {
			const mgr = withManager();
			if (!mgr) return 0;
			try {
				return Number(mgr.updateTargetFrameRate(sessionId, rate));
			} catch (err) {
				throw mapNativeError(err, 'InvalidStateError');
			}
		},
		getBoundsGeometry(sessionId: number) {
			const mgr = withManager();
			if (!mgr) return null;
			return normalizeNumberArray(mgr.getBoundsGeometry(sessionId));
		},
		createSwapchain(sessionId: number, width: number, height: number, sampleCount: number, depth: boolean, stencil: boolean, alpha: boolean) {
			const mgr = withManager();
			if (!mgr) return fallback.createSwapchain(sessionId, width, height, sampleCount);
			try {
				const json = mgr.createSwapchainJson(sessionId, width, height, sampleCount, depth, stencil, alpha);
				return normalizeSwapchainInfo(parseJsonChecked(json));
			} catch (err) {
				throw mapNativeError(err, 'OperationError');
			}
		},
		destroySwapchain(sessionId: number, swapchainId: number) {
			const mgr = withManager();
			if (!mgr) {
				fallback.destroySwapchain();
				return;
			}
			mgr.destroySwapchain(sessionId, swapchainId);
		},
		beginFrame(sessionId: number) {
			const mgr = withManager();
			if (!mgr) return fallback.beginFrame(sessionId);
			const json = mgr.beginFrameJson(sessionId);
			return normalizeFrame(parseJsonChecked(json));
		},
		endFrame(sessionId: number, swapchainId: number) {
			const mgr = withManager();
			if (!mgr) {
				fallback.endFrame();
				return;
			}
			mgr.endFrame(sessionId, swapchainId);
		},
		pollEvents(sessionId: number) {
			const mgr = withManager();
			if (!mgr) return fallback.pollEvents();
			const json = mgr.pollEventsJson(sessionId);
			return normalizeEvents(parseJsonChecked(json));
		},
		setInlineOrientation(sessionId: number, x: number, y: number, z: number, w: number) {
			const mgr = withManager();
			if (!mgr) {
				fallback.setInlineOrientation(sessionId, x, y, z, w);
				return;
			}
			mgr.setInlineOrientation(sessionId, x, y, z, w);
		},
		emulatedSetViewerPose(sessionId: number, pos: number[], ori: number[]) {
			withManager()?.emulatedSetViewerPose(sessionId, pos, ori);
		},
		emulatedAddInputSource(sessionId: number, handedness: XRHandedness, targetRayMode: XRTargetRayMode, profiles: string[]) {
			const mgr = withManager();
			return mgr ? Number(mgr.emulatedAddInputSource(sessionId, handedness, targetRayMode, JSON.stringify(profiles))) : 0;
		},
		emulatedRemoveInputSource(sessionId: number, sourceId: number) {
			withManager()?.emulatedRemoveInputSource(sessionId, sourceId);
		},
		emulatedTriggerSelect(sessionId: number, sourceId: number, cancelled: boolean) {
			withManager()?.emulatedTriggerSelect(sessionId, sourceId, cancelled);
		},
		emulatedTriggerSqueeze(sessionId: number, sourceId: number, cancelled: boolean) {
			withManager()?.emulatedTriggerSqueeze(sessionId, sourceId, cancelled);
		},
		emulatedSetVisibility(sessionId: number, state: XRVisibilityState) {
			withManager()?.emulatedSetVisibility(sessionId, state);
		},
		emulatedTriggerReset(sessionId: number) {
			withManager()?.emulatedTriggerReset(sessionId);
		},
	};
}
