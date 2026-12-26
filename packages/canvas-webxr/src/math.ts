import { createDOMException } from './errors';
import type { XRDOMPointInit, XRDOMPointReadOnlyLike } from './types';

export class XRDOMPointReadOnly implements XRDOMPointReadOnlyLike {
	readonly x: number;
	readonly y: number;
	readonly z: number;
	readonly w: number;

	constructor(x = 0, y = 0, z = 0, w = 1) {
		this.x = Number(x);
		this.y = Number(y);
		this.z = Number(z);
		this.w = Number(w);
		Object.freeze(this);
	}

	static fromPoint(other?: XRDOMPointInit): XRDOMPointReadOnly {
		return new XRDOMPointReadOnly(other?.x ?? 0, other?.y ?? 0, other?.z ?? 0, other?.w ?? 1);
	}

	toJSON(): { x: number; y: number; z: number; w: number } {
		return { x: this.x, y: this.y, z: this.z, w: this.w };
	}
}

export function createDOMPointReadOnly(x = 0, y = 0, z = 0, w = 1): XRDOMPointReadOnlyLike {
	const GlobalDOMPointReadOnly = (globalThis as any).DOMPointReadOnly;
	if (typeof GlobalDOMPointReadOnly === 'function') {
		try {
			const pt = new GlobalDOMPointReadOnly(x, y, z, w);
			if (pt && pt.x === x && pt.y === y && pt.z === z && pt.w === w) {
				return pt;
			}
		} catch {
			// Fall back to XRDOMPointReadOnly
		}
	}
	return new XRDOMPointReadOnly(x, y, z, w);
}

export function rotateVectorByQuaternion(q: readonly [number, number, number, number], v: readonly [number, number, number]): [number, number, number] {
	const [qx, qy, qz, qw] = q;
	const [vx, vy, vz] = v;
	// t = 2 * cross(q.xyz, v)
	const tx = 2 * (qy * vz - qz * vy);
	const ty = 2 * (qz * vx - qx * vz);
	const tz = 2 * (qx * vy - qy * vx);
	// v' = v + qw * t + cross(q.xyz, t)
	return [vx + qw * tx + (qy * tz - qz * ty), vy + qw * ty + (qz * tx - qx * tz), vz + qw * tz + (qx * ty - qy * tx)];
}

export function multiplyQuaternions(a: readonly [number, number, number, number], b: readonly [number, number, number, number]): [number, number, number, number] {
	const [ax, ay, az, aw] = a;
	const [bx, by, bz, bw] = b;
	return [aw * bx + ax * bw + ay * bz - az * by, aw * by - ax * bz + ay * bw + az * bx, aw * bz + ax * by - ay * bx + az * bw, aw * bw - ax * bx - ay * by - az * bz];
}

function buildTransformMatrix(px: number, py: number, pz: number, qx: number, qy: number, qz: number, qw: number): Float32Array {
	const m = new Float32Array(16);
	const xx = qx * qx;
	const yy = qy * qy;
	const zz = qz * qz;
	const xy = qx * qy;
	const xz = qx * qz;
	const yz = qy * qz;
	const wx = qw * qx;
	const wy = qw * qy;
	const wz = qw * qz;

	m[0] = 1 - 2 * (yy + zz);
	m[1] = 2 * (xy + wz);
	m[2] = 2 * (xz - wy);
	m[3] = 0;

	m[4] = 2 * (xy - wz);
	m[5] = 1 - 2 * (xx + zz);
	m[6] = 2 * (yz + wx);
	m[7] = 0;

	m[8] = 2 * (xz + wy);
	m[9] = 2 * (yz - wx);
	m[10] = 1 - 2 * (xx + yy);
	m[11] = 0;

	m[12] = px;
	m[13] = py;
	m[14] = pz;
	m[15] = 1;

	return m;
}

export class XRRigidTransform {
	private readonly _position: XRDOMPointReadOnlyLike;
	private readonly _orientation: XRDOMPointReadOnlyLike;
	private _matrix: Float32Array | null = null;
	private _inverse: XRRigidTransform | null = null;

