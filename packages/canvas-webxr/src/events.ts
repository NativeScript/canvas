import type { XRRigidTransform } from './math';

export interface XREventInit {
	bubbles?: boolean;
	cancelable?: boolean;
	composed?: boolean;
}

export type XREventListener = ((event: any) => void) | { handleEvent(event: any): void };

const NativeEvent: typeof Event | undefined = typeof (globalThis as any).Event === 'function' ? (globalThis as any).Event : undefined;

export class XREvent {
	readonly type: string;
	readonly bubbles: boolean;
	readonly cancelable: boolean;
	readonly composed: boolean;
	readonly timeStamp: number;
	defaultPrevented = false;
	target: any = null;
	currentTarget: any = null;
	private _immediatePropagationStopped = false;

	constructor(type: string, init?: XREventInit) {
		this.type = String(type);
		this.bubbles = Boolean(init?.bubbles);
		this.cancelable = Boolean(init?.cancelable);
		this.composed = Boolean(init?.composed);
		this.timeStamp = typeof performance !== 'undefined' && typeof performance.now === 'function' ? performance.now() : Date.now();
	}

	preventDefault(): void {
		if (this.cancelable) {
			this.defaultPrevented = true;
		}
	}

	stopPropagation(): void {
		// WebXR events do not bubble in a DOM tree.
	}

	stopImmediatePropagation(): void {
		this._immediatePropagationStopped = true;
	}

	get __immediatePropagationStopped(): boolean {
		return this._immediatePropagationStopped;
	}
}

export function createSimpleEvent(type: string): Event {
	if (NativeEvent) {
		try {
			return new NativeEvent(type);
		} catch {
			// Fallback below
		}
	}
	return new XREvent(type) as unknown as Event;
}

interface ListenerEntry {
	listener: XREventListener;
	once: boolean;
	capture: boolean;
}

const NativeEventTarget: (new () => EventTarget) | undefined = typeof (globalThis as any).EventTarget === 'function' ? (globalThis as any).EventTarget : undefined;

export class XREventTarget {
	private _listeners = new Map<string, ListenerEntry[]>();
	private _handlers = new Map<string, ((event: any) => void) | null>();

	addEventListener(type: string, listener: XREventListener | null, options?: boolean | AddEventListenerOptions): void {
		if (!listener) return;
		const capture = typeof options === 'boolean' ? options : Boolean(options?.capture);
		const once = typeof options === 'object' && options !== null ? Boolean(options.once) : false;
		let list = this._listeners.get(type);
		if (!list) {
			list = [];
			this._listeners.set(type, list);
		}
		if (list.some((entry) => entry.listener === listener && entry.capture === capture)) {
			return;
		}
		list.push({ listener, once, capture });
	}

	removeEventListener(type: string, listener: XREventListener | null, options?: boolean | EventListenerOptions): void {
		if (!listener) return;
		const capture = typeof options === 'boolean' ? options : Boolean(options?.capture);
		const list = this._listeners.get(type);
		if (!list) return;
		const idx = list.findIndex((entry) => entry.listener === listener && entry.capture === capture);
		if (idx !== -1) {
			list.splice(idx, 1);
		}
	}

	dispatchEvent(event: Event | XREvent): boolean {
		if (!event || typeof event.type !== 'string') {
			throw new TypeError('dispatchEvent requires an Event object');
		}
		try {
			Object.defineProperty(event, 'target', { value: this, configurable: true, writable: true });
			Object.defineProperty(event, 'currentTarget', { value: this, configurable: true, writable: true });
		} catch {
			// Native Event target may be non-configurable; ignore
		}

		const inlineHandler = this._handlers.get(event.type);
		if (typeof inlineHandler === 'function') {
			try {
				inlineHandler.call(this, event);
			} catch (err) {
				console.error(err);
			}
		}

		const list = this._listeners.get(event.type);
		if (list && list.length > 0) {
			const snapshot = list.slice();
			for (const entry of snapshot) {
				if ((event as XREvent).__immediatePropagationStopped) {
					break;
				}
				if (entry.once) {
					this.removeEventListener(event.type, entry.listener, entry.capture);
				}
				try {
					if (typeof entry.listener === 'function') {
						entry.listener.call(this, event);
					} else if (typeof entry.listener.handleEvent === 'function') {
						entry.listener.handleEvent(event);
					}
				} catch (err) {
					console.error(err);
				}
			}
		}

		return !event.defaultPrevented;
	}

	protected _getEventHandler(type: string): ((event: any) => void) | null {
		return this._handlers.get(type) ?? null;
	}

	protected _setEventHandler(type: string, handler: ((event: any) => void) | null): void {
		this._handlers.set(type, typeof handler === 'function' ? handler : null);
	}
}

// Keep prototype compatible with instanceof EventTarget when global EventTarget exists
if (NativeEventTarget && typeof Object.setPrototypeOf === 'function') {
	Object.setPrototypeOf(XREventTarget.prototype, NativeEventTarget.prototype);
}

export interface XRSessionEventInit extends XREventInit {
	session: any;
}

export class XRSessionEvent extends XREvent {
	readonly session: any;

	constructor(type: string, eventInitDict: XRSessionEventInit) {
		if (!eventInitDict || !eventInitDict.session) {
			throw new TypeError("XRSessionEvent requires a 'session' in eventInitDict");
		}
		super(type, eventInitDict);
		this.session = eventInitDict.session;
	}
}

export interface XRInputSourceEventInit extends XREventInit {
	frame: any;
	inputSource: any;
}

export class XRInputSourceEvent extends XREvent {
	readonly frame: any;
	readonly inputSource: any;

	constructor(type: string, eventInitDict: XRInputSourceEventInit) {
		if (!eventInitDict || !eventInitDict.frame || !eventInitDict.inputSource) {
			throw new TypeError("XRInputSourceEvent requires 'frame' and 'inputSource' in eventInitDict");
		}
		super(type, eventInitDict);
		this.frame = eventInitDict.frame;
		this.inputSource = eventInitDict.inputSource;
	}
}

export interface XRInputSourcesChangeEventInit extends XREventInit {
	session: any;
	added: ReadonlyArray<any>;
	removed: ReadonlyArray<any>;
}

export class XRInputSourcesChangeEvent extends XREvent {
	readonly session: any;
	readonly added: ReadonlyArray<any>;
	readonly removed: ReadonlyArray<any>;

	constructor(type: string, eventInitDict: XRInputSourcesChangeEventInit) {
		if (!eventInitDict || !eventInitDict.session || !Array.isArray(eventInitDict.added) || !Array.isArray(eventInitDict.removed)) {
			throw new TypeError("XRInputSourcesChangeEvent requires 'session', 'added', and 'removed' in eventInitDict");
		}
		super(type, eventInitDict);
		this.session = eventInitDict.session;
		this.added = Object.freeze(eventInitDict.added.slice());
		this.removed = Object.freeze(eventInitDict.removed.slice());
	}
}

export interface XRReferenceSpaceEventInit extends XREventInit {
	referenceSpace: any;
	transform?: XRRigidTransform | null;
}

export class XRReferenceSpaceEvent extends XREvent {
	readonly referenceSpace: any;
	readonly transform: XRRigidTransform | null;

	constructor(type: string, eventInitDict: XRReferenceSpaceEventInit) {
		if (!eventInitDict || !eventInitDict.referenceSpace) {
			throw new TypeError("XRReferenceSpaceEvent requires 'referenceSpace' in eventInitDict");
		}
		super(type, eventInitDict);
		this.referenceSpace = eventInitDict.referenceSpace;
		this.transform = eventInitDict.transform ?? null;
	}
}
