import { suite, test, ok, equal, arrayEqual, rejects, skipTest } from './harness';

declare const navigator: any, GPUAccelerationStructureFlags: any, GPUAccelerationStructureGeometryFlags: any, GPUAccelerationStructureInstanceFlags: any;

const raysWGSL = /* wgsl */ `
enable wgpu_ray_query;

@group(0) @binding(0) var scene: acceleration_structure;
@group(0) @binding(1) var<storage, read_write> hits: array<vec4<f32>>;

@compute @workgroup_size(1)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {
  let origin = vec3<f32>(f32(id.x) * 2.0 - 2.0, 0.0, 5.0);
  var rq: ray_query;
  rayQueryInitialize(&rq, scene, RayDesc(0u, 0xFFu, 0.001, 100.0, origin, vec3<f32>(0.0, 0.0, -1.0)));
  while (rayQueryProceed(&rq)) {}
  let hit = rayQueryGetCommittedIntersection(&rq);
  if (hit.kind == RAY_QUERY_INTERSECTION_NONE) {
    hits[id.x] = vec4<f32>(-1.0);
  } else {
    hits[id.x] = vec4<f32>(f32(hit.instance_custom_data), hit.t, f32(hit.instance_index), 0.0);
  }
}
`;

let adapterPromise: Promise<any> | null = null;

function getAdapter() {
	adapterPromise ??= navigator.gpu.requestAdapter().then((adapter) => {
		if (!adapter) {
			throw new Error('requestAdapter() returned null');
		}
		return adapter;
	});
	return adapterPromise;
}

let rayDevicePromise: Promise<any> | null = null;

async function getRayDevice() {
	const adapter = await getAdapter();
	if (!adapter.features.has('wgpu-ray-query')) {
		skipTest(`the adapter has no ray queries (${adapter.info?.description || adapter.info?.vendor || 'unknown'})`);
	}
	rayDevicePromise ??= adapter.requestDevice({ requiredFeatures: ['wgpu-ray-query'] });
	return rayDevicePromise;
}

function bufferWith(device, data: Float32Array | Uint16Array) {
	const buffer = device.createBuffer({ size: (data.byteLength + 3) & ~3, usage: (GPUBufferUsage as any).BLAS_INPUT | GPUBufferUsage.COPY_DST });
	device.queue.writeBuffer(buffer, 0, data);
	return buffer;
}

function triangle(device) {
	const vertexBuffer = bufferWith(device, new Float32Array([-0.5, -0.5, 0, 0.5, -0.5, 0, 0, 0.5, 0]));
	const indexBuffer = bufferWith(device, new Uint16Array([0, 1, 2, 0]));
	const blas = device.createBlas({
		geometries: [{ vertexFormat: 'float32x3', vertexCount: 3, indexFormat: 'uint16', indexCount: 3, flags: GPUAccelerationStructureGeometryFlags.OPAQUE }],
	});
	return { blas, geometry: { vertexBuffer, indexBuffer } };
}

async function trace(device, tlas): Promise<number[][]> {
	const module = device.createShaderModule({ code: raysWGSL });
	const layout = device.createBindGroupLayout({
		entries: [
			{ binding: 0, visibility: GPUShaderStage.COMPUTE, accelerationStructure: {} },
			{ binding: 1, visibility: GPUShaderStage.COMPUTE, buffer: { type: 'storage' } },
		],
	});
	const pipeline = device.createComputePipeline({ layout: device.createPipelineLayout({ bindGroupLayouts: [layout] }), compute: { module, entryPoint: 'main' } });
	const hits = device.createBuffer({ size: 48, usage: GPUBufferUsage.STORAGE | GPUBufferUsage.COPY_SRC });
	const readback = device.createBuffer({ size: 48, usage: GPUBufferUsage.MAP_READ | GPUBufferUsage.COPY_DST });
	const group = device.createBindGroup({
		layout,
		entries: [
			{ binding: 0, resource: tlas },
			{ binding: 1, resource: { buffer: hits } },
		],
	});
	const encoder = device.createCommandEncoder();
	const pass = encoder.beginComputePass();
	pass.setPipeline(pipeline);
	pass.setBindGroup(0, group);
	pass.dispatchWorkgroups(3);
	pass.end();
	encoder.copyBufferToBuffer(hits, 0, readback, 0, 48);
	device.queue.submit([encoder.finish()]);
	await readback.mapAsync(GPUMapMode.READ);
	const out = new Float32Array(readback.getMappedRange().slice(0));
	readback.unmap();
	return [0, 1, 2].map((i) => Array.from(out.subarray(i * 4, i * 4 + 3)));
}

