import { knownFolders, Observable } from '@nativescript/core';

export const native_ = Symbol('[[native]]');
export const context_ = Symbol('[[context]]');
export const nativeCtor_ = Symbol('[[nativeConstructor]]');

export type AudioContextState = 'suspended' | 'running' | 'closed' | 'interrupted';

export class AudioEventTarget extends Observable {
	addEventListener(type: string, callback: any, thisArg?: any) {
		if (typeof thisArg === 'boolean') thisArg = { capture: thisArg };
		let listener: any = callback;
		if (callback && typeof callback === 'object') {
			listener = callback[`on${type}`];
		}
		if (typeof listener !== 'function') return;
		const wasListening = this.hasListeners(type);
		super.addEventListener(type, listener, thisArg);
		if (!wasListening) this._onFirstListenerAdded?.(type);
	}

	removeEventListener(type: string, callback?: any, thisArg?: any) {
		if (typeof thisArg === 'boolean') thisArg = { capture: thisArg };
		let listener: any = callback;
		if (callback && typeof callback === 'object') {
			listener = callback[`on${type}`];
		}
		if (typeof listener === 'function') {
			super.removeEventListener(type, listener, thisArg);
		} else {
			super.removeEventListener(type);
		}
		if (!this.hasListeners(type)) this._onLastListenerRemoved?.(type);
	}

	dispatchEvent(event: { type: string; [k: string]: any }): boolean {
		this.notify({ ...event, eventName: event.type, object: this });
		return true;
	}

	protected _onFirstListenerAdded?(type: string): void;

	protected _onLastListenerRemoved?(type: string): void;
}

/** An OfflineAudioContext's pending suspend promises, by the frame each holds at. */
export class OfflineSuspends {
	private _pending = new Map<number, { resolve: () => void; reject: (error: unknown) => void }>();

	add(frame: number): Promise<void> {
		return new Promise((resolve, reject) => this._pending.set(frame, { resolve, reject }));
	}

	has(frame: number) {
		return this._pending.has(frame);
	}

	reached(frame: number) {
		const pending = this._pending.get(frame);
		this._pending.delete(frame);
		pending?.resolve();
	}

	/** Suspends rendering never reached. */
	rejectAll(error: () => unknown) {
		const pending = [...this._pending.values()];
		this._pending.clear();
		pending.forEach((p) => p.reject(error()));
	}
}

export class BaseAudioContext extends AudioEventTarget {
	protected _state: AudioContextState = 'running';
	private _onstatechange: ((ev: { type: 'statechange' }) => void) | null = null;

	get state(): AudioContextState {
		return this._state;
	}

	get onstatechange(): ((ev: { type: 'statechange' }) => void) | null {
		return this._onstatechange;
	}

	set onstatechange(cb: ((ev: { type: 'statechange' }) => void) | null) {
		if (this._onstatechange) super.removeEventListener('statechange', this._onstatechange);
		this._onstatechange = typeof cb === 'function' ? cb : null;
		if (this._onstatechange) super.addEventListener('statechange', this._onstatechange);
	}

	protected _setState(next: AudioContextState) {
		if (this._state === next) return;
		if (next === 'closed') this._stateBeforeInterruption = null;
		this._state = next;
		this.dispatchEvent({ type: 'statechange', target: this });
	}

	// The spec's [[state before interruption]]; non-null while an interruption is in progress.
	protected _stateBeforeInterruption: 'running' | 'suspended' | null = null;

	/** @internal Pauses (began) or restarts output; resolves false if it could not restart. */
	protected _interruptOutput(_began: boolean): Promise<boolean> {
		return Promise.resolve(true);
	}

	/** @internal The platform reported an interruption starting or ending. Ending again retries a failed restart. */
	_interruption(began: boolean) {
		if (this._state === 'closed') return;
		if (began) {
			if (this._stateBeforeInterruption) return;
			if (this._state === 'running') {
				this._stateBeforeInterruption = 'running';
				this._interruptOutput(true);
				this._setState('interrupted');
			} else {
				// No statechange while suspended, so a call or lock screen is not exposed.
				this._stateBeforeInterruption = 'suspended';
			}
			return;
		}
		if (this._stateBeforeInterruption === 'suspended') {
			this._stateBeforeInterruption = null;
		} else if (this._stateBeforeInterruption === 'running') {
			this._interruptOutput(false).then((ok) => {
				if (!ok || this._stateBeforeInterruption !== 'running' || this._state === 'closed') return;
				this._stateBeforeInterruption = null;
				this._setState('running');
			});
		}
	}

