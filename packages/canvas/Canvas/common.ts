import { CSSType, View, Property, booleanConverter, Screen, ContainerView, Utils } from '@nativescript/core';
import type { CanvasRenderingContext } from '../common';
import { CANVAS_VIEW, dataUrlToBlob, encodeOptions, isPercentLength, removeItemFromArray } from './utils';
import { OffscreenCanvas } from '../OffscreenCanvas';
import { exitFullscreen, fullscreenElement, fullscreenEnabled, requestFullscreen } from './fullscreen';
import { keyCodeOf, keyLocationOf } from './keyCodes';
import { createDrawableController, DrawableController, ElementImage, ElementSource, elementImageSource, isDrawable, mat4 } from './drawable';

export { ElementImage } from './drawable';

export interface ICanvasBase {
	/** @deprecated The canvas is usable as soon as it exists; call getContext() directly. */
	on(eventName: 'ready', callback: (data: any) => void, thisArg?: any): void;
}

interface EventOptions {
	bubbles?: boolean;
	cancelable?: boolean;
	composed?: boolean;
	target?: any;
	preventDefault?: () => void;
	stopPropagation?: () => void;
}

export class DOMRectReadOnly {
	readonly bottom: number;
	readonly height: number;
	readonly left: number;
	readonly right: number;
	readonly top: number;
	readonly width: number;
	readonly x: number;
	readonly y: number;

	constructor(x: number, y: number, width: number, height: number, top?: number, right?: number, bottom?: number, left?: number) {
		this.x = x;
		this.y = y;
		this.width = width;
		this.height = height;
		this.left = left ?? x;
		this.top = top ?? y;
		this.right = right ?? x + width;
		this.bottom = bottom ?? y + height;
	}
}

export class DOMRect extends DOMRectReadOnly {
	constructor(x: number, y: number, width: number, height: number, top?: number, right?: number, bottom?: number, left?: number) {
		super(x, y, width, height, top, right, bottom, left);
	}
}

export class Event {
	readonly type: string;
	readonly bubbles: boolean = false;
	readonly cancelable: boolean = false;
	readonly composed: boolean = false;
	readonly timeStamp: number;
	readonly target: any;
	defaultPrevented: boolean = false;

	private _preventDefault?: () => void;
	private _stopPropagation?: () => void;

	constructor(type: string, options: EventOptions) {
		this.type = type;
		this.bubbles = options?.bubbles ?? false;
		this.cancelable = options?.cancelable ?? false;
		this.composed = options?.composed ?? false;
		this.target = options?.target ?? null;
		this._preventDefault = options?.preventDefault;
		this._stopPropagation = options?.stopPropagation;
	}

	preventDefault() {
		if (this.cancelable || this._preventDefault) {
			this.defaultPrevented = true;
		}
		this._preventDefault?.();
	}

	stopPropagation() {
		this._stopPropagation?.();
	}
}

export class CustomEvent extends Event {
	detail: any;

	constructor(type: string, options?: EventOptions & { detail?: any }) {
		super(type, options);
		this.detail = options?.detail ?? null;
	}
}

export class CanvasPaintEvent extends Event {
	readonly changedElements: ReadonlyArray<View>;
	/** For Observable listeners. */
	readonly eventName: string;
	readonly object: any;

	constructor(type: string, options?: EventOptions & { changedElements?: View[] }) {
		super(type, options);
		this.changedElements = Object.freeze([...(options?.changedElements ?? [])]);
		this.eventName = type;
		this.object = options?.target ?? null;
	}
}

export class ElementGeometryUpdateEvent extends Event {
	readonly elements: ReadonlyArray<View>;
	readonly eventName: string;
	readonly object: any;

	constructor(type: string, options?: EventOptions & { elements?: View[] }) {
		super(type, options);
		this.elements = Object.freeze([...(options?.elements ?? [])]);
		this.eventName = type;
		this.object = options?.target ?? null;
	}
}

interface UIEventOptions extends EventOptions {
	detail?: number;
	view?: any;
	sourceCapabilities?: any;
}

export class UIEvent extends Event {
	readonly detail: number;
	readonly view: any;
	readonly sourceCapabilities?: any;

	constructor(type: 'load' | 'unload' | 'abort' | 'error' | 'select', options?: UIEventOptions) {
		super(type, options);
		this.detail = options?.detail ?? 0;
		this.view = options?.view ?? null;
		this.sourceCapabilities = options.sourceCapabilities ?? {};
	}
}

interface MouseEventOptions extends UIEventOptions {
	screenX?: number;
	screenY?: number;
	clientX?: number;
	clientY?: number;
	ctrlKey?: boolean;
	shiftKey?: boolean;
	altKey?: boolean;
	metaKey?: boolean;
	button?: number;
	buttons?: number;
	relatedTarget?: any;
	region?: any;
	movementX?: number;
	movementY?: number;
	pageX?: number;
	pageY?: number;
}

export class MouseEvent extends UIEvent {
	readonly screenX: number;
	readonly screenY: number;
	readonly clientX: number;
	readonly clientY: number;
	readonly ctrlKey: boolean;
	readonly shiftKey: boolean;
	readonly altKey: boolean;
	readonly metaKey: boolean;
	readonly button: number;
	readonly buttons: number;
	readonly relatedTarget: any;
	readonly region: any;
	readonly movementX: number;
	readonly movementY: number;
	readonly pageX: number;
	readonly pageY: number;

	constructor(type: 'click' | 'auxclick' | 'contextmenu' | 'dblclick' | 'wheel' | 'mousedown' | 'mouseenter' | 'mouseleave' | 'mousemove' | 'mouseout' | 'mouseover' | 'mouseup', options?: MouseEventOptions) {
		super(type as any, options);
		this.screenX = options?.screenX ?? 0;
		this.screenY = options?.screenY ?? 0;
		this.clientX = options?.clientX ?? 0;
		this.clientY = options?.clientY ?? 0;
		this.ctrlKey = options?.ctrlKey ?? false;
		this.shiftKey = options?.shiftKey ?? false;
		this.altKey = options?.altKey ?? false;
		this.metaKey = options?.metaKey ?? false;
		this.button = options?.button ?? 0;
		this.buttons = options?.buttons ?? 0;
		this.relatedTarget = options?.relatedTarget ?? null;
		this.region = options?.region ?? null;
		this.movementX = options?.movementX ?? 0;
		this.movementY = options?.movementY ?? 0;
		this.pageX = options?.pageX ?? 0;
		this.pageY = options?.pageY ?? 0;
	}
}

interface PointerEventOptions extends MouseEventOptions {
	pointerId?: number;
	width?: number;
	height?: number;
	pressure?: number;
	tangentialPressure?: number;
	pointerType?: 'mouse' | 'touch' | 'pen';
	tiltX?: number;
	tiltY?: number;
	twist?: number;
	isPrimary?: boolean;
}

export class PointerEvent extends MouseEvent {
	readonly type: string;
	readonly pointerType: string;
	readonly pointerId: number;
	readonly width: number;
	readonly height: number;
	readonly pressure: number;
	readonly tangentialPressure: number;
	readonly tiltX?: number;
	readonly tiltY?: number;
	readonly twist?: number;
	readonly isPrimary?: boolean;

	constructor(type: 'click' | 'auxclick' | 'contextmenu' | 'pointerover' | 'pointerenter' | 'pointerdown' | 'pointermove' | 'pointerrawupdate' | 'pointerup' | 'pointercancel' | 'pointerout' | 'pointerleave' | 'gotpointercapture' | 'lostpointercapture', options?: PointerEventOptions) {
		super(type as any, options);
		this.pointerType = options?.pointerType ?? '';
		this.type = type;
		this.pointerId = options?.pointerId ?? 0;
		this.width = options?.width ?? 1;
		this.height = options?.height ?? 1;
		this.pressure = options?.pressure ?? 0;
		this.tangentialPressure = options?.tangentialPressure ?? 0;
		this.tiltX = options?.tiltX ?? 0;
		this.tiltY = options?.tiltY ?? 0;
		this.twist = options?.twist ?? 0;
		this.isPrimary = options?.isPrimary ?? false;
	}
}

interface TouchOptions {
	identifier: number;
	target: any;
	clientX?: number;
	clientY?: number;
	screenX?: number;
	screenY?: number;
	pageX?: number;
	pageY?: number;
	radiusX?: number;
	radiusY?: number;
	rotationAngle?: number;
	force?: number;
}

export class Touch {
	readonly identifier: number;
	readonly target: any;
	readonly clientX: number;
	readonly clientY: number;
	readonly screenX: number;
	readonly screenY: number;
	readonly pageX: number;
	readonly pageY: number;
	readonly radiusX: number;
	readonly radiusY: number;
	readonly rotationAngle: number;
	readonly force: number;

	constructor(options: TouchOptions) {
		this.identifier = options.identifier;
		this.target = options.target;
		this.clientX = options?.clientX ?? 0;
		this.clientY = options?.clientY ?? 0;
		this.screenX = options?.screenX ?? 0;
		this.screenY = options?.screenY ?? 0;
		this.pageX = options?.pageX ?? 0;
		this.pageY = options?.pageY ?? 0;
		this.radiusX = options?.radiusX ?? 0;
		this.radiusY = options?.radiusY ?? 0;
		this.rotationAngle = options?.rotationAngle ?? 0;
		this.force = options?.force ?? 0;
	}

