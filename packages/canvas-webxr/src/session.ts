import { assertValidReferenceSpaceType, createDOMException, mapNativeError } from './errors';
import { XREventTarget, XRInputSourceEvent, XRInputSourcesChangeEvent, XRReferenceSpaceEvent, XRSessionEvent } from './events';
import { XRFrame } from './frame';
import { XRInputSource, XRInputSourceArray } from './input';
import { XRProjectionLayer } from './gpu-layer';
import { registerXRSessionInstance, XRWebGLLayer } from './layer';
import { XRRenderState } from './render-state';
import { parseBoundsGeometry, XRBoundedReferenceSpace, XRReferenceSpace } from './space';
import type { XRBackend, XREnvironmentBlendMode, XREye, XRFrameRequestCallback, XRInteractionMode, XRNativeEvent, XRNativeFrame, XRNativeInputSource, XRReferenceSpaceType, XRRenderStateInit, XRSessionInfo, XRSessionMode, XRVisibilityState } from './types';

type DrawnLayer = XRWebGLLayer | XRProjectionLayer;

interface RafEntry {
	id: number;
	callback: XRFrameRequestCallback;
	cancelled: boolean;
}

function nowMs(): number {
	return typeof performance !== 'undefined' && typeof performance.now === 'function' ? performance.now() : Date.now();
}

export class XRSession extends XREventTarget {
	readonly __backend: XRBackend;
	readonly __sessionId: number;
	readonly __mode: XRSessionMode;
	readonly __recommendedWidth: number;
	readonly __recommendedHeight: number;
	readonly __rendersToCanvas: boolean;
	readonly __webgpu: boolean;
	__ended = false;

	private _visibilityState: XRVisibilityState;
	private _frameRate: number | null;
	private _supportedFrameRates: Float32Array | null;
	private _renderState: XRRenderState;
	private _pendingRenderState: XRRenderStateInit | null = null;
	private _inputSources: XRInputSourceArray;
	private _inputSourceMap = new Map<number, XRInputSource>();
	private _enabledFeatures: ReadonlyArray<string>;
	private _environmentBlendMode: XREnvironmentBlendMode;
	private _interactionMode: XRInteractionMode;
	private _isSystemKeyboardSupported = false;

	private _layers = new Set<DrawnLayer>();
	private _referenceSpaces = new Set<XRReferenceSpace>();
	private _rafQueue: RafEntry[] = [];
	private _nextRafId = 1;
	private _scheduledTimer: any = null;
	private _scheduledUseHostRaf = false;
	private _endPromise: Promise<void> | null = null;
	private _onSessionEnded: (() => void) | null;

	private _appliedViewportScales = new Map<XREye, number>();
	private _pendingViewportScales = new Map<XREye, number>();
	private _lastNativeFrame: XRNativeFrame | null = null;

	constructor(backend: XRBackend, info: XRSessionInfo, onSessionEnded?: () => void) {
		super();
		registerXRSessionInstance(this);
		this.__backend = backend;
		this.__sessionId = info.sessionId;
		this.__mode = info.mode;
		this.__recommendedWidth = info.recommendedWidth || 1280;
		this.__recommendedHeight = info.recommendedHeight || 720;
		this.__rendersToCanvas = info.mode === 'inline' || Boolean(info.rendersToCanvas);
		this.__webgpu = (info.enabledFeatures ?? []).includes('webgpu');
		this._onSessionEnded = onSessionEnded ?? null;

		this._visibilityState = info.visibilityState ?? 'visible';
		this._frameRate = typeof info.frameRate === 'number' && Number.isFinite(info.frameRate) ? info.frameRate : null;
		this._supportedFrameRates = Array.isArray(info.supportedFrameRates) && info.supportedFrameRates.length > 0 ? new Float32Array(info.supportedFrameRates) : null;
		this._enabledFeatures = Object.freeze((info.enabledFeatures ?? []).slice());
		this._environmentBlendMode = info.environmentBlendMode ?? 'opaque';
		this._interactionMode = info.interactionMode ?? (info.mode === 'inline' ? 'screen-space' : 'world-space');
		this._inputSources = new XRInputSourceArray();

		this._renderState = new XRRenderState({
			depthNear: 0.1,
			depthFar: 1000.0,
			inlineVerticalFieldOfView: info.mode === 'inline' ? Math.PI / 2 : null,
			baseLayer: null,
		});
	}

