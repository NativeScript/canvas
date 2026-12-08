/**
 * WebGL2's `(srcData, srcOffset[, length])` overloads. The native calls take the whole array, so each is passed a
 * view of the requested range instead.
 */

type Viewable = ArrayBufferView & { subarray?(begin: number, end?: number): ArrayBufferView };

/** `data` from element `offset`, `length` elements long (0: to the end); a DataView counts bytes */
export function sourceView(data: Viewable, offset = 0, length = 0): ArrayBufferView {
	if (!offset && !length) return data;
	if (typeof data.subarray === 'function') return data.subarray(offset, length ? offset + length : undefined);

	return new Uint8Array(data.buffer, data.byteOffset + offset, length || data.byteLength - offset);
}

/** Method name, array argument index, offset argument index, whether a length follows */
type Overload = readonly [name: string, viewAt: number, offsetAt: number, hasLength: boolean];

const OVERLOADS: readonly Overload[] = [
	['texImage2D', 8, 9, false],
	['texSubImage2D', 8, 9, false],
	['texImage3D', 9, 10, false],
	['texSubImage3D', 10, 11, false],
	['compressedTexImage2D', 6, 7, true],
	['compressedTexSubImage2D', 7, 8, true],
	// bufferData(target, srcData, usage, srcOffset, length)
	['bufferData', 1, 3, true],
	['bufferSubData', 2, 3, true],
	['readPixels', 6, 7, false],
	...['1f', '2f', '3f', '4f', '1i', '2i', '3i', '4i', '1ui', '2ui', '3ui', '4ui'].map((kind) => [`uniform${kind}v`, 1, 2, true] as const),
	...['2', '3', '4', '2x3', '2x4', '3x2', '3x4', '4x2', '4x3'].map((shape) => [`uniformMatrix${shape}fv`, 2, 3, true] as const),
];

/** Wraps each overload on `proto` to pass a view of the requested range */
export function installSourceOffsets(proto: Record<string, any>): void {
	for (const [name, viewAt, offsetAt, hasLength] of OVERLOADS) {
		const original = proto[name];

		if (typeof original !== 'function') continue;
		proto[name] = wrap(original, viewAt, offsetAt, hasLength);
	}
}

function callAt(fn: (...args: any[]) => any, self: unknown, argc: number, a0: unknown, a1: unknown, a2: unknown, a3: unknown, a4: unknown, a5: unknown, a6: unknown, a7: unknown, a8: unknown, a9: unknown, a10: unknown, a11: unknown) {
	switch (argc) {
		case 0:
			return fn.call(self);
		case 1:
			return fn.call(self, a0);
		case 2:
			return fn.call(self, a0, a1);
		case 3:
			return fn.call(self, a0, a1, a2);
		case 4:
			return fn.call(self, a0, a1, a2, a3);
		case 5:
			return fn.call(self, a0, a1, a2, a3, a4);
		case 6:
			return fn.call(self, a0, a1, a2, a3, a4, a5);
		case 7:
			return fn.call(self, a0, a1, a2, a3, a4, a5, a6);
		case 8:
			return fn.call(self, a0, a1, a2, a3, a4, a5, a6, a7);
		case 9:
			return fn.call(self, a0, a1, a2, a3, a4, a5, a6, a7, a8);
		case 10:
			return fn.call(self, a0, a1, a2, a3, a4, a5, a6, a7, a8, a9);
		case 11:
			return fn.call(self, a0, a1, a2, a3, a4, a5, a6, a7, a8, a9, a10);
		default:
			return fn.call(self, a0, a1, a2, a3, a4, a5, a6, a7, a8, a9, a10, a11);
	}
}

