import assert from 'node:assert/strict';
import test from 'node:test';

import { CanvasModule } from './addon.mjs';

const SIZE = 8;

function context(version) {
	const gl = version === 1 ? CanvasModule.createWebGLContext({ version: 1 }, SIZE, SIZE) : CanvasModule.createWebGL2Context({ version: 2 }, SIZE, SIZE);
	assert.ok(gl);
	const shader = (type, source) => {
		const s = gl.createShader(type);
		gl.shaderSource(s, source);
		gl.compileShader(s);
		return s;
	};
	const program = gl.createProgram();
	gl.attachShader(program, shader(gl.VERTEX_SHADER, 'attribute vec2 p; uniform float z; void main() { gl_Position = vec4(p, z, 1.0); }'));
	gl.attachShader(program, shader(gl.FRAGMENT_SHADER, 'void main() { gl_FragColor = vec4(1.0); }'));
	gl.bindAttribLocation(program, 0, 'p');
	gl.linkProgram(program);
	gl.useProgram(program);
	gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer());
	gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 3, -1, -1, 3]), gl.STATIC_DRAW);
	gl.enableVertexAttribArray(0);
	gl.vertexAttribPointer(0, 2, gl.FLOAT, false, 0, 0);
	gl.viewport(0, 0, SIZE, SIZE);
	const z = gl.getUniformLocation(program, 'z');
	return { gl, draw: (depth) => (gl.uniform1f(z, depth * 2 - 1), gl.drawArrays(gl.TRIANGLES, 0, 3)) };
}

function renderbuffer(gl, format, samples = 0) {
	const buffer = gl.createRenderbuffer();
	gl.bindRenderbuffer(gl.RENDERBUFFER, buffer);
	if (samples) gl.renderbufferStorageMultisample(gl.RENDERBUFFER, samples, format, SIZE, SIZE);
	else gl.renderbufferStorage(gl.RENDERBUFFER, format, SIZE, SIZE);
	return buffer;
}

function target(gl) {
	const texture = gl.createTexture();
	gl.bindTexture(gl.TEXTURE_2D, texture);
	gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, SIZE, SIZE, 0, gl.RGBA, gl.UNSIGNED_BYTE, null);
	const framebuffer = gl.createFramebuffer();
	gl.bindFramebuffer(gl.FRAMEBUFFER, framebuffer);
	gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, texture, 0);
	return framebuffer;
}

function pixels(gl) {
	const px = new Uint8Array(SIZE * SIZE * 4);
	gl.readPixels(0, 0, SIZE, SIZE, gl.RGBA, gl.UNSIGNED_BYTE, px);
	return px;
}
const filled = (gl) => pixels(gl).every((v) => v === 255);

const DEPTH = { DEPTH_COMPONENT16: 1, DEPTH_COMPONENT24: 2, DEPTH_COMPONENT32F: 2, DEPTH24_STENCIL8: 2, DEPTH32F_STENCIL8: 2 };

