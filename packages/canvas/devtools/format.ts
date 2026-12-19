const GL_NAMES = new Map<number, string>();

export function glName(ctx: any, value: number): string | undefined {
	if (GL_NAMES.size === 0) {
		let proto = ctx;
		const seen = new Set<string>();
		while (proto && proto !== Object.prototype) {
			for (const key of Object.getOwnPropertyNames(proto)) {
				if (seen.has(key) || !/^[A-Z][A-Z0-9_]+$/.test(key)) continue;
				seen.add(key);
				const d = Object.getOwnPropertyDescriptor(proto, key);
				// The contexts define their constants as getters.
				let n: unknown;
				try {
					n = d && ('value' in d ? d.value : d.get?.call(ctx));
				} catch {}
				// Several names share a value (ZERO/NONE/POINTS); keep the first.
				if (typeof n === 'number' && !GL_NAMES.has(n)) GL_NAMES.set(n, key);
			}
			proto = Object.getPrototypeOf(proto);
		}
	}
	return GL_NAMES.get(value);
}

const ENUM_ARGS: Record<string, number[]> = {
	activeTexture: [0],
	bindBuffer: [0],
	bindFramebuffer: [0],
	bindRenderbuffer: [0],
	bindTexture: [0],
	blendEquation: [0],
	blendEquationSeparate: [0, 1],
	blendFunc: [0, 1],
	blendFuncSeparate: [0, 1, 2, 3],
	bufferData: [0, 2],
	bufferSubData: [0],
	checkFramebufferStatus: [0],
	cullFace: [0],
	depthFunc: [0],
	disable: [0],
	drawArrays: [0],
	drawArraysInstanced: [0],
	drawElements: [0, 2],
	drawElementsInstanced: [0, 2],
	enable: [0],
	framebufferRenderbuffer: [0, 1, 2],
	framebufferTexture2D: [0, 1, 2],
	frontFace: [0],
	generateMipmap: [0],
	getParameter: [0],
	hint: [0, 1],
	pixelStorei: [0],
	renderbufferStorage: [0, 1],
	renderbufferStorageMultisample: [0, 2],
	stencilFunc: [0],
	stencilOp: [0, 1, 2],
	texImage2D: [0, 2, 6, 7],
	texParameteri: [0, 1, 2],
	texParameterf: [0, 1],
	texStorage2D: [0, 2],
	texSubImage2D: [0, 6, 7],
	vertexAttribPointer: [2],
};

const CLEAR_BITS: [number, string][] = [
	[0x4000, 'COLOR_BUFFER_BIT'],
	[0x100, 'DEPTH_BUFFER_BIT'],
	[0x400, 'STENCIL_BUFFER_BIT'],
];

export function formatArgs(ctx: any, name: string, args: ArrayLike<any>, idOf: (o: object) => number | undefined): string[] {
	const enums = ENUM_ARGS[name];
	const out: string[] = new Array(args.length);
	for (let i = 0; i < args.length; i++) {
		const a = args[i];
		if (typeof a === 'number' && name === 'clear' && i === 0) {
			out[i] =
				CLEAR_BITS.filter(([bit]) => a & bit)
					.map(([, n]) => n)
					.join(' | ') || String(a);
		} else if (typeof a === 'number' && enums?.includes(i)) {
			out[i] = glName(ctx, a) ?? String(a);
		} else {
			out[i] = formatValue(a, idOf);
		}
	}
	return out;
}

