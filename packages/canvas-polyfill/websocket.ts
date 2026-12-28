const CONNECTING = 0;
const OPEN = 1;
const CLOSING = 2;
const CLOSED = 3;

const NORMAL = 1000;
const NO_STATUS = 1005;
const ABNORMAL = 1006;

const EVENT_OPEN = 0;
const EVENT_MESSAGE = 1;
const EVENT_ERROR = 2;
const EVENT_CLOSE = 3;

declare const okio: any;

type OnEvent = (event: number, data: any, code: number) => void;

interface Connection {
	bufferedAmount(): number;
	send(data: string | ArrayBuffer, offset: number, length: number): void;
	close(code: number, reason: string): void;
	cancel(): void;
}

const scope = globalThis as any;
// The Windows and Linux runtimes have one. Elsewhere it comes from the plugin, when the app has it.
let NativeWebSocket = scope.WebSocket;
if (!NativeWebSocket) {
	try {
		NativeWebSocket = require('@valor/nativescript-websockets/websocket').WebSocket;
	} catch (e) {}
}

function connect(url: string, protocols: string[], options: any, onEvent: OnEvent): Connection {
	const socket = new NativeWebSocket(url, protocols, options);
	const apple = !__ANDROID__ && socket.nativeBridge?.nativeSocket;
	if (apple && !NSThread.isMainThread) {
		onEvent = onThisRunLoop(apple, onEvent);
	}
	let closed: { code: number; reason: string } | null = null;
	socket.binaryType = 'arraybuffer';
	socket.addEventListener('open', () => onEvent(EVENT_OPEN, socket.protocol ?? '', 0));
	socket.addEventListener('message', ({ data }: any) => onEvent(EVENT_MESSAGE, data, 0));
	socket.addEventListener('error', ({ message }: any) => onEvent(EVENT_ERROR, message?.localizedDescription ?? message, 0));
	socket.addEventListener('close', ({ code, reason, wasClean }: any) => {
		if (wasClean) {
			onEvent(EVENT_CLOSE, reason ?? '', code);
		} else if (apple && closed && code !== undefined) {
			// The plugin does not pass on the server's answer to a close, only that the stream ended.
			onEvent(EVENT_CLOSE, closed.reason, closed.code);
		} else {
			onEvent(EVENT_ERROR, reason, 0);
		}
	});
	const connection: Connection = {
		bufferedAmount: () => socket.bufferedAmount ?? 0,
		send: (data, offset, length) => socket.send(typeof data === 'string' || length === data.byteLength ? data : data.slice(offset, offset + length)),
		close(code, reason) {
			closed = { code: code === NO_STATUS ? NORMAL : code, reason };
			socket.close(closed.code, reason);
		},
		cancel: () => socket.close(),
	};
	return __ANDROID__ && socket.nativeBridge ? adaptOkHttp(socket, connection) : connection;
}

/** In a worker the plugin's events come from a concurrent queue. */
function onThisRunLoop(native: any, onEvent: OnEvent): OnEvent {
	const queue = NSOperationQueue.new();
	queue.maxConcurrentOperationCount = 1;
	native.setDelegateOperationQueue(queue);
	const loop = CFRunLoopGetCurrent();
	return (event, data, code) => {
		CFRunLoopPerformBlock(loop, kCFRunLoopDefaultMode, () => onEvent(event, data, code));
		CFRunLoopWakeUp(loop);
	};
}

function adaptOkHttp(socket: any, connection: Connection): Connection {
	const bridge = socket.nativeBridge;
	const { onOpen, onClosed } = bridge;
	// The plugin reports the HTTP version as the subprotocol.
	bridge.onOpen = (native: any, response: any) => onOpen.call(bridge, native, { protocol: () => response.header('Sec-WebSocket-Protocol') ?? '' });
	// It closes on OkHttp's thread.
	bridge.onClosed = (...args: any[]) => bridge.scheduleToThread(() => onClosed.apply(bridge, args));
	return {
		...connection,
		bufferedAmount: () => Number(bridge.nativeWs.queueSize()),
		send(data, offset, length) {
			if (typeof data === 'string') {
				bridge.nativeWs.send(data);
			} else {
				// One call for the message, where the plugin makes one a byte.
				bridge.nativeWs.send(okio.ByteString.of(length === data.byteLength ? data : data.slice(offset, offset + length)));
			}
		},
		cancel: () => bridge.nativeWs.cancel(),
	};
}

