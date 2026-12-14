// A raw context whose hot calls are recorded by the package's encoder and whose other members
// run the recorded calls first. It needs the encoder (packages/canvas/WebGL/commands.ts) bundled:
//   npx esbuild packages/canvas/WebGL/commands.ts --format=cjs --outfile=crates/canvas-napi/bench/commands.cjs
//
//   const gl = batched(rawContext)
'use strict';

const { WebGLCommands, Op, flushWebGLCommands, isList, isWord } = require('./commands.cjs');

function batched(raw) {
	const commands = new WebGLCommands(raw);
	const ids = new WeakMap();
	/** The id recorded calls refer to `object` by, 0 for null. */
	const id = (object) => {
		if (object == null) return 0;
		let value = ids.get(object);
		if (value === undefined) ids.set(object, (value = object.__id));
		return value;
	};

	const gl = Object.create(null);
	for (let proto = Object.getPrototypeOf(raw); proto && proto !== Object.prototype; proto = Object.getPrototypeOf(proto)) {
		for (const key of Object.getOwnPropertyNames(proto)) {
			if (key === 'constructor' || key in gl) continue;
			const desc = Object.getOwnPropertyDescriptor(proto, key);
			if (typeof desc.value === 'function') {
				const method = desc.value;
				gl[key] = function () {
					flushWebGLCommands();
					return method.apply(raw, arguments);
				};
			} else if (desc.get || desc.set) {
				Object.defineProperty(gl, key, {
					get: desc.get && (() => (flushWebGLCommands(), desc.get.call(raw))),
					set: desc.set && ((v) => (flushWebGLCommands(), desc.set.call(raw, v))),
					enumerable: true,
				});
			} else {
				Object.defineProperty(gl, key, { value: desc.value, enumerable: true });
			}
		}
	}

	const u1 = (op) => (a) => commands.u1(op, a);
	const u2 = (op) => (a, b) => commands.u2(op, a, b);
	const u3 = (op) => (a, b, c) => commands.u3(op, a, b, c);
	const u4 = (op) => (a, b, c, d) => commands.u4(op, a, b, c, d);
	const f4 = (op) => (a, b, c, d) => commands.f4(op, a, b, c, d);
	const bind = (op) =>
		function (target, object) {
			commands.u2(op, target, id(object));
		};
	const list = (op, name) =>
		function (location, value) {
			if (location == null) return;
			if (isList(value)) commands.floats1(op, id(location), value);
			else direct[name](location, value);
		};
	const ilist = (op, name) =>
		function (location, value) {
			if (location == null) return;
			if (isList(value)) commands.words1(op, id(location), value);
			else direct[name](location, value);
		};
	const matrix = (op, name) =>
		function (location, transpose, value) {
			if (location == null) return;
			if (isList(value)) commands.floats2(op, id(location), transpose ? 1 : 0, value);
			else direct[name](location, transpose, value);
		};
	const direct = Object.assign(Object.create(null), gl);

	Object.assign(gl, {
		__flush: flushWebGLCommands,
		activeTexture: u1(Op.ACTIVE_TEXTURE),
		bindBuffer: bind(Op.BIND_BUFFER),
		bindFramebuffer: bind(Op.BIND_FRAMEBUFFER),
		bindRenderbuffer: bind(Op.BIND_RENDERBUFFER),
		bindTexture: bind(Op.BIND_TEXTURE),
		blendColor: f4(Op.BLEND_COLOR),
		blendEquation: u1(Op.BLEND_EQUATION),
		blendEquationSeparate: u2(Op.BLEND_EQUATION_SEPARATE),
		blendFunc: u2(Op.BLEND_FUNC),
		blendFuncSeparate: u4(Op.BLEND_FUNC_SEPARATE),
		clear: u1(Op.CLEAR),
		clearColor: f4(Op.CLEAR_COLOR),
		colorMask: (r, g, b, a) => commands.u4(Op.COLOR_MASK, r ? 1 : 0, g ? 1 : 0, b ? 1 : 0, a ? 1 : 0),
		cullFace: u1(Op.CULL_FACE),
		depthFunc: u1(Op.DEPTH_FUNC),
		depthMask: (flag) => commands.u1(Op.DEPTH_MASK, flag ? 1 : 0),
		disable: u1(Op.DISABLE),
		disableVertexAttribArray: u1(Op.DISABLE_VERTEX_ATTRIB_ARRAY),
		drawArrays: u3(Op.DRAW_ARRAYS),
		drawElements(mode, count, type, offset) {
			if (isWord(offset)) commands.u4(Op.DRAW_ELEMENTS, mode, count, type, offset);
			else direct.drawElements(mode, count, type, offset);
		},
		enable: u1(Op.ENABLE),
		enableVertexAttribArray: u1(Op.ENABLE_VERTEX_ATTRIB_ARRAY),
		frontFace: u1(Op.FRONT_FACE),
		scissor: u4(Op.SCISSOR),
		uniform1f: (l, x) => l != null && commands.if1(Op.UNIFORM1F, id(l), x),
		uniform2f: (l, x, y) => l != null && commands.if2(Op.UNIFORM2F, id(l), x, y),
		uniform3f: (l, x, y, z) => l != null && commands.if3(Op.UNIFORM3F, id(l), x, y, z),
		uniform4f: (l, x, y, z, w) => l != null && commands.if4(Op.UNIFORM4F, id(l), x, y, z, w),
		uniform1i: (l, x) => l != null && commands.u2(Op.UNIFORM1I, id(l), x),
		uniform1fv: list(Op.UNIFORM1FV, 'uniform1fv'),
		uniform2fv: list(Op.UNIFORM2FV, 'uniform2fv'),
		uniform3fv: list(Op.UNIFORM3FV, 'uniform3fv'),
		uniform4fv: list(Op.UNIFORM4FV, 'uniform4fv'),
		uniform1iv: ilist(Op.UNIFORM1IV, 'uniform1iv'),
		uniformMatrix2fv: matrix(Op.UNIFORM_MATRIX2FV, 'uniformMatrix2fv'),
		uniformMatrix3fv: matrix(Op.UNIFORM_MATRIX3FV, 'uniformMatrix3fv'),
		uniformMatrix4fv: matrix(Op.UNIFORM_MATRIX4FV, 'uniformMatrix4fv'),
		useProgram: (program) => commands.u1(Op.USE_PROGRAM, id(program)),
		vertexAttribPointer(index, size, type, normalized, stride, offset) {
			if (isWord(offset)) commands.u6(Op.VERTEX_ATTRIB_POINTER, index, size, type, normalized ? 1 : 0, stride, offset);
			else direct.vertexAttribPointer(index, size, type, normalized, stride, offset);
		},
		viewport: u4(Op.VIEWPORT),
	});
	if (typeof raw.bindVertexArray === 'function') {
		Object.assign(gl, {
			bindVertexArray: (vao) => commands.u1(Op.BIND_VERTEX_ARRAY, id(vao)),
			drawArraysInstanced: u4(Op.DRAW_ARRAYS_INSTANCED),
			drawElementsInstanced(mode, count, type, offset, instances) {
				if (isWord(offset)) commands.u5(Op.DRAW_ELEMENTS_INSTANCED, mode, count, type, offset, instances);
				else direct.drawElementsInstanced(mode, count, type, offset, instances);
			},
			vertexAttribDivisor: u2(Op.VERTEX_ATTRIB_DIVISOR),
		});
	}
	return gl;
}

module.exports = { batched, Op };
