import { XRSpace } from './space';
import type { XRGamepad, XRGamepadButton, XRHandedness, XRNativeGamepad, XRNativeInputSource, XRTargetRayMode } from './types';

function createGamepadButton(pressed: boolean, touched: boolean, value: number): XRGamepadButton {
	return Object.freeze({
		pressed: Boolean(pressed),
		touched: Boolean(touched),
		value: Number.isFinite(value) ? value : 0,
	});
}

function buildXRGamepad(native: XRNativeGamepad, timestamp: number): XRGamepad {
	const buttons = Object.freeze((native.buttons ?? []).map((b) => createGamepadButton(b.pressed, b.touched, b.value)));
	const axes = Object.freeze((native.axes ?? []).map((a) => (Number.isFinite(a) ? a : 0)));
	return Object.freeze({
		id: '',
		index: -1,
		connected: Boolean(native.connected),
		timestamp,
		mapping: 'xr-standard',
		axes,
		buttons,
		vibrationActuator: null,
	});
}

export class XRInputSource {
	/** @internal */
	readonly __id: number;
	readonly handedness: XRHandedness;
	readonly targetRayMode: XRTargetRayMode;
	readonly targetRaySpace: XRSpace;
	readonly gripSpace: XRSpace | null;
	readonly profiles: ReadonlyArray<string>;
	private _gamepad: XRGamepad | null;

	constructor(session: any, native: XRNativeInputSource, timestamp: number) {
		this.__id = native.id;
		this.handedness = native.handedness ?? 'none';
		this.targetRayMode = native.targetRayMode ?? 'tracked-pointer';
		this.targetRaySpace = new XRSpace(session, 'target-ray', native.id);
		const hasGrip = Boolean(native.gripPose) || this.targetRayMode === 'tracked-pointer';
		this.gripSpace = hasGrip ? new XRSpace(session, 'grip', native.id) : null;
		this.profiles = Object.freeze((native.profiles ?? []).slice());
		this._gamepad = native.gamepad ? buildXRGamepad(native.gamepad, timestamp) : null;
	}

	get gamepad(): XRGamepad | null {
		return this._gamepad;
	}

	/** @internal */
	__updateFromNative(native: XRNativeInputSource, timestamp: number): void {
		this._gamepad = native.gamepad ? buildXRGamepad(native.gamepad, timestamp) : null;
	}
}

export class XRInputSourceArray implements Iterable<XRInputSource> {
	/** @internal */
	private _items: XRInputSource[] = [];
	[index: number]: XRInputSource;

	constructor(initialItems: XRInputSource[] = []) {
		this._items = initialItems.slice();
		return new Proxy(this, {
			get(target, prop, receiver) {
				if (typeof prop === 'string') {
					const idx = Number(prop);
					if (Number.isInteger(idx) && idx >= 0 && String(idx) === prop) {
						return target._items[idx];
					}
				}
				const value = Reflect.get(target, prop, target);
				if (typeof value === 'function') {
					return value.bind(target);
				}
				return value;
			},
			has(target, prop) {
				if (typeof prop === 'string') {
					const idx = Number(prop);
					if (Number.isInteger(idx) && idx >= 0 && String(idx) === prop) {
						return idx < target._items.length;
					}
				}
				return Reflect.has(target, prop);
			},
			ownKeys(target) {
				const keys: (string | symbol)[] = [];
				for (let i = 0; i < target._items.length; i++) {
					keys.push(String(i));
				}
				return keys;
			},
			getOwnPropertyDescriptor(target, prop) {
				if (typeof prop === 'string') {
					const idx = Number(prop);
					if (Number.isInteger(idx) && idx >= 0 && idx < target._items.length && String(idx) === prop) {
						return {
							enumerable: true,
							configurable: true,
							writable: false,
							value: target._items[idx],
						};
					}
				}
				return Reflect.getOwnPropertyDescriptor(target, prop);
			},
		});
	}

	get length(): number {
		return this._items.length;
	}

	/** @internal */
	__setItems(items: XRInputSource[]): void {
		this._items = items.slice();
	}

	/** @internal */
	__getItems(): XRInputSource[] {
		return this._items;
	}

	entries(): IterableIterator<[number, XRInputSource]> {
		return this._items.entries();
	}

	keys(): IterableIterator<number> {
		return this._items.keys();
	}

	values(): IterableIterator<XRInputSource> {
		return this._items.values();
	}

	forEach(callbackfn: (value: XRInputSource, index: number, array: XRInputSourceArray) => void, thisArg?: any): void {
		for (let i = 0; i < this._items.length; i++) {
			callbackfn.call(thisArg, this._items[i], i, this);
		}
	}

	[Symbol.iterator](): IterableIterator<XRInputSource> {
		return this._items[Symbol.iterator]();
	}
}
