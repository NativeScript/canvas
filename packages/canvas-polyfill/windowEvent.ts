function callHandler(target: any, type: string, event: any) {
	const handler = target?.[`on${type}`];
	if (typeof handler === 'function') {
		handler.call(target, event);
	}
}

export function dispatchWindowEvent(type: string, props?: Record<string, unknown>) {
	const g = global as any;
	let event: any = { type, target: g.window, currentTarget: g.window, ...props };
	// The runtime may have its own global EventTarget, which the emitter does not reach.
	if (typeof g.dispatchEvent === 'function' && typeof g.Event === 'function') {
		event = Object.assign(new g.Event(type), props);
		g.dispatchEvent(event);
	}
	const emitter = g.emitter;
	emitter?.notify?.({ eventName: type, object: emitter, type, ...props });
	callHandler(g.window, type, event);
	if (g.window !== g && g.window?.[`on${type}`] !== g[`on${type}`]) {
		callHandler(g, type, event);
	}
}

export function dispatchDocumentEvent(type: string, bubbles = false) {
	const document = (global as any).document;
	const event = { type, target: document, currentTarget: document, bubbles, cancelable: false, defaultPrevented: false, preventDefault() {}, stopPropagation() {} };
	document?.dispatchEvent?.(event);
	callHandler(document, type, event);
	if (bubbles) {
		dispatchWindowEvent(type);
	}
}
