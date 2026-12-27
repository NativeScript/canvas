import assert from 'node:assert/strict';
import test from 'node:test';

import { CanvasModule } from './addon.mjs';

const SIZE = 8;
const context = (version) => (version === 1 ? CanvasModule.createWebGLContext({ version: 1, depth: true, stencil: true }, SIZE, SIZE) : CanvasModule.createWebGL2Context({ version: 2, depth: true, stencil: true }, SIZE, SIZE));

function pixel(gl) {
	const px = new Uint8Array(4);
	gl.readPixels(SIZE / 2, SIZE / 2, 1, 1, gl.RGBA, gl.UNSIGNED_BYTE, px);
	return [...px];
}

function triangle(gl) {
	const shader = (type, source) => {
		const s = gl.createShader(type);
		gl.shaderSource(s, source);
		gl.compileShader(s);
		return s;
	};
	const program = gl.createProgram();
	gl.attachShader(program, shader(gl.VERTEX_SHADER, 'attribute vec2 p; void main() { gl_Position = vec4(p, 0.0, 1.0); }'));
	gl.attachShader(program, shader(gl.FRAGMENT_SHADER, 'void main() { gl_FragColor = vec4(1.0); }'));
	gl.bindAttribLocation(program, 0, 'p');
	gl.linkProgram(program);
	gl.useProgram(program);
	gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer());
	gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 3, -1, -1, 3]), gl.STATIC_DRAW);
	gl.enableVertexAttribArray(0);
	gl.vertexAttribPointer(0, 2, gl.FLOAT, false, 0, 0);
	return () => gl.drawArrays(gl.TRIANGLES, 0, 3);
}

for (const version of [1, 2]) {
	test(`webgl${version}: colorMask keeps the masked channels`, () => {
		const gl = context(version);
		const check = (where) => {
			gl.colorMask(true, true, true, true);
			gl.clearColor(1, 1, 1, 1);
			gl.clear(gl.COLOR_BUFFER_BIT);
			gl.colorMask(true, false, false, false);
			gl.clearColor(0, 0, 0, 0);
			gl.clear(gl.COLOR_BUFFER_BIT);
			assert.deepEqual(pixel(gl), [0, 255, 255, 255], where);
		};
		check('canvas');
		const texture = gl.createTexture();
		gl.bindTexture(gl.TEXTURE_2D, texture);
		gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, SIZE, SIZE, 0, gl.RGBA, gl.UNSIGNED_BYTE, null);
		gl.bindFramebuffer(gl.FRAMEBUFFER, gl.createFramebuffer());
		gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, texture, 0);
		check('framebuffer');
		assert.equal(gl.getError(), 0);
	});

	test(`webgl${version}: depthMask(false) keeps depth, before and after a clear`, () => {
		const gl = context(version);
		const draw = triangle(gl);
		gl.enable(gl.DEPTH_TEST);
		gl.depthFunc(gl.LESS);
		gl.clearDepth(0);
		gl.clear(gl.DEPTH_BUFFER_BIT);
		gl.clearDepth(1);
		gl.depthMask(false);
		gl.clear(gl.COLOR_BUFFER_BIT);
		gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
		draw();
		assert.deepEqual(pixel(gl), [0, 0, 0, 0], 'depth is still 0');
		gl.depthMask(true);
		gl.clear(gl.DEPTH_BUFFER_BIT);
		draw();
		assert.deepEqual(pixel(gl), [255, 255, 255, 255]);
		assert.equal(gl.getError(), 0);
	});

	test(`webgl${version}: clear changes no state`, () => {
		const gl = context(version);
		gl.clearColor(0.25, 0.5, 0.75, 1);
		gl.clearDepth(0.25);
		gl.clearStencil(3);
		gl.colorMask(true, false, true, false);
		gl.depthMask(false);
		gl.stencilMaskSeparate(gl.FRONT, 0x0f);
		gl.stencilMaskSeparate(gl.BACK, 0xf0);
		const names = ['COLOR_CLEAR_VALUE', 'DEPTH_CLEAR_VALUE', 'STENCIL_CLEAR_VALUE', 'COLOR_WRITEMASK', 'DEPTH_WRITEMASK', 'STENCIL_WRITEMASK', 'STENCIL_BACK_WRITEMASK'];
		const state = () => names.map((name) => gl.getParameter(gl[name])).map((v) => (typeof v === 'object' ? [...v] : v));
		const before = state();
		assert.deepEqual(before, [[0.25, 0.5, 0.75, 1], 0.25, 3, [true, false, true, false], false, 0x0f, 0xf0]);
		for (const mask of [gl.COLOR_BUFFER_BIT, gl.DEPTH_BUFFER_BIT, gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT | gl.STENCIL_BUFFER_BIT]) {
			gl.clear(mask);
			assert.deepEqual(state(), before);
		}
	});
}
