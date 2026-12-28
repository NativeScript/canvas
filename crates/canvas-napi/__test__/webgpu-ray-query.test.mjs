// Ray queries (wgpu's `wgpu-ray-query`, native only) through the Node-API module, in the call
// shapes packages/canvas/WebGPU uses. The ray tests need ray queries: Metal on Apple6+ GPUs, Vulkan
// with VK_KHR_ray_query, D3D12 with DXR 1.1 and dxcompiler.dll next to the addon (WARP qualifies, so
// the fallback adapter is tried when the default one has none). They skip without one.
import assert from 'node:assert/strict';
import { after, before, test } from 'node:test';

import { CanvasModule } from './addon.mjs';

const { GPU } = CanvasModule;

const BufferUsage = { MAP_READ: 0x1, COPY_SRC: 0x4, COPY_DST: 0x8, INDEX: 0x10, VERTEX: 0x20, STORAGE: 0x80, BLAS_INPUT: 0x10000000 };
const MapMode = { READ: 1 };
const ShaderStage = { COMPUTE: 4 };
const ErrorType = { none: 0, validation: 3 };

function requestAdapter(gpu, forceFallbackAdapter = false) {
	return new Promise((resolve, reject) => gpu.requestAdapter({ powerPreference: undefined, forceFallbackAdapter }, (error, adapter) => (error ? reject(error) : resolve(adapter ?? null))));
}

function requestDevice(adapter, requiredFeatures = []) {
	return new Promise((resolve, reject) => adapter.requestDevice({ requiredFeatures }, (error, device) => (error ? reject(error) : resolve(device))));
}

function popErrorScope(device) {
	return new Promise((resolve) => device.popErrorScope((type, message) => resolve({ type, message })));
}

async function expectValidationError(device, pattern, fn) {
	device.pushErrorScope('validation');
	fn();
	const error = await popErrorScope(device);
	assert.equal(error.type, ErrorType.validation, `expected a validation error matching ${pattern}`);
	assert.match(error.message, pattern);
}

function bufferWith(device, data, usage) {
	const buffer = device.createBuffer({ size: (data.byteLength + 3) & ~3, usage: usage | BufferUsage.COPY_DST });
	device.queue.writeBuffer(buffer, 0, new Uint8Array(data.buffer, data.byteOffset, data.byteLength), 0, data.byteLength);
	return buffer;
}

function finish(encoder) {
	const commands = encoder.finish(undefined);
	encoder.destroy();
	return commands;
}

async function read(device, source, size) {
	const readback = device.createBuffer({ size, usage: BufferUsage.MAP_READ | BufferUsage.COPY_DST });
	const encoder = device.createCommandEncoder(undefined);
	encoder.copyBufferToBuffer(source, 0, readback, 0, size);
	device.queue.submit([finish(encoder)]);
	await readback.mapAsync(MapMode.READ, undefined, undefined);
	const out = new Float32Array(readback.getMappedRange(undefined, size).slice(0));
	readback.unmap();
	readback.destroy();
	return out;
}

// Row-major 3x4 translations, the layout TLAS instances take.
function translations(...offsets) {
	const out = new Float32Array(offsets.length * 12);
	offsets.forEach(([x, y, z], i) => out.set([1, 0, 0, x, 0, 1, 0, y, 0, 0, 1, z], i * 12));
	return out;
}

