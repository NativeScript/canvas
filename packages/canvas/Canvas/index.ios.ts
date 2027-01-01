import { CanvasBase, installKeyboard, doc, ignoreTouchEventsProperty, DOMRect, lengthToDevicePixels, fromCssLength } from './common';
import { DOMMatrix } from '../Canvas2D';
import { CanvasRenderingContext2D } from '../Canvas2D/CanvasRenderingContext2D';
import { WebGLRenderingContext } from '../WebGL/WebGLRenderingContext';
import { WebGL2RenderingContext } from '../WebGL2/WebGL2RenderingContext';
import { ImageSource, Utils, Screen, View, isUserInteractionEnabledProperty, widthProperty, heightProperty } from '@nativescript/core';
import { GPUCanvasContext } from '../WebGPU';
import { ImageBitmapRenderingContext } from '../ImageBitmapRenderingContext';
import { handleContextOptions, microtask, CanvasContextType, setParentPercentSize, holdBackAnimationFramesWhileBehind } from './utils';
declare var NSCCanvas, NSCCanvasListener, NSCKeyboard;

export function createSVGMatrix(): DOMMatrix {
	return new DOMMatrix();
}

const defaultOpts = {
	alpha: true,
	antialias: true,
	depth: true,
	failIfMajorPerformanceCaveat: false,
	powerPreference: 'default',
	premultipliedAlpha: true,
	preserveDrawingBuffer: false,
	stencil: false,
	desynchronized: false,
	xrCompatible: false,
	willReadFrequently: false,
};

enum ContextType {
	None,
	Canvas,
	BitmapRenderer,
	WebGL,
	WebGL2,
	WebGPU,
}

const viewRect_ = Symbol('[[viewRect]]');

export class Canvas extends CanvasBase {
	private _2dContext: CanvasRenderingContext2D | null = null;
	private _webglContext: WebGLRenderingContext | null = null;
	private _webgl2Context: WebGL2RenderingContext | null = null;
	private _gpuContext: GPUCanvasContext | null = null;
	private _bitmapRendererContext: ImageBitmapRenderingContext | null = null;
	private _canvas: any;
	private _didPause: boolean = false;
	private _isReady: boolean = false;
	private _readyListener: any;

	private _contextType = ContextType.None;
	private _is2D = false;
	private _isBatch = false;
	private _pendingWidth: number | undefined;
	private _pendingHeight: number | undefined;
	_didLayout = false;

	static useSurface = false;

	/** Default for `getContext('2d', { threaded })`: rasterize on a shared render thread. */
	static threaded2D = true;

	/**
	 * Default for `getContext('webgl' | 'webgl2', { threaded })`: run the context on the WebGL
	 * thread, so GL work and presenting never block the UI thread.
	 */
	static threadedWebGL = true;
	surfaceOnTop = false;
	_renderer;

	constructor(nativeInstance?) {
		super();
		NSCCanvas.forceGL = false;
		if (nativeInstance) {
			// allows Worker usage
			this._canvas = nativeInstance;
			(global as any).__canvasLoaded = true;
		} else {
			this._canvas = NSCCanvas.alloc().initWithFrame(CGRectZero);
			this._canvas.userInteractionEnabled = true;
			const ref = new WeakRef(this);
			const listener = (NSObject as any).extend(
				{
					contextReady() {
						if (!this._isReady) {
							const owner = ref.get();
							if (owner) {
								owner._readyEvent();
								this._isReady = true;
							}
						}
					},
				},
				{
					protocols: [NSCCanvasListener],
				},
			);
			this._readyListener = listener.new();
			this._canvas.setListener(this._readyListener);
			this._canvas.enterBackgroundListener = () => {
				if (!this.__native__context) {
					return;
				}
				this.__native__context.__stopRaf();
			};

			(global as any).__canvasLoaded = true;

			this._canvas.becomeActiveListener = () => {
				if (!this.__native__context) {
					return;
				}
				this.__native__context.__startRaf();
			};

			this._canvas.touchEventListener = (event, recognizer) => {
				this._handleEvents(event);
			};
			installKeyboard((onKey) => {
				NSCKeyboard.listener = onKey;
			});
		}
	}