	/** @internal resume() on a context suspended during an interruption: true means reject with InvalidStateError. */
	protected _resumeBlockedByInterruption(): boolean {
		if (this._state !== 'suspended' || !this._stateBeforeInterruption) return false;
		this._stateBeforeInterruption = 'running';
		setTimeout(() => {
			if (this._stateBeforeInterruption) this._setState('interrupted');
		});
		return true;
	}

	/** @internal Output restarted by resume(). */
	protected _resumed() {
		this._stateBeforeInterruption = null;
		this._setState('running');
	}

	/** @internal Output paused by suspend(). */
	protected _suspended() {
		if (this._stateBeforeInterruption) this._stateBeforeInterruption = 'suspended';
		this._setState('suspended');
	}
}

export class AudioNodeBase extends AudioEventTarget {
	protected [context_]: BaseAudioContext;

	constructor(context: BaseAudioContext) {
		super();
		if (!(context instanceof BaseAudioContext)) {
			throw new TypeError(`${this.constructor.name} constructor: Argument 1 does not implement interface BaseAudioContext.`);
		}
		this[context_] = context;
	}

	get context(): BaseAudioContext {
		return this[context_];
	}
}

export function normalizeSourcePath(source: string) {
	let filePath = source;
	if (filePath.startsWith('~/')) {
		filePath = filePath.replace('~/', knownFolders.currentApp().path + '/');
	}
	if (filePath.startsWith('file://')) {
		filePath = filePath.replace('file://', '');
	}
	return filePath;
}

export function looksLikePath(source: string): boolean {
	return source.indexOf('/') >= 0 || source.indexOf('file:') === 0 || source.indexOf('~') === 0;
}

const BASE64_PATTERN = /^[A-Za-z0-9+/\s]{16,}={0,2}$/;

/** Whether a decodeAudioData string is base64 rather than a path; base64 has '/' too, so it is checked first. */
export function isBase64Source(source: string): boolean {
	return source.startsWith('data:') || BASE64_PATTERN.test(source) || !looksLikePath(source);
}

/** The base64 after a `data:` URL's comma, or the string itself. */
export function base64Payload(source: string): string {
	if (!source.startsWith('data:')) return source;
	const comma = source.indexOf(',');
	return comma >= 0 ? source.substring(comma + 1) : source;
}

export type LatencyHint = 'interactive' | 'balanced' | 'playback' | number;

export interface AudioContextOptions {
	sampleRate?: number;
	latencyHint?: LatencyHint;
}

export interface AudioBufferCopyOptions {
	startInChannel?: number;
	byteOffset?: number;
}

const LATENCY_HINT_SECONDS = {
	interactive: 0.005,
	balanced: 0.012,
	playback: 0.025,
} as const;

export function resolveLatencyHint(hint: LatencyHint | undefined): number {
	if (hint == null) return 0;
	if (typeof hint === 'number') return Math.max(0, hint);
	return LATENCY_HINT_SECONDS[hint] ?? LATENCY_HINT_SECONDS.balanced;
}

export interface PannerOptions {
	positionX?: number;
	positionY?: number;
	positionZ?: number;
	orientationX?: number;
	orientationY?: number;
	orientationZ?: number;
	pan?: number;
	distanceModel?: DistanceModelType | number;
	panningModel?: PanningModelType | number;
	refDistance?: number;
	maxDistance?: number;
	rolloffFactor?: number;
	coneInnerAngle?: number;
	coneOuterAngle?: number;
	coneOuterGain?: number;
}

export interface ResolvedPannerOptions {
	positionX: number;
	positionY: number;
	positionZ: number;
	orientationX: number;
	orientationY: number;
	orientationZ: number;
	pan: number;
	distanceModel: number;
	panningModel: number;
	refDistance: number;
	maxDistance: number;
	rolloffFactor: number;
	coneInnerAngle: number;
	coneOuterAngle: number;
	coneOuterGain: number;
}