	preventDefault() {}

	stopPropagation() {}
}

export class TouchList extends Array {
	static fromList(list: Touch[]): TouchList {
		const ret = new TouchList();
		ret.splice(0, 0, ...list);
		return ret;
	}

	static empty() {
		return new TouchList();
	}

	item(index: number): Touch {
		return this[index];
	}
}

interface TouchEventOptions extends UIEventOptions {
	touches?: TouchList;
	targetTouches?: TouchList;
	changedTouches?: Touch[];
	ctrlKey?: boolean;
	shiftKey?: boolean;
	altKey?: boolean;
	metaKey?: boolean;
}

export class TouchEvent extends UIEvent {
	readonly touches: TouchList;
	readonly targetTouches: TouchList;
	readonly changedTouches: Touch[];
	readonly ctrlKey: boolean;
	readonly shiftKey: boolean;
	readonly altKey: boolean;
	readonly metaKey: boolean;

	constructor(type: 'touchstart' | 'touchend' | 'touchmove' | 'touchcancel', options?: TouchEventOptions) {
		super(type as any, options);
		this.touches = options?.touches ?? TouchList.empty();
		this.targetTouches = options?.touches ?? TouchList.empty();
		this.changedTouches = options?.changedTouches ?? [];
		this.altKey = options?.altKey ?? false;
		this.metaKey = options?.metaKey ?? false;
		this.ctrlKey = options?.ctrlKey ?? false;
		this.shiftKey = options?.shiftKey ?? false;
	}
}

interface WheelEventOptions extends MouseEventOptions {
	deltaX?: number;
	deltaY?: number;
	deltaZ?: number;
	deltaMode?: number;
}

export class WheelEvent extends MouseEvent {
	static readonly DOM_DELTA_PIXEL = 0;
	static readonly DOM_DELTA_LINE = 1;
	static readonly DOM_DELTA_PAGE = 2;

	readonly DOM_DELTA_PIXEL = 0;
	readonly DOM_DELTA_LINE = 1;
	readonly DOM_DELTA_PAGE = 2;

	readonly deltaX?: number;
	readonly deltaY?: number;
	readonly deltaZ?: number;
	readonly deltaMode?: number;

	constructor(type: 'wheel', options?: WheelEventOptions) {
		super('wheel', options);
		this.deltaX = options?.deltaX ?? 0;
		this.deltaY = options?.deltaY ?? 0;
		this.deltaZ = options?.deltaZ ?? 0;
		this.deltaMode = options?.deltaMode ?? 0;
	}
}

interface KeyboardEventOptions extends UIEventOptions {
	key?: string;
	code?: string;
	repeat?: boolean;
	shiftKey?: boolean;
	ctrlKey?: boolean;
	altKey?: boolean;
	metaKey?: boolean;
}

/**
 * Minimal DOM KeyboardEvent. Fed by physical/remote keys on platforms that have them
 * (tvOS: Siri Remote select/menu/play-pause and the directional presses map to DOM key names).
 */
export class KeyboardEvent extends UIEvent {
	readonly key: string;
	readonly code: string;
	readonly repeat: boolean;
	readonly shiftKey: boolean;
	readonly ctrlKey: boolean;
	readonly altKey: boolean;
	readonly metaKey: boolean;
	readonly keyCode: number;
	readonly which: number;
	readonly location: number;

	constructor(type: 'keydown' | 'keyup', options?: KeyboardEventOptions) {
		super(type as any, options);
		this.key = options?.key ?? '';
		this.code = options?.code ?? '';
		this.keyCode = this.which = keyCodeOf(this.key, this.code);
		this.location = keyLocationOf(this.code);
		this.repeat = options?.repeat ?? false;
		this.shiftKey = options?.shiftKey ?? false;
		this.ctrlKey = options?.ctrlKey ?? false;
		this.altKey = options?.altKey ?? false;
		this.metaKey = options?.metaKey ?? false;
	}

	getModifierState(modifier: string): boolean {
		switch (modifier) {
			case 'Shift':
				return this.shiftKey;
			case 'Control':
				return this.ctrlKey;
			case 'Alt':
				return this.altKey;
			case 'Meta':
				return this.metaKey;
			default:
				return false;
		}
	}
}

/** A key as a host reports it (`event: 'key'`). */
export interface HostKey {
	phase: 'down' | 'up';
	key: string;
	code: string;
	repeat?: boolean;
	shiftKey?: boolean;
	ctrlKey?: boolean;
	altKey?: boolean;
	metaKey?: boolean;
}

function keyboardEvent(data: HostKey, options: EventOptions) {
	// Hosts differ on whether a modifier counts for its own key; on the web it does, until it is up.
	const held = (name: string, flag?: boolean) => (data.key === name ? data.phase === 'down' : !!flag);
	return new KeyboardEvent(data.phase === 'up' ? 'keyup' : 'keydown', {
		...options,
		key: data.key,
		code: data.code,
		repeat: !!data.repeat,
		shiftKey: held('Shift', data.shiftKey),
		ctrlKey: held('Control', data.ctrlKey),
		altKey: held('Alt', data.altKey),
		metaKey: held('Meta', data.metaKey),
		cancelable: true,
	});
}

/**
 * A key the window got, raised as a browser bubbles it: on `canvas` (the focused one, if any),
 * then `document`, then `window`. Returns whether a listener called preventDefault().
 * @internal
 */
export function dispatchWindowKey(data: HostKey, canvas?: CanvasBase | null): boolean {
	const g = global as any;
	if (data.phase === 'down' && data.key === 'Escape' && fullscreenElement()) {
		exitFullscreen();
		return true;
	}
	let defaultPrevented = false;
	let stopped = false;
	const event = keyboardEvent(data, {
		bubbles: true,
		target: canvas ? (canvas.__target ?? canvas) : (g.document?.body ?? null),
		preventDefault: () => {
			defaultPrevented = true;
		},
		stopPropagation: () => {
			stopped = true;
		},
	});
	try {
		canvas?._raiseKey(event);
		for (const node of [g.document, g.window]) {
			if (stopped) {
				break;
			}
			if (typeof node?.dispatchEvent === 'function') {
				node.dispatchEvent(event);
			}
		}
	} catch (error) {
		console.error(error);
	}
	return defaultPrevented;
}

/** Touches wander this far, in CSS pixels, and are still a tap. */
const TAP_SLOP = 15;
const LONG_PRESS_MS = 500;
const DOUBLE_CLICK_MS = 500;
const DOUBLE_CLICK_SLOP = 24;

let focusedCanvas: WeakRef<CanvasBase> | null = null;

/** The canvas keys go to on hosts without their own keyboard focus for it: the last one pressed or focused. */
export function keyboardCanvas(): CanvasBase | null {
	const canvas = focusedCanvas?.deref();
	return canvas?.isLoaded ? canvas : null;
}

let pointerLockCanvas: CanvasBase | null = null;

function firePointerLockEvent(type: 'pointerlockchange' | 'pointerlockerror', canvas: CanvasBase) {
	const g = global as any;
	const event = new Event(type, { bubbles: true, target: g.document ?? null });
	try {
		if (typeof g.document?.dispatchEvent === 'function') {
			g.document.dispatchEvent(event);
		}
		// Listeners added through the canvas' ownerDocument.
		canvas.notify(Object.create(event, { eventName: { value: type }, object: { value: canvas, writable: true } }));
	} catch (error) {
		console.error(error);
	}
}

class Rectangle {
	top: number;
	left: number;
	width: number;
	height: number;

	constructor(top: number, left: number, width: number, height: number) {
		this.top = top;
		this.left = left;
		// check name of fields!
		this.width = width;
		this.height = height;
	}
}

export const ignoreTouchEventsProperty = new Property<CanvasBase, boolean>({
	name: 'ignoreTouchEvents',
	defaultValue: false,
	valueConverter: booleanConverter,
});

export const doc = {
	defaultView: {
		getComputedStyle: function () {
			return null;
		},
	},
};

function clampToSpec(size: number, spec: number) {
	return Utils.layout.getMeasureSpecMode(spec) === Utils.layout.AT_MOST ? Math.min(size, Utils.layout.getMeasureSpecSize(spec)) : size;
}

/** Core hands a CSS length to setNative as a bare number in dip; `canvas.width`/`height` take pixels. */
export function fromCssLength(value: any) {
	return typeof value === 'number' ? { value, unit: 'dip' } : value;
}

