import type { XREnvironmentBlendMode, XREye, XRHandedness, XRInteractionMode, XRNativeEvent, XRNativeEventKind, XRNativeFrame, XRNativeGamepad, XRNativeInputSource, XRNativePose, XRNativeView, XRReferenceSpaceType, XRSessionInfo, XRSessionMode, XRTargetRayMode, XRVisibilityState } from './types';

/** In the order of the enums in crates/canvas-webxr/src/types.rs. */
export const CODES = {
	mode: ['inline', 'immersive-vr', 'immersive-ar'] as XRSessionMode[],
	/** Also the first bits of a feature mask. */
	space: ['viewer', 'local', 'local-floor', 'bounded-floor', 'unbounded'] as XRReferenceSpaceType[],
	/** The bits after those of `space`. */
	feature: ['webgpu'],
	colorFormat: ['rgba8unorm', 'bgra8unorm', 'rgba16float'],
	visibility: ['visible', 'visible-blurred', 'hidden'] as XRVisibilityState[],
	eye: ['none', 'left', 'right'] as XREye[],
	handedness: ['none', 'left', 'right'] as XRHandedness[],
	targetRayMode: ['gaze', 'tracked-pointer', 'screen', 'transient-pointer'] as XRTargetRayMode[],
	blend: ['opaque', 'alpha-blend', 'additive'] as XREnvironmentBlendMode[],
	interaction: ['screen-space', 'world-space'] as XRInteractionMode[],
	event: ['visibilitychange', 'end', 'reset', 'frameratechange', 'selectstart', 'select', 'selectend', 'squeezestart', 'squeeze', 'squeezeend'] as XRNativeEventKind[],
};

export const FEATURES: string[] = [...CODES.space, ...CODES.feature];

export function decodeSession(values: Float64Array, mode: XRSessionMode): XRSessionInfo {
	const [sessionId, blend, interaction, visibility, features, width, height, rendersToCanvas, frameRate] = values;
	return {
		sessionId,
		mode,
		environmentBlendMode: CODES.blend[blend],
		interactionMode: CODES.interaction[interaction],
		visibilityState: CODES.visibility[visibility],
		enabledFeatures: FEATURES.filter((_, bit) => features & (1 << bit)),
		recommendedWidth: width,
		recommendedHeight: height,
		rendersToCanvas: rendersToCanvas === 1,
		frameRate: Number.isNaN(frameRate) ? null : frameRate,
		supportedFrameRates: values.length > 9 ? Array.from(values.subarray(9)) : null,
	};
}

/** Reads what crates/canvas-webxr/src/packed.rs writes. */
export class FrameReader {
	private _at = 0;

	constructor(
		private readonly _values: Float64Array,
		private readonly _profiles: (source: number) => string[],
	) {}

	read(): { frame: XRNativeFrame | null; events: XRNativeEvent[] } {
		const hasFrame = this._flag();
		const predictedDisplayTime = this._next();
		const shouldRender = this._flag();
		const visibilityState = CODES.visibility[this._next()];
		const floorOffsetY = this._next();
		const colorTexture = this._next();
		const colorTextureD3D11 = this._next();
		const viewerPose = this._pose();
		const viewCount = this._next();
		const inputCount = this._next();
		const eventCount = this._next();
		const views = this._times(viewCount, () => this._view());
		const inputSources = this._times(inputCount, () => this._input());
		const events = this._times(eventCount, () => this._event());
		return {
			frame: hasFrame ? { predictedDisplayTime, shouldRender, visibilityState, floorOffsetY, colorTexture, colorTextureD3D11, viewerPose, views, inputSources } : null,
			events,
		};
	}

	private _next(): number {
		return this._values[this._at++];
	}

	private _flag(): boolean {
		return this._next() === 1;
	}

	private _list(count: number): number[] {
		const list = Array.from(this._values.subarray(this._at, this._at + count));
		this._at += count;
		return list;
	}

	private _times<T>(count: number, read: () => T): T[] {
		const out: T[] = [];
		for (let i = 0; i < count; i++) {
			out.push(read());
		}
		return out;
	}

	private _pose(): XRNativePose | null {
		const state = this._next();
		const position = this._list(3) as [number, number, number];
		const orientation = this._list(4) as [number, number, number, number];
		const hasVelocity = this._flag();
		const linear = this._list(3) as [number, number, number];
		const angular = this._list(3) as [number, number, number];
		if (state === 0) {
			return null;
		}
		return { position, orientation, emulatedPosition: state === 2, linearVelocity: hasVelocity ? linear : null, angularVelocity: hasVelocity ? angular : null };
	}

	private _view(): XRNativeView {
		const eye = CODES.eye[this._next()];
		const position = this._list(3) as [number, number, number];
		const orientation = this._list(4) as [number, number, number, number];
		const projectionMatrix = this._list(16);
		const [x, y, width, height] = this._list(4);
		const scale = this._next();
		return { eye, position, orientation, projectionMatrix, viewport: { x, y, width, height }, recommendedViewportScale: Number.isNaN(scale) ? null : scale };
	}

	private _input(): XRNativeInputSource {
		const id = this._next();
		const handedness = CODES.handedness[this._next()];
		const targetRayMode = CODES.targetRayMode[this._next()];
		const targetRayPose = this._pose();
		const gripPose = this._pose();
		return { id, handedness, targetRayMode, profiles: this._profiles(id), targetRayPose, gripPose, gamepad: this._gamepad() };
	}

	private _gamepad(): XRNativeGamepad | null {
		const buttonCount = this._next();
		const axisCount = this._next();
		if (buttonCount < 0) {
			return null;
		}
		const buttons = this._times(buttonCount, () => ({ pressed: this._flag(), touched: this._flag(), value: this._next() }));
		return { connected: true, buttons, axes: this._list(axisCount) };
	}

	private _event(): XRNativeEvent {
		const kind = CODES.event[this._next()];
		const value = this._next();
		switch (kind) {
			case 'visibilitychange':
				return { kind, visibilityState: CODES.visibility[value] };
			case 'reset':
				return { kind, referenceSpaceType: CODES.space[value] ?? null };
			case 'frameratechange':
				return { kind, frameRate: value };
			case 'end':
				return { kind };
			default:
				return { kind, inputSourceId: value };
		}
	}
}
