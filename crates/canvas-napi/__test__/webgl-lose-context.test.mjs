// WEBGL_lose_context: a lost context answers as WebGL specifies, and comes back as a new one.
import assert from 'node:assert/strict';
import test from 'node:test';

import { CanvasModule } from './addon.mjs';

const CONTEXT_LOST_WEBGL = 0x9242;

const contexts = [
	['WebGL', () => CanvasModule.createWebGLContext({ version: 1 }, 8, 8)],
	['WebGL 2', () => CanvasModule.createWebGL2Context({ version: 2 }, 8, 8)],
];

function next(target, type) {
	return new Promise((resolve) => target.addEventListener(type, resolve, { once: true }));
}

function tick() {
	return new Promise((resolve) => setTimeout(resolve, 10));
}

function pixel(gl, x, y) {
	const out = new Uint8Array(4);
	gl.readPixels(x, y, 1, 1, gl.RGBA, gl.UNSIGNED_BYTE, out);
	return Array.from(out);
}

function plain(value) {
	return ArrayBuffer.isView(value) ? Array.from(value) : value;
}

// What a new context reports, and what a restored one must report again.
const defaults = [
	'BLEND', 'CULL_FACE', 'DEPTH_TEST', 'SCISSOR_TEST', 'STENCIL_TEST', 'DITHER', 'POLYGON_OFFSET_FILL',
	'COLOR_CLEAR_VALUE', 'DEPTH_CLEAR_VALUE', 'STENCIL_CLEAR_VALUE', 'COLOR_WRITEMASK', 'DEPTH_WRITEMASK',
	'BLEND_SRC_RGB', 'BLEND_DST_RGB', 'BLEND_EQUATION_RGB', 'BLEND_COLOR', 'CULL_FACE_MODE', 'FRONT_FACE',
	'DEPTH_FUNC', 'DEPTH_RANGE', 'LINE_WIDTH', 'PACK_ALIGNMENT', 'UNPACK_ALIGNMENT', 'ACTIVE_TEXTURE',
	'VIEWPORT', 'SCISSOR_BOX', 'CURRENT_PROGRAM', 'ARRAY_BUFFER_BINDING', 'FRAMEBUFFER_BINDING',
	'RENDERBUFFER_BINDING', 'TEXTURE_BINDING_2D', 'UNPACK_FLIP_Y_WEBGL', 'UNPACK_PREMULTIPLY_ALPHA_WEBGL',
];

function snapshot(gl) {
	return Object.fromEntries(defaults.map((name) => [name, plain(gl.getParameter(gl[name]))]));
}

const VERTEX = 'attribute vec4 position; uniform vec4 offset; void main() { gl_Position = position + offset; }';
const FRAGMENT = 'precision mediump float; void main() { gl_FragColor = vec4(1.0); }';

function program(gl) {
	const vs = gl.createShader(gl.VERTEX_SHADER);
	gl.shaderSource(vs, VERTEX);
	gl.compileShader(vs);
	const fs = gl.createShader(gl.FRAGMENT_SHADER);
	gl.shaderSource(fs, FRAGMENT);
	gl.compileShader(fs);
	const p = gl.createProgram();
	gl.attachShader(p, vs);
	gl.attachShader(p, fs);
	gl.linkProgram(p);
	return { p, vs, fs };
}

