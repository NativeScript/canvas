import { Color, isUserInteractionEnabledProperty, Screen } from '@nativescript/core';
import { offNodeEvent, onNodeEvent, setColor, setValues, Int } from '@nativescript/core/utils/arkui.harmonyos';
import { dispatchWindowKey, ignoreTouchEventsProperty } from './common';
import { harmonyKey } from './keys.harmonyos';
import { NapiCanvas } from './napi-host';

export * from './common';
export { createSVGMatrix } from './napi-host';

declare const interop: any;
declare const ArkUI_NodeEventType: any, ArkUI_NodeAttributeType: any, ArkUI_IntOffset: any, ArkUI_IntSize: any;
declare const OH_ArkUI_NodeUtils_GetPositionWithTranslateInWindow: any, OH_ArkUI_NodeUtils_GetLayoutSize: any;
declare const OH_ArkUI_NodeEvent_GetInputEvent: any, OH_ArkUI_KeyEvent_GetType: any, OH_ArkUI_KeyEvent_GetKeyCode: any, OH_ArkUI_KeyEvent_GetUnicode: any;
declare const ns_event_int: (event: any, index: number) => number, ns_event_return: (event: any, value: number) => void;

type PointerType = 'mouse' | 'pen' | 'touch';

const enum Tool {
	Pen = 2,
	Mouse = 3,
}

const enum TouchAction {
	Cancel = 0,
	Down = 1,
	Move = 2,
	Up = 3,
}

const enum MouseAction {
	Press = 1,
	Release = 2,
	Move = 3,
	Cancel = 13,
}

const enum KeyType {
	Up = 1,
}

const ARKUI_TO_WEB_BUTTON: Record<number, [button: number, buttonsBit: number]> = { 1: [0, 1], 2: [2, 2], 3: [1, 4], 4: [3, 8], 5: [4, 16] };

const WHEEL_NOTCH_PIXELS = 100;
const WHEEL_NOTCH_DEGREES = 15;
const WHEEL_PIXELS_PER_DEGREE = WHEEL_NOTCH_PIXELS / WHEEL_NOTCH_DEGREES;

const DROPPED_FRAME_DELAY = 50;
const TOUCH_FIELDS = 6;
const TOUCH_HEADER = 3;

interface Pointer {
	ptrId: number;
	x: number;
	y: number;
	pressure: number;
	tiltX: number;
	tiltY: number;
	isPrimary: boolean;
	pointerType: PointerType;
}

const modifiers = { shiftKey: false, ctrlKey: false, altKey: false, metaKey: false };
const MODIFIER_OF: Record<string, keyof typeof modifiers> = { Shift: 'shiftKey', Control: 'ctrlKey', Alt: 'altKey', Meta: 'metaKey' };
const held = new Set<string>();
// Some OpenHarmony systems never return a texture's buffers.
let texturesStarve = false;

export class Canvas extends NapiCanvas {
	static threaded2D = true;
	static threadedWebGL = true;

	private _ignoreTouchEvents = false;
	private _fingers = new Map<number, Pointer>();
	private _primary = -1;
	private _buttons = 0;
	private _isSurface = false;
	private _mouseAt: [number, number] = [0, 0];

	constructor(nativeInstance?: any) {
		super();
		this._attachHost(nativeInstance ?? new global.CanvasModule.NSCCanvas());
	}

	// @ts-ignore
	get harmonyos() {
		return this.nativeView;
	}

	createNativeView() {
		if (!this._canvas) {
			this._attachHost(new global.CanvasModule.NSCCanvas());
		}
		const ref = new WeakRef(this);
		this._isSurface = Canvas.useSurface || texturesStarve;
		const node = this._canvas.createNode(this._isSurface, () => setTimeout(() => ref.deref()?._showDropped(), DROPPED_FRAME_DELAY));
		if (!node) {
			throw new Error('The canvas could not create its XComponent');
		}
		const scale = Screen.mainScreen.scale;
		this._onViewScale(scale, scale);
		return new interop.Pointer(node);
	}