export function lengthToDevicePixels(value: any, parent: any, isWidth: boolean): number {
	if (value === undefined || value === null) {
		return NaN;
	}
	const scale = Screen.mainScreen.scale;

	function findAncestorDip(node: any): number | undefined {
		let cur = node;
		while (cur) {
			if (isWidth) {
				if (typeof cur.clientWidth === 'number' && cur.clientWidth > 0) {
					return cur.clientWidth * scale;
				}
			} else {
				if (typeof cur.clientHeight === 'number' && cur.clientHeight > 0) {
					return cur.clientHeight * scale;
				}
			}

			if (typeof cur.getMeasuredWidth === 'function' && typeof cur.getMeasuredHeight === 'function') {
				const measured = isWidth ? cur.getMeasuredWidth() : cur.getMeasuredHeight();
				if (measured > 0) {
					return measured;
				}
			}

			cur = cur.parent;
		}

		return undefined;
	}

	function resolvePercentLength(percentValue: number): number {
		const percent = percentValue > 1 ? percentValue / 100 : percentValue;
		let parentPx;
		if (parent) {
			if (isWidth && typeof parent.clientWidth === 'number') {
				parentPx = parent.clientWidth * scale;
			} else if (!isWidth && typeof parent.clientHeight === 'number') {
				parentPx = parent.clientHeight * scale;
			} else if (typeof parent.getMeasuredWidth === 'function' && typeof parent.getMeasuredHeight === 'function') {
				parentPx = isWidth ? parent.getMeasuredWidth() : parent.getMeasuredHeight();
			} else if (parent.nativeView) {
				const nativeSize = isWidth ? parent.nativeView.getWidth?.() : parent.nativeView.getHeight?.();
				if (typeof nativeSize === 'number' && nativeSize > 0) {
					parentPx = nativeSize;
				}
			}
		}

		if (!parentPx) {
			parentPx = findAncestorDip(parent);
		}

		if (!parentPx || parentPx === 0) {
			parentPx = isWidth ? Screen.mainScreen.widthPixels : Screen.mainScreen.heightPixels;
		}

		return Math.floor(parentPx * percent);
	}

	if (typeof value === 'object') {
		const unit = value.unit;
		const v = Number(value.value ?? 0);
		if (unit === '%') {
			return resolvePercentLength(v);
		} else if (unit === 'px') {
			return Math.floor(v);
		} else {
			return Math.floor(v * scale);
		}
	}

	if (typeof value === 'string') {
		const s = value.trim();
		if (s.endsWith('%')) {
			const parsed = parseFloat(s);
			return resolvePercentLength(parsed > 1 ? parsed / 100 : parsed);
		} else {
			const parsed = parseFloat(s);
			if (Number.isNaN(parsed)) {
				return NaN;
			}
			if (s.endsWith('px')) {
				return Math.floor(parsed);
			}
			return Math.floor(parsed * scale);
		}
	}

	if (typeof value === 'number') {
		return Math.floor(value);
	}

	return NaN;
}

let warnedReady = false;

type PointerType = 'mouse' | 'pen' | 'touch';

/**
 * A pointer as a host reports it to `_handleEvents`. Touch-only hosts leave out `pointerType`
 * (touch) and the buttons; a move with `buttons: 0` is a hovering mouse or pen.
 */
interface HostPointer {
	ptrId: number;
	x: number;
	y: number;
	isPrimary?: boolean;
	pointerType?: PointerType;
	/** Web numbering: 0 left (or contact), 1 middle, 2 right. */
	button?: number;
	buttons?: number;
	/** Under pointer lock: the travel, while `x`/`y` stay where the lock began. */
	movementX?: number;
	movementY?: number;
	/** 0 to 1, where the hardware reports it. */
	pressure?: number;
	tiltX?: number;
	tiltY?: number;
	shiftKey?: boolean;
	ctrlKey?: boolean;
	altKey?: boolean;
	metaKey?: boolean;
}

interface HostWheel extends HostPointer {
	deltaX: number;
	deltaY: number;
	deltaMode?: number;
}

/** What every pointer, mouse and wheel event says about where and how. */
function positionInit({ x, y, shiftKey, ctrlKey, altKey, metaKey }: HostPointer) {
	return { clientX: x, clientY: y, screenX: x, screenY: y, pageX: x, pageY: y, shiftKey, ctrlKey, altKey, metaKey };
}

/** Contact that reports no pressure counts as half, as the Pointer Events spec has it. */
function pointerInit(pointer: HostPointer, pressed: boolean) {
	return {
		...positionInit(pointer),
		pointerId: pointer.ptrId,
		pointerType: pointer.pointerType ?? 'touch',
		isPrimary: pointer.isPrimary ?? false,
		pressure: pressed ? pointer.pressure || 0.5 : 0,
		tiltX: pointer.tiltX,
		tiltY: pointer.tiltY,
	};
}

function domError(name: string, message: string) {
	const error: any = new Error(message);
	error.name = name;
	return error;
}

const MIN_ACCELERATED_2D_AREA = 128 * 129;

@CSSType('Canvas')
export abstract class CanvasBase extends ContainerView implements ICanvasBase {
	/** @deprecated The canvas is usable as soon as it exists; call getContext() directly. */
	public static readyEvent = 'ready';
	/** When false, a 2D canvas under 128x129 pixels rasterizes on the CPU. */
	static accelerateSmallCanvases = false;

	ignoreTouchEvents: boolean;
	_isCustom: boolean = false;
	_classList: Set<any>;

	_pointerMoveCallbacks = [];
	_pointerUpCallbacks = [];
	_pointerOutCallbacks = [];
	_pointerLeaveCallbacks = [];
	_pointerOverCallbacks = [];
	_pointerEnterCallbacks = [];
	_pointerDownCallbacks = [];
	_pointerCancelCallbacks = [];

	// For mouse compat because wtf
	_mouseMoveCallbacks = [];
	_mouseUpCallbacks = [];
	_mouseDownCallbacks = [];
	_mouseCancelCallbacks = [];
	_mouseWheelCallbacks = [];
	_keyDownCallbacks = [];
	_keyUpCallbacks = [];

	_touchStartCallbacks = new Array<(arg0: TouchEvent) => void>();
	_touchEndCallbacks = new Array<(arg0: TouchEvent) => void>();
	_touchMoveCallbacks = new Array<(arg0: TouchEvent) => void>();
	_touchCancelCallbacks = new Array<(arg0: TouchEvent) => void>();

	_touches: Touch[] = [];
	_touchesById: Touch[] = [];

	_lastPointerEventById: Map<number, { pointerId: number; x: number; y: number }> = new Map();
	/** Mice and pens over the canvas: they get pointerover/enter once, and pointerout/leave when they go. */
	private _hovering = new Set<number>();
	private _pressed = new Set<number>();
	private _captures = new Map<number, { wanted: boolean; held: boolean }>();
	private _press: (HostPointer & { time: number }) | null = null;
	private _lastClick: { x: number; y: number; time: number; count: number } | null = null;

	private _nodeName = 'CANVAS';

	protected constructor() {
		super();
		this._classList = new Set();
		this.style.width = { unit: '%', value: 1 };
		this.style.height = 'auto';
	}

	set nodeName(value: string) {
		this._nodeName = value;
	}

	get nodeName() {
		return this._nodeName;
	}

	get isConnected() {
		return this.parent !== null && this.parent !== undefined;
	}

	private _ownerDocumentShim: any;
	get ownerDocument() {
		if (!this._ownerDocumentShim) {
			const self = this;
			const doc_: any = (typeof window !== 'undefined' && (window as any)?.document) || doc;
			this._ownerDocumentShim = {
				defaultView: doc_?.defaultView ?? doc.defaultView,
				body: doc_?.body ?? null,
				documentElement: doc_?.documentElement ?? null,
				get pointerLockElement() {
					return CanvasBase.pointerLockElement;
				},
				get fullscreenElement() {
					return fullscreenElement();
				},
				get fullscreenEnabled() {
					return fullscreenEnabled();
				},
				exitFullscreen,
				exitPointerLock() {
					CanvasBase.exitPointerLock();
				},
				addEventListener(type: string, cb: any, opts?: any) {
					self.addEventListener(type, cb, opts);
				},
				removeEventListener(type: string, cb: any, opts?: any) {
					self.removeEventListener(type, cb, opts);
				},
			};
		}
		return this._ownerDocumentShim;
	}

	emit() {}

	dispatchEvent(event) {
		return true;
	}

	__target = null;

