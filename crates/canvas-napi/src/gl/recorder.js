// Opcodes and layout match canvas-c's webgl/commands.rs; word 0 is the recorded length.
(function (exports, runRecorded) {
	'use strict';

	const UNIFORM1F = 1;
	const UNIFORM2F = 2;
	const UNIFORM3F = 3;
	const UNIFORM4F = 4;
	const UNIFORM1I = 5;
	const UNIFORM2I = 6;
	const UNIFORM3I = 7;
	const UNIFORM4I = 8;
	const UNIFORM1FV = 9;
	const UNIFORM2FV = 10;
	const UNIFORM3FV = 11;
	const UNIFORM4FV = 12;
	const UNIFORM1IV = 13;
	const UNIFORM2IV = 14;
	const UNIFORM3IV = 15;
	const UNIFORM4IV = 16;
	const UNIFORM_MATRIX2FV = 17;
	const UNIFORM_MATRIX3FV = 18;
	const UNIFORM_MATRIX4FV = 19;
	const VIEWPORT = 20;
	const SCISSOR = 21;
	const CLEAR = 22;
	const CLEAR_COLOR = 23;
	const CLEAR_DEPTH = 24;
	const CLEAR_STENCIL = 25;
	const ENABLE = 26;
	const DISABLE = 27;
	const ACTIVE_TEXTURE = 28;
	const ENABLE_VERTEX_ATTRIB_ARRAY = 29;
	const DISABLE_VERTEX_ATTRIB_ARRAY = 30;
	const VERTEX_ATTRIB_POINTER = 31;
	const BIND_BUFFER = 32;
	const BIND_TEXTURE = 33;
	const BIND_FRAMEBUFFER = 34;
	const BIND_RENDERBUFFER = 35;
	const USE_PROGRAM = 36;
	const DEPTH_FUNC = 37;
	const DEPTH_MASK = 38;
	const DEPTH_RANGE = 39;
	const COLOR_MASK = 40;
	const BLEND_COLOR = 41;
	const BLEND_FUNC = 42;
	const BLEND_FUNC_SEPARATE = 43;
	const BLEND_EQUATION = 44;
	const BLEND_EQUATION_SEPARATE = 45;
	const CULL_FACE = 46;
	const FRONT_FACE = 47;
	const HINT = 48;
	const LINE_WIDTH = 49;
	const POLYGON_OFFSET = 50;
	const SAMPLE_COVERAGE = 51;
	const STENCIL_FUNC = 52;
	const STENCIL_FUNC_SEPARATE = 53;
	const STENCIL_MASK = 54;
	const STENCIL_MASK_SEPARATE = 55;
	const STENCIL_OP = 56;
	const STENCIL_OP_SEPARATE = 57;
	const VERTEX_ATTRIB1F = 58;
	const VERTEX_ATTRIB2F = 59;
	const VERTEX_ATTRIB3F = 60;
	const VERTEX_ATTRIB4F = 61;
	const DRAW_ARRAYS = 62;
	const DRAW_ELEMENTS = 63;
	const BIND_VERTEX_ARRAY = 64;
	const DRAW_ARRAYS_INSTANCED = 65;
	const DRAW_ELEMENTS_INSTANCED = 66;
	const DRAW_RANGE_ELEMENTS = 67;
	const VERTEX_ATTRIB_DIVISOR = 68;
	const VERTEX_ATTRIB_I_POINTER = 69;
	const VERTEX_ATTRIB_I4I = 70;
	const VERTEX_ATTRIB_I4UI = 71;
	const UNIFORM1UI = 72;
	const UNIFORM2UI = 73;
	const UNIFORM3UI = 74;
	const UNIFORM4UI = 75;
	const UNIFORM1UIV = 76;
	const UNIFORM2UIV = 77;
	const UNIFORM3UIV = 78;
	const UNIFORM4UIV = 79;
	const UNIFORM_MATRIX2X3FV = 80;
	const UNIFORM_MATRIX2X4FV = 81;
	const UNIFORM_MATRIX3X2FV = 82;
	const UNIFORM_MATRIX3X4FV = 83;
	const UNIFORM_MATRIX4X2FV = 84;
	const UNIFORM_MATRIX4X3FV = 85;
	const BIND_BUFFER_BASE = 86;
	const BIND_BUFFER_RANGE = 87;
	const BIND_SAMPLER = 88;
	const DRAW_BUFFERS = 89;
	const READ_BUFFER = 90;
	const CLEAR_BUFFERFV = 91;
	const CLEAR_BUFFERIV = 92;
	const CLEAR_BUFFERUIV = 93;
	const CLEAR_BUFFERFI = 94;

	const MAX_ARRAY = 4096;

	const { WebGLRenderingContext, WebGL2RenderingContext, WebGLBuffer, WebGLFramebuffer, WebGLProgram, WebGLRenderbuffer, WebGLSampler, WebGLTexture, WebGLUniformLocation, WebGLVertexArrayObject } = exports;

	const RECORDER = Symbol('recorder');
	const ID = Symbol('id');

	let recordByDefault = true;
	let scheduled = false;
	const atEndOfTask = typeof queueMicrotask === 'function' ? queueMicrotask : (callback) => void Promise.resolve().then(callback);

	function endOfTask() {
		scheduled = false;
		runRecorded();
	}

	function attach(gl, record) {
		if (!(gl instanceof WebGLRenderingContext || gl instanceof WebGL2RenderingContext)) {
			return null;
		}
		let recorder = null;
		if (record) {
			const w = gl.__attachCommands();
			if (w) {
				recorder = { w, f: new Float32Array(w.buffer), v2: gl instanceof WebGL2RenderingContext };
			}
		}
		gl[RECORDER] = recorder;
		return recorder;
	}

	/** -1 for a wrong type, which native throws on. */
	function idOf(value, type) {
		if (value === null || value === undefined) {
			return 0;
		}
		if (!(value instanceof type)) {
			return -1;
		}
		let id = value[ID];
		if (id === undefined) {
			id = value[ID] = value.__id;
		}
		return id;
	}

	function isList(value) {
		return typeof value === 'object' && value !== null && typeof value.length === 'number' && value.length <= MAX_ARRAY;
	}

	function isWord(value) {
		return value >>> 0 === value;
	}

	function begin(r, count) {
		let at = r.w[0] + 1;
		if (at + count > r.w.length) {
			runRecorded();
			at = 1;
		}
		if (!scheduled) {
			scheduled = true;
			atEndOfTask(endOfTask);
		}
		return at;
	}

	function u1(r, op, a) {
		const at = begin(r, 2);
		const w = r.w;
		w[at] = op;
		w[at + 1] = a;
		w[0] = at + 1;
	}

	function u2(r, op, a, b) {
		const at = begin(r, 3);
		const w = r.w;
		w[at] = op;
		w[at + 1] = a;
		w[at + 2] = b;
		w[0] = at + 2;
	}

	function u3(r, op, a, b, c) {
		const at = begin(r, 4);
		const w = r.w;
		w[at] = op;
		w[at + 1] = a;
		w[at + 2] = b;
		w[at + 3] = c;
		w[0] = at + 3;
	}

	function u4(r, op, a, b, c, d) {
		const at = begin(r, 5);
		const w = r.w;
		w[at] = op;
		w[at + 1] = a;
		w[at + 2] = b;
		w[at + 3] = c;
		w[at + 4] = d;
		w[0] = at + 4;
	}

	function u5(r, op, a, b, c, d, e) {
		const at = begin(r, 6);
		const w = r.w;
		w[at] = op;
		w[at + 1] = a;
		w[at + 2] = b;
		w[at + 3] = c;
		w[at + 4] = d;
		w[at + 5] = e;
		w[0] = at + 5;
	}

	function u6(r, op, a, b, c, d, e, f) {
		const at = begin(r, 7);
		const w = r.w;
		w[at] = op;
		w[at + 1] = a;
		w[at + 2] = b;
		w[at + 3] = c;
		w[at + 4] = d;
		w[at + 5] = e;
		w[at + 6] = f;
		w[0] = at + 6;
	}

	function f1(r, op, a) {
		const at = begin(r, 2);
		r.w[at] = op;
		r.f[at + 1] = a;
		r.w[0] = at + 1;
	}

	function f2(r, op, a, b) {
		const at = begin(r, 3);
		const f = r.f;
		r.w[at] = op;
		f[at + 1] = a;
		f[at + 2] = b;
		r.w[0] = at + 2;
	}

	function f4(r, op, a, b, c, d) {
		const at = begin(r, 5);
		const f = r.f;
		r.w[at] = op;
		f[at + 1] = a;
		f[at + 2] = b;
		f[at + 3] = c;
		f[at + 4] = d;
		r.w[0] = at + 4;
	}

	function if1(r, op, i, a) {
		const at = begin(r, 3);
		const w = r.w;
		w[at] = op;
		w[at + 1] = i;
		r.f[at + 2] = a;
		w[0] = at + 2;
	}

	function if2(r, op, i, a, b) {
		const at = begin(r, 4);
		const w = r.w;
		const f = r.f;
		w[at] = op;
		w[at + 1] = i;
		f[at + 2] = a;
		f[at + 3] = b;
		w[0] = at + 3;
	}

	function if3(r, op, i, a, b, c) {
		const at = begin(r, 5);
		const w = r.w;
		const f = r.f;
		w[at] = op;
		w[at + 1] = i;
		f[at + 2] = a;
		f[at + 3] = b;
		f[at + 4] = c;
		w[0] = at + 4;
	}

	function if4(r, op, i, a, b, c, d) {
		const at = begin(r, 6);
		const w = r.w;
		const f = r.f;
		w[at] = op;
		w[at + 1] = i;
		f[at + 2] = a;
		f[at + 3] = b;
		f[at + 4] = c;
		f[at + 5] = d;
		w[0] = at + 5;
	}

	/** Where the last `span` starts. */
	let from = 0;

	/** How many elements to record from `from`, or -1 to leave the call to native. Only WebGL 2 takes srcOffset and srcLength. */
	function span(values, srcOffset, srcLength, v2) {
		if (typeof values !== 'object' || values === null) return -1;
		const length = values.length;
		if (typeof length !== 'number') return -1;
		from = 0;
		let count = length;
		if (v2 && (srcOffset !== undefined || srcLength !== undefined)) {
			const offset = srcOffset >>> 0;
			const n = srcLength >>> 0;
			if (offset > length || n > length - offset) return -1;
			from = offset;
			count = n === 0 ? length - offset : n;
		}
		return count <= MAX_ARRAY ? count : -1;
	}

	function copy(target, at, values, count) {
		if (from === 0 && count === values.length) {
			target.set(values, at);
		} else {
			for (let i = 0; i < count; i++) target[at + i] = values[from + i];
		}
	}

	function floats1(r, op, a, values, length) {
		const at = begin(r, 3 + length);
		const w = r.w;
		w[at] = op;
		w[at + 1] = a;
		w[at + 2] = length;
		copy(r.f, at + 3, values, length);
		w[0] = at + 2 + length;
	}

	function floats2(r, op, a, b, values, length) {
		const at = begin(r, 4 + length);
		const w = r.w;
		w[at] = op;
		w[at + 1] = a;
		w[at + 2] = b;
		w[at + 3] = length;
		copy(r.f, at + 4, values, length);
		w[0] = at + 3 + length;
	}

	function words1(r, op, a, values, length) {
		const at = begin(r, 3 + length);
		const w = r.w;
		w[at] = op;
		w[at + 1] = a;
		w[at + 2] = length;
		copy(w, at + 3, values, length);
		w[0] = at + 2 + length;
	}

	function words2(r, op, a, b, values, length) {
		const at = begin(r, 4 + length);
		const w = r.w;
		w[at] = op;
		w[at + 1] = a;
		w[at + 2] = b;
		w[at + 3] = length;
		copy(w, at + 4, values, length);
		w[0] = at + 3 + length;
	}

	function words0(r, op, values) {
		const length = values.length;
		const at = begin(r, 2 + length);
		const w = r.w;
		w[at] = op;
		w[at + 1] = length;
		w.set(values, at + 2);
		w[0] = at + 1 + length;
	}

	// Receivers of the other version go to native, which throws.
	const WEBGL = {
		activeTexture: (native, v2) =>
			function activeTexture(texture) {
				let r = this[RECORDER];
				if (r === undefined) r = attach(this, recordByDefault);
				if (r === null || r.v2 !== v2) return native.call(this, texture);
				u1(r, ACTIVE_TEXTURE, texture);
			},
		blendEquation: (native, v2) =>
			function blendEquation(mode) {
				let r = this[RECORDER];
				if (r === undefined) r = attach(this, recordByDefault);
				if (r === null || r.v2 !== v2) return native.call(this, mode);
				u1(r, BLEND_EQUATION, mode);
			},
		blendEquationSeparate: (native, v2) =>
			function blendEquationSeparate(modeRGB, modeAlpha) {
				let r = this[RECORDER];
				if (r === undefined) r = attach(this, recordByDefault);
				if (r === null || r.v2 !== v2) return native.call(this, modeRGB, modeAlpha);
				u2(r, BLEND_EQUATION_SEPARATE, modeRGB, modeAlpha);
			},
		blendFunc: (native, v2) =>
			function blendFunc(sfactor, dfactor) {
				let r = this[RECORDER];
				if (r === undefined) r = attach(this, recordByDefault);
				if (r === null || r.v2 !== v2) return native.call(this, sfactor, dfactor);
				u2(r, BLEND_FUNC, sfactor, dfactor);
			},
		blendFuncSeparate: (native, v2) =>
			function blendFuncSeparate(srcRGB, dstRGB, srcAlpha, dstAlpha) {
				let r = this[RECORDER];
				if (r === undefined) r = attach(this, recordByDefault);
				if (r === null || r.v2 !== v2) return native.call(this, srcRGB, dstRGB, srcAlpha, dstAlpha);
				u4(r, BLEND_FUNC_SEPARATE, srcRGB, dstRGB, srcAlpha, dstAlpha);
			},
		clear: (native, v2) =>
			function clear(mask) {
				let r = this[RECORDER];
				if (r === undefined) r = attach(this, recordByDefault);
				if (r === null || r.v2 !== v2) return native.call(this, mask);
				u1(r, CLEAR, mask);
			},
		clearStencil: (native, v2) =>
			function clearStencil(s) {
				let r = this[RECORDER];
				if (r === undefined) r = attach(this, recordByDefault);
				if (r === null || r.v2 !== v2) return native.call(this, s);
				u1(r, CLEAR_STENCIL, s);
			},
		cullFace: (native, v2) =>
			function cullFace(mode) {
				let r = this[RECORDER];
				if (r === undefined) r = attach(this, recordByDefault);
				if (r === null || r.v2 !== v2) return native.call(this, mode);
				u1(r, CULL_FACE, mode);
			},
		depthFunc: (native, v2) =>
			function depthFunc(func) {
				let r = this[RECORDER];
				if (r === undefined) r = attach(this, recordByDefault);
				if (r === null || r.v2 !== v2) return native.call(this, func);
				u1(r, DEPTH_FUNC, func);
			},
		disable: (native, v2) =>
			function disable(cap) {
				let r = this[RECORDER];
				if (r === undefined) r = attach(this, recordByDefault);
				if (r === null || r.v2 !== v2) return native.call(this, cap);
				u1(r, DISABLE, cap);
			},
		disableVertexAttribArray: (native, v2) =>
			function disableVertexAttribArray(index) {
				let r = this[RECORDER];
				if (r === undefined) r = attach(this, recordByDefault);
				if (r === null || r.v2 !== v2) return native.call(this, index);
				u1(r, DISABLE_VERTEX_ATTRIB_ARRAY, index);
			},
		drawArrays: (native, v2) =>
			function drawArrays(mode, first, count) {
				let r = this[RECORDER];
				if (r === undefined) r = attach(this, recordByDefault);
				if (r === null || r.v2 !== v2) return native.call(this, mode, first, count);
				u3(r, DRAW_ARRAYS, mode, first, count);
			},
		enable: (native, v2) =>
			function enable(cap) {
				let r = this[RECORDER];
				if (r === undefined) r = attach(this, recordByDefault);
				if (r === null || r.v2 !== v2) return native.call(this, cap);
				u1(r, ENABLE, cap);
			},
		enableVertexAttribArray: (native, v2) =>
			function enableVertexAttribArray(index) {
				let r = this[RECORDER];
				if (r === undefined) r = attach(this, recordByDefault);
				if (r === null || r.v2 !== v2) return native.call(this, index);
				u1(r, ENABLE_VERTEX_ATTRIB_ARRAY, index);
			},
		frontFace: (native, v2) =>
			function frontFace(mode) {
				let r = this[RECORDER];
				if (r === undefined) r = attach(this, recordByDefault);
				if (r === null || r.v2 !== v2) return native.call(this, mode);
				u1(r, FRONT_FACE, mode);
			},
		hint: (native, v2) =>
			function hint(target, mode) {
				let r = this[RECORDER];
				if (r === undefined) r = attach(this, recordByDefault);
				if (r === null || r.v2 !== v2) return native.call(this, target, mode);
				u2(r, HINT, target, mode);
			},
		scissor: (native, v2) =>
			function scissor(x, y, width, height) {
				let r = this[RECORDER];
				if (r === undefined) r = attach(this, recordByDefault);
				if (r === null || r.v2 !== v2) return native.call(this, x, y, width, height);
				u4(r, SCISSOR, x, y, width, height);
			},
		stencilFunc: (native, v2) =>
			function stencilFunc(func, ref, mask) {
				let r = this[RECORDER];
				if (r === undefined) r = attach(this, recordByDefault);
				if (r === null || r.v2 !== v2) return native.call(this, func, ref, mask);
				u3(r, STENCIL_FUNC, func, ref, mask);
			},
		stencilFuncSeparate: (native, v2) =>
			function stencilFuncSeparate(face, func, ref, mask) {
				let r = this[RECORDER];
				if (r === undefined) r = attach(this, recordByDefault);
				if (r === null || r.v2 !== v2) return native.call(this, face, func, ref, mask);
				u4(r, STENCIL_FUNC_SEPARATE, face, func, ref, mask);
			},
		stencilMask: (native, v2) =>
			function stencilMask(mask) {
				let r = this[RECORDER];
				if (r === undefined) r = attach(this, recordByDefault);
				if (r === null || r.v2 !== v2) return native.call(this, mask);
				u1(r, STENCIL_MASK, mask);
			},
		stencilMaskSeparate: (native, v2) =>
			function stencilMaskSeparate(face, mask) {
				let r = this[RECORDER];
				if (r === undefined) r = attach(this, recordByDefault);
				if (r === null || r.v2 !== v2) return native.call(this, face, mask);
				u2(r, STENCIL_MASK_SEPARATE, face, mask);
			},
		stencilOp: (native, v2) =>
			function stencilOp(fail, zfail, zpass) {
				let r = this[RECORDER];
				if (r === undefined) r = attach(this, recordByDefault);
				if (r === null || r.v2 !== v2) return native.call(this, fail, zfail, zpass);
				u3(r, STENCIL_OP, fail, zfail, zpass);
			},
		stencilOpSeparate: (native, v2) =>
			function stencilOpSeparate(face, fail, zfail, zpass) {
				let r = this[RECORDER];
				if (r === undefined) r = attach(this, recordByDefault);
				if (r === null || r.v2 !== v2) return native.call(this, face, fail, zfail, zpass);
				u4(r, STENCIL_OP_SEPARATE, face, fail, zfail, zpass);
			},
		viewport: (native, v2) =>
			function viewport(x, y, width, height) {
				let r = this[RECORDER];
				if (r === undefined) r = attach(this, recordByDefault);
				if (r === null || r.v2 !== v2) return native.call(this, x, y, width, height);
				u4(r, VIEWPORT, x, y, width, height);
			},
		colorMask: (native, v2) =>
			function colorMask(red, green, blue, alpha) {
				let r = this[RECORDER];
				if (r === undefined) r = attach(this, recordByDefault);
				if (r === null || r.v2 !== v2) return native.call(this, red, green, blue, alpha);
				u4(r, COLOR_MASK, red ? 1 : 0, green ? 1 : 0, blue ? 1 : 0, alpha ? 1 : 0);
			},
		depthMask: (native, v2) =>
			function depthMask(flag) {
				let r = this[RECORDER];
				if (r === undefined) r = attach(this, recordByDefault);
				if (r === null || r.v2 !== v2) return native.call(this, flag);
				u1(r, DEPTH_MASK, flag ? 1 : 0);
			},
		blendColor: (native, v2) =>
			function blendColor(red, green, blue, alpha) {
				let r = this[RECORDER];
				if (r === undefined) r = attach(this, recordByDefault);
				if (r === null || r.v2 !== v2) return native.call(this, red, green, blue, alpha);
				f4(r, BLEND_COLOR, red, green, blue, alpha);
			},
		clearColor: (native, v2) =>
			function clearColor(red, green, blue, alpha) {
				let r = this[RECORDER];
				if (r === undefined) r = attach(this, recordByDefault);
				if (r === null || r.v2 !== v2) return native.call(this, red, green, blue, alpha);
				f4(r, CLEAR_COLOR, red, green, blue, alpha);
			},
		clearDepth: (native, v2) =>
			function clearDepth(depth) {
				let r = this[RECORDER];
				if (r === undefined) r = attach(this, recordByDefault);
				if (r === null || r.v2 !== v2) return native.call(this, depth);
				f1(r, CLEAR_DEPTH, depth);
			},
		depthRange: (native, v2) =>
			function depthRange(zNear, zFar) {
				let r = this[RECORDER];
				if (r === undefined) r = attach(this, recordByDefault);
				if (r === null || r.v2 !== v2) return native.call(this, zNear, zFar);
				f2(r, DEPTH_RANGE, zNear, zFar);
			},
		lineWidth: (native, v2) =>
			function lineWidth(width) {
				let r = this[RECORDER];
				if (r === undefined) r = attach(this, recordByDefault);
				if (r === null || r.v2 !== v2) return native.call(this, width);
				f1(r, LINE_WIDTH, width);
			},
		polygonOffset: (native, v2) =>
			function polygonOffset(factor, units) {
				let r = this[RECORDER];
				if (r === undefined) r = attach(this, recordByDefault);
				if (r === null || r.v2 !== v2) return native.call(this, factor, units);
				f2(r, POLYGON_OFFSET, factor, units);
			},
		vertexAttrib1f: (native, v2) =>
			function vertexAttrib1f(index, x) {
				let r = this[RECORDER];
				if (r === undefined) r = attach(this, recordByDefault);
				if (r === null || r.v2 !== v2) return native.call(this, index, x);
				if1(r, VERTEX_ATTRIB1F, index, x);
			},
		vertexAttrib1fv: (native, v2) =>
			function vertexAttrib1fv(index, values) {
				let r = this[RECORDER];
				if (r === undefined) r = attach(this, recordByDefault);
				if (r === null || r.v2 !== v2 || !isList(values) || values.length < 1) return native.call(this, index, values);
				if1(r, VERTEX_ATTRIB1F, index, values[0]);
			},
		vertexAttrib2f: (native, v2) =>
			function vertexAttrib2f(index, x, y) {
				let r = this[RECORDER];
				if (r === undefined) r = attach(this, recordByDefault);
				if (r === null || r.v2 !== v2) return native.call(this, index, x, y);
				if2(r, VERTEX_ATTRIB2F, index, x, y);
			},
		vertexAttrib2fv: (native, v2) =>
			function vertexAttrib2fv(index, values) {
				let r = this[RECORDER];
				if (r === undefined) r = attach(this, recordByDefault);
				if (r === null || r.v2 !== v2 || !isList(values) || values.length < 2) return native.call(this, index, values);
				if2(r, VERTEX_ATTRIB2F, index, values[0], values[1]);
			},
		vertexAttrib3f: (native, v2) =>
			function vertexAttrib3f(index, x, y, z) {
				let r = this[RECORDER];
				if (r === undefined) r = attach(this, recordByDefault);
				if (r === null || r.v2 !== v2) return native.call(this, index, x, y, z);
				if3(r, VERTEX_ATTRIB3F, index, x, y, z);
			},
		vertexAttrib3fv: (native, v2) =>
			function vertexAttrib3fv(index, values) {
				let r = this[RECORDER];
				if (r === undefined) r = attach(this, recordByDefault);
				if (r === null || r.v2 !== v2 || !isList(values) || values.length < 3) return native.call(this, index, values);
				if3(r, VERTEX_ATTRIB3F, index, values[0], values[1], values[2]);
			},
		vertexAttrib4f: (native, v2) =>
			function vertexAttrib4f(index, x, y, z, w) {
				let r = this[RECORDER];
				if (r === undefined) r = attach(this, recordByDefault);
				if (r === null || r.v2 !== v2) return native.call(this, index, x, y, z, w);
				if4(r, VERTEX_ATTRIB4F, index, x, y, z, w);
			},
		vertexAttrib4fv: (native, v2) =>
			function vertexAttrib4fv(index, values) {
				let r = this[RECORDER];
				if (r === undefined) r = attach(this, recordByDefault);
				if (r === null || r.v2 !== v2 || !isList(values) || values.length < 4) return native.call(this, index, values);
				if4(r, VERTEX_ATTRIB4F, index, values[0], values[1], values[2], values[3]);
			},
		sampleCoverage: (native, v2) =>
			function sampleCoverage(value, invert) {
				let r = this[RECORDER];
				if (r === undefined) r = attach(this, recordByDefault);
				if (r === null || r.v2 !== v2) return native.call(this, value, invert);
				const at = begin(r, 3);
				r.w[at] = SAMPLE_COVERAGE;
				r.f[at + 1] = value;
				r.w[at + 2] = invert ? 1 : 0;
				r.w[0] = at + 2;
			},
		drawElements: (native, v2) =>
			function drawElements(mode, count, type, offset) {
				let r = this[RECORDER];
				if (r === undefined) r = attach(this, recordByDefault);
				if (r === null || r.v2 !== v2 || !isWord(offset)) return native.call(this, mode, count, type, offset);
				u4(r, DRAW_ELEMENTS, mode, count, type, offset);
			},
		vertexAttribPointer: (native, v2) =>
			function vertexAttribPointer(index, size, type, normalized, stride, offset) {
				let r = this[RECORDER];
				if (r === undefined) r = attach(this, recordByDefault);
				if (r === null || r.v2 !== v2 || !isWord(offset)) return native.call(this, index, size, type, normalized, stride, offset);
				u6(r, VERTEX_ATTRIB_POINTER, index, size, type, normalized ? 1 : 0, stride, offset);
			},
		bindBuffer: (native, v2) =>
			function bindBuffer(target, buffer) {
				let r = this[RECORDER];
				if (r === undefined) r = attach(this, recordByDefault);
				const id = idOf(buffer, WebGLBuffer);
				if (r === null || r.v2 !== v2 || id < 0) return native.call(this, target, buffer);
				u2(r, BIND_BUFFER, target, id);
			},
		bindFramebuffer: (native, v2) =>
			function bindFramebuffer(target, framebuffer) {
				let r = this[RECORDER];
				if (r === undefined) r = attach(this, recordByDefault);
				const id = idOf(framebuffer, WebGLFramebuffer);
				if (r === null || r.v2 !== v2 || id < 0) return native.call(this, target, framebuffer);
				u2(r, BIND_FRAMEBUFFER, target, id);
			},
		bindRenderbuffer: (native, v2) =>
			function bindRenderbuffer(target, renderbuffer) {
				let r = this[RECORDER];
				if (r === undefined) r = attach(this, recordByDefault);
				const id = idOf(renderbuffer, WebGLRenderbuffer);
				if (r === null || r.v2 !== v2 || id < 0) return native.call(this, target, renderbuffer);
				u2(r, BIND_RENDERBUFFER, target, id);
			},
		bindTexture: (native, v2) =>
			function bindTexture(target, texture) {
				let r = this[RECORDER];
				if (r === undefined) r = attach(this, recordByDefault);
				const id = idOf(texture, WebGLTexture);
				if (r === null || r.v2 !== v2 || id < 0) return native.call(this, target, texture);
				u2(r, BIND_TEXTURE, target, id);
			},
		useProgram: (native, v2) =>
			function useProgram(program) {
				let r = this[RECORDER];
				if (r === undefined) r = attach(this, recordByDefault);
				const id = idOf(program, WebGLProgram);
				if (r === null || r.v2 !== v2 || id < 0) return native.call(this, program);
				u1(r, USE_PROGRAM, id);
			},
		uniform1f: (native, v2) =>
			function uniform1f(location, x) {
				let r = this[RECORDER];
				if (r === undefined) r = attach(this, recordByDefault);
				if (r === null || r.v2 !== v2) return native.call(this, location, x);
				if (location === null || location === undefined) return;
				const id = idOf(location, WebGLUniformLocation);
				if (id < 0) return native.call(this, location, x);
				if1(r, UNIFORM1F, id, x);
			},
		uniform1i: (native, v2) =>
			function uniform1i(location, x) {
				let r = this[RECORDER];
				if (r === undefined) r = attach(this, recordByDefault);
				if (r === null || r.v2 !== v2) return native.call(this, location, x);
				if (location === null || location === undefined) return;
				const id = idOf(location, WebGLUniformLocation);
				if (id < 0) return native.call(this, location, x);
				u2(r, UNIFORM1I, id, x);
			},
		uniform1fv: (native, v2) =>
			function uniform1fv(location, values, srcOffset, srcLength) {
				let r = this[RECORDER];
				if (r === undefined) r = attach(this, recordByDefault);
				if (r === null || r.v2 !== v2) return native.apply(this, arguments);
				if (location === null || location === undefined) return;
				const id = idOf(location, WebGLUniformLocation);
				const count = span(values, srcOffset, srcLength, v2);
				if (id < 0 || count < 0) return native.apply(this, arguments);
				floats1(r, UNIFORM1FV, id, values, count);
			},
		uniform1iv: (native, v2) =>
			function uniform1iv(location, values, srcOffset, srcLength) {
				let r = this[RECORDER];
				if (r === undefined) r = attach(this, recordByDefault);
				if (r === null || r.v2 !== v2) return native.apply(this, arguments);
				if (location === null || location === undefined) return;
				const id = idOf(location, WebGLUniformLocation);
				const count = span(values, srcOffset, srcLength, v2);
				if (id < 0 || count < 0) return native.apply(this, arguments);
				words1(r, UNIFORM1IV, id, values, count);
			},
		uniform2f: (native, v2) =>
			function uniform2f(location, x, y) {
				let r = this[RECORDER];
				if (r === undefined) r = attach(this, recordByDefault);
				if (r === null || r.v2 !== v2) return native.call(this, location, x, y);
				if (location === null || location === undefined) return;
				const id = idOf(location, WebGLUniformLocation);
				if (id < 0) return native.call(this, location, x, y);
				if2(r, UNIFORM2F, id, x, y);
			},
		uniform2i: (native, v2) =>
			function uniform2i(location, x, y) {
				let r = this[RECORDER];
				if (r === undefined) r = attach(this, recordByDefault);
				if (r === null || r.v2 !== v2) return native.call(this, location, x, y);
				if (location === null || location === undefined) return;
				const id = idOf(location, WebGLUniformLocation);
				if (id < 0) return native.call(this, location, x, y);
				u3(r, UNIFORM2I, id, x, y);
			},
		uniform2fv: (native, v2) =>
			function uniform2fv(location, values, srcOffset, srcLength) {
				let r = this[RECORDER];
				if (r === undefined) r = attach(this, recordByDefault);
				if (r === null || r.v2 !== v2) return native.apply(this, arguments);
				if (location === null || location === undefined) return;
				const id = idOf(location, WebGLUniformLocation);
				const count = span(values, srcOffset, srcLength, v2);
				if (id < 0 || count < 0) return native.apply(this, arguments);
				floats1(r, UNIFORM2FV, id, values, count);
			},
		uniform2iv: (native, v2) =>
			function uniform2iv(location, values, srcOffset, srcLength) {
				let r = this[RECORDER];
				if (r === undefined) r = attach(this, recordByDefault);
				if (r === null || r.v2 !== v2) return native.apply(this, arguments);
				if (location === null || location === undefined) return;
				const id = idOf(location, WebGLUniformLocation);
				const count = span(values, srcOffset, srcLength, v2);
				if (id < 0 || count < 0) return native.apply(this, arguments);
				words1(r, UNIFORM2IV, id, values, count);
			},
		uniform3f: (native, v2) =>
			function uniform3f(location, x, y, z) {
				let r = this[RECORDER];
				if (r === undefined) r = attach(this, recordByDefault);
				if (r === null || r.v2 !== v2) return native.call(this, location, x, y, z);
				if (location === null || location === undefined) return;
				const id = idOf(location, WebGLUniformLocation);
				if (id < 0) return native.call(this, location, x, y, z);
				if3(r, UNIFORM3F, id, x, y, z);
			},
		uniform3i: (native, v2) =>
			function uniform3i(location, x, y, z) {
				let r = this[RECORDER];
				if (r === undefined) r = attach(this, recordByDefault);
				if (r === null || r.v2 !== v2) return native.call(this, location, x, y, z);
				if (location === null || location === undefined) return;
				const id = idOf(location, WebGLUniformLocation);
				if (id < 0) return native.call(this, location, x, y, z);
				u4(r, UNIFORM3I, id, x, y, z);
			},
		uniform3fv: (native, v2) =>
			function uniform3fv(location, values, srcOffset, srcLength) {
				let r = this[RECORDER];
				if (r === undefined) r = attach(this, recordByDefault);
				if (r === null || r.v2 !== v2) return native.apply(this, arguments);
				if (location === null || location === undefined) return;
				const id = idOf(location, WebGLUniformLocation);
				const count = span(values, srcOffset, srcLength, v2);
				if (id < 0 || count < 0) return native.apply(this, arguments);
				floats1(r, UNIFORM3FV, id, values, count);
			},
		uniform3iv: (native, v2) =>
			function uniform3iv(location, values, srcOffset, srcLength) {
				let r = this[RECORDER];
				if (r === undefined) r = attach(this, recordByDefault);
				if (r === null || r.v2 !== v2) return native.apply(this, arguments);
				if (location === null || location === undefined) return;
				const id = idOf(location, WebGLUniformLocation);
				const count = span(values, srcOffset, srcLength, v2);
				if (id < 0 || count < 0) return native.apply(this, arguments);
				words1(r, UNIFORM3IV, id, values, count);
			},
		uniform4f: (native, v2) =>
			function uniform4f(location, x, y, z, w) {
				let r = this[RECORDER];
				if (r === undefined) r = attach(this, recordByDefault);
				if (r === null || r.v2 !== v2) return native.call(this, location, x, y, z, w);
				if (location === null || location === undefined) return;
				const id = idOf(location, WebGLUniformLocation);
				if (id < 0) return native.call(this, location, x, y, z, w);
				if4(r, UNIFORM4F, id, x, y, z, w);
			},
		uniform4i: (native, v2) =>
			function uniform4i(location, x, y, z, w) {
				let r = this[RECORDER];
				if (r === undefined) r = attach(this, recordByDefault);
				if (r === null || r.v2 !== v2) return native.call(this, location, x, y, z, w);
				if (location === null || location === undefined) return;
				const id = idOf(location, WebGLUniformLocation);
				if (id < 0) return native.call(this, location, x, y, z, w);
				u5(r, UNIFORM4I, id, x, y, z, w);
			},
		uniform4fv: (native, v2) =>
			function uniform4fv(location, values, srcOffset, srcLength) {
				let r = this[RECORDER];
				if (r === undefined) r = attach(this, recordByDefault);
				if (r === null || r.v2 !== v2) return native.apply(this, arguments);
				if (location === null || location === undefined) return;
				const id = idOf(location, WebGLUniformLocation);
				const count = span(values, srcOffset, srcLength, v2);
				if (id < 0 || count < 0) return native.apply(this, arguments);
				floats1(r, UNIFORM4FV, id, values, count);
			},
		uniform4iv: (native, v2) =>
			function uniform4iv(location, values, srcOffset, srcLength) {
				let r = this[RECORDER];
				if (r === undefined) r = attach(this, recordByDefault);
				if (r === null || r.v2 !== v2) return native.apply(this, arguments);
				if (location === null || location === undefined) return;
				const id = idOf(location, WebGLUniformLocation);
				const count = span(values, srcOffset, srcLength, v2);
				if (id < 0 || count < 0) return native.apply(this, arguments);
				words1(r, UNIFORM4IV, id, values, count);
			},
		uniformMatrix2fv: (native, v2) =>
			function uniformMatrix2fv(location, transpose, values, srcOffset, srcLength) {
				let r = this[RECORDER];
				if (r === undefined) r = attach(this, recordByDefault);
				if (r === null || r.v2 !== v2) return native.apply(this, arguments);
				if (location === null || location === undefined) return;
				const id = idOf(location, WebGLUniformLocation);
				const count = span(values, srcOffset, srcLength, v2);
				if (id < 0 || count < 0) return native.apply(this, arguments);
				floats2(r, UNIFORM_MATRIX2FV, id, transpose ? 1 : 0, values, count);
			},
		uniformMatrix3fv: (native, v2) =>
			function uniformMatrix3fv(location, transpose, values, srcOffset, srcLength) {
				let r = this[RECORDER];
				if (r === undefined) r = attach(this, recordByDefault);
				if (r === null || r.v2 !== v2) return native.apply(this, arguments);
				if (location === null || location === undefined) return;
				const id = idOf(location, WebGLUniformLocation);
				const count = span(values, srcOffset, srcLength, v2);
				if (id < 0 || count < 0) return native.apply(this, arguments);
				floats2(r, UNIFORM_MATRIX3FV, id, transpose ? 1 : 0, values, count);
			},
		uniformMatrix4fv: (native, v2) =>
			function uniformMatrix4fv(location, transpose, values, srcOffset, srcLength) {
				let r = this[RECORDER];
				if (r === undefined) r = attach(this, recordByDefault);
				if (r === null || r.v2 !== v2) return native.apply(this, arguments);
				if (location === null || location === undefined) return;
				const id = idOf(location, WebGLUniformLocation);
				const count = span(values, srcOffset, srcLength, v2);
				if (id < 0 || count < 0) return native.apply(this, arguments);
				floats2(r, UNIFORM_MATRIX4FV, id, transpose ? 1 : 0, values, count);
			},
	};

	const WEBGL2_ONLY = {
		drawArraysInstanced: (native, v2) =>
			function drawArraysInstanced(mode, first, count, instanceCount) {
				let r = this[RECORDER];
				if (r === undefined) r = attach(this, recordByDefault);
				if (r === null || r.v2 !== v2) return native.call(this, mode, first, count, instanceCount);
				u4(r, DRAW_ARRAYS_INSTANCED, mode, first, count, instanceCount);
			},
		readBuffer: (native, v2) =>
			function readBuffer(src) {
				let r = this[RECORDER];
				if (r === undefined) r = attach(this, recordByDefault);
				if (r === null || r.v2 !== v2) return native.call(this, src);
				u1(r, READ_BUFFER, src);
			},
		vertexAttribDivisor: (native, v2) =>
			function vertexAttribDivisor(index, divisor) {
				let r = this[RECORDER];
				if (r === undefined) r = attach(this, recordByDefault);
				if (r === null || r.v2 !== v2) return native.call(this, index, divisor);
				u2(r, VERTEX_ATTRIB_DIVISOR, index, divisor);
			},
		vertexAttribI4i: (native, v2) =>
			function vertexAttribI4i(index, x, y, z, w) {
				let r = this[RECORDER];
				if (r === undefined) r = attach(this, recordByDefault);
				if (r === null || r.v2 !== v2) return native.call(this, index, x, y, z, w);
				u5(r, VERTEX_ATTRIB_I4I, index, x, y, z, w);
			},
		vertexAttribI4ui: (native, v2) =>
			function vertexAttribI4ui(index, x, y, z, w) {
				let r = this[RECORDER];
				if (r === undefined) r = attach(this, recordByDefault);
				if (r === null || r.v2 !== v2) return native.call(this, index, x, y, z, w);
				u5(r, VERTEX_ATTRIB_I4UI, index, x, y, z, w);
			},
		vertexAttribI4iv: (native, v2) =>
			function vertexAttribI4iv(index, values) {
				let r = this[RECORDER];
				if (r === undefined) r = attach(this, recordByDefault);
				if (r === null || r.v2 !== v2 || !isList(values) || values.length < 4) return native.call(this, index, values);
				u5(r, VERTEX_ATTRIB_I4I, index, values[0], values[1], values[2], values[3]);
			},
		vertexAttribI4uiv: (native, v2) =>
			function vertexAttribI4uiv(index, values) {
				let r = this[RECORDER];
				if (r === undefined) r = attach(this, recordByDefault);
				if (r === null || r.v2 !== v2 || !isList(values) || values.length < 4) return native.call(this, index, values);
				u5(r, VERTEX_ATTRIB_I4UI, index, values[0], values[1], values[2], values[3]);
			},
		clearBufferfi: (native, v2) =>
			function clearBufferfi(buffer, drawbuffer, depth, stencil) {
				let r = this[RECORDER];
				if (r === undefined) r = attach(this, recordByDefault);
				if (r === null || r.v2 !== v2) return native.call(this, buffer, drawbuffer, depth, stencil);
				const at = begin(r, 5);
				const w = r.w;
				w[at] = CLEAR_BUFFERFI;
				w[at + 1] = buffer;
				w[at + 2] = drawbuffer;
				r.f[at + 3] = depth;
				w[at + 4] = stencil;
				w[0] = at + 4;
			},
		drawElementsInstanced: (native, v2) =>
			function drawElementsInstanced(mode, count, type, offset, instanceCount) {
				let r = this[RECORDER];
				if (r === undefined) r = attach(this, recordByDefault);
				if (r === null || r.v2 !== v2 || !isWord(offset)) return native.call(this, mode, count, type, offset, instanceCount);
				u5(r, DRAW_ELEMENTS_INSTANCED, mode, count, type, offset, instanceCount);
			},
		drawRangeElements: (native, v2) =>
			function drawRangeElements(mode, start, end, count, type, offset) {
				let r = this[RECORDER];
				if (r === undefined) r = attach(this, recordByDefault);
				if (r === null || r.v2 !== v2 || !isWord(offset)) return native.call(this, mode, start, end, count, type, offset);
				u6(r, DRAW_RANGE_ELEMENTS, mode, start, end, count, type, offset);
			},
		vertexAttribIPointer: (native, v2) =>
			function vertexAttribIPointer(index, size, type, stride, offset) {
				let r = this[RECORDER];
				if (r === undefined) r = attach(this, recordByDefault);
				if (r === null || r.v2 !== v2 || !isWord(offset)) return native.call(this, index, size, type, stride, offset);
				u5(r, VERTEX_ATTRIB_I_POINTER, index, size, type, stride, offset);
			},
		bindVertexArray: (native, v2) =>
			function bindVertexArray(vertexArray) {
				let r = this[RECORDER];
				if (r === undefined) r = attach(this, recordByDefault);
				const id = idOf(vertexArray, WebGLVertexArrayObject);
				if (r === null || r.v2 !== v2 || id < 0) return native.call(this, vertexArray);
				u1(r, BIND_VERTEX_ARRAY, id);
			},
		bindSampler: (native, v2) =>
			function bindSampler(unit, sampler) {
				let r = this[RECORDER];
				if (r === undefined) r = attach(this, recordByDefault);
				const id = idOf(sampler, WebGLSampler);
				if (r === null || r.v2 !== v2 || id < 0) return native.call(this, unit, sampler);
				u2(r, BIND_SAMPLER, unit, id);
			},
		bindBufferBase: (native, v2) =>
			function bindBufferBase(target, index, buffer) {
				let r = this[RECORDER];
				if (r === undefined) r = attach(this, recordByDefault);
				const id = idOf(buffer, WebGLBuffer);
				if (r === null || r.v2 !== v2 || id < 0) return native.call(this, target, index, buffer);
				u3(r, BIND_BUFFER_BASE, target, index, id);
			},
		bindBufferRange: (native, v2) =>
			function bindBufferRange(target, index, buffer, offset, size) {
				let r = this[RECORDER];
				if (r === undefined) r = attach(this, recordByDefault);
				const id = idOf(buffer, WebGLBuffer);
				if (r === null || r.v2 !== v2 || id < 0 || !isWord(offset) || !isWord(size)) return native.call(this, target, index, buffer, offset, size);
				u5(r, BIND_BUFFER_RANGE, target, index, id, offset, size);
			},
		uniform1ui: (native, v2) =>
			function uniform1ui(location, x) {
				let r = this[RECORDER];
				if (r === undefined) r = attach(this, recordByDefault);
				if (r === null || r.v2 !== v2) return native.call(this, location, x);
				if (location === null || location === undefined) return;
				const id = idOf(location, WebGLUniformLocation);
				if (id < 0) return native.call(this, location, x);
				u2(r, UNIFORM1UI, id, x);
			},
		uniform1uiv: (native, v2) =>
			function uniform1uiv(location, values, srcOffset, srcLength) {
				let r = this[RECORDER];
				if (r === undefined) r = attach(this, recordByDefault);
				if (r === null || r.v2 !== v2) return native.apply(this, arguments);
				if (location === null || location === undefined) return;
				const id = idOf(location, WebGLUniformLocation);
				const count = span(values, srcOffset, srcLength, v2);
				if (id < 0 || count < 0) return native.apply(this, arguments);
				words1(r, UNIFORM1UIV, id, values, count);
			},
		uniform2ui: (native, v2) =>
			function uniform2ui(location, x, y) {
				let r = this[RECORDER];
				if (r === undefined) r = attach(this, recordByDefault);
				if (r === null || r.v2 !== v2) return native.call(this, location, x, y);
				if (location === null || location === undefined) return;
				const id = idOf(location, WebGLUniformLocation);
				if (id < 0) return native.call(this, location, x, y);
				u3(r, UNIFORM2UI, id, x, y);
			},
		uniform2uiv: (native, v2) =>
			function uniform2uiv(location, values, srcOffset, srcLength) {
				let r = this[RECORDER];
				if (r === undefined) r = attach(this, recordByDefault);
				if (r === null || r.v2 !== v2) return native.apply(this, arguments);
				if (location === null || location === undefined) return;
				const id = idOf(location, WebGLUniformLocation);
				const count = span(values, srcOffset, srcLength, v2);
				if (id < 0 || count < 0) return native.apply(this, arguments);
				words1(r, UNIFORM2UIV, id, values, count);
			},
		uniform3ui: (native, v2) =>
			function uniform3ui(location, x, y, z) {
				let r = this[RECORDER];
				if (r === undefined) r = attach(this, recordByDefault);
				if (r === null || r.v2 !== v2) return native.call(this, location, x, y, z);
				if (location === null || location === undefined) return;
				const id = idOf(location, WebGLUniformLocation);
				if (id < 0) return native.call(this, location, x, y, z);
				u4(r, UNIFORM3UI, id, x, y, z);
			},
		uniform3uiv: (native, v2) =>
			function uniform3uiv(location, values, srcOffset, srcLength) {
				let r = this[RECORDER];
				if (r === undefined) r = attach(this, recordByDefault);
				if (r === null || r.v2 !== v2) return native.apply(this, arguments);
				if (location === null || location === undefined) return;
				const id = idOf(location, WebGLUniformLocation);
				const count = span(values, srcOffset, srcLength, v2);
				if (id < 0 || count < 0) return native.apply(this, arguments);
				words1(r, UNIFORM3UIV, id, values, count);
			},
		uniform4ui: (native, v2) =>
			function uniform4ui(location, x, y, z, w) {
				let r = this[RECORDER];
				if (r === undefined) r = attach(this, recordByDefault);
				if (r === null || r.v2 !== v2) return native.call(this, location, x, y, z, w);
				if (location === null || location === undefined) return;
				const id = idOf(location, WebGLUniformLocation);
				if (id < 0) return native.call(this, location, x, y, z, w);
				u5(r, UNIFORM4UI, id, x, y, z, w);
			},
		uniform4uiv: (native, v2) =>
			function uniform4uiv(location, values, srcOffset, srcLength) {
				let r = this[RECORDER];
				if (r === undefined) r = attach(this, recordByDefault);
				if (r === null || r.v2 !== v2) return native.apply(this, arguments);
				if (location === null || location === undefined) return;
				const id = idOf(location, WebGLUniformLocation);
				const count = span(values, srcOffset, srcLength, v2);
				if (id < 0 || count < 0) return native.apply(this, arguments);
				words1(r, UNIFORM4UIV, id, values, count);
			},
		uniformMatrix2x3fv: (native, v2) =>
			function uniformMatrix2x3fv(location, transpose, values, srcOffset, srcLength) {
				let r = this[RECORDER];
				if (r === undefined) r = attach(this, recordByDefault);
				if (r === null || r.v2 !== v2) return native.apply(this, arguments);
				if (location === null || location === undefined) return;
				const id = idOf(location, WebGLUniformLocation);
				const count = span(values, srcOffset, srcLength, v2);
				if (id < 0 || count < 0) return native.apply(this, arguments);
				floats2(r, UNIFORM_MATRIX2X3FV, id, transpose ? 1 : 0, values, count);
			},
		uniformMatrix2x4fv: (native, v2) =>
			function uniformMatrix2x4fv(location, transpose, values, srcOffset, srcLength) {
				let r = this[RECORDER];
				if (r === undefined) r = attach(this, recordByDefault);
				if (r === null || r.v2 !== v2) return native.apply(this, arguments);
				if (location === null || location === undefined) return;
				const id = idOf(location, WebGLUniformLocation);
				const count = span(values, srcOffset, srcLength, v2);
				if (id < 0 || count < 0) return native.apply(this, arguments);
				floats2(r, UNIFORM_MATRIX2X4FV, id, transpose ? 1 : 0, values, count);
			},
		uniformMatrix3x2fv: (native, v2) =>
			function uniformMatrix3x2fv(location, transpose, values, srcOffset, srcLength) {
				let r = this[RECORDER];
				if (r === undefined) r = attach(this, recordByDefault);
				if (r === null || r.v2 !== v2) return native.apply(this, arguments);
				if (location === null || location === undefined) return;
				const id = idOf(location, WebGLUniformLocation);
				const count = span(values, srcOffset, srcLength, v2);
				if (id < 0 || count < 0) return native.apply(this, arguments);
				floats2(r, UNIFORM_MATRIX3X2FV, id, transpose ? 1 : 0, values, count);
			},
		uniformMatrix3x4fv: (native, v2) =>
			function uniformMatrix3x4fv(location, transpose, values, srcOffset, srcLength) {
				let r = this[RECORDER];
				if (r === undefined) r = attach(this, recordByDefault);
				if (r === null || r.v2 !== v2) return native.apply(this, arguments);
				if (location === null || location === undefined) return;
				const id = idOf(location, WebGLUniformLocation);
				const count = span(values, srcOffset, srcLength, v2);
				if (id < 0 || count < 0) return native.apply(this, arguments);
				floats2(r, UNIFORM_MATRIX3X4FV, id, transpose ? 1 : 0, values, count);
			},
		uniformMatrix4x2fv: (native, v2) =>
			function uniformMatrix4x2fv(location, transpose, values, srcOffset, srcLength) {
				let r = this[RECORDER];
				if (r === undefined) r = attach(this, recordByDefault);
				if (r === null || r.v2 !== v2) return native.apply(this, arguments);
				if (location === null || location === undefined) return;
				const id = idOf(location, WebGLUniformLocation);
				const count = span(values, srcOffset, srcLength, v2);
				if (id < 0 || count < 0) return native.apply(this, arguments);
				floats2(r, UNIFORM_MATRIX4X2FV, id, transpose ? 1 : 0, values, count);
			},
		uniformMatrix4x3fv: (native, v2) =>
			function uniformMatrix4x3fv(location, transpose, values, srcOffset, srcLength) {
				let r = this[RECORDER];
				if (r === undefined) r = attach(this, recordByDefault);
				if (r === null || r.v2 !== v2) return native.apply(this, arguments);
				if (location === null || location === undefined) return;
				const id = idOf(location, WebGLUniformLocation);
				const count = span(values, srcOffset, srcLength, v2);
				if (id < 0 || count < 0) return native.apply(this, arguments);
				floats2(r, UNIFORM_MATRIX4X3FV, id, transpose ? 1 : 0, values, count);
			},
		clearBufferfv: (native, v2) =>
			function clearBufferfv(buffer, drawbuffer, values, srcOffset) {
				let r = this[RECORDER];
				if (r === undefined) r = attach(this, recordByDefault);
				if (r === null || r.v2 !== v2) return native.apply(this, arguments);
				const count = span(values, srcOffset, undefined, v2);
				if (count < 0) return native.apply(this, arguments);
				floats2(r, CLEAR_BUFFERFV, buffer, drawbuffer, values, count);
			},
		clearBufferiv: (native, v2) =>
			function clearBufferiv(buffer, drawbuffer, values, srcOffset) {
				let r = this[RECORDER];
				if (r === undefined) r = attach(this, recordByDefault);
				if (r === null || r.v2 !== v2) return native.apply(this, arguments);
				const count = span(values, srcOffset, undefined, v2);
				if (count < 0) return native.apply(this, arguments);
				words2(r, CLEAR_BUFFERIV, buffer, drawbuffer, values, count);
			},
		clearBufferuiv: (native, v2) =>
			function clearBufferuiv(buffer, drawbuffer, values, srcOffset) {
				let r = this[RECORDER];
				if (r === undefined) r = attach(this, recordByDefault);
				if (r === null || r.v2 !== v2) return native.apply(this, arguments);
				const count = span(values, srcOffset, undefined, v2);
				if (count < 0) return native.apply(this, arguments);
				words2(r, CLEAR_BUFFERUIV, buffer, drawbuffer, values, count);
			},
		drawBuffers: (native, v2) =>
			function drawBuffers(buffers) {
				let r = this[RECORDER];
				if (r === undefined) r = attach(this, recordByDefault);
				if (r === null || r.v2 !== v2 || !isList(buffers)) return native.call(this, buffers);
				words0(r, DRAW_BUFFERS, buffers);
			},
	};

	function install(prototype, methods) {
		for (const name of Object.keys(methods)) {
			const descriptor = Object.getOwnPropertyDescriptor(prototype, name);
			if (descriptor && typeof descriptor.value === 'function') {
				descriptor.value = methods[name](descriptor.value, prototype === WebGL2RenderingContext.prototype);
				Object.defineProperty(prototype, name, descriptor);
			}
		}
	}

	for (const type of [WebGLRenderingContext, WebGL2RenderingContext]) {
		install(type.prototype, WEBGL);
		/** Shared by WebGL 1 and 2. */
		Object.defineProperty(type, 'recordCommands', {
			get() {
				return recordByDefault;
			},
			set(value) {
				recordByDefault = !!value;
			},
			configurable: true,
		});
		/** Turning it off runs what is recorded first. */
		Object.defineProperty(type.prototype, 'recordCommands', {
			get() {
				const r = this[RECORDER];
				return r === undefined ? recordByDefault : r !== null;
			},
			set(value) {
				runRecorded();
				attach(this, !!value);
			},
			configurable: true,
		});
	}
	install(WebGL2RenderingContext.prototype, WEBGL2_ONLY);
});
