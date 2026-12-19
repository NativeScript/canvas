// The WebGPU flag namespaces are WebIDL namespaces: plain objects of read-only, enumerable constants.
import assert from 'node:assert/strict';
import test from 'node:test';

import { CanvasModule } from './addon.mjs';

const expected = {
	GPUBufferUsage: { MAP_READ: 0x1, MAP_WRITE: 0x2, COPY_SRC: 0x4, COPY_DST: 0x8, INDEX: 0x10, VERTEX: 0x20, UNIFORM: 0x40, STORAGE: 0x80, INDIRECT: 0x100, QUERY_RESOLVE: 0x200, BLAS_INPUT: 0x10000000 },
	GPUTextureUsage: { COPY_SRC: 0x1, COPY_DST: 0x2, TEXTURE_BINDING: 0x4, STORAGE_BINDING: 0x8, RENDER_ATTACHMENT: 0x10 },
	GPUShaderStage: { VERTEX: 0x1, FRAGMENT: 0x2, COMPUTE: 0x4 },
	GPUMapMode: { READ: 0x1, WRITE: 0x2 },
	GPUColorWrite: { RED: 0x1, GREEN: 0x2, BLUE: 0x4, ALPHA: 0x8, ALL: 0xf },
	GPUAccelerationStructureFlags: { ALLOW_UPDATE: 0x1, ALLOW_COMPACTION: 0x2, PREFER_FAST_TRACE: 0x4, PREFER_FAST_BUILD: 0x8, LOW_MEMORY: 0x10, USE_TRANSFORM: 0x20, ALLOW_RAY_HIT_VERTEX_RETURN: 0x40 },
	GPUAccelerationStructureGeometryFlags: { OPAQUE: 0x1, NO_DUPLICATE_ANY_HIT_INVOCATION: 0x2 },
	GPUAccelerationStructureInstanceFlags: { FRONT_FACE_CCW: 0x1, FORCE_OPAQUE: 0x2, FORCE_NO_OPAQUE: 0x4 },
};

test('flag namespaces hold enumerable, read-only constants', () => {
	for (const [name, constants] of Object.entries(expected)) {
		const namespace = CanvasModule[name];
		assert.deepEqual({ ...namespace }, constants, name);
		for (const key of Object.keys(constants)) {
			assert.deepEqual(Object.getOwnPropertyDescriptor(namespace, key), { value: constants[key], writable: false, enumerable: true, configurable: false }, `${name}.${key}`);
		}
	}
});