	public addEventListener(arg: string, callback: any, thisArg?: any) {
		if (arg === CanvasBase.readyEvent && !warnedReady) {
			warnedReady = true;
			console.warn("Canvas: the 'ready' event is deprecated. The canvas is usable as soon as it exists; call getContext() directly.");
		}
		if (typeof thisArg === 'boolean') {
			thisArg = {
				capture: thisArg,
			};
		}

		switch (typeof callback) {
			case 'object':
				if (callback !== null) {
					super.addEventListener(arg, callback[`on${arg}`], thisArg);
				}
				break;
			default:
				super.addEventListener(arg, callback, thisArg);
				break;
		}

		if (typeof arg !== 'string') {
			return;
		}

		switch (arg) {
			case 'mousemove':
				this._mouseMoveCallbacks.push(callback);
				break;
			case 'pointermove':
				this._pointerMoveCallbacks.push(callback);
				break;
			case 'mousedown':
				this._mouseDownCallbacks.push(callback);
				break;
			case 'pointerdown':
				this._pointerDownCallbacks.push(callback);
				break;
			case 'mouseup':
				this._mouseUpCallbacks.push(callback);
				break;
			case 'pointerup':
				this._pointerUpCallbacks.push(callback);
				break;
			case 'pointerout':
				this._pointerOutCallbacks.push(callback);
				break;
			case 'pointerleave':
				this._pointerLeaveCallbacks.push(callback);
				break;
			case 'pointerover':
				this._pointerOverCallbacks.push(callback);
				break;
			case 'pointerenter':
				this._pointerEnterCallbacks.push(callback);
				break;
			case 'mouseout':
			case 'mousecancel':
				this._mouseCancelCallbacks.push(callback);
				break;
			case 'pointercancel':
				this._pointerCancelCallbacks.push(callback);
				break;
			case 'touchstart':
				this._touchStartCallbacks.push(callback);
				break;
			case 'touchend':
				this._touchEndCallbacks.push(callback);
				break;
			case 'touchmove':
				this._touchMoveCallbacks.push(callback);
				break;
			case 'touchcancel':
				this._touchCancelCallbacks.push(callback);
				break;
			case 'wheel':
			case 'mousewheel':
			case 'dommousescroll':
				this._mouseWheelCallbacks.push(callback);
				this._setHandlesWheel(true);
				break;
			case 'keydown':
				this._keyDownCallbacks.push(callback);
				break;
			case 'keyup':
				this._keyUpCallbacks.push(callback);
				break;
		}
	}

	public removeEventListener(arg: string, callback: any, thisArg?: any) {
		if (typeof thisArg === 'boolean') {
			thisArg = {
				capture: thisArg,
			};
		}

		switch (typeof callback) {
			case 'object':
				if (callback !== null) {
					super.removeEventListener(arg, callback[`on${arg}`], thisArg);
				}
				break;
			default:
				super.removeEventListener(arg, callback, thisArg);
				break;
		}

		switch (arg) {
			case 'mousemove':
				removeItemFromArray(this._mouseMoveCallbacks, callback);
				break;
			case 'pointermove':
				removeItemFromArray(this._pointerMoveCallbacks, callback);
				break;
			case 'mousedown':
				removeItemFromArray(this._mouseDownCallbacks, callback);
				break;
			case 'pointerdown':
				removeItemFromArray(this._pointerDownCallbacks, callback);
				break;
			case 'mouseup':
				removeItemFromArray(this._mouseUpCallbacks, callback);
				break;
			case 'pointerup':
				removeItemFromArray(this._pointerUpCallbacks, callback);
				break;
			case 'pointerout':
				removeItemFromArray(this._pointerOutCallbacks, callback);
				break;
			case 'pointerleave':
				removeItemFromArray(this._pointerLeaveCallbacks, callback);
				break;
			case 'pointerover':
				removeItemFromArray(this._pointerOverCallbacks, callback);
				break;
			case 'pointerenter':
				removeItemFromArray(this._pointerEnterCallbacks, callback);
				break;
			case 'mouseout':
			case 'mousecancel':
				removeItemFromArray(this._mouseCancelCallbacks, callback);
				break;
			case 'pointercancel':
				removeItemFromArray(this._pointerCancelCallbacks, callback);
				break;
			case 'touchstart':
				removeItemFromArray(this._touchStartCallbacks, callback);
				break;
			case 'touchend':
				removeItemFromArray(this._touchEndCallbacks, callback);
				break;
			case 'touchmove':
				removeItemFromArray(this._touchMoveCallbacks, callback);
				break;
			case 'touchcancel':
				removeItemFromArray(this._touchCancelCallbacks, callback);
				break;
			case 'wheel':
			case 'mousewheel':
			case 'dommousescroll':
				removeItemFromArray(this._mouseWheelCallbacks, callback);
				this._setHandlesWheel(this._mouseWheelCallbacks.length > 0);
				break;
			case 'keydown':
				removeItemFromArray(this._keyDownCallbacks, callback);
				break;
			case 'keyup':
				removeItemFromArray(this._keyUpCallbacks, callback);
				break;
		}
	}

	private _moveCallback(pointers: HostPointer[]) {
		for (const pointer of pointers) {
			if (pointer.buttons === 0) {
				this._enterCallback(pointer);
			}
		}
		const hasPointerCallbacks = this._pointerMoveCallbacks.length > 0;
		const hasMouseCallbacks = this._mouseMoveCallbacks.length > 0;
		const hasTouchCallbacks = this._touchMoveCallbacks.length > 0;
		if (hasPointerCallbacks || hasMouseCallbacks || hasTouchCallbacks) {
			let preventDefault = false;
			const changedTouches = hasTouchCallbacks ? TouchList.empty() : null;
			const movements: { x: number; y: number }[] = [];
			for (const pointer of pointers) {
				const pointerId = pointer.ptrId;
				const previousEvent = this._lastPointerEventById.get(pointerId) ?? { pointerId, x: 0, y: 0 };
				const movement = pointer.movementX !== undefined ? { x: pointer.movementX, y: pointer.movementY ?? 0 } : { x: pointer.x - previousEvent.x, y: pointer.y - previousEvent.y };
				movements.push(movement);

				if (hasPointerCallbacks) {
					const event = new PointerEvent('pointermove', {
						...pointerInit(pointer, pointer.buttons !== 0),
						movementX: movement.x,
						movementY: movement.y,
						button: pointer.button ?? -1,
						buttons: pointer.buttons ?? 1,
						target: this.__target ?? this,
						cancelable: true,
						preventDefault: () => {
							preventDefault = true;
						},
					});

					for (const callback of this._pointerMoveCallbacks.slice()) {
						callback(event);
					}
				}

				// A hovering mouse or pen is not a touch, as on the web.
				if (!preventDefault && hasTouchCallbacks && pointer.pointerType !== 'mouse' && pointer.buttons !== 0) {
					changedTouches.push(
						new Touch({
							identifier: pointer.ptrId,
							target: this.__target ?? this,
							clientX: pointer.x,
							clientY: pointer.y,
							screenX: pointer.x,
							screenY: pointer.y,
							pageX: pointer.x,
							pageY: pointer.y,
						}),
					);
				}

				this._lastPointerEventById.set(pointerId, { pointerId, x: pointer.x, y: pointer.y });
			}

			if ((changedTouches?.length ?? 0) > 0) {
				const touches = TouchList.fromList(this._touches);

				const event = new TouchEvent('touchmove', {
					touches,
					targetTouches: touches,
					changedTouches,
					target: this.__target ?? this,
					cancelable: true,
					preventDefault: () => {
						preventDefault = true;
					},
				});

				for (const callback of this._touchMoveCallbacks.slice()) {
					callback(event);
				}
			}

			if (!preventDefault && hasMouseCallbacks) {
				pointers.forEach((pointer, i) => {
					const event = new MouseEvent('mousemove', {
						...positionInit(pointer),
						movementX: movements[i].x,
						movementY: movements[i].y,
						button: Math.max(pointer.button ?? 0, 0),
						buttons: pointer.buttons ?? 1,
						target: this.__target ?? this,
						preventDefault: () => {
							preventDefault = true;
						},
					});
					for (const callback of this._mouseMoveCallbacks.slice()) {
						callback(event);
					}
				});
			}
		}
	}

	private _upCallback(pointer: HostPointer) {
		const { ptrId, x, y, isPrimary = false, pointerType = 'touch', button = 0, buttons } = pointer;
		const upSubs = this._pointerUpCallbacks.slice();
		// A lifted touch leaves; a mouse or pen leaves when the host reports it (`leave`).
		const isTouch = pointerType === 'touch';
		const outSubs = isTouch ? this._pointerOutCallbacks.slice() : [];
		const leaveSubs = isTouch ? this._pointerLeaveCallbacks.slice() : [];
		const hasPointerCallbacks = upSubs.length > 0 || outSubs.length > 0 || leaveSubs.length > 0;
		const hasMouseCallbacks = this._mouseUpCallbacks.length > 0;
		const hasTouchCallbacks = pointerType !== 'mouse' && this._touchEndCallbacks.length > 0;
		const pointerId = ptrId;
		if (hasPointerCallbacks || hasMouseCallbacks || hasTouchCallbacks) {
			let preventDefault = false;
			if (hasPointerCallbacks) {
				const up = new PointerEvent('pointerup', {
					...pointerInit(pointer, false),
					button,
					buttons,
					target: this.__target ?? this,
					cancelable: true,
					preventDefault: () => {
						preventDefault = true;
					},
				});
				const out = new PointerEvent('pointerout', {
					pointerType: 'touch',
					pointerId,
					clientX: x,
					clientY: y,
					screenX: x,
					screenY: y,
					isPrimary,
					pageX: x,
					pageY: y,
					target: this.__target ?? this,
				});
				const leave = new PointerEvent('pointerleave', {
					pointerType: 'touch',
					pointerId,
					clientX: x,
					clientY: y,
					screenX: x,
					screenY: y,
					isPrimary,
					pageX: x,
					pageY: y,
					target: this.__target ?? this,
				});

				for (const callback of upSubs) {
					callback(up);
				}

				for (const callback of outSubs) {
					callback(out);
				}

				for (const callback of leaveSubs) {
					callback(leave);
				}
			}

			if (hasTouchCallbacks && !preventDefault) {
				const touches = TouchList.fromList(this._touches.filter((t) => t.identifier !== ptrId));

				const changedTouches = TouchList.fromList([
					new Touch({
						identifier: ptrId,
						target: this.__target ?? this,
						clientX: x,
						clientY: y,
						screenX: x,
						screenY: y,
						pageX: x,
						pageY: y,
					}),
				]);

				const event = new TouchEvent('touchend', {
					touches,
					targetTouches: touches,
					changedTouches,
					target: this.__target ?? this,
					cancelable: true,
					preventDefault: () => {
						preventDefault = true;
					},
				});

				for (const callback of this._touchEndCallbacks.slice()) {
					callback(event);
				}
			}

			if (hasMouseCallbacks && !preventDefault) {
				const event = new MouseEvent('mouseup', {
					...positionInit(pointer),
					button,
					buttons,
					target: this.__target ?? this,
					preventDefault: () => {
						preventDefault = true;
					},
				});

				for (const callback of this._mouseUpCallbacks.slice()) {
					callback(event);
				}
			}
		}

		const length = this._touches.length;
		for (let i = 0; i < length; i++) {
			if (this._touches[i].identifier == ptrId) {
				this._touches.splice(i, 1);
				break;
			}
		}

		// A mouse or pen keeps its last position for the hover moves that follow.
		if (isTouch) {
			this._lastPointerEventById.delete(pointerId);
		}
	}