function build(device, blasEntries, tlases) {
	const encoder = device.createCommandEncoder();
	encoder.buildAccelerationStructures(blasEntries, tlases);
	device.queue.submit([encoder.finish()]);
}

export function registerWebGPURayQuerySpec() {
	suite('webgpu.rayquery', () => {
		test('the ray tracing flags are globals', () => {
			equal((GPUBufferUsage as any).BLAS_INPUT, 0x10000000, '(GPUBufferUsage as any).BLAS_INPUT');
			equal(GPUAccelerationStructureFlags.PREFER_FAST_TRACE, 0x4, 'PREFER_FAST_TRACE');
			equal(GPUAccelerationStructureGeometryFlags.OPAQUE, 0x1, 'OPAQUE');
			equal(GPUAccelerationStructureInstanceFlags.FORCE_OPAQUE, 0x2, 'FORCE_OPAQUE');
		});

		test('requestDevice grants wgpu-ray-query only where the adapter lists it', async () => {
			const adapter = await getAdapter();
			if (adapter.features.has('wgpu-ray-query')) {
				const device = await adapter.requestDevice({ requiredFeatures: ['wgpu-ray-query'] });
				ok(device.features.has('wgpu-ray-query'), 'the device is missing the feature it asked for');
				device.destroy();
			} else {
				await rejects(adapter.requestDevice({ requiredFeatures: ['wgpu-ray-query'] }), 'requesting an unsupported feature resolved');
			}
		});

		test('createBlas and createTlas without the feature are validation errors', async () => {
			const device = await (await getAdapter()).requestDevice();
			device.pushErrorScope('validation');
			device.createBlas({ geometries: [{ vertexFormat: 'float32x3', vertexCount: 3 }] });
			const blasError = await device.popErrorScope();
			ok(blasError?.constructor?.name === 'GPUValidationError', `createBlas: ${blasError?.message ?? 'no error'}`);
			device.pushErrorScope('validation');
			device.createTlas({ maxInstances: 1 });
			const tlasError = await device.popErrorScope();
			ok(tlasError?.constructor?.name === 'GPUValidationError', `createTlas: ${tlasError?.message ?? 'no error'}`);
			device.destroy();
		});

		test('rays hit the instances of a built TLAS', async () => {
			const device = await getRayDevice();
			const { blas, geometry } = triangle(device);
			const tlas = device.createTlas({ maxInstances: 2 });
			tlas.setInstances(0, { blas, transforms: new Float32Array([1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 1, 0, 0, 2, 0, 1, 0, 0, 0, 0, 1, -1]), customData: new Uint32Array([7, 9]) });
			device.pushErrorScope('validation');
			build(device, [{ blas, geometries: [geometry] }], [tlas]);
			const hits = await trace(device, tlas);
			const error = await device.popErrorScope();
			equal(error, null, `validation error: ${error?.message}`);
			arrayEqual(hits[0], [-1, -1, -1], 'x = -2 misses');
			arrayEqual(hits[1], [7, 5, 0], 'x = 0 hits instance 0 at t = 5');
			arrayEqual(hits[2], [9, 6, 1], 'x = 2 hits instance 1 at t = 6');
		});

		test('setInstance takes a column-major 4x4 transform and null empties a slot', async () => {
			const device = await getRayDevice();
			const { blas, geometry } = triangle(device);
			const tlas = device.createTlas({ maxInstances: 2 });
			// A translation by (-2, 0, 0), column-major.
			tlas.setInstance(0, { blas, transform: [1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, -2, 0, 0, 1], customData: 3 });
			tlas.setInstance(1, { blas, customData: 4 });
			build(device, [{ blas, geometries: [geometry] }], [tlas]);
			arrayEqual(
				(await trace(device, tlas)).map((h) => h[0]),
				[3, 4, -1],
				'both instances',
			);
			tlas.setInstance(1, null);
			build(device, [], [tlas]);
			arrayEqual(
				(await trace(device, tlas)).map((h) => h[0]),
				[3, -1, -1],
				'slot 1 emptied',
			);
		});
	});
}
