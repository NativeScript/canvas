import type { XRLayerLike, XRWebGLLayerLike } from './types';

export class XRRenderState {
	readonly depthNear: number;
	readonly depthFar: number;
	readonly inlineVerticalFieldOfView: number | null;
	readonly baseLayer: XRWebGLLayerLike | null;
	readonly layers?: ReadonlyArray<XRLayerLike>;

	constructor(init: { depthNear: number; depthFar: number; inlineVerticalFieldOfView: number | null; baseLayer: XRWebGLLayerLike | null; layers?: ReadonlyArray<XRLayerLike> }) {
		this.depthNear = init.depthNear;
		this.depthFar = init.depthFar;
		this.inlineVerticalFieldOfView = init.inlineVerticalFieldOfView;
		this.baseLayer = init.baseLayer;
		if (init.layers !== undefined) {
			this.layers = Object.freeze(init.layers.slice());
		}
		Object.freeze(this);
	}
}
