import { native_ } from './Constants';
import type { GPUBuffer } from './GPUBuffer';
import type { GPUIndexFormat } from './Types';

export type GPUAccelerationStructureUpdateMode = 'build' | 'prefer-update';

export interface GPUBlasTriangleGeometrySizeDescriptor {
	vertexFormat?: 'float32x3' | 'float32x2' | 'float16x2' | 'float16x4' | 'snorm16x2' | 'snorm16x4';
	vertexCount: number;
	indexFormat?: GPUIndexFormat;
	indexCount?: number;
	flags?: number;
}

export interface GPUBlasDescriptor {
	label?: string;
	flags?: number;
	updateMode?: GPUAccelerationStructureUpdateMode;
	geometries: GPUBlasTriangleGeometrySizeDescriptor[];
}

export interface GPUTlasDescriptor {
	label?: string;
	maxInstances: number;
	flags?: number;
	updateMode?: GPUAccelerationStructureUpdateMode;
}

export interface GPUBlasTriangleGeometry {
	vertexBuffer: GPUBuffer;
	firstVertex?: number;
	vertexStride?: number;
	indexBuffer?: GPUBuffer;
	firstIndex?: number;
	transformBuffer?: GPUBuffer;
	transformBufferOffset?: number;
}

export interface GPUBlasBuildEntry {
	blas: GPUBlas;
	geometries: GPUBlasTriangleGeometry[];
}

export interface GPUTlasInstance {
	blas: GPUBlas;
	// 12 numbers: row-major 3x4, as the backends take it. 16: column-major 4x4, as WGSL uses.
	transform?: ArrayLike<number>;
	customData?: number;
	mask?: number;
	flags?: number;
}

export interface GPUTlasInstances {
	blas: GPUBlas | Array<GPUBlas | null>;
	transforms: Float32Array;
	customData?: Uint32Array;
	mask?: Uint8Array;
	flags?: Uint8Array;
}

const VERTEX_FORMAT_SIZES = {
	float32x3: 12,
	float32x2: 8,
	float16x4: 8,
	snorm16x4: 8,
	float16x2: 4,
	snorm16x2: 4,
};

export class GPUBlas {
	[native_];
	_strides: number[] = [];

	get label() {
		return this[native_]?.label ?? '';
	}

	destroy() {
		this[native_]?.destroy?.();
	}

	static fromNative(blas, descriptor?: GPUBlasDescriptor) {
		if (blas) {
			const ret = new GPUBlas();
			ret[native_] = blas;
			ret._strides = (descriptor?.geometries ?? []).map((g) => VERTEX_FORMAT_SIZES[g?.vertexFormat ?? 'float32x3'] ?? 12);
			return ret;
		}
		return null;
	}
}

const IDENTITY = new Float32Array([1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0]);

function toRowMajor3x4(transform: ArrayLike<number> | undefined, out: Float32Array, offset: number) {
	if (!transform) {
		out.set(IDENTITY, offset);
	} else if (transform.length >= 16) {
		for (let row = 0; row < 3; row++) {
			for (let column = 0; column < 4; column++) {
				out[offset + row * 4 + column] = transform[column * 4 + row];
			}
		}
	} else {
		for (let i = 0; i < 12; i++) {
			out[offset + i] = transform[i] ?? IDENTITY[i];
		}
	}
}

export class GPUTlas {
	[native_];

	get label() {
		return this[native_]?.label ?? '';
	}

	get maxInstances(): number {
		return this[native_]?.maxInstances ?? 0;
	}

	setInstance(index: number, instance: GPUTlasInstance | null) {
		if (!instance) {
			this[native_]?.clearInstances?.(index, 1);
			return;
		}
		const transforms = new Float32Array(12);
		toRowMajor3x4(instance.transform, transforms, 0);
		this[native_]?.setInstances?.(index, instance.blas?.[native_] ?? null, transforms, new Uint32Array([instance.customData ?? 0]), new Uint8Array([instance.mask ?? 0xff]), new Uint8Array([instance.flags ?? 0]));
	}

	setInstances(start: number, instances: GPUTlasInstances) {
		const blas = Array.isArray(instances.blas) ? instances.blas.map((b) => b?.[native_] ?? null) : (instances.blas?.[native_] ?? null);
		this[native_]?.setInstances?.(start, blas, instances.transforms, instances.customData ?? null, instances.mask ?? null, instances.flags ?? null);
	}

	clearInstances(start = 0, count = this.maxInstances) {
		this[native_]?.clearInstances?.(start, count);
	}

	destroy() {
		this[native_]?.destroy?.();
	}

	static fromNative(tlas) {
		if (tlas) {
			const ret = new GPUTlas();
			ret[native_] = tlas;
			return ret;
		}
		return null;
	}
}
