import { CODES } from './codec';
import { createDOMException } from './errors';
import { forwardTouches, isXRSessionInstance, viewportOf, XRLayer, XRViewport } from './layer';
import { XRView } from './pose';
import type { XRGPUDeviceLike, XRGPUProjectionLayerInit, XRNativeFrame } from './types';

const DEPTH_STENCIL_FORMATS = ['stencil8', 'depth16unorm', 'depth24plus', 'depth24plus-stencil8', 'depth32float', 'depth32float-stencil8'];
const RENDER_ATTACHMENT = 0x10;

function assertUsable(session: any, device: XRGPUDeviceLike): void {
	if (session.__ended) {
		throw createDOMException('The XRSession has ended', 'InvalidStateError');
	}
	if (device.__destroyed) {
		throw createDOMException('The GPUDevice is destroyed', 'InvalidStateError');
	}
}

export class XRCompositionLayer extends XRLayer {
	readonly __session: any;
	readonly layout: string = 'default';
	readonly mipLevels: number = 1;
	readonly needsRedraw: boolean = false;

	constructor(session: any) {
		super();
		this.__session = session;
	}

	__destroy(): void {}

	destroy(): void {
		this.__destroy();
	}
}

export class XRProjectionLayer extends XRCompositionLayer {
	readonly ignoreDepthValues = true;
	readonly __device: XRGPUDeviceLike;
	private readonly _canvasContext: any;
	private readonly _colorFormat: string;
	private readonly _depthStencilFormat: string | null;
	private readonly _usage: number;
	private readonly _stopTouches: (() => void) | null = null;
	private _swapchainId: number | null = null;
	private _width = 0;
	private _height = 0;
	private _depthStencil: any = null;
	private _destroyed = false;
	private _image = 0;
	private _color: any = null;

	constructor(session: any, device: XRGPUDeviceLike, init: XRGPUProjectionLayerInit) {
		super(session);
		this.__device = device;
		this._colorFormat = init.colorFormat;
		this._depthStencilFormat = init.depthStencilFormat ?? null;
		this._usage = init.textureUsage ?? RENDER_ATTACHMENT;
		if (session.__rendersToCanvas) {
			this._canvasContext = device.__canvasContext;
			if (!this._canvasContext) {
				throw createDOMException('This session is shown on a canvas: configure one with the GPUDevice first', 'InvalidStateError');
			}
			this.__syncSize();
			this._stopTouches = forwardTouches(session, this._canvasContext.canvas);
			session.__backend.showCamera?.(this._canvasContext.canvas);
		} else {
			const scale = Math.min(1, Math.max(0.2, Number(init.scaleFactor ?? 1) || 1));
			const width = (session.__recommendedWidth / 2) * scale;
			const height = session.__recommendedHeight * scale;
			const fit = Math.min(1, (device.limits?.maxTextureDimension2D ?? device.limits?.maxTextureDimension2d ?? 8192) / Math.max(width, height));
			const size = [width, height].map((value) => Math.max(1, Math.floor(value * fit)));
			const swapchain = session.__backend.createGPUSwapchain(session.__sessionId, size[0], size[1], device, this._colorFormat, this._usage);
			this._swapchainId = swapchain.swapchainId;
			this._width = swapchain.width;
			this._height = swapchain.height;
		}
		session.__registerLayer(this);
	}

	get textureWidth(): number {
		return this._width;
	}

	get textureHeight(): number {
		return this._height;
	}

	get textureArrayLength(): number {
		return this._canvasContext ? 1 : 2;
	}

	get fixedFoveation(): number | null {
		return null;
	}

	set fixedFoveation(_value: number | null) {
		// null: not supported.
	}

	__syncSize(): void {
		const canvas = this._canvasContext?.canvas;
		if (this._destroyed || !canvas || (canvas.width === this._width && canvas.height === this._height)) {
			return;
		}
		this._width = canvas.width;
		this._height = canvas.height;
		this._dropDepthStencil();
		this._swapchainId = this.__session.__backend.createSwapchain(this.__session.__sessionId, this._width, this._height, null).swapchainId;
	}

	__beginFrame(frame: XRNativeFrame): void {
		this._image = frame.colorTexture;
	}

	__endFrame(): boolean {
		const drawn = this._color !== null;
		this._color = null;
		this._image = 0;
		return drawn;
	}

	__colorTexture(): any {
		if (!this._color) {
			this._color = this._canvasContext ? this._canvasTexture() : this._image > 0 ? this.__device.__wrapTexture(this.__session.__backend.swapchainTexture(this._swapchainId, this._image)) : null;
			if (!this._color) {
				throw createDOMException('The XRProjectionLayer has no texture for this frame', 'OperationError');
			}
		}
		return this._color;
	}

