/**
 * WebGL calls recorded into one buffer and run with one native call (`__runCommands`), so a frame
 * of small calls crosses into native once per batch instead of once per call.
 *
 * Every context's recorded calls run before any call that is not recorded (through the context's
 * `native` getter, which every other path takes), and at the end of the task. Errors they raise
 * are reported by the next getError, which runs them first.
 *
 * The opcodes and their layout are `crates/canvas-c/src/webgl/commands.rs`.
 */

export const enum Op {
	UNIFORM1F = 1,
	UNIFORM2F = 2,
	UNIFORM3F = 3,
	UNIFORM4F = 4,
	UNIFORM1I = 5,
	UNIFORM2I = 6,
	UNIFORM3I = 7,
	UNIFORM4I = 8,
	UNIFORM1FV = 9,
	UNIFORM2FV = 10,
	UNIFORM3FV = 11,
	UNIFORM4FV = 12,
	UNIFORM1IV = 13,
	UNIFORM2IV = 14,
	UNIFORM3IV = 15,
	UNIFORM4IV = 16,
	UNIFORM_MATRIX2FV = 17,
	UNIFORM_MATRIX3FV = 18,
	UNIFORM_MATRIX4FV = 19,
	VIEWPORT = 20,
	SCISSOR = 21,
	CLEAR = 22,
	CLEAR_COLOR = 23,
	CLEAR_DEPTH = 24,
	CLEAR_STENCIL = 25,
	ENABLE = 26,
	DISABLE = 27,
	ACTIVE_TEXTURE = 28,
	ENABLE_VERTEX_ATTRIB_ARRAY = 29,
	DISABLE_VERTEX_ATTRIB_ARRAY = 30,
	VERTEX_ATTRIB_POINTER = 31,
	BIND_BUFFER = 32,
	BIND_TEXTURE = 33,
	BIND_FRAMEBUFFER = 34,
	BIND_RENDERBUFFER = 35,
	USE_PROGRAM = 36,
	DEPTH_FUNC = 37,
	DEPTH_MASK = 38,
	DEPTH_RANGE = 39,
	COLOR_MASK = 40,
	BLEND_COLOR = 41,
	BLEND_FUNC = 42,
	BLEND_FUNC_SEPARATE = 43,
	BLEND_EQUATION = 44,
	BLEND_EQUATION_SEPARATE = 45,
	CULL_FACE = 46,
	FRONT_FACE = 47,
	HINT = 48,
	LINE_WIDTH = 49,
	POLYGON_OFFSET = 50,
	SAMPLE_COVERAGE = 51,
	STENCIL_FUNC = 52,
	STENCIL_FUNC_SEPARATE = 53,
	STENCIL_MASK = 54,
	STENCIL_MASK_SEPARATE = 55,
	STENCIL_OP = 56,
	STENCIL_OP_SEPARATE = 57,
	VERTEX_ATTRIB1F = 58,
	VERTEX_ATTRIB2F = 59,
	VERTEX_ATTRIB3F = 60,
	VERTEX_ATTRIB4F = 61,
	DRAW_ARRAYS = 62,
	DRAW_ELEMENTS = 63,
	BIND_VERTEX_ARRAY = 64,
	DRAW_ARRAYS_INSTANCED = 65,
	DRAW_ELEMENTS_INSTANCED = 66,
	DRAW_RANGE_ELEMENTS = 67,
	VERTEX_ATTRIB_DIVISOR = 68,
	VERTEX_ATTRIB_I_POINTER = 69,
	VERTEX_ATTRIB_I4I = 70,
	VERTEX_ATTRIB_I4UI = 71,
	UNIFORM1UI = 72,
	UNIFORM2UI = 73,
	UNIFORM3UI = 74,
	UNIFORM4UI = 75,
	UNIFORM1UIV = 76,
	UNIFORM2UIV = 77,
	UNIFORM3UIV = 78,
	UNIFORM4UIV = 79,
	UNIFORM_MATRIX2X3FV = 80,
	UNIFORM_MATRIX2X4FV = 81,
	UNIFORM_MATRIX3X2FV = 82,
	UNIFORM_MATRIX3X4FV = 83,
	UNIFORM_MATRIX4X2FV = 84,
	UNIFORM_MATRIX4X3FV = 85,
	BIND_BUFFER_BASE = 86,
	BIND_BUFFER_RANGE = 87,
	BIND_SAMPLER = 88,
	DRAW_BUFFERS = 89,
	READ_BUFFER = 90,
	CLEAR_BUFFERFV = 91,
	CLEAR_BUFFERIV = 92,
	CLEAR_BUFFERUIV = 93,
	CLEAR_BUFFERFI = 94,
}

/** Words per buffer (64 KiB). */
const CAPACITY = 16384;

/** Arrays longer than this go to native directly rather than through the buffer. */
const MAX_ARRAY = 4096;