for (const [name, create] of contexts) {
	test(`${name}: a lost context answers with the values WebGL gives`, () => {
		const gl = create();
		const { p, vs } = program(gl);
		const ext = gl.getExtension('WEBGL_lose_context');
		assert.ok(ext);
		assert.equal(gl.getExtension('WEBGL_lose_context'), ext, 'the same object each time');

		ext.loseContext();
		assert.equal(gl.isContextLost(), true);
		assert.equal(gl.getError(), CONTEXT_LOST_WEBGL);
		assert.equal(gl.getError(), gl.NO_ERROR, 'reported once');

		assert.equal(gl.createBuffer(), null);
		assert.equal(gl.createTexture(), null);
		assert.equal(gl.createProgram(), null);
		assert.equal(gl.createShader(gl.VERTEX_SHADER), null);
		assert.equal(gl.createFramebuffer(), null);
		assert.equal(gl.createRenderbuffer(), null);
		assert.equal(gl.getAttribLocation(p, 'position'), -1);
		assert.equal(gl.getUniformLocation(p, 'offset'), null);
		assert.equal(gl.getActiveAttrib(p, 0), null);
		assert.equal(gl.getActiveUniform(p, 0), null);
		assert.equal(gl.getProgramParameter(p, gl.LINK_STATUS), null);
		assert.equal(gl.getShaderParameter(vs, gl.COMPILE_STATUS), null);
		assert.equal(gl.getProgramInfoLog(p), null);
		assert.equal(gl.getShaderSource(vs), null);
		assert.equal(gl.getAttachedShaders(p), null);
		assert.equal(gl.getParameter(gl.VIEWPORT), null);
		assert.equal(gl.getContextAttributes(), null);
		assert.equal(gl.getSupportedExtensions(), null);
		assert.equal(gl.getExtension('OES_texture_float'), null);
		assert.equal(gl.getShaderPrecisionFormat(gl.FRAGMENT_SHADER, gl.HIGH_FLOAT), null);
		assert.equal(gl.checkFramebufferStatus(gl.FRAMEBUFFER), gl.FRAMEBUFFER_UNSUPPORTED);
		assert.equal(gl.drawingBufferWidth, 0);
		assert.equal(gl.drawingBufferHeight, 0);

		// Every other call does nothing.
		gl.useProgram(p);
		gl.clearColor(1, 0, 0, 1);
		gl.clear(gl.COLOR_BUFFER_BIT);
		gl.drawArrays(gl.TRIANGLES, 0, 3);
		assert.equal(gl.getError(), gl.NO_ERROR);

		if (name === 'WebGL 2') {
			assert.equal(gl.createVertexArray(), null);
			assert.equal(gl.createQuery(), null);
			assert.equal(gl.createSampler(), null);
			assert.equal(gl.createTransformFeedback(), null);
			assert.equal(gl.fenceSync(gl.SYNC_GPU_COMMANDS_COMPLETE, 0), null);
			assert.equal(gl.getFragDataLocation(p, 'color'), -1);
			assert.equal(gl.getUniformBlockIndex(p, 'block'), gl.INVALID_INDEX);
			assert.equal(gl.getUniformIndices(p, ['offset']), null);
			assert.equal(gl.getIndexedParameter(gl.UNIFORM_BUFFER_BINDING, 0), null);
		} else {
			assert.equal(gl.getExtension('OES_vertex_array_object'), null);
		}

		ext.loseContext();
		assert.equal(gl.getError(), gl.NO_ERROR, 'losing it again reports nothing');
	});

	test(`${name}: webglcontextlost fires later, and restoring waits for preventDefault`, async () => {
		const gl = create();
		const ext = gl.getExtension('WEBGL_lose_context');
		let fired = 0;
		gl.canvas.addEventListener('webglcontextlost', () => fired++);
		const lost = next(gl.canvas, 'webglcontextlost');
		ext.loseContext();
		assert.equal(fired, 0, 'not during loseContext');
		const event = await lost;
		assert.equal(fired, 1);
		assert.equal(event.type, 'webglcontextlost');
		assert.equal(event.cancelable, true);
		assert.equal(event.statusMessage, '');
		assert.ok(event instanceof CanvasModule.WebGLContextEvent);

		// Not cancelled, so the context stays lost.
		let restored = 0;
		gl.canvas.addEventListener('webglcontextrestored', () => restored++);
		ext.restoreContext();
		await tick();
		assert.equal(restored, 0);
		assert.equal(gl.isContextLost(), true);
	});

	test(`${name}: a restored context is a new one`, async () => {
		const gl = create();
		const fresh = snapshot(gl);
		const ext = gl.getExtension('WEBGL_lose_context');

		const { p } = program(gl);
		const buffer = gl.createBuffer();
		const texture = gl.createTexture();
		gl.bindBuffer(gl.ARRAY_BUFFER, buffer);
		gl.bindTexture(gl.TEXTURE_2D, texture);
		gl.useProgram(p);
		gl.enable(gl.BLEND);
		gl.enable(gl.SCISSOR_TEST);
		gl.disable(gl.DITHER);
		gl.clearColor(0.5, 0.5, 0.5, 1);
		gl.colorMask(true, false, true, false);
		gl.blendFunc(gl.ONE, gl.ONE);
		gl.blendColor(1, 1, 1, 1);
		gl.depthFunc(gl.GREATER);
		gl.depthRange(0.25, 0.75);
		gl.cullFace(gl.FRONT);
		gl.frontFace(gl.CW);
		gl.pixelStorei(gl.UNPACK_ALIGNMENT, 1);
		gl.pixelStorei(gl.UNPACK_FLIP_Y_WEBGL, true);
		gl.activeTexture(gl.TEXTURE3);
		gl.viewport(1, 1, 2, 2);
		gl.scissor(1, 1, 2, 2);
		gl.enableVertexAttribArray(0);
		assert.notDeepEqual(snapshot(gl), fresh);

		gl.canvas.addEventListener('webglcontextlost', (event) => event.preventDefault(), { once: true });
		const lost = next(gl.canvas, 'webglcontextlost');
		ext.loseContext();
		await lost;
		const restored = next(gl.canvas, 'webglcontextrestored');
		ext.restoreContext();
		assert.equal(gl.isContextLost(), true, 'restored in a later task');
		const event = await restored;
		assert.equal(event.type, 'webglcontextrestored');
		assert.equal(gl.isContextLost(), false);
		assert.equal(gl.getError(), gl.NO_ERROR);

		assert.deepEqual(snapshot(gl), fresh);
		assert.equal(gl.getVertexAttrib(0, gl.VERTEX_ATTRIB_ARRAY_ENABLED), false);
		assert.equal(gl.drawingBufferWidth, 8);
		assert.ok(gl.getContextAttributes());
		assert.ok(Array.isArray(gl.getSupportedExtensions()));

		// Objects from before the loss belong to the old context.
		assert.equal(gl.isBuffer(buffer), false);
		gl.bindBuffer(gl.ARRAY_BUFFER, buffer);
		assert.equal(gl.getError(), gl.INVALID_OPERATION);
		gl.bindTexture(gl.TEXTURE_2D, texture);
		assert.equal(gl.getError(), gl.INVALID_OPERATION);
		gl.useProgram(p);
		assert.equal(gl.getError(), gl.INVALID_OPERATION);

		// And the new context draws.
		const again = program(gl);
		assert.equal(gl.getProgramParameter(again.p, gl.LINK_STATUS), true);
		assert.notEqual(gl.createBuffer(), null);
		gl.clearColor(0, 1, 0, 1);
		gl.clear(gl.COLOR_BUFFER_BIT);
		assert.deepEqual(pixel(gl, 4, 4), [0, 255, 0, 255]);
		assert.equal(gl.getError(), gl.NO_ERROR);

		assert.equal(gl.getExtension('WEBGL_lose_context'), ext, 'the extension outlives the loss');
	});

	test(`${name}: restoreContext on a live context is INVALID_OPERATION`, async () => {
		const gl = create();
		const ext = gl.getExtension('WEBGL_lose_context');
		ext.restoreContext();
		assert.equal(gl.getError(), gl.INVALID_OPERATION);
		assert.equal(gl.isContextLost(), false);
	});
}