for (const version of [1, 2]) {
	for (const [name, since] of Object.entries(DEPTH)) {
		if (since > version) continue;
		test(`webgl${version}: ${name} starts at depth 1`, () => {
			const { gl, draw } = context(version);
			target(gl);
			gl.framebufferRenderbuffer(gl.FRAMEBUFFER, name.includes('STENCIL') ? gl.DEPTH_STENCIL_ATTACHMENT : gl.DEPTH_ATTACHMENT, gl.RENDERBUFFER, renderbuffer(gl, gl[name]));
			assert.equal(gl.checkFramebufferStatus(gl.FRAMEBUFFER), gl.FRAMEBUFFER_COMPLETE);
			gl.enable(gl.DEPTH_TEST);
			gl.depthMask(false);
			gl.depthFunc(gl.EQUAL);
			draw(0.5);
			assert.equal(pixels(gl).some(Boolean), false, 'nothing is at 0.5');
			draw(1);
			assert.ok(filled(gl), 'every pixel is at 1');
			assert.equal(gl.getError(), 0);
		});
	}

	test(`webgl${version}: stencil starts at 0`, () => {
		const { gl, draw } = context(version);
		target(gl);
		gl.framebufferRenderbuffer(gl.FRAMEBUFFER, gl.STENCIL_ATTACHMENT, gl.RENDERBUFFER, renderbuffer(gl, gl.STENCIL_INDEX8));
		if (gl.checkFramebufferStatus(gl.FRAMEBUFFER) !== gl.FRAMEBUFFER_COMPLETE) return;
		gl.enable(gl.STENCIL_TEST);
		gl.stencilFunc(gl.EQUAL, 0, 0xff);
		draw(0.5);
		assert.ok(filled(gl));
		assert.equal(gl.getError(), 0);
	});

	test(`webgl${version}: new storage replaces what was drawn, and a failed call keeps it`, () => {
		const { gl, draw } = context(version);
		target(gl);
		const depth = renderbuffer(gl, gl.DEPTH_COMPONENT16);
		gl.framebufferRenderbuffer(gl.FRAMEBUFFER, gl.DEPTH_ATTACHMENT, gl.RENDERBUFFER, depth);
		gl.enable(gl.DEPTH_TEST);
		draw(0);
		gl.clear(gl.COLOR_BUFFER_BIT);
		draw(0.5);
		assert.equal(filled(gl), false, 'behind what was drawn');

		gl.renderbufferStorage(gl.RENDERBUFFER, gl.DEPTH_COMPONENT16, -1, SIZE);
		assert.equal(gl.getError(), gl.INVALID_VALUE);
		draw(0.5);
		assert.equal(filled(gl), false, 'still behind it');

		gl.renderbufferStorage(gl.RENDERBUFFER, gl.DEPTH_COMPONENT16, SIZE, SIZE);
		draw(0.5);
		assert.ok(filled(gl));
		assert.equal(gl.getError(), 0);
	});

	test(`webgl${version}: allocating leaves the context's state alone`, () => {
		const { gl, draw } = context(version);
		target(gl);
		gl.clearColor(1, 0, 1, 1);
		gl.clear(gl.COLOR_BUFFER_BIT);
		gl.clearColor(0.25, 0.5, 0.75, 1);
		gl.clearDepth(0.25);
		gl.clearStencil(3);
		gl.colorMask(true, false, true, false);
		gl.depthMask(false);
		gl.stencilMaskSeparate(gl.FRONT, 0x0f);
		gl.stencilMaskSeparate(gl.BACK, 0xf0);
		gl.scissor(0, 0, 1, 1);
		gl.enable(gl.SCISSOR_TEST);
		if (version === 2) gl.enable(gl.RASTERIZER_DISCARD);
		const get = (name) => gl.getParameter(gl[name]);
		const buffer = gl.createRenderbuffer();
		gl.bindRenderbuffer(gl.RENDERBUFFER, buffer);
		const bindings = [get('FRAMEBUFFER_BINDING'), get('RENDERBUFFER_BINDING')];
		gl.renderbufferStorage(gl.RENDERBUFFER, version === 2 ? gl.DEPTH24_STENCIL8 : gl.DEPTH_COMPONENT16, SIZE, SIZE);

		assert.deepEqual([...get('COLOR_CLEAR_VALUE')], [0.25, 0.5, 0.75, 1]);
		assert.deepEqual([...get('COLOR_WRITEMASK')], [true, false, true, false]);
		assert.deepEqual([get('DEPTH_CLEAR_VALUE'), get('DEPTH_WRITEMASK'), get('STENCIL_CLEAR_VALUE')], [0.25, false, 3]);
		assert.deepEqual([get('STENCIL_WRITEMASK'), get('STENCIL_BACK_WRITEMASK')], [0x0f, 0xf0]);
		assert.equal(gl.isEnabled(gl.SCISSOR_TEST), true);
		assert.deepEqual([get('FRAMEBUFFER_BINDING'), get('RENDERBUFFER_BINDING')], bindings);
		assert.deepEqual([...pixels(gl).subarray(0, 4)], [255, 0, 255, 255]);

		gl.framebufferRenderbuffer(gl.FRAMEBUFFER, version === 2 ? gl.DEPTH_STENCIL_ATTACHMENT : gl.DEPTH_ATTACHMENT, gl.RENDERBUFFER, buffer);
		if (version === 2) {
			assert.equal(gl.isEnabled(gl.RASTERIZER_DISCARD), true);
			gl.disable(gl.RASTERIZER_DISCARD);
		}
		gl.disable(gl.SCISSOR_TEST);
		gl.colorMask(true, true, true, true);
		gl.enable(gl.DEPTH_TEST);
		draw(0.5);
		assert.ok(filled(gl), 'the whole buffer was initialized');
		assert.equal(gl.getError(), 0);
	});
}

test('webgl2: multisampled depth starts at 1 and colour transparent black', () => {
	const { gl, draw } = context(2);
	const resolved = target(gl);
	const framebuffer = gl.createFramebuffer();
	gl.bindFramebuffer(gl.FRAMEBUFFER, framebuffer);
	gl.framebufferRenderbuffer(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.RENDERBUFFER, renderbuffer(gl, gl.RGBA8, 4));
	gl.framebufferRenderbuffer(gl.FRAMEBUFFER, gl.DEPTH_ATTACHMENT, gl.RENDERBUFFER, renderbuffer(gl, gl.DEPTH_COMPONENT24, 4));
	assert.equal(gl.checkFramebufferStatus(gl.FRAMEBUFFER), gl.FRAMEBUFFER_COMPLETE);
	const resolve = () => {
		gl.bindFramebuffer(gl.READ_FRAMEBUFFER, framebuffer);
		gl.bindFramebuffer(gl.DRAW_FRAMEBUFFER, resolved);
		gl.blitFramebuffer(0, 0, SIZE, SIZE, 0, 0, SIZE, SIZE, gl.COLOR_BUFFER_BIT, gl.NEAREST);
		gl.bindFramebuffer(gl.FRAMEBUFFER, resolved);
		const px = pixels(gl);
		gl.bindFramebuffer(gl.FRAMEBUFFER, framebuffer);
		return px;
	};
	assert.ok(resolve().every((v) => v === 0));
	gl.enable(gl.DEPTH_TEST);
	draw(0.5);
	assert.ok(resolve().every((v) => v === 255));
	assert.equal(gl.getError(), 0);
});

test('webgl2: integer colour starts at 0', () => {
	const { gl } = context(2);
	gl.bindFramebuffer(gl.FRAMEBUFFER, gl.createFramebuffer());
	for (const [format, type, View] of [
		['RGBA32UI', 'UNSIGNED_INT', Uint32Array],
		['RGBA32I', 'INT', Int32Array],
	]) {
		gl.framebufferRenderbuffer(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.RENDERBUFFER, renderbuffer(gl, gl[format]));
		const px = new View(SIZE * SIZE * 4).fill(7);
		gl.readPixels(0, 0, SIZE, SIZE, gl.RGBA_INTEGER, gl[type], px);
		assert.ok(
			px.every((v) => v === 0),
			format,
		);
	}
	assert.equal(gl.getError(), 0);
});