export function resolvePannerOptions(o: PannerOptions = {}): ResolvedPannerOptions {
	return {
		positionX: typeof o.positionX === 'number' ? o.positionX : 0,
		positionY: typeof o.positionY === 'number' ? o.positionY : 0,
		positionZ: typeof o.positionZ === 'number' ? o.positionZ : 0,
		orientationX: typeof o.orientationX === 'number' ? o.orientationX : 1.0,
		orientationY: typeof o.orientationY === 'number' ? o.orientationY : 0.0,
		orientationZ: typeof o.orientationZ === 'number' ? o.orientationZ : 0.0,
		pan: typeof o.pan === 'number' ? o.pan : 0.0,
		distanceModel: distanceModelToNumber(o.distanceModel ?? 'inverse'),
		panningModel: panningModelToNumber(o.panningModel ?? 'equalpower'),
		refDistance: typeof o.refDistance === 'number' ? o.refDistance : 1.0,
		maxDistance: typeof o.maxDistance === 'number' ? o.maxDistance : 10000.0,
		rolloffFactor: typeof o.rolloffFactor === 'number' ? o.rolloffFactor : 1.0,
		coneInnerAngle: typeof o.coneInnerAngle === 'number' ? o.coneInnerAngle : 360.0,
		coneOuterAngle: typeof o.coneOuterAngle === 'number' ? o.coneOuterAngle : 360.0,
		coneOuterGain: typeof o.coneOuterGain === 'number' ? o.coneOuterGain : 0.0,
	};
}

export interface StereoPannerOptions {
	pan?: number;
}
export interface ConstantSourceOptions {
	offset?: number;
}
export interface DelayOptions {
	delayTime?: number;
	maxDelayTime?: number;
}
export interface AnalyserOptions {
	fftSize?: number;
	smoothingTimeConstant?: number;
	minDecibels?: number;
	maxDecibels?: number;
}
export interface WaveShaperOptions {
	curve?: Float32Array | number[] | null;
	oversample?: 'none' | '2x' | '4x';
}
export interface IIRFilterOptions {
	feedforward: number[];
	feedback: number[];
}
export interface ConvolverOptions {
	buffer?: any;
	disableNormalization?: boolean;
}

/** ConvolverOptions per the spec: normalize is set before the buffer, which it scales. */
export function applyConvolverOptions(node: { normalize: boolean; buffer: any }, options: ConvolverOptions = {}) {
	node.normalize = !options.disableNormalization;
	if (options.buffer != null) node.buffer = options.buffer;
}

export interface AudioNodeChannelOptions {
	channelCount?: number;
	channelCountMode?: 'max' | 'clamped-max' | 'explicit';
	channelInterpretation?: 'speakers' | 'discrete';
}

/** A node kind's limits on channelCount, channelCountMode and channelInterpretation. */
export interface ChannelRule {
	maxCount?: number;
	fixedCount?: number;
	noMax?: boolean;
	fixedMode?: string;
	fixedInterpretation?: string;
	/** The error a disallowed value raises. */
	error?: 'NotSupportedError' | 'InvalidStateError' | 'IndexSizeError';
}

export const CHANNEL_RULES: Record<string, ChannelRule> = {
	PannerNode: { maxCount: 2, noMax: true },
	StereoPannerNode: { maxCount: 2, noMax: true },
	ConvolverNode: { maxCount: 2, noMax: true },
	DynamicsCompressorNode: { maxCount: 2, noMax: true },
	ChannelSplitterNode: { fixedMode: 'explicit', fixedInterpretation: 'discrete', error: 'InvalidStateError' },
	ChannelMergerNode: { fixedCount: 1, fixedMode: 'explicit', error: 'InvalidStateError' },
};

