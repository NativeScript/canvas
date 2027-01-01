import { Buffer, BufferUsage } from 'pixi.js';
import type { WebGPURenderer } from 'pixi.js';

/** One row of numbers per object, of which only what changed is uploaded. */
export class Rows<T extends Float32Array | Uint32Array> {
	readonly buffer: Buffer;
	private _from = Infinity;
	private _to = 0;

	constructor(
		readonly data: T,
		readonly width: number,
		label: string,
	) {
		this.buffer = new Buffer({ data, usage: BufferUsage.STORAGE | BufferUsage.COPY_DST, label, shrinkToFit: false });
		// The collector can't see what a render bundle still uses.
		this.buffer.autoGarbageCollect = false;
	}

	changed(from: number, count = 1) {
		if (count > 0) {
			this._from = Math.min(this._from, from);
			this._to = Math.max(this._to, from + count);
		}
	}

	upload(renderer: WebGPURenderer): GPUBuffer {
		const buffer = renderer.buffer.getGPUBuffer(this.buffer);
		if (this._to > this._from) {
			const { data, width } = this;
			renderer.gpu.device.queue.writeBuffer(buffer, this._from * width * 4, data.buffer, data.byteOffset + this._from * width * 4, (this._to - this._from) * width * 4);
			this._from = Infinity;
			this._to = 0;
		}
		return buffer;
	}
}
