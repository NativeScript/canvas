// One GPU device on several JS threads (worker_threads), through the handles of
// packages/canvas/WebGPU/share.ts.
import assert from 'node:assert/strict';
import test from 'node:test';
import url from 'node:url';
import { Worker, isMainThread, parentPort } from 'node:worker_threads';

import { CanvasModule } from './addon.mjs';

const { shareGPUObject: share, receiveGPUObject: receive, releaseGPUObject: release, sharedGPUObjectKind: kindOf } = CanvasModule;
const KIND = { device: 1, buffer: 2, commandBuffer: 12 };
const USAGE = { MAP_READ: 0x1, COPY_SRC: 0x4, COPY_DST: 0x8, STORAGE: 0x80 };

const callback = (call) => new Promise((resolve, reject) => call((error, value) => (error ? reject(error) : resolve(value))));
/** The error's type, 0 for none. */
const popErrorScope = (device) => new Promise((resolve) => device.popErrorScope((type) => resolve(type)));

function watch(device) {
	const errors = [];
	device.setuncapturederror((type, message) => errors.push({ type, message }));
	return { errors, lost: device.lost };
}

async function until(done, what) {
	for (let i = 0; i < 500; i++) {
		if (done()) return;
		await new Promise((resolve) => setTimeout(resolve, 10));
	}
	throw new Error(`timed out waiting for ${what}`);
}

function addPipeline(device) {
	const module = device.createShaderModule({
		code: `@group(0) @binding(0) var<storage, read_write> data: array<u32>;
@compute @workgroup_size(1) fn main(@builtin(global_invocation_id) id: vec3<u32>) { data[id.x] += 1u; }`,
	});
	return device.createComputePipeline({ layout: 'auto', compute: { module, entryPoint: 'main' } });
}

/** Adds one to each of the buffer's four numbers, `times` over. */
function addCommands(device, pipeline, group, times) {
	const encoder = device.createCommandEncoder(undefined);
	const pass = encoder.beginComputePass(undefined);
	pass.setPipeline(pipeline);
	pass.setBindGroup(0, group);
	for (let i = 0; i < times; i++) pass.dispatchWorkgroups(4, 1, 1);
	pass.end();
	pass.destroy();
	const commands = encoder.finish(undefined);
	encoder.destroy();
	return commands;
}

async function read(device, buffer) {
	const staging = device.createBuffer({ size: 16, usage: USAGE.MAP_READ | USAGE.COPY_DST, mappedAtCreation: false });
	const encoder = device.createCommandEncoder(undefined);
	encoder.copyBufferToBuffer(buffer, 0, staging, 0, 16);
	device.queue.submit([encoder.finish(undefined)]);
	await staging.mapAsync(1, 0, 16);
	const values = Array.from(new Uint32Array(staging.getMappedRange(0, 16).slice(0)));
	staging.unmap();
	return values;
}

