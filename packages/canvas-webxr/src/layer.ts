import { createDOMException } from './errors';
import { XREventTarget } from './events';
import { XRView } from './pose';
import type { XRLayerLike, XRNativeFrame, XRSwapchainInfo, XRWebGLRenderingContextLike, XRWebGLLayerInit, XRWebGLLayerLike } from './types';

export class XRViewport {
	readonly x: number;
	readonly y: number;
	readonly width: number;
	readonly height: number;

	constructor(x: number, y: number, width: number, height: number) {
		this.x = Math.trunc(x);
		this.y = Math.trunc(y);
		this.width = Math.max(0, Math.trunc(width));
		this.height = Math.max(0, Math.trunc(height));
		Object.freeze(this);
	}
}

export class XRLayer extends XREventTarget implements XRLayerLike {
	readonly __xrLayer = true;
}

const sessionInstances = new WeakSet<object>();

export function registerXRSessionInstance(session: object): void {
	sessionInstances.add(session);
}

export function isXRSessionInstance(value: unknown): value is any {
	return Boolean(value && typeof value === 'object' && sessionInstances.has(value as object));
}

export function viewportOf(view: XRView, width: number, height: number): XRViewport {
	const native = view.__viewport;
	const scale = view.__appliedViewportScale;
	const x = Math.max(0, Math.min(width, Math.floor(native.x)));
	const y = Math.max(0, Math.min(height, Math.floor(native.y)));
	const [w, h] = [
		[native.width, width - x],
		[native.height, height - y],
	].map(([size, room]) => {
		const fitting = Math.min(room, Math.max(0, Math.floor(size)));
		return fitting > 0 ? Math.max(1, Math.floor(fitting * scale)) : 0;
	});
	return new XRViewport(x, y, w, h);
}

const TOUCH_PHASES = ['pointerdown', 'pointermove', 'pointerup', 'pointercancel'];

/** Feeds the canvas's pointers to the runtime, which makes `screen` input sources of them. */
export function forwardTouches(session: any, canvas: any): (() => void) | null {
	if (!session.__backend.touch || typeof canvas?.addEventListener !== 'function') {
		return null;
	}
	const listeners = TOUCH_PHASES.map((type, phase) => {
		const listener = (event: any) => {
			const x = (event.clientX / (canvas.clientWidth || 1)) * 2 - 1;
			const y = 1 - (event.clientY / (canvas.clientHeight || 1)) * 2;
			session.__backend.touch(session.__sessionId, event.pointerId, phase, x, y);
		};
		canvas.addEventListener(type, listener);
		return { type, listener };
	});
	return () => listeners.forEach(({ type, listener }) => canvas.removeEventListener(type, listener));
}

export class XRWebGLLayer extends XRLayer implements XRWebGLLayerLike {
	readonly __session: any;
	readonly __context: XRWebGLRenderingContextLike;
	__swapchainId: number | null = null;
	private _width = 0;
	private _height = 0;
	private _destroyed = false;
	private _stopTouches: (() => void) | null = null;

	readonly antialias: boolean;
	readonly ignoreDepthValues: boolean;
	readonly framebuffer: any;
	private _fixedFoveation: number | null = 0;

	constructor(session: any, context: XRWebGLRenderingContextLike, layerInit?: XRWebGLLayerInit) {
		super();

		if (!isXRSessionInstance(session)) {
			throw new TypeError('XRWebGLLayer requires a valid XRSession');
		}
		if (!context || typeof context !== 'object') {
			throw new TypeError('XRWebGLLayer requires a valid WebGL rendering context');
		}
		if (session.__ended) {
			throw createDOMException('Cannot create XRWebGLLayer for an ended XRSession', 'InvalidStateError');
		}
		if (session.__webgpu) {
			throw createDOMException("An XRSession with the 'webgpu' feature draws with XRGPUBinding", 'InvalidStateError');
		}
		if (typeof context.isContextLost === 'function' && context.isContextLost()) {
			throw createDOMException('Cannot create XRWebGLLayer with a lost WebGL context', 'InvalidStateError');
		}

		const isImmersive = session.__mode !== 'inline';
		if (isImmersive) {
			const attrs = typeof context.getContextAttributes === 'function' ? context.getContextAttributes() : null;
			if (!attrs || attrs.xrCompatible !== true) {
				throw createDOMException('WebGL context must be XR-compatible (xrCompatible: true or makeXRCompatible()) for immersive XRSession', 'InvalidStateError');
			}
		}

		const rawScale = layerInit?.framebufferScaleFactor !== undefined ? Number(layerInit.framebufferScaleFactor) : 1.0;
		if (!Number.isFinite(rawScale) || rawScale <= 0) {
			throw new TypeError(`framebufferScaleFactor must be a finite positive number, got ${rawScale}`);
		}
		const scaleFactor = Math.min(4.0, Math.max(0.125, rawScale));

		const antialias = layerInit?.antialias !== undefined ? Boolean(layerInit.antialias) : true;
		const depth = layerInit?.depth !== undefined ? Boolean(layerInit.depth) : true;
		const stencil = layerInit?.stencil !== undefined ? Boolean(layerInit.stencil) : false;
		const ignoreDepthValues = layerInit?.ignoreDepthValues !== undefined ? Boolean(layerInit.ignoreDepthValues) : !depth;

		this.__session = session;
		this.__context = context;
		this.antialias = antialias;
		this.ignoreDepthValues = ignoreDepthValues;

		if (session.__rendersToCanvas) {
			this.framebuffer = null;
			this.__syncSize();
			this._stopTouches = forwardTouches(session, context.canvas);
			if (isImmersive) {
				session.__backend.showCamera?.(context.canvas);
			}
		} else {
			const targetW = Math.max(1, Math.round((session.__recommendedWidth || 1920) * scaleFactor));
			const targetH = Math.max(1, Math.round((session.__recommendedHeight || 1080) * scaleFactor));
			const swapchain: XRSwapchainInfo = session.__backend.createSwapchain(session.__sessionId, targetW, targetH, context);
			this.__swapchainId = swapchain.swapchainId;
			this._width = swapchain.width;
			this._height = swapchain.height;
			this.framebuffer = context.__createXROpaqueFramebuffer?.(swapchain.width, swapchain.height, depth, stencil, antialias) ?? null;
			if (!this.framebuffer) {
				session.__backend.destroySwapchain(session.__sessionId, swapchain.swapchainId);
				throw createDOMException('Could not create the framebuffer of an XRWebGLLayer', 'OperationError');
			}
		}
		session.__registerLayer(this);
	}