	constructor(position?: XRDOMPointInit, orientation?: XRDOMPointInit) {
		const px = position?.x !== undefined ? Number(position.x) : 0;
		const py = position?.y !== undefined ? Number(position.y) : 0;
		const pz = position?.z !== undefined ? Number(position.z) : 0;
		const pw = position?.w !== undefined ? Number(position.w) : 1;

		if (pw !== 1) {
			throw new TypeError(`XRRigidTransform position.w must be 1, got ${pw}`);
		}
		if (!Number.isFinite(px) || !Number.isFinite(py) || !Number.isFinite(pz)) {
			throw new TypeError('XRRigidTransform position coordinates must be finite numbers');
		}

		const ox = orientation?.x !== undefined ? Number(orientation.x) : 0;
		const oy = orientation?.y !== undefined ? Number(orientation.y) : 0;
		const oz = orientation?.z !== undefined ? Number(orientation.z) : 0;
		const ow = orientation?.w !== undefined ? Number(orientation.w) : 1;

		if (!Number.isFinite(ox) || !Number.isFinite(oy) || !Number.isFinite(oz) || !Number.isFinite(ow)) {
			throw createDOMException('XRRigidTransform orientation components must be finite', 'InvalidStateError');
		}

		const len = Math.hypot(ox, oy, oz, ow);
		if (len === 0 || !Number.isFinite(len)) {
			throw createDOMException('XRRigidTransform orientation quaternion cannot be zero-length', 'InvalidStateError');
		}

		const nx = ox / len;
		const ny = oy / len;
		const nz = oz / len;
		const nw = ow / len;

		this._position = createDOMPointReadOnly(px, py, pz, 1);
		this._orientation = createDOMPointReadOnly(nx, ny, nz, nw);
	}

	get position(): XRDOMPointReadOnlyLike {
		return this._position;
	}

	get orientation(): XRDOMPointReadOnlyLike {
		return this._orientation;
	}

	get matrix(): Float32Array {
		if (!this._matrix) {
			this._matrix = buildTransformMatrix(this._position.x, this._position.y, this._position.z, this._orientation.x, this._orientation.y, this._orientation.z, this._orientation.w);
		}
		return this._matrix;
	}

	get inverse(): XRRigidTransform {
		if (!this._inverse) {
			const iq: [number, number, number, number] = [-this._orientation.x, -this._orientation.y, -this._orientation.z, this._orientation.w];
			const [ipx, ipy, ipz] = rotateVectorByQuaternion(iq, [-this._position.x, -this._position.y, -this._position.z]);
			const inv = new XRRigidTransform({ x: ipx === 0 ? 0 : ipx, y: ipy === 0 ? 0 : ipy, z: ipz === 0 ? 0 : ipz, w: 1 }, { x: iq[0] === 0 ? 0 : iq[0], y: iq[1] === 0 ? 0 : iq[1], z: iq[2] === 0 ? 0 : iq[2], w: iq[3] === 0 ? 0 : iq[3] });
			inv._inverse = this;
			this._inverse = inv;
		}
		return this._inverse;
	}
}

export const IDENTITY_TRANSFORM = new XRRigidTransform();

/**
 * Computes rigid transform composition `a * b` (apply `b`, then `a`).
 */
export function multiplyTransforms(a: XRRigidTransform, b: XRRigidTransform): XRRigidTransform {
	const aq: [number, number, number, number] = [a.orientation.x, a.orientation.y, a.orientation.z, a.orientation.w];
	const bq: [number, number, number, number] = [b.orientation.x, b.orientation.y, b.orientation.z, b.orientation.w];
	const rotatedB = rotateVectorByQuaternion(aq, [b.position.x, b.position.y, b.position.z]);
	const q = multiplyQuaternions(aq, bq);
	return new XRRigidTransform(
		{
			x: a.position.x + rotatedB[0],
			y: a.position.y + rotatedB[1],
			z: a.position.z + rotatedB[2],
			w: 1,
		},
		{ x: q[0], y: q[1], z: q[2], w: q[3] },
	);
}

/**
 * Column-major OpenGL perspective projection matrix (NDC z in [-1, 1]).
 */
export function perspectiveFromVerticalFov(fovRadians: number, aspect: number, near: number, far: number): Float32Array {
	const clampedFov = Math.min(Math.max(fovRadians, 1e-4), Math.PI - 1e-4);
	const safeAspect = Number.isFinite(aspect) && aspect > 0 ? aspect : 1;
	const safeNear = Math.max(near, 1e-5);
	const f = 1.0 / Math.tan(clampedFov * 0.5);
	const out = new Float32Array(16);
	out[0] = f / safeAspect;
	out[5] = f;
	out[11] = -1;
	if (Number.isFinite(far) && far > safeNear) {
		const nf = 1 / (safeNear - far);
		out[10] = (far + safeNear) * nf;
		out[14] = 2 * far * safeNear * nf;
	} else {
		// Infinite far plane
		out[10] = -1;
		out[14] = -2 * safeNear;
	}
	return out;
}
