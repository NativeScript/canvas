import { native_ } from './Constants';
import { GPUBindGroup } from './GPUBindGroup';
import { GPUBindGroupLayout } from './GPUBindGroupLayout';
import { GPUBuffer } from './GPUBuffer';
import { GPUCommandBuffer } from './GPUCommandBuffer';
import { GPUComputePipeline } from './GPUComputePipeline';
import { GPUDevice } from './GPUDevice';
import { GPUPipelineLayout } from './GPUPipelineLayout';
import { GPURenderBundle } from './GPURenderBundle';
import { GPURenderPipeline } from './GPURenderPipeline';
import { GPUSampler } from './GPUSampler';
import { GPUShaderModule } from './GPUShaderModule';
import { GPUTexture } from './GPUTexture';

export type GPUShareable = GPUDevice | GPUBuffer | GPUTexture | GPUSampler | GPUBindGroupLayout | GPUBindGroup | GPUPipelineLayout | GPUShaderModule | GPURenderPipeline | GPUComputePipeline | GPURenderBundle | GPUCommandBuffer;

/** In the order of `CanvasGPUSharedKind`. */
const CLASSES: any[] = [null, GPUDevice, GPUBuffer, GPUTexture, GPUSampler, GPUBindGroupLayout, GPUBindGroup, GPUPipelineLayout, GPUShaderModule, GPURenderPipeline, GPUComputePipeline, GPURenderBundle, GPUCommandBuffer];

/**
 * A number to post to another thread, which turns it into the same GPU object with
 * `receiveGPUObject`, once. Without `object`, shares the device itself.
 *
 * What this thread has queued is on the GPU queue by the time this returns. A command buffer
 * moves: it can no longer be submitted here.
 */
export function shareGPUObject(device: GPUDevice, object: GPUShareable = device): number {
	if (!(device instanceof GPUDevice)) {
		throw new TypeError("Failed to execute 'shareGPUObject': parameter 1 is not of type 'GPUDevice'.");
	}
	if (object instanceof GPUBuffer && object.mapState !== 'unmapped') {
		throw new TypeError("Failed to execute 'shareGPUObject': the buffer is mapped.");
	}
	const native = object?.[native_];
	const handle = native ? global.CanvasModule.shareGPUObject(device[native_], native) : 0;
	if (!handle) {
		throw new TypeError("Failed to execute 'shareGPUObject': the object can't be shared.");
	}
	if (object instanceof GPUCommandBuffer) {
		native.destroy();
		object[native_] = null;
	}
	return handle;
}

/** `device` is this thread's, itself received; leave it out for a device. */
export function receiveGPUObject<T extends GPUShareable = GPUDevice>(handle: number, device?: GPUDevice): T {
	const kind = global.CanvasModule.sharedGPUObjectKind(handle);
	const native = kind ? global.CanvasModule.receiveGPUObject(handle, device?.[native_]) : null;
	if (!native) {
		throw new TypeError(kind ? "Failed to execute 'receiveGPUObject': the object belongs to another device." : "Failed to execute 'receiveGPUObject': the handle was already received, or released.");
	}
	return CLASSES[kind].fromNative(native);
}

/** Drops a handle nobody will receive; until then it keeps its object alive. */
export function releaseGPUObject(handle: number): boolean {
	return global.CanvasModule.releaseGPUObject(handle);
}
