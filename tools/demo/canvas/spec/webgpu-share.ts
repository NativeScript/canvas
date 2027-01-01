// `webgpu-share.worker.ts` is the Worker half.

import { receiveGPUObject, releaseGPUObject, shareGPUObject } from '@nativescript/canvas';
import { suite, test, ok, equal, arrayEqual, throws, skipTest } from './harness';

declare const Worker: any;
declare const navigator: any;

class WorkerClient {
	private worker = new Worker('./webgpu-share.worker.ts');
	private next = 1;
	private calls = new Map<number, { resolve: (value: any) => void; reject: (error: any) => void }>();
	private onLost: (reason: string) => void;
	lost = new Promise<string>((resolve) => (this.onLost = resolve));

	constructor() {
		this.worker.onmessage = (event: any) => {
			const { id, ok, result, message, lost } = event.data ?? {};
			if (lost) {
				this.onLost(lost);
				return;
			}
			const call = this.calls.get(id);
			this.calls.delete(id);
			if (ok) call?.resolve(result);
			else call?.reject(new Error(message));
		};
		this.worker.onerror = (error: any) => {
			for (const call of this.calls.values()) call.reject(new Error(`worker error: ${error?.message ?? error}`));
			this.calls.clear();
		};
	}

	call(op: string, args?: any): Promise<any> {
		const id = this.next++;
		return new Promise((resolve, reject) => {
			const timer = setTimeout(() => reject(new Error(`worker op ${op} timed out`)), 10000);
			const settle = (done: (value: any) => void) => (value: any) => {
				clearTimeout(timer);
				done(value);
			};
			this.calls.set(id, { resolve: settle(resolve), reject: settle(reject) });
			this.worker.postMessage({ id, op, args });
		});
	}

	terminate() {
		this.worker.terminate();
	}
}

async function setUp() {
	const adapter = await navigator.gpu?.requestAdapter();
	if (!adapter) skipTest('no WebGPU adapter');
	const device = await adapter.requestDevice();
	const buffer = device.createBuffer({ size: 16, usage: GPUBufferUsage.STORAGE | GPUBufferUsage.COPY_SRC | GPUBufferUsage.COPY_DST });
	const module = device.createShaderModule({
		code: /* wgsl */ `@group(0) @binding(0) var<storage, read_write> data: array<u32>;
@compute @workgroup_size(1) fn main(@builtin(global_invocation_id) id: vec3<u32>) { data[id.x] += 1u; }`,
	});
	const pipeline = device.createComputePipeline({ layout: 'auto', compute: { module, entryPoint: 'main' } });
	const group = device.createBindGroup({ layout: pipeline.getBindGroupLayout(0), entries: [{ binding: 0, resource: { buffer } }] });
	return { device, buffer, pipeline, group };
}

async function read(device: any, buffer: any) {
	const staging = device.createBuffer({ size: 16, usage: GPUBufferUsage.COPY_DST | GPUBufferUsage.MAP_READ });
	const encoder = device.createCommandEncoder();
	encoder.copyBufferToBuffer(buffer, 0, staging, 0, 16);
	device.queue.submit([encoder.finish()]);
	await staging.mapAsync(GPUMapMode.READ);
	const values = Array.from(new Uint32Array(staging.getMappedRange().slice(0)));
	staging.unmap();
	return values;
}

export function registerWebGPUShareSpec() {
	suite('webgpu.share', () => {
		test('a Worker writes, records and reports errors on the same device', async () => {
			const { device, buffer, pipeline, group } = await setUp();
			const worker = new WorkerClient();
			try {
				device.pushErrorScope('validation');
				const info = await worker.call('receive', {
					device: shareGPUObject(device),
					buffer: shareGPUObject(device, buffer),
					pipeline: shareGPUObject(device, pipeline),
					group: shareGPUObject(device, group),
				});
				equal(info.size, 16);
				equal(info.usage, buffer.usage);

				const same: any = receiveGPUObject(await worker.call('write', [10, 20, 30, 40]), device);
				arrayEqual(await read(device, same), [10, 20, 30, 40] as any);

				const commands: any = receiveGPUObject(await worker.call('encode', 5), device);
				device.queue.submit([commands]);
				arrayEqual(await read(device, buffer), [15, 25, 35, 45] as any);

				const error = await worker.call('scopedError');
				ok(error.caught, 'the Worker got no error');
				equal(error.uncaptured, 0);
				equal((await device.popErrorScope())?.message ?? null, null);

				device.destroy();
				equal(await worker.lost, 'destroyed');
			} finally {
				worker.terminate();
			}
		});

		test('a handle is received once', async () => {
			const { device, buffer } = await setUp();
			const handle = shareGPUObject(device, buffer);
			equal((receiveGPUObject(handle, device) as any).size, 16);
			throws(() => receiveGPUObject(handle, device));
			const dropped = shareGPUObject(device);
			ok(releaseGPUObject(dropped));
			throws(() => receiveGPUObject(dropped));

			const other = await setUp();
			throws(() => receiveGPUObject(shareGPUObject(device, buffer), other.device));

			const mapped = device.createBuffer({ size: 16, usage: GPUBufferUsage.COPY_SRC, mappedAtCreation: true });
			throws(() => shareGPUObject(device, mapped));
			throws(() => shareGPUObject(device, {} as any));
			device.destroy();
			other.device.destroy();
		});
	});
}