	static get forceGL() {
		return NSCCanvas.forceGL;
	}

	static set forceGL(value) {
		NSCCanvas.forceGL = value;
	}

	get lang() {
		return NSLocale.currentLocale.languageCode;
	}

	set lang(value: string) {
		// todo
	}

	protected _setHandlesWheel(handles: boolean) {
		if (this._canvas) {
			this._canvas.handlesWheel = handles;
		}
	}

	[ignoreTouchEventsProperty.setNative](value: boolean) {
		this._canvas.ignoreTouchEvents = value;
	}

	[isUserInteractionEnabledProperty.setNative](value: boolean) {
		this._canvas.ignoreTouchEvents = !value;
		this._canvas.userInteractionEnabled = value;
	}

	onLoaded(): void {
		super.onLoaded();
		if (this.__native__context && this._didPause) {
			this.__native__context.__startRaf();
			this._didPause = false;
		}
	}

	onUnloaded(): void {
		super.onUnloaded();
		if (!this.__native__context) {
			return;
		}
		this._didPause = true;
		this.__native__context.__stopRaf();
	}

	// @ts-ignore
	get ios() {
		return this._canvas;
	}

	get clientWidth() {
		const width = this.getMeasuredWidth();
		if (width === 0) {
			return 0;
		}
		return width / Screen.mainScreen.scale;
	}

	get clientHeight() {
		const height = this.getMeasuredHeight();
		if (height === 0) {
			return 0;
		}
		return height / Screen.mainScreen.scale;
	}

	get drawingBufferHeight() {
		if (this._canvas === undefined || this._canvas === null) {
			return 0;
		}
		return this._canvas.drawingBufferHeight;
	}

	get drawingBufferWidth() {
		if (this._canvas === undefined || this._canvas === null) {
			return 0;
		}
		return this._canvas.drawingBufferWidth;
	}

	[widthProperty.setNative](value: any) {
		setParentPercentSize(this, true, value);
		if (!this._bitmapWidthSet) {
			this.__setSurfaceWidth(fromCssLength(value));
		}
	}

	// @ts-ignore
	set width(value: any) {
		this.__assertCanResize('width');
		this.__bitmapSized('width', value);
		this.__setSurfaceWidth(value);
		this.__resetAfterResize();
	}

	// @ts-ignore
	set height(value: any) {
		this.__assertCanResize('height');
		this.__bitmapSized('height', value);
		this.__setSurfaceHeight(value);
		this.__resetAfterResize();
	}

	/** A CSS width must not touch the bitmap, so only these setters reset. */
	private __resetAfterResize() {
		try {
			(this._2dContext as any)?.reset?.();
		} catch (e) {}
	}

	// @ts-ignore
	get width(): number {
		if (this._pendingWidth !== undefined) {
			return this._pendingWidth;
		}
		if (this._canvas === undefined || this._canvas === null) {
			return 0;
		}
		return this._canvas.surfaceWidth;
	}

	private __setSurfaceWidth(value: any) {
		if (this._canvas === undefined || this._canvas === null) {
			return;
		}

		let px = NaN;

		if (typeof value === 'number') {
			px = Math.floor(value);
		} else {
			px = lengthToDevicePixels(value, this.parent, true);
		}

		if (!Number.isNaN(px)) {
			const newValue = Math.floor(px);
			if (this._pendingHeight !== undefined) {
				// Height was just set — coalesce into single resize
				const h = this._pendingHeight;
				this._pendingHeight = undefined;
				this._canvas.setSurfaceSize(newValue, h);
				this._syncNativeFit();
			} else {
				this._pendingWidth = newValue;
				microtask(() => {
					if (this._pendingWidth !== undefined) {
						this._canvas.surfaceWidth = this._pendingWidth;
						this._pendingWidth = undefined;
						this._syncNativeFit();
					}
				});
			}
		}
	}

	[heightProperty.setNative](value: any) {
		setParentPercentSize(this, false, value);
		if (!this._bitmapHeightSet) {
			this.__setSurfaceHeight(fromCssLength(value));
		}
	}

	// @ts-ignore
	get height(): number {
		if (this._pendingHeight !== undefined) {
			return this._pendingHeight;
		}
		if (this._canvas === undefined || this._canvas === null) {
			return 0;
		}
		return this._canvas.surfaceHeight;
	}

