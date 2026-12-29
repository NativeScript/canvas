import { SVGBase, readSrc, srcProperty, type SvgBackend } from './common';
import './canvas-image';
import { Screen } from '@nativescript/core';
import { createNode } from '@nativescript/core/utils/arkui.harmonyos';
import { SVGItem } from './Elements/SVGItem';
import { Helpers } from './helpers';

export * from './Elements';

declare const SVGModule: any, interop: any;
declare const ArkUI_NodeType: any, ArkUI_NodeAttributeType: any, ArkUI_ObjectFit: any, NSLayoutKind: any, NSParam: any, NSStretch: any;
declare const ns_widget_set_int: any, ns_widget_set_object: any, ns_widget_set_param: any;
declare const OH_ArkUI_DrawableDescriptor_CreateFromPixelMap: any, OH_ArkUI_DrawableDescriptor_Dispose: any, OH_PixelmapNative_Release: any;

function parseSVGDimensions(svgString: string) {
	const match = svgString.match(/<svg([^>]*)>/i);
	if (!match) {
		return { width: 0, height: 0 };
	}
	const regex = /\b(width|height|viewBox)\s*=\s*"([^"]+)"/g;
	let width: number | undefined, height: number | undefined, viewBox: number[] | undefined;
	let attribute;
	while ((attribute = regex.exec(match[1])) !== null) {
		if (attribute[1] === 'width') {
			width = parseFloat(attribute[2]) || undefined;
		} else if (attribute[1] === 'height') {
			height = parseFloat(attribute[2]) || undefined;
		} else {
			viewBox = attribute[2].split(/[\s,]+/).map(Number);
		}
	}
	if (viewBox?.length === 4) {
		const aspect = viewBox[2] / viewBox[3];
		if (!width) {
			width = height ? height * aspect : 150 * aspect;
		}
		if (!height) {
			height = width / aspect;
		}
	}
	return { width: width ?? 0, height: height ?? 0 };
}

export class SvgData {
	native: { source: string; width: number; height: number } | null = null;

	static fromNative(value) {
		if (value) {
			const data = new SvgData();
			data.native = value;
			return data;
		}
		return null;
	}

	get width(): number {
		return this.native?.width ?? 0;
	}

	get height(): number {
		return this.native?.height ?? 0;
	}

	get data(): ArrayBuffer | null {
		const width = Math.ceil(this.width);
		const height = Math.ceil(this.height);
		if (!(width > 0 && height > 0)) {
			return null;
		}
		Helpers.initialize();
		const document = SVGModule.createSVGDocument(this.native.source);
		if (!document) {
			return null;
		}
		const pixels = new Uint8Array(width * height * 4);
		document.setContainerSize(this.width, this.height);
		document.renderToBuffer(pixels, width, height, 1);
		return pixels.buffer;
	}
}

function svgData(source: string): SvgData | null {
	const { width, height } = parseSVGDimensions(source);
	return width > 0 && height > 0 ? SvgData.fromNative({ source, width, height }) : null;
}

export class Svg extends SVGBase {
	_layoutKind: any;
	private _drawable: any = null;
	private _pixelmap: any = null;

	constructor() {
		super();
		this.on('layoutChanged', () => {
			// A percentage root size is relative to the view, so a new layout can change it.
			this.__rootSizeValid = false;
			this.__redraw();
		});
	}

	createNativeView() {
		return createNode(ArkUI_NodeType.IMAGE);
	}

	initNativeView() {
		super.initNativeView();
		const widget = (this as any)._widget;
		ns_widget_set_int(widget, ArkUI_NodeAttributeType.IMAGE_SYNC_LOAD, 1);
		ns_widget_set_int(widget, ArkUI_NodeAttributeType.IMAGE_OBJECT_FIT, ArkUI_ObjectFit.FILL);
		ns_widget_set_param(widget, NSParam.STRETCH, NSStretch.NONE);
	}

	get native() {
		return this.nativeViewProtected;
	}

	setSvgData(value: SvgData) {
		if (value?.native) {
			this.__loadSource(value.native.source);
		}
	}

	[srcProperty.setNative](value: string) {
		this.__loadSrc(value);
	}

	get activeBackend(): SvgBackend {
		return 'auto';
	}

	private _freeRaster() {
		if (this._drawable) {
			OH_ArkUI_DrawableDescriptor_Dispose(this._drawable);
			OH_PixelmapNative_Release(this._pixelmap);
			this._drawable = this._pixelmap = null;
		}
	}

	__redraw() {
		const widget = (this as any)._widget;
		if (!this._attachedToDom || !widget) {
			return;
		}
		this.__resolveRootSize();
		const width = this.__rootWidth;
		const height = this.__rootHeight;
		const density = Screen.mainScreen.scale;
		const scale = density * this.__fitScale;
		ns_widget_set_param(widget, NSParam.NATURAL_WIDTH, Math.ceil(width * scale));
		ns_widget_set_param(widget, NSParam.NATURAL_HEIGHT, Math.ceil(height * scale));
		const pixelWidth = this.getMeasuredWidth();
		const pixelHeight = this.getMeasuredHeight();
		if (!(pixelWidth > 0 && pixelHeight > 0)) {
			return;
		}
		this.__document.setContainerSize(width, height);
		const address = this.__document.renderToPixelmap(pixelWidth, pixelHeight, scale);
		if (!address) {
			return;
		}
		const pixelmap = new interop.Pointer(address);
		const drawable = OH_ArkUI_DrawableDescriptor_CreateFromPixelMap(pixelmap);
		ns_widget_set_object(widget, ArkUI_NodeAttributeType.IMAGE_SRC, drawable);
		this._freeRaster();
		this._drawable = drawable;
		this._pixelmap = pixelmap;
	}

	onLoaded() {
		super.onLoaded();
		this._attachedToDom = true;
		this.__startAnimations();
		this.__redraw();
	}

	onUnloaded() {
		this._attachedToDom = false;
		this.__stopAnimations();
		super.onUnloaded();
	}

	disposeNativeView() {
		super.disposeNativeView();
		this._freeRaster();
	}

	addChild(view: SVGItem) {
		this._addView(view);
		view._attached = true;
		this.__children.push(view);
	}

	removeChild(view: SVGItem) {
		if (view._attached) {
			this._removeView(view);
			view._attached = false;
			this.__children = this.__children.filter((item) => item !== view);
		}
	}

	static fromSrcSync(value: string): SvgData | null {
		// Markup only: reading a file or URL synchronously is not possible here.
		return typeof value === 'string' && value.indexOf('<svg') > -1 ? svgData(value) : null;
	}

	static fromSrc(value: string): Promise<SvgData> {
		return new Promise((resolve, reject) => {
			if (typeof value !== 'string' || value.length === 0) {
				reject(new Error('Source is not valid'));
				return;
			}
			readSrc(
				value,
				(source) => {
					const data = svgData(source);
					if (data) {
						resolve(data);
					} else {
						reject(new Error('Failed to parse SVG'));
					}
				},
				reject,
			);
		});
	}
}

Svg.prototype._layoutKind = NSLayoutKind.IMAGE;