function exception(name: string, message: string): Error {
	if (typeof scope.DOMException === 'function') {
		return new scope.DOMException(message, name);
	}
	const error = new Error(message);
	error.name = name;
	return error;
}

const BaseEvent: any =
	scope.Event ??
	class {
		type: string;
		constructor(type: string) {
			this.type = type;
		}
	};

const MessageEvent: any =
	scope.MessageEvent ??
	class MessageEvent extends BaseEvent {
		data: any;
		origin: string;
		lastEventId: string;
		source: any;
		ports: any[];
		constructor(type: string, init: any = {}) {
			super(type, init);
			this.data = init.data ?? null;
			this.origin = init.origin ?? '';
			this.lastEventId = init.lastEventId ?? '';
			this.source = init.source ?? null;
			this.ports = init.ports ?? [];
		}
	};

const CloseEvent: any =
	scope.CloseEvent ??
	class CloseEvent extends BaseEvent {
		wasClean: boolean;
		code: number;
		reason: string;
		constructor(type: string, init: any = {}) {
			super(type, init);
			this.wasClean = init.wasClean ?? false;
			this.code = init.code ?? 0;
			this.reason = init.reason ?? '';
		}
	};

/** With unpaired surrogates replaced, as they have no UTF-8 form. */
function wellFormed(text: string): string {
	return text.replace(/[\uD800-\uDBFF][\uDC00-\uDFFF]|[\uD800-\uDFFF]/g, (match) => (match.length === 2 ? match : '\uFFFD'));
}

function utf8Length(text: string): number {
	let length = text.length;
	for (let i = 0; i < text.length; i++) {
		const code = text.charCodeAt(i);
		// Each half of a surrogate pair counts 2.
		length += code < 0x80 ? 0 : code < 0x800 || (code & 0xf800) === 0xd800 ? 1 : 2;
	}
	return length;
}

