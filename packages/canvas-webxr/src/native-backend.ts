import { CODES, decodeSession, FEATURES, FrameReader } from './codec';
import { createDOMException, mapNativeError } from './errors';
import type { NativeXRModule } from './native-module';
import type { XRBackend, XRHandedness, XRNativeEvent, XRNativeFrame, XRRuntimeInfo, XRSessionInfo, XRSessionMode, XRSwapchainInfo, XRTargetRayMode, XRVisibilityState } from './types';

/** What a platform adds to canvas's native runtime. */
export interface XRPlatformHooks {
	/** The one its canvases and headsets have, if not `rgba8unorm`. */
	colorFormat?: string;
	/** Before a session is asked about or made. */
	prepare?(): void;
	/** Before a frame of a session that follows the device's sensors. */
	beforeFrame?(module: NativeXRModule): void;
	/** Shows the AR camera under a canvas. */
	showCamera?(canvas: any): void;
	/** Opens the immersive space that `immersive-vr` sessions are shown in. */
	openSpace?(): Promise<void>;
}

function featureMask(features: string[], required: boolean): number {
	let mask = 0;
	for (const feature of features) {
		const bit = FEATURES.indexOf(feature);
		if (bit >= 0) {
			mask |= 1 << bit;
		} else if (required) {
			throw createDOMException(`Required feature '${feature}' is not supported`, 'NotSupportedError');
		}
	}
	return mask;
}

export class NativeBackend implements XRBackend {
	/** Two views and two controllers fit; it grows for more. */
	private _values = new Float64Array(512);
	private _events: XRNativeEvent[] = [];
	private _profiles = new Map<string, string[]>();
	private _sessions = new Map<number, XRSessionInfo>();

	constructor(
		private readonly _module: NativeXRModule,
		private readonly _platform: XRPlatformHooks = {},
	) {}

	runtimeInfo(): XRRuntimeInfo {
		this._platform.prepare?.();
		const [backend, runtimeName] = this._module.runtimeInfo().split('\n');
		return { backend, runtimeName: runtimeName || null };
	}

	setEmulated(enabled: boolean) {
		this._module.setEmulated(enabled);
	}

	isSessionSupported(mode: XRSessionMode): boolean {
		this._platform.prepare?.();
		return this._module.isSessionSupported(CODES.mode.indexOf(mode));
	}

	async prepareSession(mode: XRSessionMode, features: string[]): Promise<void> {
		if (this._platform.openSpace && mode === 'immersive-vr' && features.includes('webgpu') && this.runtimeInfo().backend === 'compositor-services') {
			await this._platform.openSpace();
		}
	}

	get preferredColorFormat(): string {
		return this._platform.colorFormat ?? 'rgba8unorm';
	}

	requestSession(mode: XRSessionMode, requiredFeatures: string[], optionalFeatures: string[]): XRSessionInfo {
		this._platform.prepare?.();
		const required = featureMask(requiredFeatures, true);
		const optional = featureMask(optionalFeatures, false);
		const info = this._call('NotSupportedError', () => decodeSession(this._module.requestSession(CODES.mode.indexOf(mode), required, optional), mode));
		this._sessions.set(info.sessionId, info);
		return info;
	}

	endSession(sessionId: number) {
		this._sessions.delete(sessionId);
		this._events = [];
		this._profiles.clear();
		this._module.endSession(sessionId);
	}

	updateRenderState(sessionId: number, depthNear: number, depthFar: number, inlineVerticalFov: number | null) {
		this._module.updateRenderState(sessionId, depthNear, depthFar, inlineVerticalFov ?? NaN);
	}

	updateTargetFrameRate(sessionId: number, rate: number): number {
		return this._call('InvalidStateError', () => this._module.updateTargetFrameRate(sessionId, rate));
	}

	getBoundsGeometry(sessionId: number): number[] | null {
		const bounds = this._module.boundsGeometry(sessionId);
		return bounds ? Array.from(bounds) : null;
	}