/** Contexts with recorded calls; read inline where every unrecorded call passes. */
export const pending: WebGLCommands[] = [];
let scheduled = false;
const atEndOfTask: (callback: () => void) => void = typeof queueMicrotask === 'function' ? queueMicrotask : (callback) => void Promise.resolve().then(callback);

function flushAtEndOfTask() {
	scheduled = false;
	flushWebGLCommands();
}

/** Runs the calls every context has recorded. */
export function flushWebGLCommands() {
	const count = pending.length;
	if (count === 0) {
		return;
	}
	let error: unknown;
	for (let i = 0; i < count; i++) {
		const commands = pending[i];
		commands.queued = false;
		commands.limit = 0;
		try {
			commands.flush();
		} catch (e) {
			// A context that throws (one already disposed) must not hold back the others.
			error ??= e;
		}
	}
	pending.length = 0;
	if (error !== undefined) {
		throw error;
	}
}

/** A value an array opcode can copy: an array or a view with a length. */
export function isList(value: any): boolean {
	return typeof value === 'object' && value !== null && typeof value.length === 'number' && value.length <= MAX_ARRAY;
}

/** An offset or size the buffer holds as is: a whole number in [0, 2^32). */
export function isWord(value: number): boolean {
	return value >>> 0 === value;
}

export class WebGLCommands {
	readonly words = new Uint32Array(CAPACITY);
	readonly floats = new Float32Array(this.words.buffer);
	length = 0;
	queued = false;
	/** CAPACITY while queued, else 0: one bounds check in each recorder covers both. */
	limit = 0;

	constructor(readonly native: any) {}

	/** Runs this context's recorded calls. */
	flush() {
		const length = this.length;
		if (length !== 0) {
			this.length = 0;
			this.native.__runCommands(this.words, length);
		}
	}

	/** Where `count` more words go when they do not fit under `limit`: queues this, or runs a full buffer. */
	private make(count: number): number {
		if (this.queued) {
			this.flush();
		} else {
			this.queued = true;
			this.limit = CAPACITY;
			pending.push(this);
			if (!scheduled) {
				scheduled = true;
				atEndOfTask(flushAtEndOfTask);
			}
			if (this.length + count > CAPACITY) {
				this.flush();
			}
		}
		return this.length;
	}

	u1(op: Op, a: number) {
		let at = this.length;
		if (at + 2 > this.limit) {
			at = this.make(2);
		}
		this.length = at + 2;
		const w = this.words;
		w[at] = op;
		w[at + 1] = a;
	}

	u2(op: Op, a: number, b: number) {
		let at = this.length;
		if (at + 3 > this.limit) {
			at = this.make(3);
		}
		this.length = at + 3;
		const w = this.words;
		w[at] = op;
		w[at + 1] = a;
		w[at + 2] = b;
	}

	u3(op: Op, a: number, b: number, c: number) {
		let at = this.length;
		if (at + 4 > this.limit) {
			at = this.make(4);
		}
		this.length = at + 4;
		const w = this.words;
		w[at] = op;
		w[at + 1] = a;
		w[at + 2] = b;
		w[at + 3] = c;
	}

	u4(op: Op, a: number, b: number, c: number, d: number) {
		let at = this.length;
		if (at + 5 > this.limit) {
			at = this.make(5);
		}
		this.length = at + 5;
		const w = this.words;
		w[at] = op;
		w[at + 1] = a;
		w[at + 2] = b;
		w[at + 3] = c;
		w[at + 4] = d;
	}

	u5(op: Op, a: number, b: number, c: number, d: number, e: number) {
		let at = this.length;
		if (at + 6 > this.limit) {
			at = this.make(6);
		}
		this.length = at + 6;
		const w = this.words;
		w[at] = op;
		w[at + 1] = a;
		w[at + 2] = b;
		w[at + 3] = c;
		w[at + 4] = d;
		w[at + 5] = e;
	}

	u6(op: Op, a: number, b: number, c: number, d: number, e: number, f: number) {
		let at = this.length;
		if (at + 7 > this.limit) {
			at = this.make(7);
		}
		this.length = at + 7;
		const w = this.words;
		w[at] = op;
		w[at + 1] = a;
		w[at + 2] = b;
		w[at + 3] = c;
		w[at + 4] = d;
		w[at + 5] = e;
		w[at + 6] = f;
	}

	f1(op: Op, a: number) {
		let at = this.length;
		if (at + 2 > this.limit) {
			at = this.make(2);
		}
		this.length = at + 2;
		this.words[at] = op;
		this.floats[at + 1] = a;
	}

	f2(op: Op, a: number, b: number) {
		let at = this.length;
		if (at + 3 > this.limit) {
			at = this.make(3);
		}
		this.length = at + 3;
		const f = this.floats;
		this.words[at] = op;
		f[at + 1] = a;
		f[at + 2] = b;
	}

