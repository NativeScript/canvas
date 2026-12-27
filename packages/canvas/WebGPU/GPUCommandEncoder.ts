import { native_ } from './Constants';
import { GPUBuffer } from './GPUBuffer';
import type { GPUBlasBuildEntry, GPUTlas } from './GPUAccelerationStructure';
import { GPUCommandBuffer } from './GPUCommandBuffer';
import { GPUComputePassEncoder } from './GPUComputePassEncoder';
import { GPUQuerySet } from './GPUQuerySet';
import { GPURenderPassEncoder } from './GPURenderPassEncoder';
import { GPUImageCopyBuffer, GPUImageCopyTexture, GPURenderPassColorAttachment, GPURenderPassDepthStencilAttachment, GPURenderPassDescriptor, GPURenderPassTimestampWrites } from './Interfaces';
import { GPUExtent3D } from './Types';
import { parseComputePassDescriptor, parseOrigin, parseRenderPassDescriptor } from './Utils';

export class GPUCommandEncoder {
	[native_];

	get label() {
		return this[native_]?.label ?? '';
	}

	static fromNative(encoder) {
		if (encoder) {
			const ret = new GPUCommandEncoder();
			ret[native_] = encoder;
			return ret;
		}
		return null;
	}

	beginComputePass(descriptor?: {
		label?: string;
		timestampWrites?: {
			beginningOfPassWriteIndex: number;
			endOfPassWriteIndex: number;
			querySet: GPUQuerySet;
		};
	}) {
		const desc = parseComputePassDescriptor(descriptor);
		return GPUComputePassEncoder.fromNative(this[native_].beginComputePass(desc));
	}

	beginRenderPass(descriptor: GPURenderPassDescriptor) {
		const desc = parseRenderPassDescriptor(descriptor);
		const passEncoder = this[native_].beginRenderPass(desc);
		return GPURenderPassEncoder.fromNative(passEncoder);
	}

	buildAccelerationStructures(blasEntries: GPUBlasBuildEntry[], tlases: GPUTlas[]) {
		const entries = (blasEntries ?? []).map((entry) => ({
			blas: entry.blas?.[native_],
			geometries: (entry.geometries ?? []).map((geometry, i) => ({
				vertexBuffer: geometry.vertexBuffer?.[native_],
				firstVertex: geometry.firstVertex ?? 0,
				vertexStride: geometry.vertexStride ?? entry.blas?._strides?.[i] ?? 12,
				indexBuffer: geometry.indexBuffer?.[native_],
				firstIndex: geometry.firstIndex ?? 0,
				transformBuffer: geometry.transformBuffer?.[native_],
				transformBufferOffset: geometry.transformBufferOffset ?? 0,
			})),
		}));
		this[native_].buildAccelerationStructures(
			entries,
			(tlases ?? []).map((tlas) => tlas?.[native_]),
		);
	}

	clearBuffer(buffer: GPUBuffer, offset?: number, size?: number) {
		this[native_].clearBuffer(buffer[native_], offset ?? -1, size ?? -1);
	}

	copyBufferToBuffer(source: GPUBuffer, sourceOffset: number, destination: GPUBuffer, destinationOffset: number, size?: number) {
		this[native_].copyBufferToBuffer(source[native_], sourceOffset, destination[native_], destinationOffset, size ?? -1);
	}

	copyBufferToTexture(source: GPUImageCopyBuffer, destination: GPUImageCopyTexture, copySize: GPUExtent3D) {
		const src: GPUImageCopyBuffer = {
			buffer: source.buffer[native_],
			bytesPerRow: source.bytesPerRow,
		};

		if (typeof source.offset === 'number') {
			src.offset = source.offset;
		}

		if (typeof source.rowsPerImage === 'number') {
			src.rowsPerImage = source.rowsPerImage;
		}

		const dst: GPUImageCopyTexture = {
			texture: destination.texture[native_],
		};

		if (destination.aspect) {
			dst.aspect = destination.aspect;
		}

		if (typeof destination.mipLevel === 'number') {
			dst.mipLevel = destination.mipLevel;
		}

		if (destination.origin) {
			dst.origin = parseOrigin(destination.origin);
		}

		let size: GPUExtent3D;

		if (Array.isArray(copySize)) {
			size = {
				width: copySize[0],
				height: copySize[1] ?? 1,
				depthOrArrayLayers: copySize[2] ?? 1,
			};
		} else {
			size = { ...copySize };
		}

		this[native_].copyBufferToTexture(src, dst, size);
	}

	copyTextureToBuffer(source: GPUImageCopyTexture, destination: GPUImageCopyBuffer, copySize: GPUExtent3D) {
		const src: GPUImageCopyTexture = {
			texture: source.texture[native_],
		};

		if (source.aspect) {
			src.aspect = source.aspect;
		}

		if (typeof source.mipLevel === 'number') {
			src.mipLevel = source.mipLevel;
		}

		if (source.origin) {
			src.origin = parseOrigin(source.origin);
		}

		const dst: GPUImageCopyBuffer = {
			buffer: destination.buffer[native_],
			bytesPerRow: destination.bytesPerRow,
		};

		if (typeof destination.offset === 'number') {
			dst.offset = destination.offset;
		}

		if (typeof destination.rowsPerImage === 'number') {
			dst.rowsPerImage = destination.rowsPerImage;
		}

		let size: GPUExtent3D;

		if (Array.isArray(copySize)) {
			size = {
				width: copySize[0],
				height: copySize[1] ?? 1,
				depthOrArrayLayers: copySize[2] ?? 1,
			};
		} else {
			size = { ...copySize };
		}

		this[native_].copyTextureToBuffer(src, dst, size);
	}

	copyTextureToTexture(source: GPUImageCopyTexture, destination: GPUImageCopyTexture, copySize: GPUExtent3D) {
		const src: GPUImageCopyTexture = {
			texture: source.texture[native_],
		};

		if (source.aspect) {
			src.aspect = source.aspect;
		}

		if (typeof source.mipLevel === 'number') {
			src.mipLevel = source.mipLevel;
		}

		if (source.origin) {
			src.origin = parseOrigin(source.origin);
		}

		const dst: GPUImageCopyTexture = {
			texture: destination.texture[native_],
		};

		if (destination.aspect) {
			dst.aspect = destination.aspect;
		}

		if (typeof destination.mipLevel === 'number') {
			dst.mipLevel = destination.mipLevel;
		}

		if (destination.origin) {
			dst.origin = parseOrigin(destination.origin);
		}

		let size: GPUExtent3D;

		if (Array.isArray(copySize)) {
			size = {
				width: copySize[0],
				height: copySize[1] ?? 1,
				depthOrArrayLayers: copySize[2] ?? 1,
			};
		} else {
			size = { ...copySize };
		}

		this[native_].copyTextureToTexture(src, dst, size);
	}

	finish(descriptor?: { label?: string }) {
		const ret = this[native_].finish(descriptor);
		const buffer = GPUCommandBuffer.fromNative(ret);
		// finish() consumes the encoder; release it now instead of waiting for GC
		this[native_]?.destroy?.();
		this[native_] = null;
		return buffer;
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

	resolveQuerySet(querySet: GPUQuerySet, firstQuery: number, queryCount: number, destination: GPUBuffer, destinationOffset: number) {
		this[native_].resolveQuerySet(querySet[native_], firstQuery, queryCount, destination[native_], destinationOffset);
	}

	writeTimestamp(querySet: GPUQuerySet, queryIndex: number) {
		this[native_].writeTimestamp(querySet[native_], queryIndex);
	}
}