export function formatValue(a: any, idOf: (o: object) => number | undefined): string {
	switch (typeof a) {
		case 'number':
			return Number.isInteger(a) ? String(a) : String(Math.round(a * 1e4) / 1e4);
		case 'string':
			return JSON.stringify(a.length > 80 ? a.slice(0, 77) + '...' : a);
		case 'boolean':
		case 'bigint':
			return String(a);
		case 'undefined':
			return 'undefined';
		case 'function':
			return 'fn';
	}
	if (a === null) return 'null';
	if (ArrayBuffer.isView(a)) {
		const len = (a as any).length ?? a.byteLength;
		return `${a.constructor?.name ?? 'View'}(${len})`;
	}
	if (a instanceof ArrayBuffer) return `ArrayBuffer(${a.byteLength})`;
	if (Array.isArray(a)) {
		return a.length <= 4 ? `[${a.map((v) => formatValue(v, idOf)).join(', ')}]` : `Array(${a.length})`;
	}
	const name = a.constructor?.name ?? 'Object';
	const id = idOf(a);
	if (id !== undefined) return `${name}#${id}`;
	if (typeof a.width === 'number' && typeof a.height === 'number') return `${name}(${a.width}x${a.height})`;
	if (name === 'Object') {
		const keys = Object.keys(a);
		return `{${keys.slice(0, 3).join(', ')}${keys.length > 3 ? ', ...' : ''}}`;
	}
	return name;
}

export function texelBytes(internalformat: number, format: number, type: number): number {
	const sized = SIZED[internalformat];
	if (sized) return sized;
	const channels = CHANNELS[format] ?? CHANNELS[internalformat] ?? 4;
	switch (type) {
		case 0x1406: // FLOAT
			return channels * 4;
		case 0x140b: // HALF_FLOAT
		case 0x8d61: // HALF_FLOAT_OES
			return channels * 2;
		case 0x8363: // UNSIGNED_SHORT_5_6_5
		case 0x8033: // UNSIGNED_SHORT_4_4_4_4
		case 0x8034: // UNSIGNED_SHORT_5_5_5_1
		case 0x1403: // UNSIGNED_SHORT
			return 2;
		case 0x1405: // UNSIGNED_INT
		case 0x84fa: // UNSIGNED_INT_24_8
			return 4;
		default:
			return channels;
	}
}

const CHANNELS: Record<number, number> = {
	0x1906: 1, // ALPHA
	0x1909: 1, // LUMINANCE
	0x190a: 2, // LUMINANCE_ALPHA
	0x1907: 3, // RGB
	0x1908: 4, // RGBA
	0x1903: 1, // RED
	0x8227: 2, // RG
	0x1902: 1, // DEPTH_COMPONENT
	0x84f9: 1, // DEPTH_STENCIL
};

const SIZED: Record<number, number> = {
	0x8229: 1, // R8
	0x822b: 2, // RG8
	0x8051: 3, // RGB8
	0x8058: 4, // RGBA8
	0x8c43: 4, // SRGB8_ALPHA8
	0x822d: 2, // R16F
	0x822f: 4, // RG16F
	0x881a: 8, // RGBA16F
	0x822e: 4, // R32F
	0x8230: 8, // RG32F
	0x8814: 16, // RGBA32F
	0x8c3a: 4, // R11F_G11F_B10F
	0x8059: 4, // RGB10_A2
	0x81a5: 2, // DEPTH_COMPONENT16
	0x81a6: 4, // DEPTH_COMPONENT24
	0x8cac: 4, // DEPTH_COMPONENT32F
	0x88f0: 4, // DEPTH24_STENCIL8
	0x8cad: 8, // DEPTH32F_STENCIL8
	0x8d48: 1, // STENCIL_INDEX8
	0x8056: 2, // RGBA4
	0x8d62: 2, // RGB565
	0x8057: 2, // RGB5_A1
};

export function gpuFormatBytes(format: string): number {
	if (/^bc[1-7]|^etc2|^eac|^astc/.test(format)) {
		// Compressed: 8 or 16 bytes per 4x4 block.
		return /^bc1|^bc4|^etc2-rgb8unorm|^etc2-rgb8a1|^eac-r11/.test(format) ? 0.5 : 1;
	}
	const m = /^(r|rg|rgba|bgra)(8|16|32)/.exec(format);
	if (m) return m[1].replace('bgra', 'rgba').length * (Number(m[2]) / 8);
	if (format === 'rgb10a2unorm' || format === 'rg11b10ufloat' || format === 'rgb9e5ufloat') return 4;
	if (format === 'depth16unorm') return 2;
	if (format === 'depth32float-stencil8') return 5;
	if (format.startsWith('depth') || format === 'stencil8') return format === 'stencil8' ? 1 : 4;
	return 4;
}