/** Throws the spec's error for a channel setting `rule` disallows; `name` is the DOMException name helper. */
export function checkChannelSetting(rule: ChannelRule | undefined, prop: 'channelCount' | 'channelCountMode' | 'channelInterpretation', value: any, current: number, makeError: (name: string, message: string) => Error) {
	if (prop === 'channelCount') {
		if (!(value >= 1 && value <= 32)) throw makeError('NotSupportedError', `channelCount ${value} is out of range`);
		if (rule?.fixedCount != null && value !== rule.fixedCount) throw makeError(rule.error ?? 'InvalidStateError', `channelCount must be ${rule.fixedCount}`);
		if (rule?.fixedMode && rule.fixedInterpretation && value !== current) throw makeError(rule.error ?? 'InvalidStateError', 'channelCount cannot change');
		if (rule?.maxCount != null && value > rule.maxCount) throw makeError('NotSupportedError', `channelCount ${value} is above ${rule.maxCount}`);
	} else if (prop === 'channelCountMode') {
		if (rule?.fixedMode && value !== rule.fixedMode) throw makeError(rule.error ?? 'InvalidStateError', `channelCountMode must be '${rule.fixedMode}'`);
		if (rule?.noMax && value === 'max') throw makeError('NotSupportedError', "channelCountMode cannot be 'max'");
	} else if (rule?.fixedInterpretation && value !== rule.fixedInterpretation) {
		throw makeError(rule.error ?? 'InvalidStateError', `channelInterpretation must be '${rule.fixedInterpretation}'`);
	}
}
export interface DynamicsCompressorOptions {
	threshold?: number;
	knee?: number;
	ratio?: number;
	attack?: number;
	release?: number;
}
export interface ChannelSplitterOptions {
	numberOfOutputs?: number;
}
export interface ChannelMergerOptions {
	numberOfInputs?: number;
}
export interface PeriodicWaveOptions {
	real?: Float32Array | number[];
	imag?: Float32Array | number[];
	disableNormalization?: boolean;
}

export interface AudioParamHooks {
	nativeSet(value: number): void;
	nativeScheduleSet(value: number, time: number): void;
	nativeScheduleLinearRamp(value: number, time: number): void;
	nativeCancel(time: number): void;
	nativeScheduleExpRamp?(value: number, time: number): void;
	nativeScheduleTarget?(value: number, startTime: number, timeConstant: number): void;
	nativeScheduleCurve?(values: Float32Array, startTime: number, duration: number): void;
	nativeGetValue?(): number;
	/** The value automation and connected audio give at the current time. */
	nativeComputedValue?(): number;
	nativeSetAutomationRate?(rate: string): void;
	nativeCancelAndHold(heldValue: number, time: number): void;
}

export function makeStubParamHooks(): AudioParamHooks {
	let current = 0;
	return {
		nativeSet(v) {
			current = v;
		},
		nativeScheduleSet(v) {
			current = v;
		},
		nativeScheduleLinearRamp(v) {
			current = v;
		},
		nativeCancel() {},
		nativeCancelAndHold(v) {
			current = v;
		},
		nativeGetValue() {
			return current;
		},
		nativeSetAutomationRate() {},
	};
}

function checkTime(method: string, time: number) {
	if (typeof time === 'number' && time < 0) throw new RangeError(`AudioParam.${method}: time must be >= 0`);
}

export class AudioParamBase {
	private readonly hooks: AudioParamHooks;
	private _cachedValue: number;
	private _automationRate: string = 'a-rate';

	constructor(hooks: AudioParamHooks, initialValue = 0) {
		this.hooks = hooks;
		this._cachedValue = initialValue;
	}

	get value(): number {
		if (this.hooks.nativeComputedValue) {
			const v = this.hooks.nativeComputedValue();
			if (Number.isFinite(v)) return v;
		}
		return this._cachedValue;
	}

	set value(v: number) {
		const nv = +v;
		if (nv === this._cachedValue && !this.hooks.nativeComputedValue) return;
		this._cachedValue = nv;
		this.hooks.nativeSet(nv);
	}

	protected _syncFromNative() {
		if (this.hooks.nativeGetValue) {
			const v = this.hooks.nativeGetValue();
			if (Number.isFinite(v)) this._cachedValue = v;
		}
	}

	get automationRate(): string {
		return this._automationRate;
	}

	set automationRate(v: string) {
		this._automationRate = v;
		this.hooks.nativeSetAutomationRate?.(v);
	}

	setValueAtTime(value: number, time: number = 0): AudioParamBase {
		checkTime('setValueAtTime', time);
		const nv = +value;
		this._cachedValue = nv;
		this.hooks.nativeScheduleSet(nv, time || 0);
		return this;
	}

