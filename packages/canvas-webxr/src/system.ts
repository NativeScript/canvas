import { assertValidSessionMode, createDOMException, mapNativeError } from './errors';
import { createSimpleEvent, XREventTarget } from './events';
import { perspectiveFromVerticalFov } from './math';
import { XRSession } from './session';
import type { XRBackend, XRNativeEvent, XRNativeFrame, XRRuntimeInfo, XRSessionInfo, XRSessionInit, XRSessionMode, XRSwapchainInfo } from './types';

function nowMs(): number {
	return typeof performance !== 'undefined' && typeof performance.now === 'function' ? performance.now() : Date.now();
}

interface InlineSessionState {
	id: number;
	depthNear: number;
	depthFar: number;
	inlineVerticalFov: number;
	orientation: [number, number, number, number];
}

const INLINE_SUPPORTED_FEATURES = new Set(['viewer', 'local']);

/**
 * Pure TypeScript inline-only fallback backend.
 * Always supports `'inline'` with `'viewer'` and `'local'` reference spaces.
 * Never claims `'immersive-vr'` or `'immersive-ar'` support.
 */
export class InlineFallbackBackend implements XRBackend {
	private _nextSessionId = 1;
	private _sessions = new Map<number, InlineSessionState>();

	runtimeInfo(): XRRuntimeInfo {
		return {
			backend: 'inline-ts',
			openxrAvailable: false,
			openxrRuntimeName: null,
			emulated: false,
		};
	}

	isSessionSupported(mode: XRSessionMode): boolean {
		return mode === 'inline';
	}

	requestSession(mode: XRSessionMode, requiredFeatures: string[], optionalFeatures: string[]): XRSessionInfo {
		if (mode !== 'inline') {
			throw createDOMException(`Session mode '${mode}' is not supported by inline fallback backend`, 'NotSupportedError');
		}
		for (const feat of requiredFeatures) {
			if (!INLINE_SUPPORTED_FEATURES.has(feat)) {
				throw createDOMException(`Required feature '${feat}' is not supported for inline sessions`, 'NotSupportedError');
			}
		}
		const enabled = new Set<string>(['viewer']);
		for (const feat of requiredFeatures) {
			enabled.add(feat);
		}
		for (const feat of optionalFeatures) {
			if (INLINE_SUPPORTED_FEATURES.has(feat)) {
				enabled.add(feat);
			}
		}

		const id = this._nextSessionId++;
		this._sessions.set(id, {
			id,
			depthNear: 0.1,
			depthFar: 1000.0,
			inlineVerticalFov: Math.PI / 2,
			orientation: [0, 0, 0, 1],
		});

		return {
			sessionId: id,
			mode: 'inline',
			environmentBlendMode: 'opaque',
			interactionMode: 'screen-space',
			visibilityState: 'visible',
			enabledFeatures: Array.from(enabled),
			recommendedWidth: 1280,
			recommendedHeight: 720,
			frameRate: null,
			supportedFrameRates: null,
		};
	}

	endSession(sessionId: number): void {
		this._sessions.delete(sessionId);
	}

	updateRenderState(sessionId: number, depthNear: number, depthFar: number, inlineVerticalFov: number | null): void {
		const s = this._sessions.get(sessionId);
		if (!s) return;
		s.depthNear = depthNear;
		s.depthFar = depthFar;
		if (typeof inlineVerticalFov === 'number' && Number.isFinite(inlineVerticalFov)) {
			s.inlineVerticalFov = inlineVerticalFov;
		}
	}

	getBoundsGeometry(): number[] | null {
		return null;
	}

	createSwapchain(_sessionId: number, width: number, height: number, sampleCount: number): XRSwapchainInfo {
		return {
			swapchainId: 0,
			width,
			height,
			sampleCount,
			colorTexture: 0,
			depthTexture: 0,
			nativeHandle: 0,
		};
	}

	destroySwapchain(): void {
		// No-op for inline fallback
	}

	beginFrame(sessionId: number): XRNativeFrame | null {
		const s = this._sessions.get(sessionId);
		if (!s) return null;
		const proj = Array.from(perspectiveFromVerticalFov(s.inlineVerticalFov, 1280 / 720, s.depthNear, s.depthFar));
		return {
			predictedDisplayTime: nowMs(),
			shouldRender: true,
			visibilityState: 'visible',
			viewerPose: {
				position: [0, 0, 0],
				orientation: s.orientation.slice() as [number, number, number, number],
				emulatedPosition: true,
				linearVelocity: null,
				angularVelocity: null,
			},
			floorOffsetY: 1.6,
			views: [
				{
					eye: 'none',
					position: [0, 0, 0],
					orientation: s.orientation.slice() as [number, number, number, number],
					projectionMatrix: proj,
					viewport: { x: 0, y: 0, width: 1280, height: 720 },
					recommendedViewportScale: null,
				},
			],
			inputSources: [],
			swapchainImageIndex: null,
			colorTexture: 0,
		};
	}

	endFrame(): void {
		// No-op for inline fallback
	}