	get visibilityState(): XRVisibilityState {
		return this._visibilityState;
	}

	get frameRate(): number | null {
		return this._frameRate;
	}

	get supportedFrameRates(): Float32Array | null {
		return this._supportedFrameRates;
	}

	get renderState(): XRRenderState {
		return this._renderState;
	}

	get inputSources(): XRInputSourceArray {
		return this._inputSources;
	}

	get enabledFeatures(): ReadonlyArray<string> {
		return this._enabledFeatures;
	}

	get isSystemKeyboardSupported(): boolean {
		return this._isSystemKeyboardSupported;
	}

	get environmentBlendMode(): XREnvironmentBlendMode {
		return this._environmentBlendMode;
	}

	get interactionMode(): XRInteractionMode {
		return this._interactionMode;
	}

	// Event handler attributes
	get onend(): ((event: XRSessionEvent) => void) | null {
		return this._getEventHandler('end');
	}
	set onend(handler: ((event: XRSessionEvent) => void) | null) {
		this._setEventHandler('end', handler);
	}

	get oninputsourceschange(): ((event: XRInputSourcesChangeEvent) => void) | null {
		return this._getEventHandler('inputsourceschange');
	}
	set oninputsourceschange(handler: ((event: XRInputSourcesChangeEvent) => void) | null) {
		this._setEventHandler('inputsourceschange', handler);
	}

	get onselect(): ((event: XRInputSourceEvent) => void) | null {
		return this._getEventHandler('select');
	}
	set onselect(handler: ((event: XRInputSourceEvent) => void) | null) {
		this._setEventHandler('select', handler);
	}

	get onselectstart(): ((event: XRInputSourceEvent) => void) | null {
		return this._getEventHandler('selectstart');
	}
	set onselectstart(handler: ((event: XRInputSourceEvent) => void) | null) {
		this._setEventHandler('selectstart', handler);
	}

	get onselectend(): ((event: XRInputSourceEvent) => void) | null {
		return this._getEventHandler('selectend');
	}
	set onselectend(handler: ((event: XRInputSourceEvent) => void) | null) {
		this._setEventHandler('selectend', handler);
	}

	get onsqueeze(): ((event: XRInputSourceEvent) => void) | null {
		return this._getEventHandler('squeeze');
	}
	set onsqueeze(handler: ((event: XRInputSourceEvent) => void) | null) {
		this._setEventHandler('squeeze', handler);
	}

	get onsqueezestart(): ((event: XRInputSourceEvent) => void) | null {
		return this._getEventHandler('squeezestart');
	}
	set onsqueezestart(handler: ((event: XRInputSourceEvent) => void) | null) {
		this._setEventHandler('squeezestart', handler);
	}

	get onsqueezeend(): ((event: XRInputSourceEvent) => void) | null {
		return this._getEventHandler('squeezeend');
	}
	set onsqueezeend(handler: ((event: XRInputSourceEvent) => void) | null) {
		this._setEventHandler('squeezeend', handler);
	}

	get onvisibilitychange(): ((event: XRSessionEvent) => void) | null {
		return this._getEventHandler('visibilitychange');
	}
	set onvisibilitychange(handler: ((event: XRSessionEvent) => void) | null) {
		this._setEventHandler('visibilitychange', handler);
	}

	get onframeratechange(): ((event: XRSessionEvent) => void) | null {
		return this._getEventHandler('frameratechange');
	}
	set onframeratechange(handler: ((event: XRSessionEvent) => void) | null) {
		this._setEventHandler('frameratechange', handler);
	}

	__registerLayer(layer: DrawnLayer): void {
		this._layers.add(layer);
	}

	__registerReferenceSpace(space: XRReferenceSpace): void {
		this._referenceSpaces.add(space);
	}

	__setPendingViewportScale(eye: XREye, scale: number): void {
		this._pendingViewportScales.set(eye, Math.min(1.0, Math.max(0.25, scale)));
	}