async function work() {
	let device, watched, buffer, pipeline, group;
	const ops = {
		receive(handles) {
			device = receive(handles.device);
			watched = watch(device);
			watched.lost.then((info) => parentPort.postMessage({ lost: info.reason }));
			buffer = receive(handles.buffer, device);
			pipeline = receive(handles.pipeline, device);
			group = receive(handles.group, device);
			return { size: buffer.size, usage: buffer.usage, features: [...device.features].length };
		},
		read: () => read(device, buffer),
		/** Queued here and not waited for: sharing the buffer has to do that. */
		write(values) {
			device.queue.writeBuffer(buffer, 0, new Uint32Array(values), 0);
			return share(device, buffer);
		},
		run(times) {
			for (let i = 0; i < times; i++) device.queue.submit([addCommands(device, pipeline, group, 1)]);
			return callback((done) => device.queue.onSubmittedWorkDone(() => done(null, true)));
		},
		encode: (times) => share(device, addCommands(device, pipeline, group, times)),
		texture(color) {
			const texture = device.createTexture({
				mipLevelCount: 1, sampleCount: 1, dimension: '2d', format: 'rgba8unorm', usage: 0x1 | 0x2, viewFormats: [], width: 1, height: 1, depthOrArrayLayers: 1,
			});
			device.queue.writeTexture({ texture }, new Uint8Array(color), { bytesPerRow: 4 }, { width: 1, height: 1, depthOrArrayLayers: 1 });
			return share(device, texture);
		},
		async scopedError() {
			device.pushErrorScope('validation');
			device.createBuffer({ size: 16, usage: USAGE.MAP_READ | USAGE.STORAGE, mappedAtCreation: false });
			return { type: await popErrorScope(device), uncaptured: watched.errors.length };
		},
		async uncapturedError() {
			device.createBuffer({ size: 16, usage: USAGE.MAP_READ | USAGE.STORAGE, mappedAtCreation: false });
			await until(() => watched.errors.length, 'the uncaptured error');
			return watched.errors.splice(0).length;
		},
		/** Errors of work on the queue thread, which each JS thread has its own of. */
		async queueError() {
			device.queue.writeBuffer(buffer, 2, new Uint32Array(1), 0);
			// Waits for the queue thread, where the write is checked.
			device.pushErrorScope('validation');
			await popErrorScope(device);
			await until(() => watched.errors.length, 'the queue error');
			return watched.errors.splice(0).length;
		},
	};
	parentPort.on('message', async ({ id, op, arg }) => {
		try {
			parentPort.postMessage({ id, result: await ops[op](arg) });
		} catch (error) {
			parentPort.postMessage({ id, error: error.stack });
		}
	});
}

function client() {
	const worker = new Worker(url.fileURLToPath(import.meta.url));
	const calls = new Map();
	let next = 1;
	const fail = (error) => {
		for (const { reject } of calls.values()) reject(error);
		calls.clear();
	};
	const lost = new Promise((resolve) => worker.on('message', (message) => 'lost' in message && resolve(message.lost)));
	worker.on('message', ({ id, result, error }) => {
		const call = calls.get(id);
		if (!call) return;
		calls.delete(id);
		if (error) call.reject(new Error(error));
		else call.resolve(result);
	});
	worker.on('error', fail);
	worker.on('exit', (code) => fail(new Error(`worker exited with ${code}`)));
	return {
		lost,
		call: (op, arg) => new Promise((resolve, reject) => {
			const id = next++;
			calls.set(id, { resolve, reject });
			worker.postMessage({ id, op, arg });
		}),
		terminate: () => worker.terminate(),
	};
}

async function setUp() {
	const gpu = new CanvasModule.GPU();
	const adapter = await callback((done) => gpu.requestAdapter({}, done));
	if (!adapter) return null;
	const device = await callback((done) => adapter.requestDevice({ requiredFeatures: [] }, done));
	const buffer = device.createBuffer({ size: 16, usage: USAGE.STORAGE | USAGE.COPY_SRC | USAGE.COPY_DST, mappedAtCreation: false });
	const pipeline = addPipeline(device);
	const group = device.createBindGroup({ layout: pipeline.getBindGroupLayout(0), entries: [{ binding: 0, resource: { buffer, offset: 0, size: 16 } }] });
	const handles = () => ({ device: share(device, device), buffer: share(device, buffer), pipeline: share(device, pipeline), group: share(device, group) });
	return { adapter, device, buffer, pipeline, group, handles, watched: watch(device) };
}