	pollEvents(): XRNativeEvent[] {
		return [];
	}

	setInlineOrientation(sessionId: number, x: number, y: number, z: number, w: number): void {
		const s = this._sessions.get(sessionId);
		if (!s) return;
		const len = Math.hypot(x, y, z, w);
		if (len > 0 && Number.isFinite(len)) {
			s.orientation = [x / len, y / len, z / len, w / len];
		}
	}
}

export class XRSystem extends XREventTarget {
	private _backend: XRBackend;
	private _activeImmersiveSession: XRSession | null = null;
	private _immersivePending = false;
	private _activeInlineSessions = new Set<XRSession>();

	constructor(backend: XRBackend = new InlineFallbackBackend()) {
		super();
		this._backend = backend;
	}

	get ondevicechange(): ((event: Event) => void) | null {
		return this._getEventHandler('devicechange');
	}

	set ondevicechange(handler: ((event: Event) => void) | null) {
		this._setEventHandler('devicechange', handler);
	}

	/** @internal */
	__getBackend(): XRBackend {
		return this._backend;
	}

	/** @internal */
	__setBackend(backend: XRBackend): void {
		this._backend = backend;
		this._activeImmersiveSession = null;
		this._immersivePending = false;
		this._activeInlineSessions.clear();
		this.dispatchEvent(createSimpleEvent('devicechange'));
	}

	isSessionSupported(mode: XRSessionMode): Promise<boolean> {
		try {
			assertValidSessionMode(mode);
		} catch (err) {
			return Promise.reject(err);
		}
		try {
			return Promise.resolve(Boolean(this._backend.isSessionSupported(mode)));
		} catch (err) {
			return Promise.reject(mapNativeError(err, 'SecurityError'));
		}
	}

	requestSession(mode: XRSessionMode, options?: XRSessionInit): Promise<XRSession> {
		try {
			assertValidSessionMode(mode);
		} catch (err) {
			return Promise.reject(err);
		}

		const isImmersive = mode !== 'inline';
		if (isImmersive && (this._immersivePending || this._activeImmersiveSession !== null)) {
			return Promise.reject(createDOMException('An active or pending immersive XRSession already exists', 'InvalidStateError'));
		}

		const requiredSet = new Set<string>(['viewer']);
		if (isImmersive) {
			requiredSet.add('local');
		}
		if (options?.requiredFeatures) {
			for (const f of options.requiredFeatures) {
				requiredSet.add(String(f));
			}
		}

		const optionalSet = new Set<string>();
		if (options?.optionalFeatures) {
			for (const f of options.optionalFeatures) {
				const s = String(f);
				if (!requiredSet.has(s)) {
					optionalSet.add(s);
				}
			}
		}

		const requiredFeatures = Array.from(requiredSet);
		const optionalFeatures = Array.from(optionalSet);

		let graphicsBindingJson: string | null = null;
		if (typeof options?.graphicsBindingJson === 'string' && options.graphicsBindingJson.trim().length > 0) {
			graphicsBindingJson = options.graphicsBindingJson;
		} else if (typeof options?.graphicsBinding === 'string' && options.graphicsBinding.trim().length > 0) {
			graphicsBindingJson = options.graphicsBinding;
		} else if (options?.graphicsBinding && typeof options.graphicsBinding === 'object') {
			graphicsBindingJson = JSON.stringify(options.graphicsBinding);
		} else if (options?.gl && typeof options.gl.__getXRGraphicsBinding === 'function') {
			const binding = options.gl.__getXRGraphicsBinding();
			if (binding && typeof binding === 'object') {
				graphicsBindingJson = JSON.stringify(binding);
			}
		}

		if (isImmersive) {
			this._immersivePending = true;
		}

		return Promise.resolve().then(() => {
			try {
				const sessionInfo = this._backend.requestSession(mode, requiredFeatures, optionalFeatures, graphicsBindingJson);
				// Verify every required feature was actually enabled by the backend
				const enabledSet = new Set(sessionInfo.enabledFeatures ?? []);
				for (const req of requiredFeatures) {
					if (!enabledSet.has(req)) {
						try {
							this._backend.endSession(sessionInfo.sessionId);
						} catch {
							// ignore cleanup error
						}
						throw createDOMException(`Required feature '${req}' is not supported`, 'NotSupportedError');
					}
				}

				let sessionRef: XRSession | null = null;
				const session = new XRSession(this._backend, sessionInfo, () => {
					if (isImmersive) {
						if (this._activeImmersiveSession === sessionRef) {
							this._activeImmersiveSession = null;
						}
					} else if (sessionRef) {
						this._activeInlineSessions.delete(sessionRef);
					}
				});
				sessionRef = session;

				if (isImmersive) {
					this._activeImmersiveSession = session;
				} else {
					this._activeInlineSessions.add(session);
				}

				return session;
			} catch (err) {
				throw mapNativeError(err, 'NotSupportedError');
			} finally {
				if (isImmersive) {
					this._immersivePending = false;
				}
			}
		});
	}
}