	updateRenderState(newState?: XRRenderStateInit): void {
		if (this.__ended) {
			throw createDOMException('Cannot call updateRenderState on an ended XRSession', 'InvalidStateError');
		}
		if (!newState || typeof newState !== 'object') {
			return;
		}
		if (newState.baseLayer !== undefined && newState.layers !== undefined) {
			throw createDOMException('Cannot set both baseLayer and layers in updateRenderState', 'NotSupportedError');
		}
		if (newState.inlineVerticalFieldOfView !== undefined && newState.inlineVerticalFieldOfView !== null) {
			if (this.__mode !== 'inline') {
				throw createDOMException('inlineVerticalFieldOfView is only valid for inline XRSession', 'InvalidStateError');
			}
		}
		if (newState.baseLayer && this.__webgpu) {
			throw createDOMException("An XRSession with the 'webgpu' feature has layers, not a baseLayer", 'InvalidStateError');
		}
		if (newState.baseLayer !== undefined && newState.baseLayer !== null) {
			if (!(newState.baseLayer instanceof XRWebGLLayer) || newState.baseLayer.__session !== this) {
				throw createDOMException('baseLayer was created for a different XRSession', 'InvalidStateError');
			}
		}
		if (newState.layers !== undefined) {
			if (!Array.isArray(newState.layers)) {
				throw new TypeError('layers must be a sequence of XRLayer objects');
			}
			if (newState.layers.length > 1) {
				throw createDOMException('An XRSession shows one layer', 'NotSupportedError');
			}
			for (const layer of newState.layers) {
				if ((layer as any)?.__session && (layer as any).__session !== this) {
					throw createDOMException('Layer in layers was created for a different XRSession', 'InvalidStateError');
				}
			}
		}

		const pending: XRRenderStateInit = this._pendingRenderState ? { ...this._pendingRenderState } : {};
		if (newState.depthNear !== undefined) pending.depthNear = Number(newState.depthNear);
		if (newState.depthFar !== undefined) pending.depthFar = Number(newState.depthFar);
		if (newState.inlineVerticalFieldOfView !== undefined) {
			pending.inlineVerticalFieldOfView = newState.inlineVerticalFieldOfView === null ? null : Number(newState.inlineVerticalFieldOfView);
		}
		if (newState.baseLayer !== undefined) {
			pending.baseLayer = newState.baseLayer;
			delete pending.layers;
		}
		if (newState.layers !== undefined) {
			pending.layers = newState.layers.slice();
			pending.baseLayer = null;
		}
		this._pendingRenderState = pending;
	}

	private _applyPendingRenderState(): void {
		if (!this._pendingRenderState) {
			return;
		}
		const pending = this._pendingRenderState;
		this._pendingRenderState = null;

		let depthNear = pending.depthNear !== undefined && Number.isFinite(pending.depthNear) ? pending.depthNear : this._renderState.depthNear;
		let depthFar = pending.depthFar !== undefined && !Number.isNaN(pending.depthFar) && pending.depthFar > 0 ? pending.depthFar : this._renderState.depthFar;
		depthNear = Math.max(1e-4, depthNear);
		if (depthFar <= depthNear) {
			depthFar = depthNear + 1e-3;
		}

		let inlineVerticalFieldOfView = this._renderState.inlineVerticalFieldOfView;
		if (this.__mode === 'inline') {
			if (pending.inlineVerticalFieldOfView !== undefined && pending.inlineVerticalFieldOfView !== null) {
				if (Number.isFinite(pending.inlineVerticalFieldOfView)) {
					inlineVerticalFieldOfView = Math.min(Math.PI - 1e-4, Math.max(1e-4, pending.inlineVerticalFieldOfView));
				}
			} else if (inlineVerticalFieldOfView === null) {
				inlineVerticalFieldOfView = Math.PI / 2;
			}
		} else {
			inlineVerticalFieldOfView = null;
		}

		const baseLayer = pending.baseLayer !== undefined ? pending.baseLayer : this._renderState.baseLayer;
		const layers = pending.layers !== undefined ? pending.layers : this._renderState.layers;

		this._renderState = new XRRenderState({
			depthNear,
			depthFar,
			inlineVerticalFieldOfView,
			baseLayer,
			layers,
		});

		try {
			this.__backend.updateRenderState(this.__sessionId, depthNear, depthFar, inlineVerticalFieldOfView);
		} catch (err) {
			console.error(err);
		}
	}

