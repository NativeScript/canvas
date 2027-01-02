import { Screen } from '@nativescript/core';
import { Kind, NUINode, Op } from '@nativescript/core/utils/nui.tizen';
import { Svg as LinuxSvg } from './index.linux';

export * from './index.linux';

declare const Tizen: any;

/** Tizen.NUI.FittingModeType.Fill */
const FILL = 5;

/** Rasterized on the CPU, into an image that NUI shows. */
export class Svg extends LinuxSvg {
	private _url: any = null;
	private _naturalWidth = 0;
	private _naturalHeight = 0;

	createNativeView(): any {
		const node = new NUINode(Kind.Image);
		node.call(Op.Fitting, FILL);
		return node;
	}

	get native() {
		return this.nativeViewProtected;
	}

	onMeasure(widthMeasureSpec: number, heightMeasureSpec: number) {
		this.__resolveRootSize();
		const scale = Screen.mainScreen.scale;
		this._naturalWidth = this.__rootWidth;
		this._naturalHeight = this.__rootHeight;
		(this as any)._setNaturalSize(widthMeasureSpec, heightMeasureSpec, Math.ceil(this.__rootWidth * scale), Math.ceil(this.__rootHeight * scale));
	}

	__redraw() {
		const node = this.nativeViewProtected;
		if (!this._attachedToDom || !node) {
			return;
		}
		this.__resolveRootSize();
		const width = this.__rootWidth;
		const height = this.__rootHeight;
		if (width !== this._naturalWidth || height !== this._naturalHeight) {
			this.requestLayout();
		}
		const scale = Screen.mainScreen.scale;
		const actual = this.getActualSize();
		const pixelWidth = Math.round(actual.width * scale);
		const pixelHeight = Math.round(actual.height * scale);
		if (!(pixelWidth > 0 && pixelHeight > 0)) {
			return;
		}
		const pixels = new Uint8Array(pixelWidth * pixelHeight * 4);
		this.__document.setContainerSize(width, height);
		this.__document.renderToBuffer(pixels, pixelWidth, pixelHeight, scale * this.__fitScale);
		const data = new Tizen.NUI.PixelData(pixels, pixels.length, pixelWidth, pixelHeight, Tizen.NUI.PixelFormat.RGBA8888);
		const url = data.GenerateUrl();
		node.call(Op.Image, url.ToString());
		data.Dispose();
		this._url?.Dispose();
		this._url = url;
	}

	disposeNativeView() {
		super.disposeNativeView();
		this._url?.Dispose();
		this._url = null;
	}
}