// The uniform and buffer setters run many times a frame, so they test `offset` rather than collect a rest
// array or read `arguments`; both allocate on every call unless V8 inlines the wrapper.
function wrap(original: (...args: any[]) => any, viewAt: number, offsetAt: number, hasLength: boolean) {
	const view = (data: any, offset: any, length: any) => (ArrayBuffer.isView(data) ? sourceView(data, offset ?? 0, hasLength ? (length ?? 0) : 0) : data);

	if (offsetAt === 2) {
		return function (this: unknown, a: any, data: any, offset?: number, length?: number) {
			return original.call(this, a, offset === undefined ? data : view(data, offset, length));
		};
	}

	if (offsetAt === 3 && viewAt === 1) {
		return function (this: unknown, a: any, data: any, c: any, offset?: number, length?: number) {
			return original.call(this, a, offset === undefined ? data : view(data, offset, length), c);
		};
	}

	if (offsetAt === 3 && viewAt === 2) {
		return function (this: unknown, a: any, b: any, data: any, offset?: number, length?: number) {
			return original.call(this, a, b, offset === undefined ? data : view(data, offset, length));
		};
	}

	if (offsetAt === 7) {
		return function (this: unknown, a0: unknown, a1: unknown, a2: unknown, a3: unknown, a4: unknown, a5: unknown, a6: unknown, a7?: number, a8?: number, a9?: unknown, a10?: unknown, a11?: unknown) {
			const argc = arguments.length;
			if (argc === 7) return original.call(this, a0, a1, a2, a3, a4, a5, a6);
			if (argc > 7 && ArrayBuffer.isView(a6)) {
				return original.call(this, a0, a1, a2, a3, a4, a5, sourceView(a6, a7 ?? 0, hasLength ? (a8 ?? 0) : 0));
			}
			return callAt(original, this, argc, a0, a1, a2, a3, a4, a5, a6, a7, a8, a9, a10, a11);
		};
	}

	if (offsetAt === 8) {
		return function (this: unknown, a0: unknown, a1: unknown, a2: unknown, a3: unknown, a4: unknown, a5: unknown, a6: unknown, a7: unknown, a8?: number, a9?: number, a10?: unknown, a11?: unknown) {
			const argc = arguments.length;
			if (argc === 8) return original.call(this, a0, a1, a2, a3, a4, a5, a6, a7);
			if (argc > 8 && ArrayBuffer.isView(a7)) {
				return original.call(this, a0, a1, a2, a3, a4, a5, a6, sourceView(a7, a8 ?? 0, a9 ?? 0));
			}
			return callAt(original, this, argc, a0, a1, a2, a3, a4, a5, a6, a7, a8, a9, a10, a11);
		};
	}

	if (offsetAt === 9) {
		return function (this: unknown, a0: unknown, a1: unknown, a2: unknown, a3: unknown, a4: unknown, a5: unknown, a6: unknown, a7: unknown, a8: unknown, a9?: number, a10?: unknown, a11?: unknown) {
			const argc = arguments.length;
			if (argc === 9) return original.call(this, a0, a1, a2, a3, a4, a5, a6, a7, a8);
			if (argc === 6) return original.call(this, a0, a1, a2, a3, a4, a5);
			if (argc === 7) return original.call(this, a0, a1, a2, a3, a4, a5, a6);
			if (argc > 9 && ArrayBuffer.isView(a8)) {
				return original.call(this, a0, a1, a2, a3, a4, a5, a6, a7, sourceView(a8, a9 ?? 0, 0));
			}
			return callAt(original, this, argc, a0, a1, a2, a3, a4, a5, a6, a7, a8, a9, a10, a11);
		};
	}

	if (offsetAt === 10) {
		return function (this: unknown, a0: unknown, a1: unknown, a2: unknown, a3: unknown, a4: unknown, a5: unknown, a6: unknown, a7: unknown, a8: unknown, a9: unknown, a10?: number, a11?: unknown) {
			const argc = arguments.length;
			if (argc === 10) return original.call(this, a0, a1, a2, a3, a4, a5, a6, a7, a8, a9);
			if (argc > 10 && ArrayBuffer.isView(a9)) {
				return original.call(this, a0, a1, a2, a3, a4, a5, a6, a7, a8, sourceView(a9, a10 ?? 0, 0));
			}
			return callAt(original, this, argc, a0, a1, a2, a3, a4, a5, a6, a7, a8, a9, a10, a11);
		};
	}

	return function (this: unknown, a0: unknown, a1: unknown, a2: unknown, a3: unknown, a4: unknown, a5: unknown, a6: unknown, a7: unknown, a8: unknown, a9: unknown, a10: unknown, a11?: number) {
		const argc = arguments.length;
		if (argc === 11) return original.call(this, a0, a1, a2, a3, a4, a5, a6, a7, a8, a9, a10);
		if (argc > 11 && ArrayBuffer.isView(a10)) {
			return original.call(this, a0, a1, a2, a3, a4, a5, a6, a7, a8, a9, sourceView(a10, a11 ?? 0, 0));
		}
		return callAt(original, this, argc, a0, a1, a2, a3, a4, a5, a6, a7, a8, a9, a10, a11);
	};
}