	updateTargetFrameRate(rate: number): Promise<void> {
		if (this.__ended) {
			return Promise.reject(createDOMException('Cannot update target frame rate on an ended XRSession', 'InvalidStateError'));
		}
		const target = Number(rate);
		if (!this._supportedFrameRates || this._supportedFrameRates.length === 0) {
			return Promise.reject(createDOMException('Target frame rate selection is not supported on this session', 'InvalidStateError'));
		}
		let matched = false;
		for (let i = 0; i < this._supportedFrameRates.length; i++) {
			if (Math.abs(this._supportedFrameRates[i] - target) < 1e-3) {
				matched = true;
				break;
			}
		}
		if (!matched) {
			return Promise.reject(createDOMException(`Frame rate ${rate} is not in supportedFrameRates`, 'InvalidStateError'));
		}
		try {
			let applied = target;
			if (typeof this.__backend.updateTargetFrameRate === 'function') {
				const res = this.__backend.updateTargetFrameRate(this.__sessionId, target);
				if (!Number.isFinite(res) || res <= 0) {
					return Promise.reject(createDOMException(`Backend rejected target frame rate ${rate}`, 'InvalidStateError'));
				}
				applied = res;
			}
			const changed = this._frameRate !== applied;
			this._frameRate = applied;
			if (changed) {
				this.dispatchEvent(new XRSessionEvent('frameratechange', { session: this }));
			}
			return Promise.resolve();
		} catch (err) {
			return Promise.reject(mapNativeError(err, 'InvalidStateError'));
		}
	}

	requestReferenceSpace(type: XRReferenceSpaceType): Promise<XRReferenceSpace> {
		try {
			assertValidReferenceSpaceType(type);
		} catch (err) {
			return Promise.reject(err);
		}
		if (this.__ended) {
			return Promise.reject(createDOMException('Cannot requestReferenceSpace on an ended XRSession', 'InvalidStateError'));
		}
		if (!this._enabledFeatures.includes(type)) {
			return Promise.reject(createDOMException(`Reference space '${type}' is not enabled for this XRSession`, 'NotSupportedError'));
		}

		let space: XRReferenceSpace;
		if (type === 'bounded-floor') {
			const bounds = parseBoundsGeometry(this.__backend.getBoundsGeometry?.(this.__sessionId));
			if (bounds.length === 0) {
				return Promise.reject(createDOMException('No bounds are set up', 'NotSupportedError'));
			}
			space = new XRBoundedReferenceSpace(this, bounds);
		} else {
			space = new XRReferenceSpace(this, type);
		}
		this._referenceSpaces.add(space);
		return Promise.resolve(space);
	}

	requestAnimationFrame(callback: XRFrameRequestCallback): number {
		if (typeof callback !== 'function') {
			throw new TypeError('requestAnimationFrame requires a callback function');
		}
		if (this.__ended) {
			return 0;
		}
		const id = this._nextRafId++;
		this._rafQueue.push({ id, callback, cancelled: false });
		this._scheduleNextFrame();
		return id;
	}

	cancelAnimationFrame(handle: number): void {
		const targetId = Number(handle);
		for (const entry of this._rafQueue) {
			if (entry.id === targetId) {
				entry.cancelled = true;
				break;
			}
		}
	}

	private _scheduleNextFrame(): void {
		if (this.__ended || this._scheduledTimer !== null) {
			return;
		}
		const hostRaf = (globalThis as any).requestAnimationFrame;
		if (typeof hostRaf === 'function') {
			this._scheduledUseHostRaf = true;
			this._scheduledTimer = hostRaf(() => {
				this._scheduledTimer = null;
				this._tickFrame();
			});
		} else {
			this._scheduledUseHostRaf = false;
			this._scheduledTimer = setTimeout(() => {
				this._scheduledTimer = null;
				this._tickFrame();
			}, 4);
		}
	}

	private _cancelScheduledFrame(): void {
		if (this._scheduledTimer === null) {
			return;
		}
		const handle = this._scheduledTimer;
		this._scheduledTimer = null;
		if (this._scheduledUseHostRaf && typeof (globalThis as any).cancelAnimationFrame === 'function') {
			(globalThis as any).cancelAnimationFrame(handle);
		} else {
			clearTimeout(handle);
		}
	}

