import { isUserInteractionEnabledProperty, Screen } from '@nativescript/core';
import { EventKind } from '@nativescript/core/utils/nui.tizen';
import { dispatchWindowKey, ignoreTouchEventsProperty } from './common';
import { NapiCanvas } from './napi-host';

export * from './common';
export { createSVGMatrix } from './napi-host';

declare const NativeScript: any;

/** Tizen.NUI.PointStateType */
const enum PointState {
	Down,
	Up,
	Motion,
	Leave,
	Stationary,
	Interrupted,
}

const REMOTE_TO_WEB_KEY: Record<string, string> = {
	Up: 'ArrowUp',
	Down: 'ArrowDown',
	Left: 'ArrowLeft',
	Right: 'ArrowRight',
	Return: 'Enter',
	XF86PlayBack: 'MediaPlayPause',
	XF86AudioPlay: 'MediaPlay',
	XF86AudioPause: 'MediaPause',
	XF86AudioStop: 'MediaStop',
	XF86AudioNext: 'MediaTrackNext',
	XF86AudioPrev: 'MediaTrackPrevious',
	XF86AudioForward: 'MediaFastForward',
	XF86AudioRewind: 'MediaRewind',
	XF86RaiseChannel: 'ChannelUp',
	XF86LowerChannel: 'ChannelDown',
	XF86Red: 'ColorF0Red',
	XF86Green: 'ColorF1Green',
	XF86Yellow: 'ColorF2Yellow',
	XF86Blue: 'ColorF3Blue',
};

export class Canvas extends NapiCanvas {
	private _ignoreTouchEvents = false;
	private _down = false;
	private _held = new Set<string>();

	constructor(nativeInstance?: any) {
		super();
		this._attachHost(nativeInstance ?? new global.CanvasModule.NSCCanvas());
	}

	createNativeView() {
		if (!this._canvas) {
			this._attachHost(new global.CanvasModule.NSCCanvas());
		}
		const { NativeGLView } = NativeScript;
		const view = new NativeGLView(...this._canvas.viewArguments());
		this._canvas.setView(NativeGLView.RequestRender, view.Address);
		const scale = Screen.mainScreen.scale;
		this._onViewScale(scale, scale);
		return view;
	}

	initNativeView(): void {
		super.initNativeView();
		const ref = new WeakRef(this);
		this.nativeViewProtected.on(EventKind.Touch, (state: PointState, x: number, y: number) => ref.deref()?._onTouch(state, x, y) ?? false);
	}

	disposeNativeView(): void {
		this._canvas?.setView(0, 0);
		this._held.clear();
		super.disposeNativeView();
	}

	[ignoreTouchEventsProperty.setNative](value: boolean) {
		this._ignoreTouchEvents = value;
	}

	[isUserInteractionEnabledProperty.setNative](value: boolean) {
		(super[isUserInteractionEnabledProperty.setNative] as any)?.call(this, value);
		this._ignoreTouchEvents = !value;
	}

	private _onTouch(state: PointState, px: number, py: number): boolean {
		if (!this._canvas || this._ignoreTouchEvents) {
			return false;
		}
		const scale = Screen.mainScreen.scale;
		const pointer = { ptrId: 0, x: px / scale, y: py / scale, isPrimary: true, pointerType: 'mouse' };
		switch (state) {
			case PointState.Down:
				this._down = true;
				this._handleEvents({ event: 'down', button: 0, buttons: 1, ...pointer });
				break;
			case PointState.Motion:
				this._handleEvents({ event: 'move', pointers: [{ button: -1, buttons: this._down ? 1 : 0, ...pointer }] });
				break;
			case PointState.Up:
				this._down = false;
				this._handleEvents({ event: 'up', button: 0, buttons: 0, ...pointer });
				break;
			case PointState.Interrupted:
				this._down = false;
				this._handleEvents({ event: 'cancel', ...pointer });
				break;
		}
		return true;
	}

	// The remote's keys, while the canvas or a view in it has the focus.
	_onRemoteKey(name: string, pressed: boolean): boolean {
		const key = REMOTE_TO_WEB_KEY[name] ?? name;
		const repeat = pressed && this._held.has(key);
		pressed ? this._held.add(key) : this._held.delete(key);
		const code = /^\d$/.test(key) ? `Digit${key}` : key;
		return dispatchWindowKey({ phase: pressed ? 'down' : 'up', key, code, repeat, shiftKey: false, ctrlKey: false, altKey: false, metaKey: false }, this);
	}

	onLayout(left: number, top: number, right: number, bottom: number) {
		super.onLayout(left, top, right, bottom);
		const scale = Screen.mainScreen.scale;
		this._onViewScale(scale, scale);
		this._onViewSize((right - left) / scale, (bottom - top) / scale);
	}

	_rectOf(nativeView: any) {
		const view = nativeView?.view ?? nativeView;
		if (!view?.ScreenPosition) {
			return null;
		}
		const scale = Screen.mainScreen.scale;
		const at = view.ScreenPosition;
		const size = view.Size;
		return { x: at.X / scale, y: at.Y / scale, width: size.Width / scale, height: size.Height / scale };
	}
}
