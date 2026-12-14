// `__runCommands`: WebGL calls recorded as 32-bit words (crates/canvas-c/src/webgl/commands.rs)
// and run in one native call. Encoded by hand here, so the layout is checked apart from the
// package's encoder.
import assert from 'node:assert/strict';
import test from 'node:test';

import { CanvasModule } from './addon.mjs';

const SIZE = 8;
const op = { UNIFORM4F: 4, UNIFORM4FV: 12, CLEAR: 22, CLEAR_COLOR: 23, ENABLE: 26, USE_PROGRAM: 36, DRAW_ARRAYS: 62, BIND_VERTEX_ARRAY: 64, CLEAR_BUFFERFV: 91 };

/** Words from a list of numbers, where an `f(x)` entry is stored as its float bits. */
function words(...items) {
	const out = new Uint32Array(items.length);
	const floats = new Float32Array(out.buffer);
	items.forEach((item, i) => {
		if (typeof item === 'object') floats[i] = item.f;
		else out[i] = item;
	});
	return out;
}
const f = (x) => ({ f: x });

function context() {
	const gl = CanvasModule.createWebGL2Context({ version: 2 }, SIZE, SIZE);
	assert.equal(typeof gl.__runCommands, 'function');
	return gl;
}

function pixel(gl) {
	const px = new Uint8Array(4);
	gl.readPixels(SIZE / 2, SIZE / 2, 1, 1, 0x1908, 0x1401, px);
	return Array.from(px);
}

function program(gl) {
	const shader = (type, source) => {
		const s = gl.createShader(type);
		gl.shaderSource(s, source);
		gl.compileShader(s);
		return s;
	};
	const p = gl.createProgram();
	gl.attachShader(p, shader(0x8b31, '#version 300 es\nin vec2 p; void main() { gl_Position = vec4(p, 0.0, 1.0); }'));
	gl.attachShader(p, shader(0x8b30, '#version 300 es\nprecision mediump float; uniform vec4 c; out vec4 o; void main() { o = c; }'));
	gl.linkProgram(p);
	const vao = gl.createVertexArray();
	gl.bindVertexArray(vao);
	gl.bindBuffer(0x8892, gl.createBuffer());
	gl.bufferData(0x8892, new Float32Array([-1, -1, 3, -1, -1, 3]), 0x88e4);
	gl.enableVertexAttribArray(0);
	gl.vertexAttribPointer(0, 2, 0x1406, false, 0, 0);
	gl.bindVertexArray(null);
	return { p, vao, colour: gl.getUniformLocation(p, 'c') };
}

test('a batch runs its calls in order', () => {
	const gl = context();
	const { p, vao, colour } = program(gl);
	const batch = words(op.CLEAR_COLOR, f(0), f(0), f(1), f(1), op.CLEAR, 0x4000, op.USE_PROGRAM, p.__id, op.UNIFORM4F, colour.__id, f(1), f(0), f(0), f(1), op.UNIFORM4FV, colour.__id, 4, f(0), f(1), f(0), f(1), op.BIND_VERTEX_ARRAY, vao.__id, op.DRAW_ARRAYS, 0x0004, 0, 3);
	gl.__runCommands(batch, batch.length);
	assert.equal(gl.getError(), 0);
	assert.deepEqual(pixel(gl), [0, 255, 0, 255], 'the later uniform drew');
});

test('a batch stops at an unknown opcode, keeping what came before', () => {
	const gl = context();
	const batch = words(op.CLEAR_COLOR, f(1), f(0), f(0), f(1), op.CLEAR, 0x4000, 9999, op.CLEAR_COLOR, f(0), f(0), f(1), f(1), op.CLEAR, 0x4000);
	gl.__runCommands(batch, batch.length);
	assert.deepEqual(pixel(gl), [255, 0, 0, 255]);
});

test('a command cut short by the length is not run', () => {
	const gl = context();
	gl.clearColor(0, 0, 0, 1);
	gl.clear(0x4000);
	const batch = words(op.CLEAR_COLOR, f(1), f(1), f(1), f(1), op.CLEAR, 0x4000);
	gl.__runCommands(batch, batch.length - 1);
	gl.clear(0x4000);
	assert.deepEqual(pixel(gl), [255, 255, 255, 255], 'clearColor ran, the cut clear did not, the direct one did');
});

test('a length past the array, a huge value count and the wrong array type are safe', () => {
	const gl = context();
	const { colour } = program(gl);
	gl.__runCommands(words(op.ENABLE, 0x0be2), 1000);
	assert.equal(gl.isEnabled(0x0be2), true, 'the length is clamped to the array');
	gl.__runCommands(words(op.UNIFORM4FV, colour.__id, 0xffffffff, f(1)), 4);
	gl.__runCommands(new Float32Array([op.CLEAR, 0x4000]), 2);
	gl.__runCommands(words(), 0);
	assert.equal(gl.getError(), 0);
});

test('clearBufferfv records', () => {
	const gl = context();
	const batch = words(op.CLEAR_BUFFERFV, 0x1800, 0, 4, f(1), f(0), f(1), f(1));
	gl.__runCommands(batch, batch.length);
	assert.deepEqual(pixel(gl), [255, 0, 255, 255]);
});
