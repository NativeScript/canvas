interface Poses {
	f32: Float32Array;
	u32: Uint32Array;
	slots: number;
	stale: boolean;
}

const handleF64 = new Float64Array(1);
const handleU32 = new Uint32Array(handleF64.buffer);

function poses(set: any, stride: number): Poses {
	let p: Poses = set.__poses;
	if (p === undefined) {
		p = set.__poses = { f32: new Float32Array(0), u32: new Uint32Array(0), slots: 0, stale: true };
	}
	if (p.stale) {
		const needed = set.writePoses(p.f32);
		if (needed > p.slots) {
			let slots = Math.max(64, p.slots * 2);
			while (slots < needed) slots *= 2;
			p.f32 = new Float32Array(slots * stride);
			p.u32 = new Uint32Array(p.f32.buffer);
			p.slots = slots;
			set.writePoses(p.f32);
		}
		p.stale = false;
	}
	return p;
}

function slotOf(p: Poses, handle: number, stride: number): number {
	handleF64[0] = handle;
	const index = handleU32[0];
	if (index >= p.slots) return -1;
	const s = index * stride;
	return p.u32[s + stride - 1] === ((handleU32[1] + 1) >>> 0) ? s : -1;
}

export function posesStale(set: any): void {
	const p: Poses = set.__poses;
	if (p !== undefined) p.stale = true;
}

export function poseMoved(set: any, handle: number, stride: number): void {
	const p: Poses = set.__poses;
	if (p === undefined || p.stale) return;
	handleF64[0] = handle;
	const index = handleU32[0];
	if (index < p.slots) p.u32[index * stride + stride - 1] = 0;
}

export function installPoseGetters(proto: any, dim: 2 | 3): void {
	const translation = proto.rbTranslation;
	const rotation = proto.rbRotation;
	if (dim === 3) {
		proto.rbTranslation = function (this: any, handle: number, out: Float32Array): void {
			const p = poses(this, 8);
			const s = slotOf(p, handle, 8);
			if (s < 0) return translation.call(this, handle, out);
			const a = p.f32;
			out[0] = a[s];
			out[1] = a[s + 1];
			out[2] = a[s + 2];
		};
		proto.rbRotation = function (this: any, handle: number, out: Float32Array): void {
			const p = poses(this, 8);
			const s = slotOf(p, handle, 8);
			if (s < 0) return rotation.call(this, handle, out);
			const a = p.f32;
			out[0] = a[s + 3];
			out[1] = a[s + 4];
			out[2] = a[s + 5];
			out[3] = a[s + 6];
		};
	} else {
		proto.rbTranslation = function (this: any, handle: number, out: Float32Array): void {
			const p = poses(this, 4);
			const s = slotOf(p, handle, 4);
			if (s < 0) return translation.call(this, handle, out);
			out[0] = p.f32[s];
			out[1] = p.f32[s + 1];
		};
		proto.rbRotation = function (this: any, handle: number): number {
			const p = poses(this, 4);
			const s = slotOf(p, handle, 4);
			return s < 0 ? rotation.call(this, handle) : p.f32[s + 2];
		};
	}
}

const noScales = new Float32Array(0);

/**
 * Writes where the bodies are to `out`, a column-major 4x4 matrix each: the layout of three.js's
 * `InstancedMesh.instanceMatrix.array`. Returns how many of them changed.
 *
 * `handles` holds `body.handle` of each body, and `scales` one or three numbers per body. The matrix
 * of a body that was removed stays as it is. In 2D so does z, which is free to use for layers.
 */
export function writeBodyMatrices(world: { bodies: { raw: unknown } }, handles: Float64Array, out: Float32Array, scales?: Float32Array): number {
	if (!(handles instanceof Float64Array) || !(out instanceof Float32Array) || (scales && !(scales instanceof Float32Array))) {
		throw new TypeError('writeBodyMatrices takes a Float64Array of body handles and Float32Arrays');
	}
	const count = handles.length;
	if (out.length < count * 16 || (scales && scales.length !== count && scales.length < count * 3)) {
		throw new RangeError('writeBodyMatrices: an array is too small for the bodies');
	}
	if (count === 0) return 0;
	return (world.bodies.raw as any).writeMatrices(new Uint32Array(handles.buffer, handles.byteOffset, count * 2), out, scales ?? noScales);
}