	private __setSurfaceHeight(value: any) {
		if (this._canvas === undefined || this._canvas === null) {
			return;
		}

		let px = NaN;

		if (typeof value === 'number') {
			px = Math.floor(value);
		} else {
			px = lengthToDevicePixels(value, this.parent, false);
		}

		if (!Number.isNaN(px)) {
			const newValue = Math.floor(px);
			if (this._pendingWidth !== undefined) {
				// Width was just set — coalesce into single resize
				const w = this._pendingWidth;
				this._pendingWidth = undefined;
				this._canvas.setSurfaceSize(w, newValue);
				this._syncNativeFit();
			} else {
				this._pendingHeight = newValue;
				microtask(() => {
					if (this._pendingHeight !== undefined) {
						this._canvas.surfaceHeight = this._pendingHeight;
						this._pendingHeight = undefined;
						this._syncNativeFit();
					}
				});
			}
		}
	}

	static createCustomView() {
		const canvas = new Canvas();
		canvas._isCustom = true;
		return canvas;
	}

	onLayout(left: number, top: number, right: number, bottom: number) {
		super.onLayout(left, top, right, bottom);
		if (this.getChildrenCount() > 0) {
			const width = right - left;
			let y = 0;
			this.eachChildView((child) => {
				const size = child.getMeasuredHeight();
				View.layoutChild(this, child, 0, y, width, y + size);
				y += size;
				return true;
			});
		}
		(this._drawables as any)?.layoutHost?.();
		if (!this.parent) {
			return;
		}
		if (!Object.hasOwn(this.parent, 'clientWidth') && !Object.hasOwn(this.parent, 'clientHeight')) {
			Object.defineProperties(this.parent, {
				clientWidth: {
					get: function () {
						return Math.floor(this.getMeasuredWidth() / Screen.mainScreen.scale);
					},
				},
				clientHeight: {
					get: function () {
						return Math.floor(this.getMeasuredHeight() / Screen.mainScreen.scale);
					},
				},
			});
		}

		if (typeof (<any>this.parent).getBoundingClientRect !== 'function') {
			(<any>this.parent).getBoundingClientRect = function () {
				const view = this;
				if (!view) {
					return new DOMRect(0, 0, 0, 0);
				}
				const nativeView = view?.nativeView;
				if (!view[viewRect_]) {
					view[viewRect_] = new Float32Array(8);
				}

				if (!nativeView) {
					return new DOMRect(0, 0, 0, 0);
				}

				nativeView.getBoundingClientRect(view[viewRect_]);

				return new DOMRect(view[viewRect_][6], view[viewRect_][7], view[viewRect_][4], view[viewRect_][5], view[viewRect_][0], view[viewRect_][1], view[viewRect_][2], view[viewRect_][3]);
			};
		}

		if (!Object.hasOwn(this.parent, 'ownerDocument')) {
			Object.defineProperty(this.parent, 'ownerDocument', {
				get: function () {
					return global?.window?.document ?? doc;
				},
			});
		}
	}

	public onMeasure(widthMeasureSpec: number, heightMeasureSpec: number) {
		const nativeView = this._canvas;
		if (nativeView) {
			const [width, height] = this._aspectSize(Utils.layout.getMeasureSpecSize(widthMeasureSpec), Utils.layout.getMeasureSpecSize(heightMeasureSpec), widthMeasureSpec, heightMeasureSpec);
			this.setMeasuredDimension(width, height);
			// Children never size the canvas.
			const childWidth = Utils.layout.makeMeasureSpec(width, Utils.layout.EXACTLY);
			const childHeight = Utils.layout.makeMeasureSpec(0, Utils.layout.UNSPECIFIED);
			this.eachChildView((child) => {
				View.measureChild(this, child, childWidth, childHeight);
				return true;
			});
		}
	}

	createNativeView() {
		return this._canvas;
	}

	disposeNativeView(): void {
		this._canvas?.setListener?.(null);
		this._2dContext = undefined;
		this._webglContext = undefined;
		this._webgl2Context = undefined;
		this._gpuContext = undefined;
		this._bitmapRendererContext = undefined;
		this._contextType = ContextType.None;
		this._is2D = false;
		this._readyListener = undefined;
		this._canvas = undefined;
		super.disposeNativeView();
	}