	initNativeView(): void {
		super.initNativeView();
		const widget = (this as any)._widget;
		const types = ArkUI_NodeEventType;
		const ref = new WeakRef(this);
		const on = (type: number, handler: (canvas: Canvas, event: any) => void) =>
			onNodeEvent(widget, type, (event: any) => {
				const canvas = ref.deref();
				if (canvas?._canvas && !canvas._ignoreTouchEvents) {
					handler(canvas, event);
				}
			});
		// A surface node is black by default.
		setColor(widget, ArkUI_NodeAttributeType.BACKGROUND_COLOR, new Color('transparent'));
		setValues(widget, ArkUI_NodeAttributeType.FOCUSABLE, [new Int(1)]);
		setValues(widget, ArkUI_NodeAttributeType.FOCUS_ON_TOUCH, [new Int(1)]);
		on(types.TOUCH_EVENT, (canvas, event) => canvas._onTouch(canvas._canvas.readTouch(event.toNumber())));
		on(types.ON_MOUSE, (canvas, event) => canvas._onMouse(canvas._canvas.readMouse(event.toNumber())));
		on(types.ON_HOVER, (canvas, event) => canvas._onHover(ns_event_int(event, 0) !== 0));
		on(types.ON_AXIS, (canvas, event) => canvas._onWheel(canvas._canvas.readWheel(event.toNumber())));
		on(types.ON_KEY_EVENT, (canvas, event) => {
			if (canvas._onKey(OH_ArkUI_NodeEvent_GetInputEvent(event))) {
				ns_event_return(event, 1);
			}
		});
	}

	private _showDropped() {
		if (this._canvas?.showDropped() === false && !this._isSurface) {
			texturesStarve = true;
			this._replaceNode();
		}
	}

	private _replaceNode() {
		const parent: any = this.parent;
		if (!parent) {
			return;
		}
		let index = 0;
		parent.eachChild((child: any) => child !== this && ++index > 0);
		const observers: any[] = Object.values(this._gestureObservers).flat();
		for (const observer of observers) {
			observer._detach();
		}
		this._stopInput();
		parent._removeViewFromNativeVisualTree(this);
		this.setNativeView(this.createNativeView());
		(this as any)._isAddedToNativeVisualTree = parent._addViewToNativeVisualTree(this, parent._childIndexToNativeChildIndex(index));
		for (const observer of observers) {
			observer._attach(observer.type);
		}
		this.requestLayout();
	}

	disposeNativeView(): void {
		this._stopInput();
		super.disposeNativeView();
	}

	private _stopInput() {
		const widget = (this as any)._widget;
		const { TOUCH_EVENT, ON_MOUSE, ON_HOVER, ON_AXIS, ON_KEY_EVENT } = ArkUI_NodeEventType;
		for (const type of [TOUCH_EVENT, ON_MOUSE, ON_HOVER, ON_AXIS, ON_KEY_EVENT]) {
			offNodeEvent(widget, type);
		}
		this._fingers.clear();
	}

	[ignoreTouchEventsProperty.setNative](value: boolean) {
		this._ignoreTouchEvents = value;
	}

	[isUserInteractionEnabledProperty.setNative](value: boolean) {
		(super[isUserInteractionEnabledProperty.setNative] as any)?.call(this, value);
		this._ignoreTouchEvents = !value;
	}

	private _onTouch(data: number[]) {
		const [action, tool, changedId] = data;
		if (tool === Tool.Mouse) {
			return;
		}
		const scale = Screen.mainScreen.scale;
		const pointerType: PointerType = tool === Tool.Pen ? 'pen' : 'touch';
		const pointers: Pointer[] = [];
		for (let i = TOUCH_HEADER; i < data.length; i += TOUCH_FIELDS) {
			const ptrId = data[i];
			if (this._fingers.size === 0 && action === TouchAction.Down) {
				this._primary = ptrId;
			}
			pointers.push({ ptrId, x: data[i + 1] / scale, y: data[i + 2] / scale, pressure: data[i + 3], tiltX: data[i + 4], tiltY: data[i + 5], isPrimary: ptrId === this._primary, pointerType });
		}
		switch (action) {
			case TouchAction.Down:
				// Before API 15 the event doesn't say which finger is new.
				for (const pointer of pointers) {
					if (!this._fingers.has(pointer.ptrId)) {
						this._fingers.set(pointer.ptrId, pointer);
						this._handleEvents({ event: 'down', button: 0, buttons: 1, ...pointer });
					}
				}
				break;
			case TouchAction.Move: {
				const moved = pointers.filter((pointer) => this._fingers.has(pointer.ptrId));
				for (const pointer of moved) {
					this._fingers.set(pointer.ptrId, pointer);
				}
				this._handleEvents({ event: 'move', pointers: moved.map((pointer) => ({ button: -1, buttons: 1, ...pointer })) });
				break;
			}
			case TouchAction.Up: {
				const pointer = pointers.find((candidate) => candidate.ptrId === changedId) ?? pointers[0];
				if (pointer && this._fingers.delete(pointer.ptrId)) {
					this._handleEvents({ event: 'up', button: 0, buttons: 0, ...pointer });
				}
				break;
			}
			case TouchAction.Cancel:
				for (const pointer of this._fingers.values()) {
					this._handleEvents({ event: 'cancel', ...pointer });
				}
				this._fingers.clear();
				break;
		}
	}