	createSwapchain(sessionId: number, width: number, height: number, context: any): XRSwapchainInfo {
		return this._swapchain(() => this._module.createSwapchain(sessionId, width, height, context?.native ?? context ?? null));
	}

	createGPUSwapchain(sessionId: number, width: number, height: number, device: any, format: string, usage: number): XRSwapchainInfo {
		return this._swapchain(() => this._module.createGPUSwapchain(sessionId, width, height, device.native, CODES.colorFormat.indexOf(format), usage));
	}

	swapchainTexture(swapchainId: number, image: number): any {
		return this._module.swapchainTexture(swapchainId, image);
	}

	private _swapchain(create: () => Float64Array): XRSwapchainInfo {
		const [swapchainId, width, height, layers] = this._call('OperationError', create);
		return { swapchainId, width, height, layers };
	}

	destroySwapchain(sessionId: number, swapchainId: number) {
		this._module.destroySwapchain(sessionId, swapchainId);
	}

	beginFrame(sessionId: number): XRNativeFrame | null {
		if (this._sessions.get(sessionId)?.mode === 'inline') {
			this._platform.beforeFrame?.(this._module);
		}
		const count = this._module.beginFrame(sessionId, this._values);
		if (count > this._values.length) {
			this._values = new Float64Array(count * 2);
			this._module.readFrame(this._values);
		}
		const { frame, events } = new FrameReader(this._values, (source) => this._inputProfiles(sessionId, source)).read();
		this._events = events;
		return frame;
	}

	endFrame(sessionId: number, rendered: boolean) {
		this._module.endFrame(sessionId, rendered);
	}

	pollEvents(): XRNativeEvent[] {
		const events = this._events;
		this._events = [];
		return events;
	}

	setInlineOrientation(sessionId: number, x: number, y: number, z: number, w: number) {
		this._module.setInlineOrientation(sessionId, x, y, z, w);
	}

	touch(sessionId: number, pointer: number, phase: number, x: number, y: number) {
		this._module.touch(sessionId, pointer, phase, x, y);
	}

	showCamera(canvas: any) {
		this._platform.showCamera?.(canvas);
	}

	emulatedSetViewerPose(sessionId: number, pos: number[], ori: number[]) {
		this._module.emulatedSetViewerPose(sessionId, pos[0], pos[1], pos[2], ori[0], ori[1], ori[2], ori[3]);
	}

	emulatedAddInputSource(sessionId: number, handedness: XRHandedness, targetRayMode: XRTargetRayMode, profiles: string[]): number {
		return this._module.emulatedAddInputSource(sessionId, CODES.handedness.indexOf(handedness), CODES.targetRayMode.indexOf(targetRayMode), profiles.join('\n'));
	}

	emulatedRemoveInputSource(sessionId: number, sourceId: number) {
		this._module.emulatedRemoveInputSource(sessionId, sourceId);
	}

	emulatedTriggerSelect(sessionId: number, sourceId: number, cancelled: boolean) {
		this._module.emulatedTriggerSelect(sessionId, sourceId, cancelled);
	}

	emulatedTriggerSqueeze(sessionId: number, sourceId: number, cancelled: boolean) {
		this._module.emulatedTriggerSqueeze(sessionId, sourceId, cancelled);
	}

	emulatedSetVisibility(sessionId: number, state: XRVisibilityState) {
		this._module.emulatedSetVisibility(sessionId, CODES.visibility.indexOf(state));
	}

	emulatedTriggerReset(sessionId: number) {
		this._module.emulatedTriggerReset(sessionId);
	}

	/** A source keeps its profiles for life, so each is asked for once. */
	private _inputProfiles(session: number, source: number): string[] {
		const key = `${session}:${source}`;
		let profiles = this._profiles.get(key);
		if (!profiles) {
			profiles = this._module.inputProfiles(session, source).split('\n').filter(Boolean);
			this._profiles.set(key, profiles);
		}
		return profiles;
	}

	private _call<T>(fallback: 'NotSupportedError' | 'InvalidStateError' | 'OperationError', call: () => T): T {
		try {
			return call();
		} catch (err) {
			throw mapNativeError(err, fallback);
		}
	}
}