	private _downCallback(pointer: HostPointer) {
		const { ptrId, x, y, pointerType = 'touch', button = 0, buttons } = pointer;
		if (pointerType !== 'touch') {
			this._enterCallback(pointer);
		}
		const hasPointerCallbacks = this._pointerDownCallbacks.length > 0;
		const hasMouseCallbacks = this._mouseDownCallbacks.length > 0;
		const hasTouchCallbacks = pointerType !== 'mouse' && this._touchStartCallbacks.length > 0;
		if (hasPointerCallbacks || hasMouseCallbacks || hasTouchCallbacks) {
			let preventDefault = false;
			const pointerId = ptrId;
			if (hasPointerCallbacks) {
				const event = new PointerEvent('pointerdown', {
					...pointerInit(pointer, true),
					button,
					buttons: buttons ?? 1,
					target: this.__target ?? this,
					cancelable: true,
					preventDefault: () => {
						preventDefault = true;
					},
				});

				for (const callback of this._pointerDownCallbacks.slice()) {
					callback(event);
				}
			}

			if (hasTouchCallbacks && !preventDefault) {
				const touch = new Touch({
					identifier: ptrId,
					target: this.__target ?? this,
					clientX: x,
					clientY: y,
					screenX: x,
					screenY: y,
					pageX: x,
					pageY: y,
				});
				this._touches.push(touch);
				this._touchesById[ptrId] = touch;

				const touches = TouchList.fromList(this._touches);
				const touchEvent = new TouchEvent('touchstart', {
					touches,
					targetTouches: touches,
					changedTouches: this._touches,
					target: this.__target ?? this,
					cancelable: true,
					preventDefault: () => {
						preventDefault = true;
					},
				});

				for (const callback of this._touchStartCallbacks.slice()) {
					callback(touchEvent);
				}
			}

			if (hasMouseCallbacks && !preventDefault) {
				const event = new MouseEvent('mousedown', {
					...positionInit(pointer),
					button,
					buttons: buttons ?? 1,
					target: this.__target ?? this,
					preventDefault: () => {
						preventDefault = true;
					},
				});

				for (const callback of this._mouseDownCallbacks.slice()) {
					callback(event);
				}
			}

			this._lastPointerEventById.set(pointerId, { pointerId, x, y });
		}
	}

	private _cancelCallback({ ptrId, x, y, isPrimary = false, pointerType = 'touch' }: HostPointer) {
		const hasPointerCallbacks = this._pointerCancelCallbacks.length > 0;
		const hasMouseCallbacks = this._mouseCancelCallbacks.length > 0;
		const hasTouchCallbacks = pointerType !== 'mouse' && this._touchCancelCallbacks.length > 0;

		if (hasPointerCallbacks || hasMouseCallbacks || hasTouchCallbacks) {
			let preventDefault = false;
			const pointerId = ptrId;
			if (hasPointerCallbacks) {
				const event = new PointerEvent('pointercancel', {
					pointerType,
					pointerId,
					clientX: x,
					clientY: y,
					screenX: x,
					screenY: y,
					pageX: x,
					pageY: y,
					isPrimary,
					target: this.__target ?? this,
					cancelable: true,
					preventDefault: () => {
						preventDefault = true;
					},
				});

				for (const callback of this._pointerCancelCallbacks.slice()) {
					callback(event);
				}
			}

			if (hasTouchCallbacks && !preventDefault) {
				const touch = new Touch({
					identifier: ptrId,
					target: this.__target ?? this,
					clientX: x,
					clientY: y,
					screenX: x,
					screenY: y,
					pageX: x,
					pageY: y,
				});
				const touchesList = [touch];
				const touchesById = [];
				touchesById[ptrId] = touch;
				const touches = TouchList.fromList(touchesList);
				const touchEvent = new TouchEvent('touchcancel', {
					touches,
					targetTouches: touches,
					changedTouches: touchesList,
					target: this.__target ?? this,
					cancelable: true,
					preventDefault: () => {
						preventDefault = true;
					},
				});

				for (const callback of this._touchCancelCallbacks.slice()) {
					callback(touchEvent);
				}
			}

			if (hasMouseCallbacks && !preventDefault) {
				const event = new MouseEvent('mouseout', {
					clientX: x,
					clientY: y,
					screenX: x,
					screenY: y,
					pageX: x,
					pageY: y,
					target: this.__target ?? this,
					preventDefault: () => {
						preventDefault = true;
					},
				});

				for (const callback of this._mouseCancelCallbacks) {
					callback(event);
				}
			}

			this._lastPointerEventById.set(pointerId, { pointerId, x, y });
		}
	}

	/** pointerover and pointerenter, once per mouse or pen coming over the canvas. */
	private _enterCallback({ ptrId, x, y, isPrimary = false, pointerType = 'mouse' }: HostPointer) {
		if (this._hovering.has(ptrId)) {
			return;
		}
		this._hovering.add(ptrId);
		this._lastPointerEventById.set(ptrId, { pointerId: ptrId, x, y });
		this._boundaryEvent('pointerover', this._pointerOverCallbacks, { ptrId, x, y, isPrimary, pointerType });
		this._boundaryEvent('pointerenter', this._pointerEnterCallbacks, { ptrId, x, y, isPrimary, pointerType });
	}

	private _leaveCallback({ ptrId, x, y, isPrimary = false, pointerType = 'mouse' }: HostPointer) {
		if (!this._hovering.delete(ptrId)) {
			return;
		}
		this._lastPointerEventById.delete(ptrId);
		this._boundaryEvent('pointerout', this._pointerOutCallbacks, { ptrId, x, y, isPrimary, pointerType });
		this._boundaryEvent('pointerleave', this._pointerLeaveCallbacks, { ptrId, x, y, isPrimary, pointerType });
	}

	private _boundaryEvent(type: 'pointerover' | 'pointerenter' | 'pointerout' | 'pointerleave', callbacks: any[], { ptrId, x, y, isPrimary, pointerType }: HostPointer) {
		if (callbacks.length === 0) {
			return;
		}
		const event = new PointerEvent(type, {
			pointerType,
			pointerId: ptrId,
			clientX: x,
			clientY: y,
			screenX: x,
			screenY: y,
			pageX: x,
			pageY: y,
			isPrimary,
			button: -1,
			target: this.__target ?? this,
		});
		for (const callback of callbacks.slice()) {
			callback(event);
		}
	}

	private _keyCallback(data: HostKey) {
		const callbacks = data.phase === 'up' ? this._keyUpCallbacks : this._keyDownCallbacks;
		if (callbacks.length === 0) {
			return;
		}
		this._raiseKey(keyboardEvent(data, { target: this.__target ?? this }));
	}

	/** @internal */
	_raiseKey(event: KeyboardEvent) {
		const callbacks = event.type === 'keyup' ? this._keyUpCallbacks : this._keyDownCallbacks;
		for (const callback of callbacks.slice()) {
			callback(event);
		}
	}

	/** The element shown full screen, or null. */
	static get fullscreenElement(): any {
		return fullscreenElement();
	}

	static get fullscreenEnabled(): boolean {
		return fullscreenEnabled();
	}

	static requestFullscreen(element: any): Promise<void> {
		return requestFullscreen(element);
	}

	static exitFullscreen(): Promise<void> {
		return exitFullscreen();
	}

	requestFullscreen(): Promise<void> {
		return requestFullscreen(this.__target ?? this);
	}

	/** The canvas holding the pointer lock (its DOM element when it has one), or null. */
	static get pointerLockElement(): any {
		return pointerLockCanvas ? (pointerLockCanvas.__target ?? pointerLockCanvas) : null;
	}

	static exitPointerLock() {
		const canvas = pointerLockCanvas;
		if (!canvas) {
			return;
		}
		pointerLockCanvas = null;
		canvas._releasePointerLock();
		Promise.resolve().then(() => firePointerLockEvent('pointerlockchange', canvas));
	}