	_getFit(frame: CGRect): { fit: number; frame: CGRect; transform?: CATransform3D } {
		const styleWidth = this.style.width;
		const styleHeight = this.style.height;
		let fit = 1;
		let newFrame = frame;

		if (typeof styleWidth === 'object' && typeof styleHeight === 'object') {
			if (styleWidth?.unit === '%' && styleWidth.value >= 1 && styleHeight?.unit === '%' && styleHeight.value >= 1) {
				fit = 1;
			} else if ((styleWidth?.unit === 'px' || styleWidth?.unit === 'dip') && (styleHeight?.unit === 'px' || styleHeight?.unit === 'dip')) {
				const width = Math.floor(this._canvas.surfaceWidth / Screen.mainScreen.scale);
				const height = Math.floor(this._canvas.surfaceHeight / Screen.mainScreen.scale);

				if (frame.size.width > width || frame.size.height > height) {
					fit = 4;
				} else {
					fit = 1;
				}
			} else {
				fit = 1;
			}
		} else if (typeof styleWidth === 'object' && styleHeight === 'auto') {
			if (styleWidth?.unit === 'px' || styleWidth?.unit === 'dip' || styleWidth?.unit === '%') {
				fit = 2;
			}
		} else if (styleWidth === 'auto' && typeof styleHeight === 'object') {
			if (styleHeight?.unit === 'px' || styleHeight?.unit === 'dip' || styleHeight?.unit === '%') {
				fit = 3;
			}
		} else if (styleWidth === 'auto' && styleHeight === 'auto') {
			// when auto/auto is set force the frame size to be the same as the canvas
			const width = Math.floor(this._canvas.surfaceWidth / Screen.mainScreen.scale);
			const height = Math.floor(this._canvas.surfaceHeight / Screen.mainScreen.scale);
			newFrame = CGRectMake(frame.origin.x, frame.origin.y, width, height);
			fit = 0;
		} else {
			fit = 1;
		}

		let transform: CATransform3D | undefined;

		const scaledInternalWidth = Math.floor(this._canvas.surfaceWidth / Screen.mainScreen.scale);
		const scaledInternalHeight = Math.floor(this._canvas.surfaceHeight / Screen.mainScreen.scale);

		let scaleX = frame.size.width / scaledInternalWidth;
		let scaleY = frame.size.height / scaledInternalHeight;

		switch (fit) {
			case 0:
				transform = CATransform3DIdentity;
				break;
			case 1:
				transform = CATransform3DMakeScale(scaleX, scaleY, 0);
				break;
			case 2:
				{
					const dx = (frame.size.width - scaledInternalWidth) / 2;
					const dy = (scaledInternalHeight * scaleX - scaledInternalHeight) / 2;

					transform = CATransform3DMakeScale(scaleX, scaleX, 0);

					transform = CATransform3DConcat(transform, CATransform3DMakeTranslation(dx, dy, 0));
				}
				break;
			case 3:
				{
					const dx = (scaledInternalWidth * scaleY - scaledInternalWidth) / 2;
					const dy = (frame.size.height - scaledInternalHeight) / 2;

					transform = CATransform3DMakeScale(scaleY, scaleY, 0);

					transform = CATransform3DConcat(transform, CATransform3DMakeTranslation(dx, dy, 0));
				}
				break;
			case 4:
				{
					const scale = Math.min(Math.min(scaleX, scaleY), 1);

					transform = CATransform3DMakeScale(scale, scale, 1);
				}
				break;
		}

		return { fit, frame: newFrame, transform };
	}

	private _syncNativeFit(frame: CGRect = this._canvas?.frame) {
		if (!this._canvas || !frame) {
			return;
		}
		const { fit } = this._getFit(frame);
		this._canvas.fit = fit;
	}

	_setNativeViewFrame(nativeView: any, currentFrame: CGRect): void {
		super._setNativeViewFrame(nativeView, currentFrame);
		this._syncNativeFit(currentFrame);
	}

