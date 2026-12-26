import { createDOMException } from './errors';
import { XREventTarget } from './events';
import { XRView } from './pose';
import type { XRLayerLike, XRSwapchainInfo, XRWebGLRenderingContextLike, XRWebGLLayerInit, XRWebGLLayerLike } from './types';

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

export class XRWebGLLayer extends XRLayer implements XRWebGLLayerLike {
	/** @internal */
	readonly __session: any;
	/** @internal */
	readonly __context: XRWebGLRenderingContextLike;
	/** @internal */
	readonly __swapchainId: number | null;
	/** @internal */
	private _swapchainInfo: XRSwapchainInfo | null = null;
	private _destroyed = false;

	readonly antialias: boolean;
	readonly ignoreDepthValues: boolean;
	readonly framebuffer: any;
	readonly framebufferWidth: number;
	readonly framebufferHeight: number;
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
		const alpha = layerInit?.alpha !== undefined ? Boolean(layerInit.alpha) : true;
		const ignoreDepthValues = layerInit?.ignoreDepthValues !== undefined ? Boolean(layerInit.ignoreDepthValues) : !depth;

		this.__session = session;
		this.__context = context;
		this.antialias = antialias;
		this.ignoreDepthValues = ignoreDepthValues;

		if (!isImmersive) {
			this.__swapchainId = null;
			this.framebuffer = null;
			this.framebufferWidth = Math.max(1, Math.trunc(context.drawingBufferWidth || context.canvas?.width || 300));
			this.framebufferHeight = Math.max(1, Math.trunc(context.drawingBufferHeight || context.canvas?.height || 150));
		} else {
			const targetW = Math.max(1, Math.round((session.__recommendedWidth || 1920) * scaleFactor));
			const targetH = Math.max(1, Math.round((session.__recommendedHeight || 1080) * scaleFactor));
			const sampleCount = antialias ? 4 : 1;
			const swapchain: XRSwapchainInfo = session.__backend.createSwapchain(session.__sessionId, targetW, targetH, sampleCount, depth, stencil, alpha);
			this._swapchainInfo = swapchain;
			this.__swapchainId = swapchain.swapchainId;
			this.framebufferWidth = swapchain.width;
			this.framebufferHeight = swapchain.height;

			if (typeof context.__createXROpaqueFramebuffer === 'function') {
				this.framebuffer = context.__createXROpaqueFramebuffer(swapchain.colorTexture, swapchain.depthTexture, swapchain.width, swapchain.height, depth, stencil, antialias);
			} else {
				this.framebuffer = {
					__xrOpaqueFramebuffer: true,
					__swapchainId: swapchain.swapchainId,
					__colorTexture: swapchain.colorTexture,
					__depthTexture: swapchain.depthTexture,
					__width: swapchain.width,
					__height: swapchain.height,
					__active: false,
				};
			}

			if (typeof session.__registerLayer === 'function') {
				session.__registerLayer(this);
			}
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

	/** @internal */
	__attachColorTexture(colorTexture: number): void {
		if (this.framebuffer === null || this._destroyed || !(colorTexture > 0)) {
			return;
		}
		if (typeof this.__context.__attachXRColorTexture === 'function') {
			this.__context.__attachXRColorTexture(this.framebuffer, colorTexture);
		} else if (this.framebuffer && typeof this.framebuffer === 'object') {
			this.framebuffer.__colorTexture = colorTexture;
		}
	}

	/** @internal */
	__attachD3D11Texture(nativeHandle: number): void {
		if (this.framebuffer === null || this._destroyed || !(nativeHandle > 0)) {
			return;
		}
		if (typeof this.__context.__attachXRD3D11Texture === 'function') {
			this.__context.__attachXRD3D11Texture(this.framebuffer, nativeHandle);
		} else if (this.framebuffer && typeof this.framebuffer === 'object') {
			this.framebuffer.__colorTextureNativeHandle = nativeHandle;
		}
	}

	/** @internal */
	__setActive(active: boolean): void {
		if (this.framebuffer === null || this._destroyed) {
			return;
		}
		if (typeof this.__context.__setXROpaqueFramebufferActive === 'function') {
			this.__context.__setXROpaqueFramebufferActive(this.framebuffer, active);
		} else if (this.framebuffer && typeof this.framebuffer === 'object') {
			this.framebuffer.__active = active;
		}
	}

	/** @internal */
	__flush(): void {
		if (typeof this.__context.__flushXR === 'function') {
			this.__context.__flushXR();
		}
	}

	/** @internal */
	__destroy(): void {
		if (this._destroyed) return;
		this.__setActive(false);
		this._destroyed = true;
		if (this.framebuffer !== null && typeof this.__context.__destroyXROpaqueFramebuffer === 'function') {
			try {
				this.__context.__destroyXROpaqueFramebuffer(this.framebuffer);
			} catch {
				// Ignore cleanup errors on lost contexts
			}
		}
		if (this.__swapchainId !== null && this.__session?.__backend) {
			try {
				this.__session.__backend.destroySwapchain(this.__session.__sessionId, this.__swapchainId);
			} catch {
				// Ignore cleanup errors if session already ended natively
			}
		}
		this._swapchainInfo = null;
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

		const nativeVp = view.__viewport;
		const baseX = Math.max(0, Math.min(this.framebufferWidth, Math.floor(nativeVp.x)));
		const baseY = Math.max(0, Math.min(this.framebufferHeight, Math.floor(nativeVp.y)));
		const maxW = Math.max(0, this.framebufferWidth - baseX);
		const maxH = Math.max(0, this.framebufferHeight - baseY);
		const baseW = Math.min(maxW, Math.max(0, Math.floor(nativeVp.width)));
		const baseH = Math.min(maxH, Math.max(0, Math.floor(nativeVp.height)));
		const scaledW = baseW > 0 ? Math.max(1, Math.floor(baseW * scale)) : 0;
		const scaledH = baseH > 0 ? Math.max(1, Math.floor(baseH * scale)) : 0;

		return new XRViewport(baseX, baseY, scaledW, scaledH);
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