const TOKEN = /^[!#$%&'*+\-.^_`|~0-9A-Za-z]+$/;

interface Listener {
	callback: any;
	once: boolean;
	handler?: boolean;
}

class WebSocketImpl {
	static readonly CONNECTING = CONNECTING;
	static readonly OPEN = OPEN;
	static readonly CLOSING = CLOSING;
	static readonly CLOSED = CLOSED;

	readonly CONNECTING = CONNECTING;
	readonly OPEN = OPEN;
	readonly CLOSING = CLOSING;
	readonly CLOSED = CLOSED;

	readonly url: string;
	readonly extensions = '';

	private _connection: Connection | null = null;
	private _state = CONNECTING;
	private _protocols: string[];
	private _protocol = '';
	private _origin: string;
	private _binaryType: 'blob' | 'arraybuffer' = 'blob';
	private _unsent = 0;
	private _opened = false;
	private _closedWithoutCode = false;
	private _listeners: Record<string, Listener[]> = {};

	/** `options` go to the native socket: @valor/nativescript-websockets takes `headers` and `ssl`. */
	constructor(url: string | URL, protocols: string | string[] = [], options?: any) {
		let parsed: URL;
		try {
			parsed = new URL(String(url));
		} catch (e) {
			throw exception('SyntaxError', `Failed to construct 'WebSocket': The URL '${url}' is invalid.`);
		}
		const href = parsed.href.replace(/^http/, 'ws');
		if (!/^wss?:/.test(href)) {
			throw exception('SyntaxError', `Failed to construct 'WebSocket': The URL's scheme must be either 'http', 'https', 'ws', or 'wss'. '${parsed.protocol}' is not allowed.`);
		}
		if (href.includes('#')) {
			throw exception('SyntaxError', `Failed to construct 'WebSocket': The URL contains a fragment identifier ('${parsed.hash.slice(1)}'). Fragment identifiers are not allowed in WebSocket URLs.`);
		}
		const list = (typeof protocols === 'string' ? [protocols] : Array.from(protocols)).map(String);
		list.forEach((protocol, i) => {
			if (!TOKEN.test(protocol)) {
				throw exception('SyntaxError', `Failed to construct 'WebSocket': The subprotocol '${protocol}' is invalid.`);
			}
			if (list.indexOf(protocol) !== i) {
				throw exception('SyntaxError', `Failed to construct 'WebSocket': The subprotocol '${protocol}' is duplicated.`);
			}
		});
		this.url = href;
		this._origin = href.replace(/^(wss?:\/\/)(?:[^/?@]*@)?([^/?]*).*$/, '$1$2');
		this._protocols = list;
		const onEvent: OnEvent = (event, data, code) => this._onEvent(event, data, code);
		try {
			this._connection = connect(href, list, options, onEvent);
		} catch (e) {
			setTimeout(() => this._fail(String(e)));
		}
	}

	get readyState(): number {
		return this._state;
	}

	get protocol(): string {
		return this._protocol;
	}

	get bufferedAmount(): number {
		return this._unsent + (this._connection?.bufferedAmount() ?? 0);
	}

	get binaryType(): 'blob' | 'arraybuffer' {
		return this._binaryType;
	}

	set binaryType(value: 'blob' | 'arraybuffer') {
		if (value === 'blob' || value === 'arraybuffer') {
			this._binaryType = value;
		}
	}

	send(data: string | ArrayBuffer | ArrayBufferView | Blob): void {
		if (arguments.length === 0) {
			throw new TypeError(`Failed to execute 'send' on 'WebSocket': 1 argument required, but only 0 present.`);
		}
		if (this._state === CONNECTING) {
			throw exception('InvalidStateError', `Failed to execute 'send' on 'WebSocket': Still in CONNECTING state.`);
		}
		const blob = (data as any)?.constructor?.InternalAccessor?.getBuffer?.(data);
		const bytes = blob ?? data;
		let payload: string | ArrayBuffer;
		let offset = 0;
		let length: number;
		if (ArrayBuffer.isView(bytes)) {
			payload = bytes.buffer as ArrayBuffer;
			offset = bytes.byteOffset;
			length = bytes.byteLength;
		} else if (bytes instanceof ArrayBuffer) {
			payload = bytes;
			length = bytes.byteLength;
		} else {
			payload = wellFormed(String(bytes));
			length = this._state === OPEN ? 0 : utf8Length(payload);
		}
		if (this._state === OPEN) {
			this._connection!.send(payload, offset, length);
		} else {
			this._unsent += length;
		}
	}

	close(code?: number, reason?: string): void {
		if (code !== undefined) {
			code = Math.round(Math.min(65535, Math.max(0, Number(code) || 0)));
			if (code !== NORMAL && (code < 3000 || code > 4999)) {
				throw exception('InvalidAccessError', `Failed to execute 'close' on 'WebSocket': The close code must be either 1000, or between 3000 and 4999. ${code} is neither.`);
			}
		}
		const text = reason === undefined ? '' : wellFormed(String(reason));
		if (utf8Length(text) > 123) {
			throw exception('SyntaxError', `Failed to execute 'close' on 'WebSocket': The close reason must not be greater than 123 UTF-8 bytes.`);
		}
		if (this._state >= CLOSING) {
			return;
		}
		const connecting = this._state === CONNECTING;
		this._state = CLOSING;
		if (connecting) {
			this._connection?.cancel();
			return;
		}
		this._closedWithoutCode = code === undefined && text === '';
		this._connection!.close(this._closedWithoutCode ? NO_STATUS : (code ?? NORMAL), text);
	}

	private _onEvent(event: number, data: any, code: number) {
		if (this._state === CLOSED) {
			return;
		}
		if (event === EVENT_OPEN) {
			if (this._state !== CONNECTING) {
				return;
			}
			if (this._protocols.length ? !this._protocols.includes(data) : data !== '') {
				this._connection!.cancel();
				this._fail(data === '' ? 'no subprotocol in the response' : `the response has the subprotocol '${data}', which was not requested`);
				return;
			}
			this._protocol = data;
			this._state = OPEN;
			this._opened = true;
			this.dispatchEvent(new BaseEvent('open'));
		} else if (event === EVENT_MESSAGE) {
			if (this._state === OPEN) {
				const message = typeof data === 'string' || this._binaryType === 'arraybuffer' ? data : new Blob([data]);
				this.dispatchEvent(new MessageEvent('message', { data: message, origin: this._origin }));
			}
		} else if (event === EVENT_ERROR || !this._opened) {
			this._fail(data);
		} else {
			// 1000 is sent for a close without a code, and the server answers with the same.
			const noStatus = this._closedWithoutCode && code === NORMAL;
			this._finish(noStatus ? NO_STATUS : code, noStatus ? '' : data, true);
		}
	}

	private _fail(message: string) {
		if (this._state !== CLOSED) {
			console.error(`WebSocket connection to '${this.url}' failed: ${this._state === CLOSING ? 'closed before it was established' : message}`);
			this._state = CLOSED;
			this.dispatchEvent(new BaseEvent('error'));
			this._finish(ABNORMAL, '', false);
		}
	}

	private _finish(code: number, reason: string, wasClean: boolean) {
		this._state = CLOSED;
		this._unsent = this.bufferedAmount;
		this._connection = null;
		this.dispatchEvent(new CloseEvent('close', { code, reason, wasClean }));
	}

	addEventListener(type: string, callback: any, options?: boolean | AddEventListenerOptions) {
		const listeners = (this._listeners[type] ??= []);
		if (callback != null && !listeners.some((listener) => listener.callback === callback && !listener.handler)) {
			listeners.push({ callback, once: typeof options === 'object' && !!options?.once });
		}
	}

	removeEventListener(type: string, callback: any) {
		this._listeners[type] = (this._listeners[type] ?? []).filter((listener) => listener.callback !== callback || listener.handler);
	}

	dispatchEvent(event: any): boolean {
		for (const name of ['target', 'currentTarget', 'srcElement']) {
			Object.defineProperty(event, name, { value: this, configurable: true });
		}
		for (const listener of (this._listeners[event.type] ?? []).slice()) {
			if (!this._listeners[event.type].includes(listener)) {
				continue;
			}
			if (listener.once) {
				this.removeEventListener(event.type, listener.callback);
			}
			try {
				if (typeof listener.callback === 'function') {
					listener.callback.call(this, event);
				} else {
					listener.callback.handleEvent(event);
				}
			} catch (e) {
				setTimeout(() => {
					throw e;
				});
			}
		}
		return !event.defaultPrevented;
	}

	get [Symbol.toStringTag]() {
		return 'WebSocket';
	}
}

for (const type of ['open', 'message', 'error', 'close']) {
	Object.defineProperty(WebSocketImpl.prototype, `on${type}`, {
		get(this: any) {
			return this._listeners[type]?.find((listener: Listener) => listener.handler)?.callback ?? null;
		},
		set(this: any, callback: any) {
			const listeners: Listener[] = (this._listeners[type] ??= []);
			const current = listeners.find((listener) => listener.handler);
			if (typeof callback !== 'function') {
				this._listeners[type] = listeners.filter((listener) => listener !== current);
			} else if (current) {
				current.callback = callback;
			} else {
				listeners.push({ callback, once: false, handler: true });
			}
		},
		configurable: true,
		enumerable: true,
	});
}
Object.defineProperty(WebSocketImpl, 'name', { value: 'WebSocket' });

export { WebSocketImpl as WebSocket, MessageEvent, CloseEvent };

if (NativeWebSocket) {
	for (const [name, value] of Object.entries({ WebSocket: WebSocketImpl, MessageEvent, CloseEvent })) {
		for (const target of [scope, scope.window]) {
			if (target && target[name] !== value) {
				Object.defineProperty(target, name, { value, configurable: true, writable: true });
			}
		}
	}
}
