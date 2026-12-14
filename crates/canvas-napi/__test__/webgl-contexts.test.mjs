// Several WebGL contexts used in turn on one thread (Windows: one ANGLE display), each drawing,
// reading back and uploading the others' drawing buffers.
import assert from 'node:assert/strict';
import test from 'node:test';

import { CanvasModule } from './addon.mjs';

const SIZE = 16;
const CONTEXTS = 4;
const ITERATIONS = 400;

function scene(gl) {
	const shader = (type, source) => {
		const s = gl.createShader(type);
		gl.shaderSource(s, source);
		gl.compileShader(s);
		return s;
	};
	const program = gl.createProgram();
	gl.attachShader(program, shader(0x8b31, '#version 300 es\nin vec2 p; void main() { gl_Position = vec4(p, 0.0, 1.0); }'));
	gl.attachShader(program, shader(0x8b30, '#version 300 es\nprecision mediump float; uniform vec4 c; out vec4 o; void main() { o = c; }'));
	gl.linkProgram(program);
	gl.useProgram(program);
	gl.bindVertexArray(gl.createVertexArray());
	gl.bindBuffer(0x8892, gl.createBuffer());
	gl.bufferData(0x8892, new Float32Array([-1, -1, 3, -1, -1, 3]), 0x88e4);
	gl.enableVertexAttribArray(0);
	gl.vertexAttribPointer(0, 2, 0x1406, false, 0, 0);
	const texture = gl.createTexture();
	const framebuffer = gl.createFramebuffer();
	return { gl, colour: gl.getUniformLocation(program, 'c'), texture, framebuffer };
}

const near = (got, want) => want.every((v, i) => Math.abs(got[i] - v) <= 1);

test('WebGL contexts used in turn draw, read back and upload each other', () => {
	const scenes = Array.from({ length: CONTEXTS }, () => scene(CanvasModule.createWebGL2Context({ version: 2 }, SIZE, SIZE)));
	assert.ok(scenes.every((s) => s.gl));
	const px = new Uint8Array(4);
	const drawn = [];
	for (let i = 0; i < ITERATIONS; i++) {
		scenes.forEach(({ gl, colour }, id) => {
			const want = [(i * 7 + id * 50) % 256, (i * 13 + id * 90) % 256, 255];
			drawn[id] = want;
			gl.bindFramebuffer(0x8d40, null);
			gl.uniform4f(colour, want[0] / 255, want[1] / 255, 1, 1);
			gl.drawArrays(0x0004, 0, 3);
		});
		if (i % 10 !== 0) continue;
		scenes.forEach(({ gl, texture, framebuffer }, id) => {
			gl.readPixels(SIZE / 2, SIZE / 2, 1, 1, 0x1908, 0x1401, px);
			assert.ok(near(px, drawn[id]), `context ${id} iteration ${i}: drew [${drawn[id]}], read [${px}]`);

			const source = (id + 1) % CONTEXTS;
			gl.bindTexture(0x0de1, texture);
			gl.texImage2D(0x0de1, 0, 0x1908, 0x1908, 0x1401, scenes[source].gl);
			gl.bindFramebuffer(0x8d40, framebuffer);
			gl.framebufferTexture2D(0x8d40, 0x8ce0, 0x0de1, texture, 0);
			gl.readPixels(SIZE / 2, SIZE / 2, 1, 1, 0x1908, 0x1401, px);
			assert.ok(near(px, drawn[source]), `context ${id} iteration ${i}: uploaded context ${source} [${drawn[source]}], read [${px}]`);
		});
	}
	assert.deepEqual(
		scenes.map(({ gl }) => gl.getError()),
		scenes.map(() => 0),
	);
});