	private _canvasTexture(): any {
		const texture = this._canvasContext.getCurrentTexture();
		if (texture && texture.format !== this._colorFormat) {
			throw createDOMException(`The canvas is configured as '${texture.format}', and the layer as '${this._colorFormat}'`, 'InvalidStateError');
		}
		return texture;
	}

	__depthStencilTexture(): any {
		if (this._depthStencilFormat && !this._depthStencil) {
			this._depthStencil = this.__device.createTexture({
				label: 'XRProjectionLayer',
				size: [this._width, this._height, this.textureArrayLength],
				format: this._depthStencilFormat,
				usage: this._usage,
			});
		}
		return this._depthStencil;
	}

	private _dropDepthStencil(): void {
		this._depthStencil?.destroy();
		this._depthStencil = null;
	}

	__destroy(): void {
		if (this._destroyed) {
			return;
		}
		this._destroyed = true;
		this._stopTouches?.();
		this._dropDepthStencil();
		if (this._swapchainId !== null) {
			this.__session.__backend.destroySwapchain(this.__session.__sessionId, this._swapchainId);
		}
	}
}

export class XRSubImage {
	constructor(readonly viewport: XRViewport) {}
}

export class XRGPUSubImage extends XRSubImage {
	readonly motionVectorTexture = null;

	constructor(
		readonly colorTexture: any,
		readonly depthStencilTexture: any,
		viewport: XRViewport,
		private readonly _arrayLayer: number,
	) {
		super(viewport);
	}

	getViewDescriptor() {
		return { dimension: '2d', mipLevelCount: 1, arrayLayerCount: 1, baseArrayLayer: this._arrayLayer };
	}
}

export class XRGPUBinding {
	readonly nativeProjectionScaleFactor = 1;
	readonly usesDepthValues = false;
	private readonly _session: any;
	private readonly _device: XRGPUDeviceLike;

	constructor(session: any, device: XRGPUDeviceLike) {
		if (!isXRSessionInstance(session)) {
			throw new TypeError('XRGPUBinding requires a valid XRSession');
		}
		if (!device || typeof device !== 'object') {
			throw new TypeError('XRGPUBinding requires a valid GPUDevice');
		}
		assertUsable(session, device);
		if (!session.__webgpu) {
			throw createDOMException("The XRSession was not requested with the 'webgpu' feature", 'InvalidStateError');
		}
		if (!device.__xrCompatible) {
			throw createDOMException('The GPUDevice must come from an adapter requested with xrCompatible: true', 'InvalidStateError');
		}
		this._session = session;
		this._device = device;
	}

	getPreferredColorFormat(): string {
		// Canvases show sessions on Apple's platforms, where this is their format.
		return this._session.__rendersToCanvas ? 'bgra8unorm' : 'rgba8unorm';
	}

	createProjectionLayer(init: XRGPUProjectionLayerInit): XRProjectionLayer {
		assertUsable(this._session, this._device);
		if (!CODES.colorFormat.includes(init?.colorFormat as any)) {
			throw createDOMException(`'${init?.colorFormat}' is not a color format of XR layers`, 'NotSupportedError');
		}
		if (init.depthStencilFormat && !DEPTH_STENCIL_FORMATS.includes(init.depthStencilFormat)) {
			throw createDOMException(`'${init.depthStencilFormat}' is not a depth/stencil format of XR layers`, 'NotSupportedError');
		}
		return new XRProjectionLayer(this._session, this._device, init);
	}

	getViewSubImage(layer: XRProjectionLayer, view: XRView): XRGPUSubImage {
		if (!(layer instanceof XRProjectionLayer) || !(view instanceof XRView)) {
			throw new TypeError('getViewSubImage requires an XRProjectionLayer and an XRView');
		}
		if (view.__session !== this._session || layer.__session !== this._session || layer.__device !== this._device) {
			throw createDOMException('The layer or view belongs to another XRSession or GPUDevice', 'InvalidStateError');
		}
		assertUsable(this._session, this._device);
		if (!view.__frame?.__active || !view.__frame.__animationFrame || !this._session.renderState.layers?.includes(layer)) {
			throw createDOMException("getViewSubImage needs an active XRFrame, and a layer of the session's render state", 'InvalidStateError');
		}
		return new XRGPUSubImage(layer.__colorTexture(), layer.__depthStencilTexture(), viewportOf(view, layer.textureWidth, layer.textureHeight), view.eye === 'right' ? 1 : 0);
	}
}