	/** @internal */
	get _pointerLocked() {
		return pointerLockCanvas === this;
	}

	/**
	 * Overridden by hosts that can lock the pointer: hide it, hold it in place and report travel.
	 * `unadjustedMovement` asks for travel without pointer acceleration, where the host supports it.
	 */
	protected _acquirePointerLock(options?: { unadjustedMovement?: boolean }): boolean {
		return false;
	}

	protected _releasePointerLock() {}

	/** The host lost the lock: Esc, the window was deactivated or the canvas unloaded. */
	protected _pointerLockLost() {
		if (pointerLockCanvas === this) {
			CanvasBase.exitPointerLock();
		}
	}

	protected _requestPointerLock(options?: { unadjustedMovement?: boolean }): Promise<void> {
		if (pointerLockCanvas === this) {
			return Promise.resolve();
		}
		const previous = pointerLockCanvas;
		if (previous) {
			pointerLockCanvas = null;
			previous._releasePointerLock();
		}
		if (!this._acquirePointerLock(options)) {
			return Promise.resolve().then(() => {
				if (previous) {
					firePointerLockEvent('pointerlockchange', previous);
				}
				firePointerLockEvent('pointerlockerror', this);
				throw domError('WrongDocumentError', "Failed to execute 'requestPointerLock' on 'Element': The pointer could not be locked; the canvas must be in an active window.");
			});
		}
		pointerLockCanvas = this;
		return Promise.resolve().then(() => firePointerLockEvent('pointerlockchange', this));
	}

	private _wheelCallback(data: HostWheel) {
		if (this._mouseWheelCallbacks.length === 0) {
			return;
		}
		const event = new WheelEvent('wheel', {
			...positionInit(data),
			deltaX: data.deltaX,
			deltaY: data.deltaY,
			deltaZ: 0,
			deltaMode: data.deltaMode ?? 0,
			target: this.__target ?? this,
			bubbles: true,
			cancelable: true,
		});
		for (const callback of this._mouseWheelCallbacks.slice()) {
			callback(event);
		}
	}

	/** Hosts take scrolling from the views around the canvas only while a page listens for it. */
	protected _setHandlesWheel(_handles: boolean) {}

	private _tracksClicks() {
		return this.hasListeners('click') || this.hasListeners('dblclick') || this.hasListeners('auxclick') || this.hasListeners('contextmenu');
	}

	private _pressCallback(pointer: HostPointer) {
		focusedCanvas = new WeakRef(this);
		this._press = null;
		if (!this._tracksClicks()) {
			return;
		}
		// A second finger makes it a gesture, not a click.
		if (this._pressed.size === 1) {
			this._press = { ...pointer, time: Date.now() };
		}
	}

	private _dragCallback(pointer: HostPointer) {
		const press = this._press;
		if (press?.ptrId === pointer.ptrId && (pointer.pointerType ?? 'touch') === 'touch' && Math.hypot(pointer.x - press.x, pointer.y - press.y) > TAP_SLOP) {
			this._press = null;
		}
	}

	private _releaseCallback(pointer: HostPointer) {
		const press = this._press;
		this._press = null;
		if (!press || press.ptrId !== pointer.ptrId) {
			return;
		}
		const button = press.button ?? 0;
		if (button !== 0) {
			this._raiseClick('auxclick', pointer, button, 1);
			return;
		}
		const touch = (pointer.pointerType ?? 'touch') === 'touch';
		const now = Date.now();
		if (touch && now - press.time > LONG_PRESS_MS) {
			return;
		}
		const last = this._lastClick;
		const again = last && now - last.time <= DOUBLE_CLICK_MS && Math.hypot(pointer.x - last.x, pointer.y - last.y) <= DOUBLE_CLICK_SLOP;
		const count = again ? last.count + 1 : 1;
		this._lastClick = { x: pointer.x, y: pointer.y, time: now, count };
		this._raiseClick('click', pointer, 0, count);
		if (count % 2 === 0) {
			this._raiseClick('dblclick', pointer, 0, count);
		}
	}

	private _raiseClick(type: 'click' | 'dblclick' | 'auxclick' | 'contextmenu', pointer: HostPointer, button: number, detail: number) {
		if (!this.hasListeners(type)) {
			return;
		}
		const init = { button, buttons: 0, detail, bubbles: true, cancelable: true, target: this.__target ?? this };
		const event = type === 'dblclick' ? new MouseEvent(type, { ...positionInit(pointer), ...init }) : new PointerEvent(type, { ...pointerInit(pointer, false), ...init });
		this.notify(Object.create(event, { eventName: { value: type }, object: { value: this, writable: true } }));
	}

	private _pinchCallback(data: { event: string; deltaX: number; deltaY: number; deltaMode: number; pointers: { ptrId: number; x: number; y: number }[]; isInProgress: boolean }) {
		// move callback

		const hasPointerCallbacks = this._pointerMoveCallbacks.length > 0;
		const hasMouseCallbacks = this._mouseMoveCallbacks.length > 0;
		const hasMouseWheel = this._mouseWheelCallbacks.length > 0;
		const hasTouchCallbacks = this._touchMoveCallbacks.length > 0;

		if (hasPointerCallbacks || hasMouseCallbacks || hasMouseWheel || hasTouchCallbacks) {
			const changedTouches = hasTouchCallbacks ? TouchList.empty() : null;
			let preventDefault = false;
			for (const pointer of data.pointers) {
				const pointerId = pointer.ptrId;

				const previousEvent = this._lastPointerEventById.get(pointerId) ?? { pointerId, x: 0, y: 0 };

				if (hasPointerCallbacks) {
					const event = new PointerEvent('pointermove', {
						pointerType: 'touch',
						pointerId,
						clientX: pointer.x,
						clientY: pointer.y,
						screenX: pointer.x,
						screenY: pointer.y,
						pageX: pointer.x,
						pageY: pointer.y,
						movementX: pointer.x - previousEvent.x,
						movementY: pointer.y - previousEvent.y,
						button: -1,
						target: this.__target ?? this,
						cancelable: true,
						preventDefault: () => {
							preventDefault = true;
						},
					});

					for (const callback of this._pointerMoveCallbacks.slice()) {
						callback(event);
					}
				}

				if (hasTouchCallbacks && !preventDefault) {
					changedTouches.push(
						new Touch({
							identifier: pointer.ptrId,
							target: this.__target ?? this,
							clientX: pointer.x,
							clientY: pointer.y,
							screenX: pointer.x,
							screenY: pointer.y,
							pageX: pointer.x,
							pageY: pointer.y,
						}),
					);
				}

				this._lastPointerEventById.set(pointerId, { pointerId, x: pointer.x, y: pointer.y });
			}

			if ((changedTouches?.length ?? 0) > 0) {
				const touches = TouchList.fromList(this._touches);

				const event = new TouchEvent('touchmove', {
					touches,
					targetTouches: touches,
					changedTouches,
					target: this.__target ?? this,
					cancelable: true,
					preventDefault: () => {
						preventDefault = true;
					},
				});

				for (const callback of this._touchMoveCallbacks.slice()) {
					callback(event);
				}
			}

			if (!preventDefault && hasMouseCallbacks) {
				for (const pointer of data.pointers) {
					const pointerId = pointer.ptrId;

					const previousEvent = this._lastPointerEventById.get(pointerId) ?? { pointerId, x: 0, y: 0 };

					const event = new MouseEvent('mousemove', {
						clientX: pointer.x,
						clientY: pointer.y,
						screenX: pointer.x,
						screenY: pointer.y,
						pageX: pointer.x,
						pageY: pointer.y,
						movementX: pointer.x - previousEvent.x,
						movementY: pointer.y - previousEvent.y,
						button: -1,
						target: this.__target ?? this,
						preventDefault: () => {
							preventDefault = true;
						},
					});

					for (const callback of this._mouseMoveCallbacks.slice()) {
						callback(event);
					}
				}
			}

			if (hasMouseWheel) {
				this._wheelCallback({ ...data.pointers[0], ptrId: 0, x: data.pointers[0]?.x ?? 0, y: data.pointers[0]?.y ?? 0, deltaX: data.deltaX, deltaY: data.deltaY, deltaMode: data.deltaMode });
			}
		}
	}

	/** `event`: the native view's event JSON, or (Node-API hosts) the same shape as an object. */
	_handleEvents(event) {
		try {
			const data = typeof event === 'string' ? JSON.parse(event) : event;
			switch (data.event) {
				case 'down':
					this._pressed.add(data.ptrId);
					// A touch belongs to the canvas it started on.
					if ((data.pointerType ?? 'touch') === 'touch') {
						this.setPointerCapture(data.ptrId);
					}
					this._pressCallback(data);
					this._downCallback(data);
					if ((data.pointerType ?? 'touch') !== 'touch' && data.button === 2) {
						this._raiseClick('contextmenu', data, 2, 0);
					}
					break;
				case 'move':
					for (const pointer of data.pointers) {
						this._updateCapture(pointer);
						this._dragCallback(pointer);
					}
					this._moveCallback(data.pointers);
					break;
				case 'up':
					this._updateCapture(data);
					this._upCallback(data);
					this._endCapture(data);
					this._releaseCallback(data);
					break;
				case 'enter':
					this._enterCallback(data);
					break;
				case 'leave':
					this._leaveCallback(data);
					break;
				case 'scale':
					for (const pointer of data.pointers) {
						this._updateCapture(pointer);
					}
					this._pinchCallback(data);
					break;
				case 'wheel':
					this._wheelCallback(data);
					break;
				case 'key':
					this._keyCallback(data);
					break;
				case 'cancel':
					this._updateCapture(data);
					this._cancelCallback(data);
					this._endCapture(data);
					this._press = null;
					break;
				default:
					break;
			}
		} catch (error) {
			console.error(error);
		}
	}

