import { native_ } from './Constants';
import { GPUBindGroup } from './GPUBindGroup';
import { GPUBuffer } from './GPUBuffer';
import { GPURenderBundle } from './GPURenderBundle';
import { GPURenderPipeline } from './GPURenderPipeline';
import { setImmediates } from './Utils';

export class GPURenderBundleEncoder {
	[native_];

	get label() {
		return this[native_]?.label ?? '';
	}

	draw(vertexCount: number, instanceCount: number = 1, firstVertex: number = 0, firstInstance: number = 0) {
		this[native_].draw(vertexCount, instanceCount ?? 1, firstVertex ?? 0, firstInstance ?? 0);
	}

	drawIndexed(indexCount: number, instanceCount: number = 1, firstIndex: number = 0, baseVertex: number = 0, firstInstance: number = 0) {
		this[native_].drawIndexed(indexCount, instanceCount ?? 1, firstIndex ?? 0, baseVertex ?? 0, firstInstance ?? 0);
	}

	drawIndexedIndirect(indirectBuffer: GPUBuffer, indirectOffset: number) {
		this[native_].drawIndexedIndirect(indirectBuffer[native_], indirectOffset);
	}

	drawIndirect(indirectBuffer: GPUBuffer, indirectOffset: number) {
		this[native_].drawIndirect(indirectBuffer[native_], indirectOffset);
	}

	finish() {
		return GPURenderBundle.fromNative(this[native_].finish());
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
			this[native_].setBindGroup(Number(index), group, dynamicOffsetsData, dynamicOffsetsDataStart, dynamicOffsetsDataLength);
		} else {
			this[native_].setBindGroup(Number(index), group);
		}
	}

	/** Sets the pipeline's `var<immediate>` from `rangeOffset` bytes on. Cheaper than a uniform buffer for a few bytes per draw. */
	setImmediates(rangeOffset: number, data: BufferSource, dataOffset?: number, size?: number) {
		setImmediates(this[native_], rangeOffset, data, dataOffset, size);
	}

	setIndexBuffer(buffer: GPUBuffer, indexFormat: 'uint16' | 'uint32', offset?: number, size?: number) {
		// 0 = uint16, 1 = uint32: an int keeps the call on the fast path.
		// -1: the rest of the buffer.
		this[native_].setIndexBuffer(buffer[native_], indexFormat === 'uint16' ? 0 : 1, offset ?? 0, size ?? -1);
	}

	setPipeline(renderPipeline: GPURenderPipeline) {
		this[native_].setPipeline(renderPipeline[native_]);
	}

	setVertexBuffer(slot: number, buffer: GPUBuffer, offset?: number, size?: number) {
		this[native_].setVertexBuffer(Number(slot), buffer[native_], offset ?? 0, size ?? -1);
	}

	static fromNative(encoder) {
		if (encoder) {
			const ret = new GPURenderBundleEncoder();
			ret[native_] = encoder;
			return ret;
		}
		return null;
	}
}
