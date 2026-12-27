import assert from 'node:assert/strict';
import test from 'node:test';

import { CanvasModule } from './addon.mjs';

const SIZE = 8;
const context = (version) => (version === 1 ? CanvasModule.createWebGLContext({ version: 1, antialias: false }, SIZE, SIZE) : CanvasModule.createWebGL2Context({ version: 2, antialias: false }, SIZE, SIZE));

function pixel(gl) {
	const px = new Uint8Array(4);
	gl.readPixels(SIZE / 2, SIZE / 2, 1, 1, gl.RGBA, gl.UNSIGNED_BYTE, px);
	return [...px];
}

test('a multisampled framebuffer resolves to the canvas', () => {
	const gl = context(2);
	const buffer = gl.createRenderbuffer();
	gl.bindRenderbuffer(gl.RENDERBUFFER, buffer);
	gl.renderbufferStorageMultisample(gl.RENDERBUFFER, 4, gl.RGBA8, SIZE, SIZE);
	const framebuffer = gl.createFramebuffer();
	gl.bindFramebuffer(gl.FRAMEBUFFER, framebuffer);
	gl.framebufferRenderbuffer(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.RENDERBUFFER, buffer);
	gl.clearColor(0, 1, 0, 1);
	gl.clear(gl.COLOR_BUFFER_BIT);
	gl.bindFramebuffer(gl.READ_FRAMEBUFFER, framebuffer);
	gl.bindFramebuffer(gl.DRAW_FRAMEBUFFER, null);
	gl.blitFramebuffer(0, 0, SIZE, SIZE, 0, 0, SIZE, SIZE, gl.COLOR_BUFFER_BIT, gl.NEAREST);
	assert.equal(gl.getError(), gl.NO_ERROR);
	gl.bindFramebuffer(gl.READ_FRAMEBUFFER, null);
	assert.deepEqual(pixel(gl), [0, 255, 0, 255]);
});

for (const version of [1, 2]) {
	test(`webgl${version}: MAX_TEXTURE_MAX_ANISOTROPY_EXT`, (t) => {
		const gl = context(version);
		const ext = gl.getExtension('EXT_texture_filter_anisotropic');
		if (!ext) return t.skip('no EXT_texture_filter_anisotropic');
		assert.ok(gl.getParameter(0x84ff) >= 2);
		assert.equal(gl.getError(), gl.NO_ERROR);
	});

	test(`webgl${version}: UNPACK_PREMULTIPLY_ALPHA_WEBGL reads back`, () => {
		const gl = context(version);
		assert.equal(gl.getParameter(0x9241), false);
		gl.pixelStorei(0x9241, true);
		assert.equal(gl.getParameter(0x9241), true);
	});

	test(`webgl${version}: shader variables start at zero`, () => {
		const gl = context(version);
		const shader = (type, source) => {
			const s = gl.createShader(type);
			gl.shaderSource(s, source);
			gl.compileShader(s);
			assert.ok(gl.getShaderParameter(s, gl.COMPILE_STATUS), gl.getShaderInfoLog(s));
			assert.equal(gl.getShaderSource(s), source);
			return s;
		};
		const program = gl.createProgram();
		gl.attachShader(program, shader(gl.VERTEX_SHADER, 'attribute vec2 p; void main() { gl_Position = vec4(p, 0.0, 1.0); }'));
		gl.attachShader(program, shader(gl.FRAGMENT_SHADER, 'precision mediump float; vec3 light; float a; void main() { vec3 b; light.g += 1.0; a += 1.0; gl_FragColor = vec4(light + b, a); }'));
		gl.bindAttribLocation(program, 0, 'p');
		gl.linkProgram(program);
		gl.useProgram(program);
		gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer());
		gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 3, -1, -1, 3]), gl.STATIC_DRAW);
		gl.enableVertexAttribArray(0);
		gl.vertexAttribPointer(0, 2, gl.FLOAT, false, 0, 0);
		gl.drawArrays(gl.TRIANGLES, 0, 3);
		assert.deepEqual(pixel(gl), [0, 255, 0, 255]);
		assert.equal(gl.getVertexAttrib(0, 0x8625), gl.FLOAT);
	});
}