	f4(op: Op, a: number, b: number, c: number, d: number) {
		let at = this.length;
		if (at + 5 > this.limit) {
			at = this.make(5);
		}
		this.length = at + 5;
		const f = this.floats;
		this.words[at] = op;
		f[at + 1] = a;
		f[at + 2] = b;
		f[at + 3] = c;
		f[at + 4] = d;
	}

	/** An integer (a location or an index), then floats. */
	if1(op: Op, i: number, a: number) {
		let at = this.length;
		if (at + 3 > this.limit) {
			at = this.make(3);
		}
		this.length = at + 3;
		const w = this.words;
		w[at] = op;
		w[at + 1] = i;
		this.floats[at + 2] = a;
	}

	if2(op: Op, i: number, a: number, b: number) {
		let at = this.length;
		if (at + 4 > this.limit) {
			at = this.make(4);
		}
		this.length = at + 4;
		const w = this.words;
		const f = this.floats;
		w[at] = op;
		w[at + 1] = i;
		f[at + 2] = a;
		f[at + 3] = b;
	}

	if3(op: Op, i: number, a: number, b: number, c: number) {
		let at = this.length;
		if (at + 5 > this.limit) {
			at = this.make(5);
		}
		this.length = at + 5;
		const w = this.words;
		const f = this.floats;
		w[at] = op;
		w[at + 1] = i;
		f[at + 2] = a;
		f[at + 3] = b;
		f[at + 4] = c;
	}

	if4(op: Op, i: number, a: number, b: number, c: number, d: number) {
		let at = this.length;
		if (at + 6 > this.limit) {
			at = this.make(6);
		}
		this.length = at + 6;
		const w = this.words;
		const f = this.floats;
		w[at] = op;
		w[at + 1] = i;
		f[at + 2] = a;
		f[at + 3] = b;
		f[at + 4] = c;
		f[at + 5] = d;
	}

	sampleCoverage(value: number, invert: boolean) {
		let at = this.length;
		if (at + 3 > this.limit) {
			at = this.make(3);
		}
		this.length = at + 3;
		this.words[at] = Op.SAMPLE_COVERAGE;
		this.floats[at + 1] = value;
		this.words[at + 2] = invert ? 1 : 0;
	}

	clearBufferfi(buffer: number, drawbuffer: number, depth: number, stencil: number) {
		let at = this.length;
		if (at + 5 > this.limit) {
			at = this.make(5);
		}
		this.length = at + 5;
		const w = this.words;
		w[at] = Op.CLEAR_BUFFERFI;
		w[at + 1] = buffer;
		w[at + 2] = drawbuffer;
		this.floats[at + 3] = depth;
		w[at + 4] = stencil;
	}

	/** A float list after one fixed word (uniform*fv). `values` passed `isList`. */
	floats1(op: Op, a: number, values: ArrayLike<number>) {
		const length = values.length;
		let at = this.length;
		if (at + 3 + length > this.limit) {
			at = this.make(3 + length);
		}
		this.length = at + 3 + length;
		const w = this.words;
		w[at] = op;
		w[at + 1] = a;
		w[at + 2] = length;
		this.floats.set(values, at + 3);
	}

	/** A float list after two fixed words (uniformMatrix*fv, clearBufferfv). */
	floats2(op: Op, a: number, b: number, values: ArrayLike<number>) {
		const length = values.length;
		let at = this.length;
		if (at + 4 + length > this.limit) {
			at = this.make(4 + length);
		}
		this.length = at + 4 + length;
		const w = this.words;
		w[at] = op;
		w[at + 1] = a;
		w[at + 2] = b;
		w[at + 3] = length;
		this.floats.set(values, at + 4);
	}

	/** An integer list after one fixed word (uniform*iv, uniform*uiv). */
	words1(op: Op, a: number, values: ArrayLike<number>) {
		const length = values.length;
		let at = this.length;
		if (at + 3 + length > this.limit) {
			at = this.make(3 + length);
		}
		this.length = at + 3 + length;
		const w = this.words;
		w[at] = op;
		w[at + 1] = a;
		w[at + 2] = length;
		w.set(values, at + 3);
	}

	/** An integer list after two fixed words (clearBufferiv/uiv). */
	words2(op: Op, a: number, b: number, values: ArrayLike<number>) {
		const length = values.length;
		let at = this.length;
		if (at + 4 + length > this.limit) {
			at = this.make(4 + length);
		}
		this.length = at + 4 + length;
		const w = this.words;
		w[at] = op;
		w[at + 1] = a;
		w[at + 2] = b;
		w[at + 3] = length;
		w.set(values, at + 4);
	}

	/** An integer list alone (drawBuffers). */
	words0(op: Op, values: ArrayLike<number>) {
		const length = values.length;
		let at = this.length;
		if (at + 2 + length > this.limit) {
			at = this.make(2 + length);
		}
		this.length = at + 2 + length;
		const w = this.words;
		w[at] = op;
		w[at + 1] = length;
		w.set(values, at + 2);
	}
}