// Three rays along -z from z = 5, at x = -2, 0 and 2. Each writes (customData, t, instanceIndex,
// primitiveIndex) of the closest hit, or -1s on a miss.
const raysWGSL = (flags = '0u') => /* wgsl */ `
enable wgpu_ray_query;

@group(0) @binding(0) var scene: acceleration_structure;
@group(0) @binding(1) var<storage, read_write> hits: array<vec4<f32>>;

@compute @workgroup_size(1)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {
  let origin = vec3<f32>(f32(id.x) * 2.0 - 2.0, 0.0, 5.0);
  var rq: ray_query;
  rayQueryInitialize(&rq, scene, RayDesc(${flags}, 0xFEu, 0.001, 100.0, origin, vec3<f32>(0.0, 0.0, -1.0)));
  while (rayQueryProceed(&rq)) {}
  let hit = rayQueryGetCommittedIntersection(&rq);
  if (hit.kind == RAY_QUERY_INTERSECTION_NONE) {
    hits[id.x] = vec4<f32>(-1.0);
  } else {
    hits[id.x] = vec4<f32>(f32(hit.instance_custom_data), hit.t, f32(hit.instance_index), f32(hit.primitive_index));
  }
}
`;

const MISS = [-1, -1, -1, -1];

let gpu;
let adapter;
let plainDevice;
let device;
let skip = false;

before(async () => {
	gpu = new GPU();
	adapter = await requestAdapter(gpu);
	if (!adapter) {
		skip = 'no WebGPU adapter';
		return;
	}
	plainDevice = await requestDevice(adapter);
	let rayAdapter = adapter;
	if (!rayAdapter.features.has('wgpu-ray-query')) {
		rayAdapter = await requestAdapter(gpu, true).catch(() => null);
	}
	if (!rayAdapter?.features.has('wgpu-ray-query')) {
		const info = adapter.requestAdapterInfo();
		skip = `the adapter has no ray queries (${info.description || info.vendor || 'unknown'})`;
		return;
	}
	device = await requestDevice(rayAdapter, ['wgpu-ray-query']);
});

after(() => {
	device?.destroy();
	plainDevice?.destroy();
});

test('without wgpu-ray-query: requestDevice rejects it and createBlas is a validation error', async (t) => {
	if (!adapter) return t.skip('no WebGPU adapter');
	if (!adapter.features.has('wgpu-ray-query')) {
		await assert.rejects(requestDevice(adapter, ['wgpu-ray-query']), /support/i);
	}
	assert.ok(!plainDevice.features.has('wgpu-ray-query'), 'the feature is only on devices that ask for it');
	await expectValidationError(plainDevice, /feature/i, () => plainDevice.createBlas({ geometries: [{ vertexFormat: 'float32x3', vertexCount: 3 }] }));
	await expectValidationError(plainDevice, /feature/i, () => plainDevice.createTlas({ maxInstances: 1 }));
});

// A one-triangle BLAS around the origin in the z = 0 plane, indexed, built.
function triangleScene(device) {
	const vertices = bufferWith(device, new Float32Array([-0.5, -0.5, 0, 0.5, -0.5, 0, 0, 0.5, 0]), BufferUsage.BLAS_INPUT);
	const indices = bufferWith(device, new Uint16Array([0, 1, 2, 0]), BufferUsage.BLAS_INPUT);
	const blas = device.createBlas({
		label: 'triangle',
		flags: CanvasModule.GPUAccelerationStructureFlags.PREFER_FAST_TRACE,
		updateMode: 'build',
		geometries: [{ vertexFormat: 'float32x3', vertexCount: 3, indexFormat: 'uint16', indexCount: 3, flags: CanvasModule.GPUAccelerationStructureGeometryFlags.OPAQUE }],
	});
	const geometry = { vertexBuffer: vertices, vertexStride: 12, firstVertex: 0, indexBuffer: indices, firstIndex: 0 };
	return { blas, geometry, buffers: [vertices, indices] };
}

