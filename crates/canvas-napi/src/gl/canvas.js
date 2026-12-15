// `gl.canvas` for contexts made without a view: createWebGLContext(options, width, height).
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

	for (const type of [WebGLRenderingContext, WebGL2RenderingContext]) {
		/** Null for a host view's context: its host owns the canvas. */
		Object.defineProperty(type.prototype, 'canvas', {
			get() {
				return canvases.get(this) ?? null;
			},
			enumerable: true,
			configurable: true,
		});
	}
});
