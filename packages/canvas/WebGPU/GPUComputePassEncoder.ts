import { native_ } from './Constants';
import { GPUBindGroup } from './GPUBindGroup';
import { GPUBuffer } from './GPUBuffer';
import { GPUComputePipeline } from './GPUComputePipeline';
import { setImmediates } from './Utils';

export class GPUComputePassEncoder {
	[native_];

	get label() {
		return this[native_]?.label ?? '';
	}

	dispatchWorkgroups(workgroupCountX: number, workgroupCountY: number = 1, workgroupCountZ: number = 1) {
		this[native_].dispatchWorkgroups(workgroupCountX, workgroupCountY ?? 1, workgroupCountZ ?? 1);
	}

	dispatchWorkgroupsIndirect(indirectBuffer: GPUBuffer, indirectOffset: number) {
		this[native_].dispatchWorkgroupsIndirect(indirectBuffer[native_], indirectOffset);
	}

	end() {
		// end() consumes the pass; release it now instead of waiting for GC
		const n = this[native_];
		n?.end();
		n?.destroy?.();
		this[native_] = null;
	}

	insertDebugMarker(markerLabel: string) {
		this[native_].insertDebugMarker(markerLabel);
	}

	popDebugGroup() {
		this[native_].popDebugGroup();
	}

	pushDebugGroup(groupLabel: string) {
		this[native_].pushDebugGroup(groupLabel);
	}

	// Index arguments are converted to numbers, as WebIDL does: `for...in` keys arrive as strings.
	setBindGroup(index: number, bindGroup: GPUBindGroup, dynamicOffsetsData?: number[] | Uint32Array, dynamicOffsetsDataStart?: number, dynamicOffsetsDataLength?: number) {
		const group = bindGroup?.[native_];
		if (!group) {
			return;
		}
		if (Array.isArray(dynamicOffsetsData)) {
			const data = new Uint32Array(dynamicOffsetsData);
			this[native_].setBindGroup(Number(index), group, data, 0, data.length);
		} else if (dynamicOffsetsData instanceof Uint32Array) {
			const start = dynamicOffsetsDataStart ?? 0;
			const length = dynamicOffsetsDataLength ?? dynamicOffsetsData.length - start;
			this[native_].setBindGroup(Number(index), group, dynamicOffsetsData, start, length);
		} else {
			this[native_].setBindGroup(Number(index), group);
		}
	}

	/** Sets the pipeline's `var<immediate>` from `rangeOffset` bytes on. Cheaper than a uniform buffer for a few bytes per draw. */
	setImmediates(rangeOffset: number, data: BufferSource, dataOffset?: number, size?: number) {
		setImmediates(this[native_], rangeOffset, data, dataOffset, size);
	}

	setPipeline(renderPipeline: GPUComputePipeline) {
		this[native_].setPipeline(renderPipeline[native_]);
	}

	static fromNative(pass) {
		if (pass) {
			const ret = new GPUComputePassEncoder();
			ret[native_] = pass;
			return ret;
		}
		return null;
	}
}