	private _mouse(x: number, y: number) {
		this._mouseAt = [x, y];
		return { ptrId: 0, x, y, isPrimary: true, pointerType: 'mouse', ...modifiers };
	}

	private _onMouse([action, pressed, px, py]: number[]) {
		const scale = Screen.mainScreen.scale;
		const pointer = this._mouse(px / scale, py / scale);
		const [button, bit] = ARKUI_TO_WEB_BUTTON[pressed] ?? [0, 0];
		switch (action) {
			case MouseAction.Press:
				this._buttons |= bit;
				this._handleEvents({ event: 'down', button, buttons: this._buttons, ...pointer });
				break;
			case MouseAction.Release:
				this._buttons &= ~bit;
				this._handleEvents({ event: 'up', button, buttons: this._buttons, ...pointer });
				break;
			case MouseAction.Move:
				this._handleEvents({ event: 'move', pointers: [{ button: -1, buttons: this._buttons, ...pointer }] });
				break;
			case MouseAction.Cancel:
				this._buttons = 0;
				this._handleEvents({ event: 'cancel', ...pointer });
				break;
		}
	}

	private _onHover(inside: boolean) {
		this._handleEvents({ event: inside ? 'enter' : 'leave', ...this._mouse(...this._mouseAt) });
	}

	private _onWheel([dx, dy, px, py]: number[]) {
		if (!dx && !dy) {
			return;
		}
		const scale = Screen.mainScreen.scale;
		this._handleEvents({ event: 'wheel', deltaX: dx * WHEEL_PIXELS_PER_DEGREE, deltaY: dy * WHEEL_PIXELS_PER_DEGREE, deltaMode: 0, ...this._mouse(px / scale, py / scale) });
	}

	private _onKey(input: any): boolean {
		const phase = OH_ArkUI_KeyEvent_GetType(input) === KeyType.Up ? 'up' : 'down';
		const { key, code } = harmonyKey(OH_ArkUI_KeyEvent_GetKeyCode(input), OH_ArkUI_KeyEvent_GetUnicode(input));
		const down = phase === 'down';
		const repeat = down && held.has(code);
		if (down) {
			held.add(code);
		} else {
			held.delete(code);
		}
		const modifier = MODIFIER_OF[key];
		if (modifier) {
			modifiers[modifier] = down;
		}
		return dispatchWindowKey({ phase, key, code, repeat, ...modifiers }, this);
	}

	onLayout(left: number, top: number, right: number, bottom: number) {
		super.onLayout(left, top, right, bottom);
		const scale = Screen.mainScreen.scale;
		this._onViewScale(scale, scale);
		this._onViewSize((right - left) / scale, (bottom - top) / scale);
	}

	_rectOf(nativeView: any) {
		if (!nativeView) {
			return null;
		}
		const scale = Screen.mainScreen.scale;
		const origin = new ArkUI_IntOffset();
		const size = new ArkUI_IntSize();
		if (OH_ArkUI_NodeUtils_GetPositionWithTranslateInWindow(nativeView, origin) !== 0 || OH_ArkUI_NodeUtils_GetLayoutSize(nativeView, size) !== 0) {
			return null;
		}
		return { x: origin.x / scale, y: origin.y / scale, width: size.width / scale, height: size.height / scale };
	}
}
