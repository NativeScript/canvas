import { XREventTarget, XRReferenceSpaceEvent } from './events';
import { createDOMPointReadOnly, IDENTITY_TRANSFORM, multiplyTransforms, rotateVectorByQuaternion, XRRigidTransform } from './math';
import type { XRDOMPointReadOnlyLike, XRReferenceSpaceType } from './types';

export type XRSpaceKind = 'reference' | 'target-ray' | 'grip';

export class XRSpace extends XREventTarget {
	/** @internal */
	readonly __session: any;
	/** @internal */
	readonly __kind: XRSpaceKind;
	/** @internal */
	readonly __inputSourceId: number | null;

	constructor(session: any, kind: XRSpaceKind = 'reference', inputSourceId: number | null = null) {
		super();
		this.__session = session;
		this.__kind = kind;
		this.__inputSourceId = inputSourceId;
	}
}

export class XRReferenceSpace extends XRSpace {
	/** @internal */
	readonly __referenceSpaceType: XRReferenceSpaceType;
	/** @internal */
	readonly __originOffset: XRRigidTransform;

	constructor(session: any, type: XRReferenceSpaceType, originOffset: XRRigidTransform = IDENTITY_TRANSFORM) {
		super(session, 'reference', null);
		this.__referenceSpaceType = type;
		this.__originOffset = originOffset;
	}

	get onreset(): ((event: XRReferenceSpaceEvent) => void) | null {
		return this._getEventHandler('reset');
	}

	set onreset(handler: ((event: XRReferenceSpaceEvent) => void) | null) {
		this._setEventHandler('reset', handler);
	}

	getOffsetReferenceSpace(originOffset: XRRigidTransform): XRReferenceSpace {
		if (!(originOffset instanceof XRRigidTransform)) {
			throw new TypeError('getOffsetReferenceSpace requires an XRRigidTransform');
		}
		const combined = multiplyTransforms(this.__originOffset, originOffset);
		const derived = new XRReferenceSpace(this.__session, this.__referenceSpaceType, combined);
		if (this.__session && typeof this.__session.__registerReferenceSpace === 'function') {
			this.__session.__registerReferenceSpace(derived);
		}
		return derived;
	}
}

function transformPoint(transform: XRRigidTransform, point: XRDOMPointReadOnlyLike): XRDOMPointReadOnlyLike {
	const q: [number, number, number, number] = [transform.orientation.x, transform.orientation.y, transform.orientation.z, transform.orientation.w];
	const rotated = rotateVectorByQuaternion(q, [point.x, point.y, point.z]);
	return createDOMPointReadOnly(transform.position.x + rotated[0], transform.position.y + rotated[1], transform.position.z + rotated[2], 1);
}

export class XRBoundedReferenceSpace extends XRReferenceSpace {
	private readonly _boundsGeometry: ReadonlyArray<XRDOMPointReadOnlyLike>;

	constructor(session: any, boundsGeometry: ReadonlyArray<XRDOMPointReadOnlyLike>, originOffset: XRRigidTransform = IDENTITY_TRANSFORM) {
		super(session, 'bounded-floor', originOffset);
		this._boundsGeometry = Object.freeze(boundsGeometry.slice());
	}

	get boundsGeometry(): ReadonlyArray<XRDOMPointReadOnlyLike> {
		return this._boundsGeometry;
	}

	override getOffsetReferenceSpace(originOffset: XRRigidTransform): XRBoundedReferenceSpace {
		if (!(originOffset instanceof XRRigidTransform)) {
			throw new TypeError('getOffsetReferenceSpace requires an XRRigidTransform');
		}
		const combined = multiplyTransforms(this.__originOffset, originOffset);
		const inv = originOffset.inverse;
		const transformedBounds = this._boundsGeometry.map((pt) => transformPoint(inv, pt));
		const derived = new XRBoundedReferenceSpace(this.__session, transformedBounds, combined);
		if (this.__session && typeof this.__session.__registerReferenceSpace === 'function') {
			this.__session.__registerReferenceSpace(derived);
		}
		return derived;
	}
}

export function parseBoundsGeometry(raw: number[] | null | undefined): XRDOMPointReadOnlyLike[] {
	if (!raw || raw.length === 0) {
		return [];
	}
	const points: XRDOMPointReadOnlyLike[] = [];
	const stride = raw.length % 4 === 0 ? 4 : 3;
	for (let i = 0; i + stride - 1 < raw.length; i += stride) {
		const x = Number(raw[i]) || 0;
		const y = Number(raw[i + 1]) || 0;
		const z = Number(raw[i + 2]) || 0;
		const w = stride === 4 ? Number(raw[i + 3]) || 1 : 1;
		points.push(createDOMPointReadOnly(x, y, z, w));
	}
	return points;
}
