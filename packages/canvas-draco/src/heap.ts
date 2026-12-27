const PAGE = 65536;
const BASE = 1024;

// Growing replaces the views, as wasm memory does.
export class Heap {
	private free: { at: number; size: number }[] = [];
	private used = new Map<number, number>();
	private end = BASE;

	private module: any;

	constructor(module: any) {
		this.module = module;
		this.map(new ArrayBuffer(PAGE));
	}

	private map(buffer: ArrayBuffer) {
		const m = this.module;
		m.HEAP8 = new Int8Array(buffer);
		m.HEAPU8 = new Uint8Array(buffer);
		m.HEAP16 = new Int16Array(buffer);
		m.HEAPU16 = new Uint16Array(buffer);
		m.HEAP32 = new Int32Array(buffer);
		m.HEAPU32 = new Uint32Array(buffer);
		m.HEAPF32 = new Float32Array(buffer);
		m.HEAPF64 = new Float64Array(buffer);
	}

	malloc(bytes: number): number {
		const size = Math.max(8, Math.ceil(Number(bytes) / 8) * 8);
		if (!(size < 2147483648)) {
			return 0;
		}
		const index = this.free.findIndex((block) => block.size >= size);
		let at = this.end;
		if (index >= 0) {
			const block = this.free[index];
			at = block.at;
			block.at += size;
			block.size -= size;
			if (block.size === 0) {
				this.free.splice(index, 1);
			}
		} else {
			this.end += size;
			this.grow(at);
		}
		this.used.set(at, size);
		return at;
	}

	release(ptr: number) {
		const size = this.used.get(ptr);
		if (size === undefined) {
			return;
		}
		this.used.delete(ptr);
		const next = this.free.findIndex((block) => block.at > ptr);
		const i = next < 0 ? this.free.length : next;
		this.free.splice(i, 0, { at: ptr, size });
		this.merge(i);
		this.merge(i - 1);
		const last = this.free[this.free.length - 1];
		if (last.at + last.size === this.end) {
			this.end = last.at;
			this.free.pop();
		}
	}

	private merge(i: number) {
		const block = this.free[i];
		const next = this.free[i + 1];
		if (block && next && block.at + block.size === next.at) {
			block.size += next.size;
			this.free.splice(i + 1, 1);
		}
	}

	private grow(live: number) {
		const current = this.module.HEAPU8;
		if (this.end <= current.length) {
			return;
		}
		const size = Math.max(this.end, Math.min(current.length * 1.2, current.length + 96 * 1024 * 1024));
		const buffer = new ArrayBuffer(Math.ceil(size / PAGE) * PAGE);
		new Uint8Array(buffer).set(current.subarray(0, live));
		this.map(buffer);
	}

	at(ptr: number): Uint8Array {
		return this.module.HEAPU8.subarray(ptr > 0 ? ptr : 0);
	}
}
