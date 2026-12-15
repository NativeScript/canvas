// gl.canvas for contexts made without a view: its width and height size the drawing buffer.
import assert from 'node:assert/strict';
import test from 'node:test';

import { CanvasModule } from './addon.mjs';

// macOS test builds draw into an NSOpenGLView, which has no resize.
const skip = process.platform === 'darwin' && 'no offscreen resize on macOS';

function pixel(gl, x, y) {
	const out = new Uint8Array(4);
	gl.readPixels(x, y, 1, 1, gl.RGBA, gl.UNSIGNED_BYTE, out);
	return Array.from(out);
}

const contexts = [
	['WebGL', (w, h) => CanvasModule.createWebGLContext({ version: 1 }, w, h)],
	['WebGL 2', (w, h) => CanvasModule.createWebGL2Context({ version: 2 }, w, h)],
];

for (const [name, create] of contexts) {
	test(`${name}: gl.canvas has the size the context was made with`, () => {
		const gl = create(24, 12);
		assert.ok(gl.canvas, 'has a canvas');
		assert.equal(gl.canvas, gl.canvas, 'the same object each time');
		assert.equal(gl.canvas.width, 24);
		assert.equal(gl.canvas.height, 12);
		assert.equal(gl.canvas.getContext(name === 'WebGL' ? 'webgl' : 'webgl2'), gl);
		assert.equal(gl.canvas.getContext(name === 'WebGL' ? 'webgl2' : 'webgl'), null);
		const fallback = create();
		assert.equal(fallback.canvas.width, 300);
		assert.equal(fallback.canvas.height, 150);
	});

	test(`${name}: setting width or height resizes and clears the drawing buffer`, { skip }, () => {
		const gl = create(8, 8);
		gl.clearColor(1, 0, 0, 1);
		gl.clear(gl.COLOR_BUFFER_BIT);
		assert.deepEqual(pixel(gl, 4, 4), [255, 0, 0, 255]);

		gl.canvas.width = 32;
		assert.equal(gl.canvas.width, 32);
		assert.equal(gl.drawingBufferWidth, 32);
		assert.equal(gl.drawingBufferHeight, 8);
		assert.deepEqual(pixel(gl, 4, 4), [0, 0, 0, 0], 'cleared');
		assert.deepEqual(Array.from(gl.getParameter(gl.VIEWPORT)), [0, 0, 8, 8], 'the viewport is left as it was');
		assert.deepEqual(Array.from(gl.getParameter(gl.COLOR_CLEAR_VALUE)), [1, 0, 0, 1], 'and so is the clear color');

		gl.viewport(0, 0, 32, 20);
		gl.canvas.height = 20;
		assert.equal(gl.drawingBufferHeight, 20);
		gl.clear(gl.COLOR_BUFFER_BIT);
		assert.deepEqual(pixel(gl, 31, 19), [255, 0, 0, 255]);
		assert.equal(gl.getError(), 0);
	});

	test(`${name}: the same size clears too, and a bound framebuffer stays bound`, { skip }, () => {
		const gl = create(8, 8);
		gl.clearColor(0, 1, 0, 1);
		gl.enable(gl.SCISSOR_TEST);
		gl.scissor(0, 0, 4, 4);
		gl.clear(gl.COLOR_BUFFER_BIT);
		const framebuffer = gl.createFramebuffer();
		gl.bindFramebuffer(gl.FRAMEBUFFER, framebuffer);
		gl.canvas.width = 8;
		assert.notEqual(gl.getParameter(gl.FRAMEBUFFER_BINDING), null);
		assert.equal(gl.isEnabled(gl.SCISSOR_TEST), true);
		gl.bindFramebuffer(gl.FRAMEBUFFER, null);
		assert.deepEqual(pixel(gl, 1, 1), [0, 0, 0, 0]);
		assert.equal(gl.getError(), 0);
	});
}

test('calls made before a resize run before it', { skip }, () => {
	const gl = CanvasModule.createWebGL2Context({ version: 2 }, 8, 8);
	gl.clearColor(0, 0, 1, 1);
	gl.canvas.width = 16;
	gl.clear(gl.COLOR_BUFFER_BIT);
	assert.equal(gl.drawingBufferWidth, 16);
	assert.deepEqual(pixel(gl, 15, 7), [0, 0, 255, 255]);
});

test('width and height take what OffscreenCanvas takes', () => {
	const gl = CanvasModule.createWebGLContext({ version: 1 }, 8, 8);
	assert.throws(() => (gl.canvas.width = -1), TypeError);
	assert.throws(() => (gl.canvas.height = NaN), TypeError);
	assert.equal(gl.canvas.width, 8);
	gl.canvas.width = '10.7';
	assert.equal(gl.canvas.width, 10);
});

test('gl.canvas is an EventTarget', { skip: typeof EventTarget !== 'function' && 'no EventTarget' }, () => {
	const gl = CanvasModule.createWebGLContext({ version: 1 }, 8, 8);
	assert.ok(gl.canvas instanceof EventTarget);
	let heard = 0;
	gl.canvas.addEventListener('ping', () => heard++);
	gl.canvas.dispatchEvent(new Event('ping'));
	assert.equal(heard, 1);
});