function tracer(device, flags) {
	const module = device.createShaderModule({ code: raysWGSL(flags), sourceMap: undefined, compilationHints: undefined });
	const layout = device.createBindGroupLayout({
		entries: [
			{ binding: 0, visibility: ShaderStage.COMPUTE, accelerationStructure: {} },
			{ binding: 1, visibility: ShaderStage.COMPUTE, buffer: { type: 'storage' } },
		],
	});
	const pipeline = device.createComputePipeline({ layout: device.createPipelineLayout({ bindGroupLayouts: [layout] }), compute: { module, entryPoint: 'main' } });
	const hits = device.createBuffer({ size: 48, usage: BufferUsage.STORAGE | BufferUsage.COPY_SRC });
	return {
		hits,
		async trace(tlas) {
			const group = device.createBindGroup({
				layout,
				entries: [
					{ binding: 0, resource: tlas },
					{ binding: 1, resource: { buffer: hits, offset: 0, size: 48 } },
				],
			});
			const encoder = device.createCommandEncoder(undefined);
			const pass = encoder.beginComputePass(undefined);
			pass.setPipeline(pipeline);
			pass.setBindGroup(0, group);
			pass.dispatchWorkgroups(3, 1, 1);
			pass.end();
			pass.destroy();
			device.queue.submit([finish(encoder)]);
			const out = await read(device, hits, 48);
			return [0, 1, 2].map((i) => Array.from(out.subarray(i * 4, i * 4 + 4)));
		},
	};
}

function build(device, blasEntries, tlases) {
	const encoder = device.createCommandEncoder(undefined);
	encoder.buildAccelerationStructures(blasEntries, tlases);
	device.queue.submit([finish(encoder)]);
}

test('rays hit the instances of a built TLAS', async (t) => {
	if (skip) return t.skip(skip);
	assert.ok(device.features.has('wgpu-ray-query'));
	const { blas, geometry } = triangleScene(device);
	assert.equal(blas.label, 'triangle');
	const tlas = device.createTlas({ label: 'scene', maxInstances: 4, flags: 0, updateMode: 'build' });
	assert.equal(tlas.label, 'scene');
	assert.equal(tlas.maxInstances, 4);

	// Instance 0 at the origin (t = 5), instance 1 under the x = 2 ray and 1 further away (t = 6).
	assert.equal(tlas.setInstances(0, blas, translations([0, 0, 0], [2, 0, -1]), new Uint32Array([7, 9]), null, null), true);

	device.pushErrorScope('validation');
	build(device, [{ blas, geometries: [geometry] }], [tlas]);
	const { trace } = tracer(device);
	const hits = await trace(tlas);
	assert.deepEqual(await popErrorScope(device), { type: ErrorType.none, message: null });

	assert.deepEqual(hits[0], MISS, 'x = -2 hits nothing');
	assert.deepEqual(hits[1], [7, 5, 0, 0], 'x = 0 hits instance 0');
	assert.deepEqual(hits[2], [9, 6, 1, 0], 'x = 2 hits instance 1');
});

test('instance writes, masks, clears and per-instance BLASes take effect on the next build', async (t) => {
	if (skip) return t.skip(skip);
	const { blas, geometry } = triangleScene(device);
	// A second BLAS, unindexed, scaled 2x: its triangle reaches x = 1 at y = -1.
	const wide = bufferWith(device, new Float32Array([-1, -1, 0, 1, -1, 0, 0, 1, 0]), BufferUsage.BLAS_INPUT);
	const blas2 = device.createBlas({ geometries: [{ vertexFormat: 'float32x3', vertexCount: 3, flags: 1 }] });
	const tlas = device.createTlas({ maxInstances: 3 });
	const { trace } = tracer(device);

	tlas.setInstances(0, [blas, blas], translations([0, 0, 0], [2, 0, 0]), new Uint32Array([1, 2]), new Uint8Array([0xff, 0xff]), null);
	build(device, [{ blas, geometries: [geometry] }, { blas: blas2, geometries: [{ vertexBuffer: wide }] }], [tlas]);
	assert.deepEqual((await trace(tlas)).map((h) => h[0]), [-1, 1, 2]);

	// Empty slot 1, put blas2 in slot 2 under the x = -2 ray, hide slot 0 from the rays' 0xFE cull mask.
	// Not mask 0: drivers treat that as an inactive instance, and lavapipe then drops the next one.
	tlas.clearInstances(1, 1);
	tlas.setInstances(2, blas2, translations([-2, 0, 0]), new Uint32Array([3]), null, null);
	tlas.setInstances(0, blas, translations([0, 0, 0]), new Uint32Array([1]), new Uint8Array([0x01]), null);
	build(device, [], [tlas]);
	assert.deepEqual((await trace(tlas)).map((h) => h[0]), [3, -1, -1]);

	// A null in the BLAS array empties its slot; slot 2 now holds `blas` at the origin.
	tlas.setInstances(1, [null, blas], translations([2, 0, 0], [0, 0, 0]), new Uint32Array([0, 5]), null, null);
	build(device, [], [tlas]);
	assert.deepEqual((await trace(tlas)).map((h) => h[0]), [-1, 5, -1]);
	// Masks default to 0xff when omitted.
	tlas.setInstances(0, [blas], translations([-2, 0, 0]), new Uint32Array([4]), null, null);
	build(device, [], [tlas]);
	assert.deepEqual((await trace(tlas)).map((h) => h[0]), [4, 5, -1]);
});