	private _syncInputSources(nativeSources: XRNativeInputSource[], timestamp: number): { added: XRInputSource[]; removed: XRInputSource[] } {
		const seenIds = new Set<number>();
		const added: XRInputSource[] = [];
		const currentList: XRInputSource[] = [];

		for (const nativeSrc of nativeSources) {
			seenIds.add(nativeSrc.id);
			let existing = this._inputSourceMap.get(nativeSrc.id);
			if (!existing) {
				existing = new XRInputSource(this, nativeSrc, timestamp);
				this._inputSourceMap.set(nativeSrc.id, existing);
				added.push(existing);
			} else {
				existing.__updateFromNative(nativeSrc, timestamp);
			}
			currentList.push(existing);
		}

		const removed: XRInputSource[] = [];
		for (const [id, src] of Array.from(this._inputSourceMap.entries())) {
			if (!seenIds.has(id)) {
				this._inputSourceMap.delete(id);
				removed.push(src);
			}
		}

		this._inputSources.__setItems(currentList);
		return { added, removed };
	}

	private _dispatchInputEvent(type: string, inputSource: XRInputSource, nativeFrame: XRNativeFrame | null): void {
		const timestamp = nativeFrame?.predictedDisplayTime ?? nowMs();
		const eventFrame = new XRFrame(this, timestamp, nativeFrame, this._appliedViewportScales);
		eventFrame.__active = true;
		eventFrame.__animationFrame = false;
		try {
			this.dispatchEvent(
				new XRInputSourceEvent(type, {
					frame: eventFrame,
					inputSource,
				}),
			);
		} finally {
			eventFrame.__active = false;
			eventFrame.__animationFrame = false;
		}
	}

	private _processNativeEvents(events: XRNativeEvent[], nativeFrame: XRNativeFrame | null, removedInputSources?: Map<number, XRInputSource>): boolean {
		let ended = false;
		for (const ev of events) {
			switch (ev.kind) {
				case 'visibilitychange': {
					if (ev.visibilityState && ev.visibilityState !== this._visibilityState) {
						this._visibilityState = ev.visibilityState;
						this.dispatchEvent(new XRSessionEvent('visibilitychange', { session: this }));
					}
					break;
				}
				case 'frameratechange': {
					if (typeof ev.frameRate === 'number' && Number.isFinite(ev.frameRate) && ev.frameRate !== this._frameRate) {
						this._frameRate = ev.frameRate;
						this.dispatchEvent(new XRSessionEvent('frameratechange', { session: this }));
					}
					break;
				}
				case 'reset': {
					for (const space of Array.from(this._referenceSpaces)) {
						if (!ev.referenceSpaceType || space.__referenceSpaceType === ev.referenceSpaceType) {
							space.dispatchEvent(new XRReferenceSpaceEvent('reset', { referenceSpace: space, transform: null }));
						}
					}
					break;
				}
				case 'selectstart':
				case 'select':
				case 'selectend':
				case 'squeezestart':
				case 'squeeze':
				case 'squeezeend': {
					if (ev.inputSourceId !== null && ev.inputSourceId !== undefined) {
						const src = this._inputSourceMap.get(ev.inputSourceId) ?? removedInputSources?.get(ev.inputSourceId);
						if (src) {
							this._dispatchInputEvent(ev.kind, src, nativeFrame);
						}
					}
					break;
				}
				case 'end': {
					ended = true;
					break;
				}
				default:
					break;
			}
		}
		return ended;
	}

	private _drawnLayer(): DrawnLayer | null {
		const { baseLayer, layers } = this._renderState;
		const layer = baseLayer ?? layers?.[0];
		return layer instanceof XRWebGLLayer || layer instanceof XRProjectionLayer ? layer : null;
	}