	/**
	 * Builds the 2D context object. `getContext('2d')` keeps it as the canvas's
	 * context; `getContext('bitmaprenderer')` keeps it privately as the handle
	 * onto the output bitmap.
	 */
	private __create2DContext(type: CanvasContextType, options?: any): CanvasRenderingContext2D {
		const opts = { ...defaultOpts, ...handleContextOptions(type, options), fontColor: this.parent?.style?.color?.android || -16777216 };

		const threaded = !!(options?.threaded ?? Canvas.threaded2D);
		if (threaded) {
			holdBackAnimationFramesWhileBehind();
		}
		if ('threaded2D' in this._canvas) {
			this._canvas.threaded2D = threaded;
		}
		const ctx = this._canvas.create2DContext(opts.alpha, opts.antialias, opts.depth, opts.failIfMajorPerformanceCaveat, opts.powerPreference, opts.premultipliedAlpha, opts.preserveDrawingBuffer, opts.stencil, opts.desynchronized, opts.xrCompatible, opts.fontColor, this._software2D(!!opts.willReadFrequently), opts.colorSpace ?? 0);

		const context = new (CanvasRenderingContext2D as any)(ctx, opts);
		// @ts-ignore
		context._canvas = this;
		// @ts-ignore
		context._type = '2d';
		// @ts-ignore
		context.__threaded = threaded;
		return context;
	}

	private __setThreadedWebGL(options?: any) {
		const threaded = !!(options?.threaded ?? Canvas.threadedWebGL);
		if ('threadedWebGL' in this._canvas) {
			this._canvas.threadedWebGL = threaded;
		}
		if (threaded) {
			holdBackAnimationFramesWhileBehind();
		}
	}

	_hasContext(): boolean {
		return this._contextType !== ContextType.None;
	}

	/** @internal */
	_createOffscreenSurface() {
		const pointer = (this._canvas as any)?.transferToOffscreenSurface?.();
		if (pointer == null || String(pointer) === '0') {
			return null;
		}
		return global.CanvasModule.OffscreenSurface?.fromPointer(BigInt(String(pointer))) ?? null;
	}

	_resizeBitmap(width: number, height: number) {
		this._bitmapWidthSet = this._bitmapHeightSet = true;
		this.__setSurfaceWidth(width);
		this.__setSurfaceHeight(height);
	}

