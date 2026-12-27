// `gl.canvas` for contexts made without a view: createWebGLContext(options, width, height), and the
// context events WEBGL_lose_context fires at it.
(function (exports) {
	'use strict';

	const { WebGLRenderingContext, WebGL2RenderingContext } = exports;
	const canvases = new WeakMap();
	const Base = typeof EventTarget === 'function' ? EventTarget : Object;

	/** As OffscreenCanvas's `[EnforceRange] unsigned long long`. */
	function size(value, name) {
		const n = Number(value);
		if (!Number.isFinite(n) || n < 0 || n > Number.MAX_SAFE_INTEGER) {
			throw new TypeError(`Failed to set the '${name}' property: Value is outside the 'unsigned long long' value range.`);
		}
		return Math.trunc(n);
	}

	/** The drawing buffer of one context. Setting width or height resizes and clears it, as on a canvas. */
	class WebGLContextCanvas extends Base {
		#gl;
		#width;
		#height;

		constructor(gl, width, height) {
			super();
			this.#gl = gl;
			this.#width = width;
			this.#height = height;
		}

		get width() {
			return this.#width;
		}

		set width(value) {
			this.#width = size(value, 'width');
			this.#resize();
		}

		get height() {
			return this.#height;
		}

		set height(value) {
			this.#height = size(value, 'height');
			this.#resize();
		}

		#resize() {
			this.#gl.__resize(Math.min(this.#width, 0x7fffffff), Math.min(this.#height, 0x7fffffff));
		}

		/** This canvas's context for its own type, else null. */
		getContext(type) {
			const v2 = this.#gl instanceof WebGL2RenderingContext;
			return type === (v2 ? 'webgl2' : 'webgl') || (!v2 && type === 'experimental-webgl') ? this.#gl : null;
		}
	}

	function wrap(name) {
		const create = exports[name];
		if (typeof create !== 'function') {
			return;
		}
		exports[name] = {
			[name](options, target, height) {
				const gl = create.apply(this, arguments);
				// A BigInt is a host view's context, which its view sizes.
				if (gl && typeof target !== 'bigint') {
					const width = typeof target === 'number' ? Math.trunc(target) || 0 : 300;
					canvases.set(gl, new WebGLContextCanvas(gl, width, typeof height === 'number' ? Math.trunc(height) || 0 : 150));
				}
				return gl;
			},
		}[name];
	}

	wrap('createWebGLContext');
	wrap('createWebGL2Context');

	const LoseContext = exports.WEBGL_lose_context;
	const loseExtensions = new WeakMap();
	const owners = new WeakMap();
	const restorable = new WeakSet();

	for (const type of [WebGLRenderingContext, WebGL2RenderingContext]) {
		/** Null for a host view's context: its host owns the canvas. */
		Object.defineProperty(type.prototype, 'canvas', {
			get() {
				return canvases.get(this) ?? null;
			},
			enumerable: true,
			configurable: true,
		});

		if (typeof type.prototype.makeXRCompatible !== 'function') {
			type.prototype.makeXRCompatible = function makeXRCompatible() {
				if (this.isContextLost()) {
					const err = typeof DOMException !== 'undefined' ? new DOMException('Cannot make a lost WebGL context XR-compatible', 'InvalidStateError') : Object.assign(new Error('Cannot make a lost WebGL context XR-compatible'), { name: 'InvalidStateError' });
					return Promise.reject(err);
				}
				this.setXRCompatible(true);
				return Promise.resolve();
			};
		}

		const getExtension = type.prototype.getExtension;
		if (LoseContext && typeof getExtension === 'function') {
			/** One WEBGL_lose_context per context, so restoreContext still reaches it after a loss. */
			type.prototype.getExtension = function getExtension_(name) {
				const ext = getExtension.apply(this, arguments);
				if (ext instanceof LoseContext) {
					const known = loseExtensions.get(this);
					if (known) {
						return known;
					}
					loseExtensions.set(this, ext);
					owners.set(ext, this);
				}
				return ext;
			};
			Object.defineProperty(type.prototype.getExtension, 'name', { value: 'getExtension' });
		}
	}

	const EventBase = typeof Event === 'function' ? Event : null;

	/** The event a lost or restored context fires at its canvas. */
	class WebGLContextEvent extends (EventBase ?? Object) {
		#statusMessage;

		constructor(type, init = {}) {
			super(type, init);
			this.#statusMessage = init.statusMessage === undefined ? '' : String(init.statusMessage);
		}

		get statusMessage() {
			return this.#statusMessage;
		}
	}

	if (EventBase) {
		exports.WebGLContextEvent = WebGLContextEvent;
	}

	/** The canvas that hears this extension's context events; null leaves events to the host. */
	function eventTarget(ext) {
		const gl = owners.get(ext);
		const canvas = gl && canvases.get(gl);
		return EventBase && canvas && typeof canvas.dispatchEvent === 'function' ? canvas : null;
	}

	if (LoseContext) {
		const { loseContext, restoreContext } = LoseContext.prototype;
		// The bare calls, for a host that fires the events itself.
		Object.defineProperty(LoseContext.prototype, '__loseContext', { value: loseContext, configurable: true });
		Object.defineProperty(LoseContext.prototype, '__restoreContext', { value: restoreContext, configurable: true });

		LoseContext.prototype.loseContext = function loseContext_() {
			const lost = loseContext.call(this);
			const canvas = eventTarget(this);
			if (!canvas) {
				return lost;
			}
			if (lost) {
				const gl = owners.get(this);
				setTimeout(() => {
					const event = new WebGLContextEvent('webglcontextlost', { cancelable: true });
					canvas.dispatchEvent(event);
					// Only a page that cancelled the loss can have its context back.
					if (event.defaultPrevented) {
						restorable.add(gl);
					}
				});
			}
		};

		LoseContext.prototype.restoreContext = function restoreContext_() {
			const canvas = eventTarget(this);
			if (!canvas) {
				return restoreContext.call(this);
			}
			const gl = owners.get(this);
			if (!gl.isContextLost()) {
				// INVALID_OPERATION.
				restoreContext.call(this);
				return;
			}
			if (!restorable.delete(gl)) {
				return;
			}
			setTimeout(() => {
				if (restoreContext.call(this)) {
					canvas.dispatchEvent(new WebGLContextEvent('webglcontextrestored'));
				}
			});
		};

		Object.defineProperty(LoseContext.prototype.loseContext, 'name', { value: 'loseContext' });
		Object.defineProperty(LoseContext.prototype.restoreContext, 'name', { value: 'restoreContext' });
	}
});