	private _tickFrame(): void {
		if (this.__ended) {
			return;
		}

		// 1. Apply pending renderState atomically before frame callbacks
		this._applyPendingRenderState();

		// 2. Apply pending viewport scale requests from previous frame
		if (this._pendingViewportScales.size > 0) {
			for (const [eye, scale] of this._pendingViewportScales.entries()) {
				this._appliedViewportScales.set(eye, scale);
			}
			this._pendingViewportScales.clear();
		}

		const layer = this._drawnLayer();
		layer?.__syncSize();

		// 3. Begin native frame & poll events
		let nativeFrame: XRNativeFrame | null = null;
		let nativeEvents: XRNativeEvent[] = [];
		try {
			nativeFrame = this.__backend.beginFrame(this.__sessionId);
			nativeEvents = this.__backend.pollEvents(this.__sessionId) ?? [];
		} catch (err) {
			console.error(err);
		}

		let removedInputSources: Map<number, XRInputSource> | undefined;
		if (nativeFrame) {
			this._lastNativeFrame = nativeFrame;
			if (nativeFrame.visibilityState && nativeFrame.visibilityState !== this._visibilityState) {
				this._visibilityState = nativeFrame.visibilityState;
				this.dispatchEvent(new XRSessionEvent('visibilitychange', { session: this }));
			}

			// Sync input sources before dispatching input events
			const { added, removed } = this._syncInputSources(nativeFrame.inputSources ?? [], nativeFrame.predictedDisplayTime);
			if (removed.length > 0) {
				removedInputSources = new Map<number, XRInputSource>();
				for (const src of removed) {
					removedInputSources.set(src.__id, src);
				}
			}
			if (added.length > 0 || removed.length > 0) {
				this.dispatchEvent(
					new XRInputSourcesChangeEvent('inputsourceschange', {
						session: this,
						added,
						removed,
					}),
				);
			}
		}

		// 4. Process polled native events (input events get active=true, animationFrame=false XRFrame!)
		const shouldEnd = this._processNativeEvents(nativeEvents, nativeFrame ?? this._lastNativeFrame, removedInputSources);
		if (shouldEnd || this.__ended) {
			if (nativeFrame) {
				try {
					this.__backend.endFrame(this.__sessionId, false);
				} catch {
					// ignore
				}
			}
			if (!this.__ended) {
				void this.end();
			}
			return;
		}

		// 5. Execute queued rAF callbacks only when the runtime indicates shouldRender.
		// Per W3C WebXR spec, when shouldRender is false (e.g. visibilityState === 'hidden'),
		// keep active callbacks queued, complete the native frame cycle, and reschedule
		// so they fire cleanly once rendering resumes.
		if (nativeFrame && nativeFrame.shouldRender) {
			const pendingCallbacks = this._rafQueue;
			this._rafQueue = [];
			const activeCallbacks = pendingCallbacks.filter((c) => !c.cancelled);

			if (activeCallbacks.length > 0) {
				const frame = new XRFrame(this, nativeFrame.predictedDisplayTime, nativeFrame, this._appliedViewportScales);
				layer?.__beginFrame(nativeFrame);
				frame.__active = true;
				frame.__animationFrame = true;
				try {
					for (const entry of activeCallbacks) {
						if (entry.cancelled || this.__ended) {
							continue;
						}
						try {
							entry.callback(frame.predictedDisplayTime, frame);
						} catch (err) {
							console.error(err);
						}
					}
				} finally {
					frame.__active = false;
					frame.__animationFrame = false;
					const drawn = layer?.__endFrame() ?? false;
					try {
						this.__backend.endFrame(this.__sessionId, drawn);
					} catch (err) {
						console.error(err);
					}
				}
			} else {
				try {
					this.__backend.endFrame(this.__sessionId, false);
				} catch {
					// ignore
				}
			}
		} else {
			// Hidden, or no frame yet (the runtime has no layer to show, or tracking is starting).
			this._rafQueue = this._rafQueue.filter((c) => !c.cancelled);
			if (nativeFrame) {
				try {
					this.__backend.endFrame(this.__sessionId, false);
				} catch {
					// ignore
				}
			}
		}

		// 6. Continue scheduling if more callbacks were registered during frame or remain pending
		if (!this.__ended && this._rafQueue.some((c) => !c.cancelled)) {
			this._scheduleNextFrame();
		}
	}

	end(): Promise<void> {
		if (this._endPromise) {
			return this._endPromise;
		}
		this.__ended = true;
		this._cancelScheduledFrame();
		this._rafQueue = [];

		for (const layer of Array.from(this._layers)) {
			layer.__destroy();
		}
		this._layers.clear();

		try {
			this.__backend.endSession(this.__sessionId);
		} catch (err) {
			console.error(err);
		}

		if (this._onSessionEnded) {
			const cb = this._onSessionEnded;
			this._onSessionEnded = null;
			cb();
		}

		this._endPromise = Promise.resolve().then(() => {
			this.dispatchEvent(new XRSessionEvent('end', { session: this }));
		});
		return this._endPromise;
	}
}
