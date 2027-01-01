import '@nativescript/canvas/worker';
import { GPUDevice, receiveGPUObject, shareGPUObject } from '@nativescript/canvas/worker';

declare const self: any;

let device: any;
let buffer: any;
let pipeline: any;
let group: any;
const uncaptured: string[] = [];

const ops: Record<string, (args: any) => any> = {
	receive(handles) {
		device = receiveGPUObject<GPUDevice>(handles.device);
		device.onuncapturederror = (event: any) => uncaptured.push(event.error?.message ?? 'error');
		device.lost.then((info: any) => self.postMessage({ lost: info.reason }));
		buffer = receiveGPUObject(handles.buffer, device);
		pipeline = receiveGPUObject(handles.pipeline, device);
		group = receiveGPUObject(handles.group, device);
		return { size: buffer.size, usage: buffer.usage };
	},

	write(values) {
		device.queue.writeBuffer(buffer, 0, new Uint32Array(values));
		return shareGPUObject(device, buffer);
	},

	encode(times) {
		const encoder = device.createCommandEncoder();
		const pass = encoder.beginComputePass();
		pass.setPipeline(pipeline);
		pass.setBindGroup(0, group);
		for (let i = 0; i < times; i++) pass.dispatchWorkgroups(4);
		pass.end();
		return shareGPUObject(device, encoder.finish());
	},

	async scopedError() {
		device.pushErrorScope('validation');
		device.createBuffer({ size: 16, usage: GPUBufferUsage.MAP_READ | GPUBufferUsage.STORAGE });
		const error = await device.popErrorScope();
		return { caught: !!error, uncaptured: uncaptured.length };
	},
};

self.onmessage = async (event: any) => {
	const { id, op, args } = event.data ?? {};
	try {
		self.postMessage({ id, ok: true, result: await ops[op](args) });
	} catch (e) {
		self.postMessage({ id, ok: false, message: e?.stack ?? String(e) });
	}
};