	linearRampToValueAtTime(value: number, time: number): AudioParamBase {
		checkTime('linearRampToValueAtTime', time);
		const nv = +value;
		this._cachedValue = nv;
		this.hooks.nativeScheduleLinearRamp(nv, time);
		return this;
	}

	exponentialRampToValueAtTime(value: number, time: number): AudioParamBase {
		checkTime('exponentialRampToValueAtTime', time);
		const nv = +value;
		if (nv === 0) throw new RangeError('exponentialRampToValueAtTime: value must not be 0');
		this._cachedValue = nv;
		if (this.hooks.nativeScheduleExpRamp) {
			this.hooks.nativeScheduleExpRamp(nv, time);
		} else {
			this.hooks.nativeScheduleLinearRamp(nv, time);
		}
		return this;
	}

	setTargetAtTime(target: number, startTime: number, timeConstant: number): AudioParamBase {
		checkTime('setTargetAtTime', startTime);
		const nv = +target;
		if (timeConstant < 0) throw new RangeError('setTargetAtTime: timeConstant must be >= 0');
		this._cachedValue = nv;
		if (this.hooks.nativeScheduleTarget) {
			this.hooks.nativeScheduleTarget(nv, startTime, timeConstant);
		} else {
			const end = startTime + Math.max(0.001, timeConstant * 5);
			this.hooks.nativeScheduleLinearRamp(nv, end);
		}
		return this;
	}

	setValueCurveAtTime(values: Float32Array | number[], startTime: number, duration: number): AudioParamBase {
		if (!values || (values as { length: number }).length < 2) {
			throw new RangeError('setValueCurveAtTime: values must have length >= 2');
		}
		checkTime('setValueCurveAtTime', startTime);
		if (!(duration > 0)) throw new RangeError('setValueCurveAtTime: duration must be > 0');
		const f32 = values instanceof Float32Array ? values : Float32Array.from(values);
		this._cachedValue = f32[f32.length - 1];
		if (this.hooks.nativeScheduleCurve) {
			this.hooks.nativeScheduleCurve(f32, startTime, duration);
			return this;
		}

		const n = f32.length;
		const step = duration / (n - 1);
		this.hooks.nativeScheduleSet(f32[0], startTime);
		for (let i = 1; i < n; i++) {
			this.hooks.nativeScheduleLinearRamp(f32[i], startTime + step * i);
		}
		return this;
	}

	cancelScheduledValues(time: number): AudioParamBase {
		checkTime('cancelScheduledValues', time);
		this.hooks.nativeCancel(time || 0);
		return this;
	}

	cancelAndHoldAtTime(time: number): AudioParamBase {
		checkTime('cancelAndHoldAtTime', time);
		const t = time || 0;
		const held = this._cachedValue;
		this.hooks.nativeCancelAndHold(held, t);
		return this;
	}
}

export class AudioListenerBase {
	protected [context_]: BaseAudioContext;
	protected _positionX: AudioParamBase | null = null;
	protected _positionY: AudioParamBase | null = null;
	protected _positionZ: AudioParamBase | null = null;
	protected _forwardX: AudioParamBase | null = null;
	protected _forwardY: AudioParamBase | null = null;
	protected _forwardZ: AudioParamBase | null = null;
	protected _upX: AudioParamBase | null = null;
	protected _upY: AudioParamBase | null = null;
	protected _upZ: AudioParamBase | null = null;

	constructor(context: BaseAudioContext) {
		if (!(context instanceof BaseAudioContext)) throw new TypeError('AudioListener constructor: invalid BaseAudioContext');
		this[context_] = context;
	}

	get positionX() {
		return this._positionX!;
	}
	get positionY() {
		return this._positionY!;
	}
	get positionZ() {
		return this._positionZ!;
	}

	get forwardX() {
		return this._forwardX!;
	}
	get forwardY() {
		return this._forwardY!;
	}
	get forwardZ() {
		return this._forwardZ!;
	}

	get upX() {
		return this._upX!;
	}
	get upY() {
		return this._upY!;
	}
	get upZ() {
		return this._upZ!;
	}

	setPosition(x: number, y: number, z: number) {
		const nx = +x;
		const ny = +y;
		const nz = +z;
		this.positionX.value = nx;
		this.positionY.value = ny;
		this.positionZ.value = nz;
	}