	get classList() {
		return this._classList;
	}

	_readyEvent() {
		this.notify({
			eventName: 'ready',
			object: this,
		});
	}

	getAttribute(attrib) {
		return this[attrib];
	}

	setAttribute(attrib, value?) {
		this[attrib] = value ?? attrib;
	}

	private _subViews: View[] = [];
	private _content: 'fallback' | 'drawable' = 'fallback';
	/** @internal */
	_drawables: DrawableController | null = null;
	private _paintRequested = false;
	private _pendingGeometry: Map<View, any> | null = null;

	onpaint: ((event: CanvasPaintEvent) => void) | null = null;

	onelementgeometryupdate: ((event: ElementGeometryUpdateEvent) => void) | null = null;

	get content(): 'fallback' | 'drawable' {
		return this._content;
	}

	set content(value: string) {
		const next =
			String(value ?? '')
				.trim()
				.toLowerCase() === 'drawable'
				? 'drawable'
				: 'fallback';
		if (next === this._content) {
			return;
		}
		this._content = next;
		this._updateDrawableActivity();
	}

	/** @internal */
	_ensureDrawables(): DrawableController | null {
		if (!this._drawables && this.nativeViewProtected) {
			this._drawables = createDrawableController(this);
			if (this._drawables && this._paintRequested) {
				this._paintRequested = false;
				this._drawables.requestPaint();
			}
		}
		return this._drawables;
	}

	private _updateDrawableActivity() {
		// Only a drawable canvas, or one with children, gets a host view.
		const controller = this._content === 'drawable' ? this._ensureDrawables() : this._drawables;
		if (!controller) {
			return;
		}
		if (this._content === 'drawable' && this.isLoaded) {
			DrawableController.activate(controller);
		} else {
			DrawableController.deactivate(controller);
		}
	}

	onLoaded() {
		super.onLoaded();
		this._updateDrawableActivity();
	}

	onUnloaded() {
		super.onUnloaded();
		this._updateDrawableActivity();
	}

	disposeNativeView() {
		this._drawables?.dispose();
		this._drawables = null;
		super.disposeNativeView();
	}

	requestLayout() {
		super.requestLayout();
		this._drawables?.markHot();
	}

	_addChildFromBuilder(name: string, value: any) {
		if (value instanceof View) {
			this.addChild(value);
		}
	}

	addChild(child: View) {
		this.insertChild(child, this._subViews.length);
	}

	insertChild(child: View, atIndex: number) {
		const index = Math.max(0, Math.min(atIndex ?? this._subViews.length, this._subViews.length));
		this._subViews.splice(index, 0, child);
		this._addView(child, index);
		this._drawables?.markHot();
	}

	removeChild(child: View) {
		this._removeView(child);
	}

	removeChildren() {
		while (this._subViews.length) {
			this._removeView(this._subViews[this._subViews.length - 1]);
		}
	}

	// Frameworks remove children of non-layout views through this.
	_removeView(child: any) {
		const index = this._subViews.indexOf(child);
		if (index > -1) {
			this._subViews.splice(index, 1);
		}
		this._drawables?.clearGeometry(child);
		super._removeView(child);
	}

	getChildrenCount(): number {
		return this._subViews.length;
	}

	get _childrenCount(): number {
		return this._subViews.length;
	}

	getChildAt(index: number): View {
		return this._subViews[index];
	}

	getChildIndex(child: View): number {
		return this._subViews.indexOf(child);
	}

	eachChildView(callback: (child: View) => boolean) {
		for (const child of this._subViews.slice()) {
			if (callback(child) === false) {
				break;
			}
		}
	}

	_addViewToNativeVisualTree(child: any, atIndex?: number): boolean {
		super._addViewToNativeVisualTree(child, atIndex);
		return this._ensureDrawables()?.attachChild(child, atIndex) ?? false;
	}

	_removeViewFromNativeVisualTree(child: any) {
		super._removeViewFromNativeVisualTree(child);
		this._drawables?.detachChild(child);
	}

	requestPaint() {
		const controller = this._ensureDrawables();
		if (controller) {
			controller.requestPaint();
		} else {
			this._paintRequested = true;
		}
	}

	/** @internal */
	_dispatchPaint(changed: View[]) {
		const event = new CanvasPaintEvent('paint', { changedElements: changed, target: this });
		if (typeof this.onpaint === 'function') {
			this.onpaint.call(this, event);
		}
		this.notify(event as any);
	}

	private _drawableTarget(element: any, method: string): View {
		const view = element instanceof ElementImage ? element._element?.deref() : element;
		if (!(view instanceof View)) {
			throw new TypeError(`Failed to execute '${method}' on 'HTMLCanvasElement': parameter 1 is not of type 'Element' or 'ElementImage'.`);
		}
		if (!this._isOwnDescendant(view)) {
			throw domError('InvalidStateError', `Failed to execute '${method}' on 'HTMLCanvasElement': The element is not a descendant of this canvas.`);
		}
		const controller = this._ensureDrawables();
		if (!controller) {
			throw domError('NotSupportedError', `Failed to execute '${method}' on 'HTMLCanvasElement': Drawable elements are not supported on this platform.`);
		}
		return view;
	}

	/** Not through another canvas. */
	private _isOwnDescendant(view: View): boolean {
		let node: any = view.parent;
		while (node) {
			if (node === this) {
				return true;
			}
			if (node instanceof CanvasBase) {
				return false;
			}
			node = node.parent;
		}
		return false;
	}

	/** @internal */
	_elementSource(element: any, method: string): ElementSource {
		if (element instanceof ElementImage) {
			return elementImageSource(element, method);
		}
		if (!(element instanceof View)) {
			throw new TypeError(`Failed to execute '${method}': parameter 1 is not of type 'Element' or 'ElementImage'.`);
		}
		if (this._content !== 'drawable') {
			throw domError('InvalidStateError', `Failed to execute '${method}': The canvas's content attribute is not "drawable".`);
		}
		if (!isDrawable(element)) {
			throw domError('InvalidStateError', `Failed to execute '${method}': The element is not drawable.`);
		}
		const view = this._drawableTarget(element, method);
		const rec = this._drawables.snapshot(view);
		if (!rec) {
			throw domError('InvalidStateError', `Failed to execute '${method}': The element has no snapshot yet; draw it from a paint event.`);
		}
		const controller = this._drawables;
		return {
			get asset() {
				return controller.assetOf(view, rec);
			},
			nativeSnapshot: () => controller.nativeSnapshot(view),
			width: rec.width,
			height: rec.height,
			defaultWidth: rec.defaultWidth,
			defaultHeight: rec.defaultHeight,
			cssWidth: rec.cssWidth,
			cssHeight: rec.cssHeight,
			view,
			canvas: this,
		};
	}

	captureElementImage(element: View): ElementImage {
		const source = this._elementSource(element, 'captureElementImage');
		const asset = this._drawables.render(source.view, source.width, source.height);
		if (!asset) {
			throw domError('InvalidStateError', "Failed to execute 'captureElementImage': The element could not be captured.");
		}
		const image = ElementImage._create();
		image._asset = asset;
		image._width = source.width;
		image._height = source.height;
		image._defaultWidth = source.defaultWidth;
		image._defaultHeight = source.defaultHeight;
		image._cssWidth = source.cssWidth;
		image._cssHeight = source.cssHeight;
		image._element = new WeakRef(source.view);
		image._canvas = new WeakRef(this);
		return image;
	}

	updateElementGeometry(element: View | ElementImage, options: { canvasTransform?: any; canvasClip?: any; preserveHitTestOrder?: boolean } = {}) {
		const view = this._drawableTarget(element, 'updateElementGeometry');
		this._drawables.updateGeometry(view, options);
	}

	clearElementGeometry(element: View | ElementImage) {
		const view = this._drawableTarget(element, 'clearElementGeometry');
		this._drawables.clearGeometry(view);
	}

	getElementTransform(element: View | ElementImage): any {
		const view = this._drawableTarget(element, 'getElementTransform');
		return mat4.toDOMMatrix(this._drawables.getGeometry(view)?.transform ?? null) as any;
	}

	getElementImageDefaultSize(element: View | ElementImage): { width: number; height: number } {
		if (element instanceof ElementImage) {
			return { width: element._defaultWidth, height: element._defaultHeight };
		}
		const view = this._drawableTarget(element, 'getElementImageDefaultSize');
		return this._drawables.defaultSize(view);
	}

