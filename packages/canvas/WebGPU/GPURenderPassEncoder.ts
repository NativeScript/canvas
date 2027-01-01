import { native_ } from './Constants';
import { GPUBindGroup } from './GPUBindGroup';
import { GPUBuffer } from './GPUBuffer';
import { GPURenderBundle } from './GPURenderBundle';
import { GPURenderPipeline } from './GPURenderPipeline';
import { GPUColor } from './Types';
import { setImmediates } from './Utils';

export class GPURenderPassEncoder {
	[native_];

	get label() {
		return this[native_]?.label ?? '';
	}

	beginOcclusionQuery(queryIndex: number) {
		this[native_].beginOcclusionQuery(queryIndex);
	}

	draw(vertexCount: number, instanceCount: number = 1, firstVertex: number = 0, firstInstance: number = 0) {
		this[native_].draw(vertexCount, instanceCount ?? 1, firstVertex ?? 0, firstInstance ?? 0);
	}

	drawIndexed(indexCount: number, instanceCount: number = 1, firstVertex: number = 0, baseVertex: number = 0, firstInstance: number = 0) {
		this[native_].drawIndexed(indexCount, instanceCount ?? 1, firstVertex ?? 0, baseVertex ?? 0, firstInstance ?? 0);
	}

	drawIndexedIndirect(indirectBuffer: GPUBuffer, indirectOffset: number) {
		this[native_].drawIndexedIndirect(indirectBuffer[native_], indirectOffset);
	}

	drawIndirect(indirectBuffer: GPUBuffer, indirectOffset: number) {
		this[native_].drawIndirect(indirectBuffer[native_], indirectOffset);
	}

	multiDrawIndexed(indexCount: number, instanceCount: number = 1, firstVertex: number = 0, firstInstance: number = 0, count = 0) {
		this[native_].multiDrawIndexed(indexCount, instanceCount ?? 1, firstVertex ?? 0, firstInstance ?? 0, count ?? 0);
	}

	/** Draws `maxDrawCount` times from consecutive indirect arguments, or, needing 'multi-draw-indirect-count', as many as the u32 in `drawCountBuffer` says. */
	multiDrawIndexedIndirect(indirectBuffer: GPUBuffer, indirectOffset: number, maxDrawCount = 0, drawCountBuffer?: GPUBuffer, drawCountBufferOffset = 0) {
		if (drawCountBuffer) {
			this[native_].multiDrawIndexedIndirect(indirectBuffer[native_], indirectOffset, maxDrawCount ?? 0, drawCountBuffer[native_], drawCountBufferOffset ?? 0);
		} else {
			this[native_].multiDrawIndexedIndirect(indirectBuffer[native_], indirectOffset, maxDrawCount ?? 0);
		}
	}

	/** As `multiDrawIndexedIndirect`, without an index buffer. */
	multiDrawIndirect(indirectBuffer: GPUBuffer, indirectOffset: number, maxDrawCount = 0, drawCountBuffer?: GPUBuffer, drawCountBufferOffset = 0) {
		if (drawCountBuffer) {
			this[native_].multiDrawIndirect(indirectBuffer[native_], indirectOffset, maxDrawCount ?? 0, drawCountBuffer[native_], drawCountBufferOffset ?? 0);
		} else {
			this[native_].multiDrawIndirect(indirectBuffer[native_], indirectOffset, maxDrawCount ?? 0);
		}
	}

	end() {
		// end() consumes the pass; release it now instead of waiting for GC
		const n = this[native_];
		n?.end();
		n?.destroy?.();
		this[native_] = null;
	}

	endOcclusionQuery() {
		this[native_].endOcclusionQuery();
	}

	executeBundles(bundles: GPURenderBundle[]) {
		if (Array.isArray(bundles)) {
			this[native_].executeBundles(bundles.map((bundle) => bundle[native_]));
		}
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

	setBlendConstant(color: GPUColor) {
		if (Array.isArray(color)) {
			this[native_].setBlendConstant({
				r: color[0],
				g: color[1],
				b: color[2],
				a: color[3],
			});
		} else {
			this[native_].setBlendConstant(color);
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

	setScissorRect(x: number, y: number, width: number, height: number) {
		this[native_].setScissorRect(x, y, width, height);
	}

	setStencilReference(reference: number) {
		this[native_].setStencilReference(reference);
	}

	setVertexBuffer(slot: number, buffer: GPUBuffer, offset?: number, size?: number) {
		this[native_].setVertexBuffer(Number(slot), buffer[native_], offset ?? 0, size ?? -1);
	}

	setViewport(x, y, width, height, minDepth, maxDepth) {
		this[native_].setViewport(x, y, width, height, minDepth, maxDepth);
	}

	static fromNative(pass) {
		if (pass) {
			const ret = new GPURenderPassEncoder();
			ret[native_] = pass;
			return ret;
		}
		return null;
	}
}