	setOrientation(forwardX: number, forwardY: number, forwardZ: number, upX?: number, upY?: number, upZ?: number) {
		const fx = +forwardX;
		const fy = +forwardY;
		const fz = +forwardZ;
		const ux = typeof upX === 'number' ? +upX : 0;
		const uy = typeof upY === 'number' ? +upY : 1;
		const uz = typeof upZ === 'number' ? +upZ : 0;
		this.forwardX.value = fx;
		this.forwardY.value = fy;
		this.forwardZ.value = fz;
		this.upX.value = ux;
		this.upY.value = uy;
		this.upZ.value = uz;
	}
}

export type DistanceModelType = 'linear' | 'inverse' | 'exponential';
export type PanningModelType = 'equalpower' | 'HRTF';

const DISTANCE_MODEL_NAMES: DistanceModelType[] = ['inverse', 'linear', 'exponential'];
const PANNING_MODEL_NAMES: PanningModelType[] = ['equalpower', 'HRTF'];

export function distanceModelToNumber(value: DistanceModelType | number | null | undefined): number {
	if (typeof value === 'number') return value;
	if (typeof value !== 'string') return 0;
	const i = DISTANCE_MODEL_NAMES.indexOf(value.toLowerCase() as DistanceModelType);
	return i === -1 ? 0 : i;
}

export function distanceModelFromNumber(value: number): DistanceModelType {
	return DISTANCE_MODEL_NAMES[value | 0] ?? 'inverse';
}

export function panningModelToNumber(value: PanningModelType | number | null | undefined): number {
	if (typeof value === 'number') return value;
	if (typeof value !== 'string') return 0;
	const normalized = value.toLowerCase();
	if (normalized === 'equalpower') return 0;
	if (normalized === 'hrtf') return 1;
	return 0;
}

export function panningModelFromNumber(value: number): PanningModelType {
	return PANNING_MODEL_NAMES[value | 0] ?? 'equalpower';
}

export interface MediaElementTapProvider {
	attachAudioContextTap?(contextNative: any): any;
	detachAudioContextTap?(): void;
}

export interface MediaElementLike extends MediaElementTapProvider {
	src?: string;
	currentTime?: number;
	loop?: boolean;
	volume?: number;
	play?(): Promise<void> | void;
	pause?(): void;
	addEventListener?(type: string, cb: Function, opts?: any): void;
	removeEventListener?(type: string, cb: Function, opts?: any): void;
	[k: string]: any;
}

// The element keeps its source node, which is what plays it, as nothing else may refer to that.
const usedMediaElements = new WeakMap<MediaElementLike, object>();

export function resolveNativePlayer(mediaElement: MediaElementLike): any {
	const m = mediaElement as any;
	return m?.helper?.player ?? m?.player ?? m?._player ?? m?._audio ?? null;
}

export function assertMediaElementUsable(context: BaseAudioContext, mediaElement: MediaElementLike): void {
	if (!(context instanceof BaseAudioContext)) {
		throw new TypeError('MediaElementAudioSourceNode: invalid context');
	}
	if (!mediaElement || (typeof mediaElement.play !== 'function' && typeof mediaElement.src !== 'string')) {
		throw new TypeError('MediaElementAudioSourceNode: requires a media element with `src` and `play()`');
	}
	if (usedMediaElements.has(mediaElement)) {
		if (typeof DOMException !== 'undefined') {
			throw new DOMException('The media element has already been connected to an AudioContext', 'InvalidStateError');
		}
		throw new Error('The media element has already been connected to an AudioContext');
	}
}

export function markMediaElementUsed(mediaElement: MediaElementLike, source: object): void {
	try {
		usedMediaElements.set(mediaElement, source);
	} catch (e) {}
}

export function unmarkMediaElementUsed(mediaElement: MediaElementLike): void {
	try {
		usedMediaElements.delete(mediaElement);
	} catch (e) {}
}

export function throwInvalidMediaElement(): never {
	if (typeof DOMException !== 'undefined') {
		throw new DOMException('Failed to attach a native source for the media element', 'InvalidStateError');
	}
	throw new Error('Failed to attach a native source for the media element');
}