	/** @internal From this canvas's OffscreenCanvas, batched into a microtask. */
	_queueElementGeometry(element: View | ElementImage, options: any) {
		const view = element instanceof ElementImage ? element._element?.deref() : element;
		if (!(view instanceof View)) {
			return;
		}
		const first = !this._pendingGeometry;
		this._pendingGeometry ??= new Map();
		this._pendingGeometry.set(view, options === null ? null : { ...(this._pendingGeometry.get(view) ?? {}), ...options });
		if (!first) {
			return;
		}
		queueMicrotask(() => {
			const pending = this._pendingGeometry;
			this._pendingGeometry = null;
			const elements: View[] = [];
			for (const [target, opts] of pending ?? []) {
				if (!this._isOwnDescendant(target) || !this._ensureDrawables()) {
					continue;
				}
				if (opts === null) {
					this._drawables.clearGeometry(target);
				} else {
					this._drawables.updateGeometry(target, opts);
				}
				elements.push(target);
			}
			const event = new ElementGeometryUpdateEvent('elementgeometryupdate', { elements, target: this });
			if (typeof this.onelementgeometryupdate === 'function') {
				this.onelementgeometryupdate.call(this, event);
			}
			this.notify(event as any);
		});
	}

	/** Set by `transferControlToOffscreen()`: the canvas then only shows its OffscreenCanvas's frames. */
	protected _transferredToOffscreen = false;

	/** getContext() without the transfer check, for this canvas's OffscreenCanvas. */
	public abstract _getContext(type: string, contextAttributes?: any): CanvasRenderingContext | null;

	/** @internal */
	public abstract _hasContext(): boolean;

	/** Sets the drawing buffer's size, as `width`/`height` do but without the transfer check. */
	public abstract _resizeBitmap(width: number, height: number): void;

	public getContext(type: string, contextAttributes?: any): CanvasRenderingContext | null {
		if (this._transferredToOffscreen) {
			throw domError('InvalidStateError', "Failed to execute 'getContext' on 'HTMLCanvasElement': Cannot get context from a canvas that has transferred its control to offscreen.");
		}
		return this._getContext(type, contextAttributes);
	}

	/**
	 * Hands drawing over to an OffscreenCanvas, which draws into this canvas's surface so its frames
	 * still show here. The canvas can't have a context, and can't be transferred twice.
	 */
	transferControlToOffscreen() {
		if (this._transferredToOffscreen) {
			throw domError('InvalidStateError', "Failed to execute 'transferControlToOffscreen' on 'HTMLCanvasElement': Cannot transfer control from a canvas for more than one time.");
		}
		if (this._hasContext()) {
			throw domError('InvalidStateError', "Failed to execute 'transferControlToOffscreen' on 'HTMLCanvasElement': Cannot transfer control from a canvas that has a rendering context.");
		}
		const offscreen = OffscreenCanvas._fromPlaceholder(this as any);
		this._transferredToOffscreen = true;
		return offscreen;
	}

	// Once the app sizes the bitmap, CSS only sizes the view.
	protected _bitmapWidthSet = false;
	protected _bitmapHeightSet = false;

	protected __bitmapSized(name: 'width' | 'height', value: any) {
		if (isPercentLength(value)) {
			return;
		}
		if (name === 'width') {
			this._bitmapWidthSet = true;
		} else {
			this._bitmapHeightSet = true;
		}
	}

	/** The axis sized from the other by the bitmap's aspect ratio: 1 height, 2 width. */
	protected _aspectAxis(): 0 | 1 | 2 {
		const autoWidth = this.style.width === 'auto';
		const autoHeight = this.style.height === 'auto';
		if (autoHeight && !autoWidth) {
			return 1;
		}
		if (autoWidth && !autoHeight) {
			return 2;
		}
		return 0;
	}

	protected _aspectSize(width: number, height: number, widthSpec: number, heightSpec: number): [number, number] {
		const bitmapWidth = this.width as number;
		const bitmapHeight = this.height as number;
		if (!(bitmapWidth > 0 && bitmapHeight > 0)) {
			return [width, height];
		}
		const axis = this._aspectAxis();
		if (axis === 1 && width > 0 && Utils.layout.getMeasureSpecMode(heightSpec) !== Utils.layout.EXACTLY) {
			return [width, clampToSpec(Math.round((width * bitmapHeight) / bitmapWidth), heightSpec)];
		}
		if (axis === 2 && height > 0 && Utils.layout.getMeasureSpecMode(widthSpec) !== Utils.layout.EXACTLY) {
			return [clampToSpec(Math.round((height * bitmapWidth) / bitmapHeight), widthSpec), height];
		}
		return [width, height];
	}

	/** CPU raster: willReadFrequently, or a bitmap under 128x129 pixels. */
	protected _software2D(willReadFrequently: boolean): boolean {
		if (willReadFrequently) {
			return true;
		}
		if ((this.constructor as typeof CanvasBase).accelerateSmallCanvases) {
			return false;
		}
		const area = (this.width as number) * (this.height as number);
		return area > 0 && area < MIN_ACCELERATED_2D_AREA;
	}

	/** A transferred canvas's size belongs to its OffscreenCanvas. */
	protected __assertCanResize(name: 'width' | 'height') {
		if (this._transferredToOffscreen) {
			throw domError('InvalidStateError', `Failed to set the '${name}' property on 'HTMLCanvasElement': Cannot resize canvas after call to transferControlToOffscreen().`);
		}
	}

	public abstract getBoundingClientRect(): {
		x: number;
		y: number;
		width: number;
		height: number;
		top: number;
		right: number;
		bottom: number;
		left: number;
	};

	setPointerCapture(pointerId: number) {
		this._assertActivePointer('setPointerCapture', pointerId);
		if (!this._pressed.has(pointerId)) {
			return;
		}
		const capture = this._captures.get(pointerId);
		if (capture) {
			capture.wanted = true;
		} else {
			this._captures.set(pointerId, { wanted: true, held: false });
		}
	}

	releasePointerCapture(pointerId: number) {
		this._assertActivePointer('releasePointerCapture', pointerId);
		const capture = this._captures.get(pointerId);
		if (capture) {
			capture.wanted = false;
		}
	}

	hasPointerCapture(pointerId: number): boolean {
		return this._captures.get(pointerId)?.wanted ?? false;
	}

	private _assertActivePointer(method: string, pointerId: number) {
		if (!this._pressed.has(pointerId) && !this._hovering.has(pointerId)) {
			throw domError('NotFoundError', `Failed to execute '${method}' on 'Element': No active pointer with the given id is found.`);
		}
	}

	/** Fires gotpointercapture or lostpointercapture ahead of the pointer's next event. */
	private _updateCapture(pointer: HostPointer) {
		const capture = this._captures.get(pointer.ptrId);
		if (!capture || capture.wanted === capture.held) {
			return;
		}
		capture.held = capture.wanted;
		if (!capture.held) {
			this._captures.delete(pointer.ptrId);
		}
		const type = capture.held ? 'gotpointercapture' : 'lostpointercapture';
		if (!this.hasListeners(type)) {
			return;
		}
		const event = new PointerEvent(type, {
			bubbles: true,
			pointerId: pointer.ptrId,
			pointerType: pointer.pointerType ?? 'touch',
			clientX: pointer.x,
			clientY: pointer.y,
			screenX: pointer.x,
			screenY: pointer.y,
			pageX: pointer.x,
			pageY: pointer.y,
			isPrimary: pointer.isPrimary,
			target: this.__target ?? this,
		});
		this.notify(Object.create(event, { eventName: { value: type }, object: { value: this, writable: true } }));
	}

	private _endCapture(pointer: HostPointer) {
		const capture = this._captures.get(pointer.ptrId);
		if (capture) {
			capture.wanted = false;
			this._updateCapture(pointer);
			this._captures.delete(pointer.ptrId);
		}
		this._pressed.delete(pointer.ptrId);
	}

	abstract toDataURL(type?: string, encoderOptions?: number): any;

	toBlob(callback: (blob: Blob | null) => void, type?: string, quality?: number): void {
		if (typeof callback !== 'function') {
			throw new TypeError("Failed to execute 'toBlob' on 'HTMLCanvasElement': parameter 1 is not of type 'Function'.");
		}
		const options = encodeOptions(type, quality);
		// Encoded now: the canvas may be drawn to before the callback.
		dataUrlToBlob(this.toDataURL(options.type, options.quality)).then(callback, () => callback(null));
	}

	focus(): boolean {
		focusedCanvas = new WeakRef(this);
		return super.focus();
	}

	blur() {
		if (focusedCanvas?.deref() === this) {
			focusedCanvas = null;
		}
	}

	getRootNode() {
		return this;
	}
}

(CanvasBase.prototype as any)[CANVAS_VIEW] = true;

let keyboardInstalled = false;

/** Sends the keys a mobile host hands over to the page. */
export function installKeyboard(listen: (onKey: (json: string) => boolean) => void) {
	if (!keyboardInstalled) {
		keyboardInstalled = true;
		listen((json) => dispatchWindowKey(JSON.parse(json), keyboardCanvas()));
	}
}