	get framebufferWidth(): number {
		return this.__session.__rendersToCanvas ? Math.max(1, this.__context.drawingBufferWidth || this.__context.canvas?.width || 300) : this._width;
	}

	get framebufferHeight(): number {
		return this.__session.__rendersToCanvas ? Math.max(1, this.__context.drawingBufferHeight || this.__context.canvas?.height || 150) : this._height;
	}

	/** Tells the runtime the canvas's size, which its projection and viewport depend on. */
	__syncSize(): void {
		const width = this.framebufferWidth;
		const height = this.framebufferHeight;
		if (this._destroyed || !this.__session.__rendersToCanvas || (width === this._width && height === this._height)) {
			return;
		}
		this._width = width;
		this._height = height;
		if (this.__session.__mode !== 'inline') {
			this.__swapchainId = this.__session.__backend.createSwapchain(this.__session.__sessionId, width, height, this.__context).swapchainId;
		}
	}

	get fixedFoveation(): number | null {
		return this._fixedFoveation;
	}

	set fixedFoveation(value: number | null) {
		if (value === null || value === undefined) {
			this._fixedFoveation = 0;
			return;
		}
		const num = Number(value);
		if (!Number.isFinite(num)) {
			return;
		}
		this._fixedFoveation = Math.min(1, Math.max(0, num));
	}

	__beginFrame(frame: XRNativeFrame): void {
		if (this.framebuffer && !this._destroyed) {
			if (frame.colorTexture > 0) {
				this.__context.__attachXRColorTexture?.(this.framebuffer, frame.colorTexture);
			} else if (frame.colorTextureD3D11) {
				this.__context.__attachXRD3D11Texture?.(this.framebuffer, frame.colorTextureD3D11);
			}
		}
		this._setActive(true);
	}

	__endFrame(): boolean {
		this._setActive(false);
		return true;
	}

	private _setActive(active: boolean): void {
		if (this.framebuffer && !this._destroyed) {
			this.__context.__setXROpaqueFramebufferActive?.(this.framebuffer, active);
		}
	}

	__destroy(): void {
		if (this._destroyed) return;
		this._setActive(false);
		this._destroyed = true;
		this._stopTouches?.();
		if (this.framebuffer) {
			try {
				this.__context.__destroyXROpaqueFramebuffer?.(this.framebuffer);
			} catch {
				// Ignore cleanup errors on lost contexts
			}
		}
		if (this.__swapchainId !== null) {
			try {
				this.__session.__backend.destroySwapchain(this.__session.__sessionId, this.__swapchainId);
			} catch {
				// Ignore cleanup errors if session already ended natively
			}
		}
	}

	getViewport(view: XRView): XRViewport | null {
		if (!(view instanceof XRView)) {
			throw new TypeError('getViewport requires an XRView');
		}
		if (view.__session !== this.__session) {
			throw createDOMException('XRView does not belong to the same XRSession as this XRWebGLLayer', 'InvalidStateError');
		}
		if (!view.__frame || !view.__frame.__active) {
			throw createDOMException('getViewport cannot be called with an XRView from an inactive XRFrame', 'InvalidStateError');
		}

		const scale = view.__appliedViewportScale;

		if (this.__session.__mode === 'inline') {
			const w = Math.max(1, Math.floor(this.framebufferWidth * scale));
			const h = Math.max(1, Math.floor(this.framebufferHeight * scale));
			return new XRViewport(0, 0, w, h);
		}

		return viewportOf(view, this.framebufferWidth, this.framebufferHeight);
	}

	static getNativeFramebufferScaleFactor(session: any): number {
		if (!isXRSessionInstance(session)) {
			throw new TypeError('getNativeFramebufferScaleFactor requires an XRSession');
		}
		if (session.__ended) {
			return 0.0;
		}
		return 1.0;
	}
}
