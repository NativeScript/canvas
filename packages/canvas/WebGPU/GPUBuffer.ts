import { native_, mapState_ } from './Constants';

const size_ = Symbol('[[size]]');
const usage_ = Symbol('[[usage]]');
const pendingMap_ = Symbol('[[pendingMap]]');

function abortError(message: string) {
	const DOMExceptionCtor = (global as any).DOMException;
	if (typeof DOMExceptionCtor === 'function') {
		return new DOMExceptionCtor(message, 'AbortError');
	}
	const error = new Error(message);
	error.name = 'AbortError';
	return error;
}

export class GPUBuffer {
	[native_];
	[mapState_]: 'unmapped' | 'mapped' | 'pending' = 'unmapped';
	[pendingMap_]: { settled: boolean; reject: (error: any) => void } | null = null;

	get label() {
		return this[native_]?.label ?? '';
	}

	[size_] = 0;
	[usage_] = 0;

	get size() {
		return this[size_];
	}

	get usage() {
		return this[usage_];
	}

	get native() {
		return this[native_];
	}

	destroy() {
		const pending = this[pendingMap_];
		if (pending) {
			pending.settled = true;
			this[pendingMap_] = null;
			pending.reject(abortError('GPUBuffer.destroy() was called before mapAsync() resolved'));
		}
		this[mapState_] = 'unmapped';
		this[native_]?.destroy?.();
	}

	get mapState() {
		return this[mapState_];
	}

	getMappedRange(offset?: number, size?: number): ArrayBuffer {
		let rangeSize;
		if (size === undefined) {
			rangeSize = Math.max(0, this.size - (offset ?? 0));
		} else {
			rangeSize = size;
		}

		return this[native_].getMappedRange(offset, rangeSize);
	}

	mapAsync(mode: number, offset?: number, size?: number): Promise<void> {
		const previousSrc = this[mapState_];
		this[mapState_] = 'pending';
		return new Promise<void>((resolve, reject) => {
			const pending = { settled: false, reject };
			this[pendingMap_] = pending;
			this[native_].mapAsync(mode, offset, size).then(
				(value) => {
					if (pending.settled) {
						return;
					}
					pending.settled = true;
					this[pendingMap_] = null;
					this[mapState_] = 'mapped';
					resolve(value);
				},
				(e) => {
					if (pending.settled) {
						return;
					}
					pending.settled = true;
					this[pendingMap_] = null;
					this[mapState_] = previousSrc;
					reject(e);
				},
			);
		});
	}

	unmap() {
		// The pending map is rejected now, whatever the GPU side does with it.
		const pending = this[pendingMap_];
		if (pending) {
			pending.settled = true;
			this[pendingMap_] = null;
			pending.reject(abortError('GPUBuffer.unmap() was called before mapAsync() resolved'));
		}
		this[native_].unmap();
		this[mapState_] = 'unmapped';
	}

	static fromNative(buffer, mappedAtCreation: boolean = false) {
		if (buffer) {
			const ret = new GPUBuffer();
			ret[native_] = buffer;
			ret[size_] = buffer.size ?? 0;
			ret[usage_] = buffer.usage ?? 0;
			if (mappedAtCreation) {
				ret[mapState_] = 'mapped';
			}
			return ret;
		}
		return null;
	}
}