if (!isMainThread) {
	await work();
} else {
	test('a worker uses the same device, buffers and pipelines', async (t) => {
		const main = await setUp();
		if (!main) return t.skip('no WebGPU adapter');
		const { device, buffer, watched } = main;
		const worker = client();
		t.after(() => worker.terminate());

		// Queued, then shared right away.
		device.queue.writeBuffer(buffer, 0, new Uint32Array([1, 2, 3, 4]), 0);
		const received = await worker.call('receive', main.handles());
		assert.deepEqual(received, { size: buffer.size, usage: buffer.usage, features: [...device.features].length });
		assert.deepEqual(await worker.call('read'), [1, 2, 3, 4]);

		const back = await worker.call('write', [10, 20, 30, 40]);
		assert.equal(kindOf(back), KIND.buffer);
		const same = receive(back, device);
		assert.deepEqual(await read(device, same), [10, 20, 30, 40]);

		// Recorded there, submitted here.
		const commands = await worker.call('encode', 5);
		assert.equal(kindOf(commands), KIND.commandBuffer);
		device.queue.submit([receive(commands, device)]);
		assert.deepEqual(await read(device, buffer), [15, 25, 35, 45]);

		// Both at once.
		const here = Promise.resolve().then(async () => {
			for (let i = 0; i < 200; i++) device.queue.submit([addCommands(device, main.pipeline, main.group, 1)]);
		});
		await Promise.all([here, worker.call('run', 200)]);
		assert.deepEqual(await read(device, buffer), [415, 425, 435, 445]);
		assert.deepEqual(watched.errors, []);

		device.destroy();
		assert.equal((await watched.lost).reason, 1);
		assert.equal(await worker.lost, 1);
	});

	test('errors stay on the thread that caused them', async (t) => {
		const main = await setUp();
		if (!main) return t.skip('no WebGPU adapter');
		const { device, watched } = main;
		const worker = client();
		t.after(() => worker.terminate());
		await worker.call('receive', main.handles());

		device.pushErrorScope('validation');
		assert.deepEqual(await worker.call('scopedError'), { type: 3, uncaptured: 0 });
		assert.equal(await worker.call('uncapturedError'), 1);
		assert.equal(await worker.call('queueError'), 1);
		assert.equal(await popErrorScope(device), 0);
		assert.deepEqual(watched.errors, []);

		device.createBuffer({ size: 16, usage: USAGE.MAP_READ | USAGE.STORAGE, mappedAtCreation: false });
		await until(() => watched.errors.length, 'the uncaptured error');
		assert.deepEqual(await worker.call('scopedError'), { type: 3, uncaptured: 0 });

		// The worker going away leaves the device alone.
		await worker.terminate();
		device.queue.writeBuffer(main.buffer, 0, new Uint32Array([5, 6, 7, 8]), 0);
		assert.deepEqual(await read(device, main.buffer), [5, 6, 7, 8]);
		device.destroy();
	});

	test('a texture outlives the worker that made it', async (t) => {
		const main = await setUp();
		if (!main) return t.skip('no WebGPU adapter');
		const { device, watched } = main;
		const worker = client();
		await worker.call('receive', main.handles());
		const handle = await worker.call('texture', [10, 20, 30, 40]);
		await worker.terminate();

		const texture = receive(handle, device);
		assert.equal(texture.width, 1);
		const readback = device.createBuffer({ size: 256, usage: USAGE.MAP_READ | USAGE.COPY_DST, mappedAtCreation: false });
		const encoder = device.createCommandEncoder(undefined);
		encoder.copyTextureToBuffer({ texture }, { buffer: readback, bytesPerRow: 256 }, { width: 1, height: 1, depthOrArrayLayers: 1 });
		device.queue.submit([encoder.finish(undefined)]);
		await readback.mapAsync(1, 0, 256);
		assert.deepEqual(Array.from(new Uint8Array(readback.getMappedRange(0, 256).slice(0, 4))), [10, 20, 30, 40]);
		readback.unmap();
		assert.deepEqual(watched.errors, []);
		device.destroy();
	});

	test('a handle works once, and only with its own device', async (t) => {
		const main = await setUp();
		if (!main) return t.skip('no WebGPU adapter');
		const other = await setUp();
		const { device, buffer } = main;

		const handle = share(device, buffer);
		assert.equal(receive(handle, other.device), null);
		assert.equal(receive(handle), null);
		assert.equal(receive(handle, device).size, 16);
		assert.equal(kindOf(handle), 0);
		assert.equal(receive(handle, device), null);

		const dropped = share(device, device);
		assert.equal(kindOf(dropped), KIND.device);
		assert.equal(release(dropped), true);
		assert.equal(release(dropped), false);
		assert.equal(receive(dropped), null);
		assert.equal(receive(0), null);

		assert.equal(share(device, {}), 0);
		assert.equal(share(device, main.adapter), 0);
		assert.equal(share(device, undefined), 0);
		device.destroy();
		other.device.destroy();
	});
}