	_getContext(type: string, options?: any): CanvasRenderingContext2D | WebGLRenderingContext | WebGL2RenderingContext | GPUCanvasContext | null {
		if (!this._canvas) {
			return null;
		}
		if (typeof type === 'string') {
			if (type === '2d') {
				if (this._webglContext || this._webgl2Context || this._gpuContext || this._bitmapRendererContext) {
					return null;
				}

				if (!this._2dContext) {
					this._2dContext = this.__create2DContext(type, options);
					this._contextType = ContextType.Canvas;
					this._is2D = true;
				}

				return this._2dContext;
			} else if (type === 'bitmaprenderer') {
				if (this._2dContext || this._webglContext || this._webgl2Context || this._gpuContext) {
					return null;
				}

				if (!this._bitmapRendererContext) {
					// The output bitmap is the canvas's own 2D surface; the 2D context
					// is the handle onto it and is never handed out as a '2d' context.
					const backing = this.__create2DContext(type, options);
					this._bitmapRendererContext = new ImageBitmapRenderingContext(this as any, backing, handleContextOptions(type, options));
					this._contextType = ContextType.BitmapRenderer;
					this._is2D = true;
				}

				return this._bitmapRendererContext as never;
			} else if (type === 'webgl' || type === 'experimental-webgl') {
				if (this._2dContext || this._webgl2Context || this._bitmapRendererContext) {
					return null;
				}
				if (!this._webglContext) {
					const opts = { version: 1, ...defaultOpts, ...handleContextOptions(type, options) };

					this.__setThreadedWebGL(options);
					this._canvas.initContext(type, opts.alpha, false, opts.depth, opts.failIfMajorPerformanceCaveat, opts.powerPreference, opts.premultipliedAlpha, opts.preserveDrawingBuffer, opts.stencil, opts.desynchronized, opts.xrCompatible, false, opts.colorSpace ?? 0);
					// Mac Catalyst and visionOS have no OpenGL ES.
					if (Number(this._canvas.nativeContext) === 0) {
						return null;
					}

					this._webglContext = new (WebGLRenderingContext as any)(this._canvas, opts);
					(this._webglContext as any)._canvas = this;
					this._webglContext._type = 'webgl';
					this._contextType = ContextType.WebGL;
				}
				return this._webglContext;
			} else if (type === 'webgl2' || type === 'experimental-webgl2') {
				if (this._2dContext || this._webglContext || this._bitmapRendererContext) {
					return null;
				}

				if (!this._webgl2Context) {
					const opts = { version: 2, ...defaultOpts, ...handleContextOptions(type, options) };

					this.__setThreadedWebGL(options);
					this._canvas.initContext(type, opts.alpha, false, opts.depth, opts.failIfMajorPerformanceCaveat, opts.powerPreference, opts.premultipliedAlpha, opts.preserveDrawingBuffer, opts.stencil, opts.desynchronized, opts.xrCompatible, false, opts.colorSpace ?? 0);
					if (Number(this._canvas.nativeContext) === 0) {
						return null;
					}

					this._webgl2Context = new (WebGL2RenderingContext as any)(this._canvas, opts);
					(this._webgl2Context as any)._canvas = this;
					(this._webgl2Context as any)._type = 'webgl2';
					this._contextType = ContextType.WebGL2;
				}
				return this._webgl2Context;
			} else if (type === 'webgpu') {
				if (this._2dContext || this._webglContext || this._webgl2Context || this._bitmapRendererContext) {
					return null;
				}

				if (!this._gpuContext) {
					const ptr = navigator.gpu.native.__getPointer();
					const number = NSNumber.numberWithLong(Number(ptr));
					this._canvas.initWebGPUContext(number);

					this._gpuContext = new (GPUCanvasContext as any)(this._canvas);

					(this._gpuContext as any)._canvas = this;
					(this._gpuContext as any)._type = 'webgpu';
					this._contextType = ContextType.WebGPU;
					holdBackAnimationFramesWhileBehind();
				}

				return this._gpuContext;
			}
		}
		return null;
	}

	get __native__context() {
		switch (this._contextType) {
			case ContextType.Canvas:
				return this._2dContext?.native;
			case ContextType.BitmapRenderer:
				return this._bitmapRendererContext?.native;
			case ContextType.WebGL:
				return this._webglContext?.native;
			case ContextType.WebGL2:
				return this._webgl2Context?.native;
			case ContextType.WebGPU:
				return this._gpuContext?.native;
			default:
				return null;
		}
	}

	get native() {
		return this.__native__context;
	}

	toDataURL(type = 'image/png', encoderOptions = 0.92) {
		if (this.width === 0 || this.height === 0) {
			return 'data:,';
		}
		if (!this.native) {
			return this._canvas.toDataURL(type, encoderOptions);
		}
		if (this._contextType === ContextType.WebGPU) {
			return this._gpuContext.__toDataURL(type, encoderOptions);
		}
		return this.native?.__toDataURL?.(type, encoderOptions);
	}

	snapshot(flip: boolean = false): ImageSource | null {
		if (this._canvas) {
			const bm = this._canvas.snapshot?.(flip ?? false);
			if (bm) {
				return new ImageSource(bm);
			}
		}
		return null;
	}

	private _jsBuffer: Float32Array;

	private get _boundingClientRect() {
		if (this._jsBuffer === undefined) {
			this._jsBuffer = new Float32Array(8);
		}
		return this._jsBuffer;
	}

	getBoundingClientRect(): {
		x: number;
		y: number;
		width: number;
		height: number;
		top: number;
		right: number;
		bottom: number;
		left: number;
	} {
		if (!this._canvas || !this.parent) {
			return new DOMRect(0, 0, 0, 0);
		}

		this._canvas.getBoundingClientRect(this._boundingClientRect);

		return new DOMRect(this._boundingClientRect[6], this._boundingClientRect[7], this._boundingClientRect[4], this._boundingClientRect[5], this._boundingClientRect[0], this._boundingClientRect[1], this._boundingClientRect[2], this._boundingClientRect[3]);
	}
}
