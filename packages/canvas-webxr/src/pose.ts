import { createDOMPointReadOnly, XRRigidTransform } from './math';
import type { XRDOMPointReadOnlyLike, XREye, XRNativeViewport } from './types';

export class XRPose {
	readonly transform: XRRigidTransform;
	readonly linearVelocity: XRDOMPointReadOnlyLike | null;
	readonly angularVelocity: XRDOMPointReadOnlyLike | null;
	readonly emulatedPosition: boolean;

	constructor(transform: XRRigidTransform, emulatedPosition = false, linearVelocity: readonly [number, number, number] | null = null, angularVelocity: readonly [number, number, number] | null = null) {
		this.transform = transform;
		this.emulatedPosition = Boolean(emulatedPosition);
		this.linearVelocity = linearVelocity ? createDOMPointReadOnly(linearVelocity[0], linearVelocity[1], linearVelocity[2], 0) : null;
		this.angularVelocity = angularVelocity ? createDOMPointReadOnly(angularVelocity[0], angularVelocity[1], angularVelocity[2], 0) : null;
	}
}

export class XRView {
	readonly eye: XREye;
	readonly projectionMatrix: Float32Array;
	readonly transform: XRRigidTransform;
	readonly recommendedViewportScale: number | null;
	/** @internal */
	readonly __session: any;
	/** @internal */
	readonly __frame: any;
	/** @internal */
	readonly __viewport: XRNativeViewport;
	/** @internal */
	readonly __appliedViewportScale: number;

	constructor(options: { eye: XREye; projectionMatrix: Float32Array | number[]; transform: XRRigidTransform; recommendedViewportScale?: number | null; session: any; frame: any; viewport: XRNativeViewport; appliedViewportScale?: number }) {
		this.eye = options.eye;
		this.projectionMatrix = options.projectionMatrix instanceof Float32Array ? new Float32Array(options.projectionMatrix) : new Float32Array(options.projectionMatrix);
		this.transform = options.transform;
		this.recommendedViewportScale = typeof options.recommendedViewportScale === 'number' && Number.isFinite(options.recommendedViewportScale) ? options.recommendedViewportScale : null;
		this.__session = options.session;
		this.__frame = options.frame;
		this.__viewport = {
			x: options.viewport.x,
			y: options.viewport.y,
			width: options.viewport.width,
			height: options.viewport.height,
		};
		this.__appliedViewportScale = typeof options.appliedViewportScale === 'number' && Number.isFinite(options.appliedViewportScale) ? Math.min(1.0, Math.max(0.25, options.appliedViewportScale)) : 1.0;
	}

	requestViewportScale(scale: number | null): void {
		if (scale === null || scale === undefined) {
			if (this.__session && typeof this.__session.__setPendingViewportScale === 'function') {
				this.__session.__setPendingViewportScale(this.eye, 1.0);
			}
			return;
		}
		const num = Number(scale);
		if (!Number.isFinite(num) || num <= 0) {
			return;
		}
		const clamped = Math.min(1.0, Math.max(0.25, num));
		if (this.__session && typeof this.__session.__setPendingViewportScale === 'function') {
			this.__session.__setPendingViewportScale(this.eye, clamped);
		}
	}
}

export class XRViewerPose extends XRPose {
	readonly views: ReadonlyArray<XRView>;

	constructor(transform: XRRigidTransform, views: XRView[], emulatedPosition = false, linearVelocity: readonly [number, number, number] | null = null, angularVelocity: readonly [number, number, number] | null = null) {
		super(transform, emulatedPosition, linearVelocity, angularVelocity);
		this.views = Object.freeze(views.slice());
	}
}