test('RAY_FLAG_SKIP_TRIANGLES and RAY_FLAG_SKIP_AABBS leave out their kind of geometry', async (t) => {
	if (skip) return t.skip(skip);
	const { blas, geometry } = triangleScene(device);
	const tlas = device.createTlas({ maxInstances: 1 });
	tlas.setInstances(0, blas, translations([0, 0, 0]), new Uint32Array([7]), null, null);
	build(device, [{ blas, geometries: [geometry] }], [tlas]);

	assert.deepEqual(await tracer(device, 'RAY_FLAG_SKIP_TRIANGLES').trace(tlas), [MISS, MISS, MISS]);
	assert.deepEqual(await tracer(device, 'RAY_FLAG_SKIP_AABBS').trace(tlas), [MISS, [7, 5, 0, 0], MISS]);
});

test('misuse is reported as validation errors', async (t) => {
	if (skip) return t.skip(skip);
	const { blas, geometry } = triangleScene(device);
	const tlas = device.createTlas({ maxInstances: 2 });

	await expectValidationError(device, /outside the TLAS/, () => assert.equal(tlas.setInstances(1, blas, translations([0, 0, 0], [1, 0, 0]), null, null, null), false));
	await expectValidationError(device, /2 geometries|created with 1/, () => {
		const encoder = device.createCommandEncoder(undefined);
		encoder.buildAccelerationStructures([{ blas, geometries: [geometry, geometry] }], []);
		encoder.destroy();
	});

	// Vertex buffers need BLAS_INPUT.
	const plain = device.createBuffer({ size: 36, usage: BufferUsage.VERTEX | BufferUsage.COPY_DST });
	device.pushErrorScope('validation');
	build(device, [{ blas, geometries: [{ ...geometry, vertexBuffer: plain }] }], []);
	const usage = await popErrorScope(device);
	assert.equal(usage.type, ErrorType.validation);
	assert.match(usage.message, /usage|BLAS_INPUT/i);

	const destroyedBlas = device.createBlas({ geometries: [{ vertexFormat: 'float32x3', vertexCount: 3 }] });
	destroyedBlas.destroy();
	await expectValidationError(device, /BLAS 0 is destroyed/, () => {
		const encoder = device.createCommandEncoder(undefined);
		encoder.buildAccelerationStructures([{ blas: destroyedBlas, geometries: [geometry] }], []);
		encoder.destroy();
	});

	tlas.destroy();
	await expectValidationError(device, /TLAS 0 is destroyed/, () => {
		const encoder = device.createCommandEncoder(undefined);
		encoder.buildAccelerationStructures([], [tlas]);
		encoder.destroy();
	});
	const layout = device.createBindGroupLayout({ entries: [{ binding: 0, visibility: ShaderStage.COMPUTE, accelerationStructure: { vertexReturn: false } }] });
	await expectValidationError(device, /binding 0 is destroyed/, () => device.createBindGroup({ layout, entries: [{ binding: 0, resource: tlas }] }));
});
