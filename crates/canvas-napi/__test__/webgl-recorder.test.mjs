import assert from 'node:assert/strict';
import test from 'node:test';

import { CanvasModule } from './addon.mjs';

const SIZE = 8;
const { WebGLRenderingContext, WebGL2RenderingContext } = CanvasModule;

const recorded = (gl) => gl.__attachCommands()[0];

function context(record = true) {
	const gl = CanvasModule.createWebGL2Context({ version: 2 }, SIZE, SIZE);
	gl.recordCommands = record;
	return gl;
}

function pixels(gl) {
	const out = new Uint8Array(SIZE * SIZE * 4);
	gl.readPixels(0, 0, SIZE, SIZE, gl.RGBA, gl.UNSIGNED_BYTE, out);
	return out;
}

function program(gl) {
	const shader = (type, source) => {
		const s = gl.createShader(type);
		gl.shaderSource(s, source);
		gl.compileShader(s);
		return s;
	};
	const p = gl.createProgram();
	gl.attachShader(p, shader(gl.VERTEX_SHADER, '#version 300 es\nin vec2 p; uniform mat4 m; void main() { gl_Position = m * vec4(p, 0.0, 1.0); }'));
	gl.attachShader(p, shader(gl.FRAGMENT_SHADER, '#version 300 es\nprecision mediump float; uniform vec4 c; uniform float k; out vec4 o; void main() { o = c * k; }'));
	gl.linkProgram(p);
	const vao = gl.createVertexArray();
	gl.bindVertexArray(vao);
	const buffer = gl.createBuffer();
	gl.bindBuffer(gl.ARRAY_BUFFER, buffer);
	gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 1, -1, -1, 1, 1, 1]), gl.STATIC_DRAW);
	gl.enableVertexAttribArray(0);
	gl.vertexAttribPointer(0, 2, gl.FLOAT, false, 0, 0);
	const indices = gl.createBuffer();
	gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, indices);
	gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, new Uint16Array([0, 1, 2, 2, 1, 3]), gl.STATIC_DRAW);
	gl.bindVertexArray(null);
	return { p, vao, m: gl.getUniformLocation(p, 'm'), c: gl.getUniformLocation(p, 'c'), k: gl.getUniformLocation(p, 'k') };
}

function scene(gl) {
	const { p, vao, m, c, k } = program(gl);
	gl.viewport(0, 0, SIZE, SIZE);
	gl.clearColor(0.2, 0.4, 0.6, 1);
	gl.clear(gl.COLOR_BUFFER_BIT);
	gl.enable(gl.SCISSOR_TEST);
	gl.scissor(0, 0, SIZE / 2, SIZE);
	gl.enable(gl.BLEND);
	gl.blendFuncSeparate(gl.SRC_ALPHA, gl.ONE_MINUS_SRC_ALPHA, gl.ONE, gl.ZERO);
	gl.useProgram(p);
	gl.bindVertexArray(vao);
	gl.uniformMatrix4fv(m, false, [0.5, 0, 0, 0, 0, 0.5, 0, 0, 0, 0, 1, 0, 0.25, 0, 0, 1]);
	gl.uniform4fv(c, new Float32Array([1, 0.5, 0, 0.5]));
	gl.uniform1f(k, 1);
	gl.drawElements(gl.TRIANGLES, 6, gl.UNSIGNED_SHORT, 0);
	gl.disable(gl.SCISSOR_TEST);
	gl.uniform4f(c, 0, 1, 0, 1);
	gl.uniformMatrix4fv(m, false, new Float32Array([0.25, 0, 0, 0, 0, 0.25, 0, 0, 0, 0, 1, 0, -0.5, -0.5, 0, 1]));
	gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4);
	gl.bindVertexArray(null);
}

test('the recorder replaces the small calls on both prototypes, on by default', () => {
	for (const type of [WebGLRenderingContext, WebGL2RenderingContext]) {
		assert.equal(type.recordCommands, true);
		assert.ok(!String(type.prototype.drawArrays).includes('[native code]'), 'drawArrays');
		assert.ok(String(type.prototype.readPixels).includes('[native code]'), 'readPixels stays native');
	}
	assert.ok(!String(WebGL2RenderingContext.prototype.bindVertexArray).includes('[native code]'));
	assert.equal(context().recordCommands, true);
});

test('a receiver of the other version, or not a context, is rejected as natively', () => {
	const gl1 = CanvasModule.createWebGLContext({ version: 1 }, SIZE, SIZE);
	const gl2 = context();
	assert.throws(() => WebGL2RenderingContext.prototype.bindVertexArray.call(gl1, null), /Illegal invocation/);
	assert.throws(() => WebGL2RenderingContext.prototype.uniform1f.call({}, null, 1), /Illegal invocation/);
	assert.throws(() => WebGLRenderingContext.prototype.clear.call({}, 0x4000), /Illegal invocation/);
	gl2.clear(gl2.COLOR_BUFFER_BIT);
	assert.equal(recorded(gl1), 0);
});

test('a recorded frame draws what the same calls draw one by one', () => {
	const recordedGl = context(true);
	const direct = context(false);
	scene(recordedGl);
	assert.ok(recorded(recordedGl) > 0, 'calls were recorded');
	scene(direct);
	assert.equal(recorded(direct), 0, 'nothing recorded with recording off');
	assert.deepEqual(pixels(recordedGl), pixels(direct));
	assert.equal(recordedGl.getError(), 0);
	assert.equal(direct.getError(), 0);
});

test('a call that is not recorded runs after the recorded ones, on any context', () => {
	const a = context();
	const b = context();
	a.clearColor(1, 0, 0, 1);
	a.clear(a.COLOR_BUFFER_BIT);
	assert.ok(recorded(a) > 0);
	b.getError();
	assert.equal(recorded(a), 0, 'a call into b ran what a recorded');
	assert.deepEqual(Array.from(pixels(a).subarray(0, 4)), [255, 0, 0, 255]);
});

test('getError reports errors from recorded calls', () => {
	const gl = context();
	gl.enable(0x1234);
	assert.equal(gl.getError(), gl.INVALID_ENUM);
	assert.equal(gl.getError(), 0);
});

test('getUniform sees recorded uniforms', () => {
	const gl = context();
	const { p, c } = program(gl);
	gl.useProgram(p);
	gl.uniform4f(c, 0.25, 0.5, 0.75, 1);
	assert.deepEqual(Array.from(gl.getUniform(p, c)), [0.25, 0.5, 0.75, 1]);
});

test('what is recorded runs at the end of the task', async () => {
	const gl = context();
	gl.clearColor(0, 1, 0, 1);
	gl.clear(gl.COLOR_BUFFER_BIT);
	assert.ok(recorded(gl) > 0);
	await null;
	assert.equal(recorded(gl), 0);
});

test('a full buffer runs and recording carries on', () => {
	const gl = context();
	const capacity = gl.__attachCommands().length;
	for (let i = 0; i < capacity; i++) {
		gl.clearColor(i & 1, 0, 0, 1);
	}
	assert.ok(recorded(gl) < capacity);
	gl.clear(gl.COLOR_BUFFER_BIT);
	assert.deepEqual(Array.from(pixels(gl).subarray(0, 4)), [255, 0, 0, 255]);
});

test('__runCommands from another encoder runs after what the recorder holds', () => {
	const gl = context();
	gl.clearColor(0, 0, 1, 1);
	const batch = new Uint32Array([22, gl.COLOR_BUFFER_BIT]);
	gl.__runCommands(batch, batch.length);
	assert.deepEqual(Array.from(pixels(gl).subarray(0, 4)), [0, 0, 255, 255]);
});

test('calls the buffer cannot hold go to native, as with recording off', () => {
	const results = [true, false].map((record) => {
		const gl = context(record);
		const { p, c } = program(gl);
		gl.useProgram(p);
		const out = [];
		// An array past the inline limit, and offsets native rejects.
		gl.uniform4fv(c, new Float32Array(8192).fill(0.5));
		out.push(Array.from(gl.getUniform(p, c)), gl.getError());
		gl.drawElements(gl.TRIANGLES, 3, gl.UNSIGNED_SHORT, -2);
		out.push(gl.getError());
		gl.drawElements(gl.TRIANGLES, 3, gl.UNSIGNED_SHORT, 1);
		out.push(gl.getError());
		return out;
	});
	assert.deepEqual(results[0], results[1]);
	assert.equal(results[0][2], 0x0501, 'a negative offset is INVALID_VALUE');
	assert.equal(results[0][3], 0x0502, 'an offset not a multiple of the index size is INVALID_OPERATION');
});

test('srcOffset and srcLength are recorded, as WebGL 2 reads them', () => {
	const gl = context();
	const { p, m, c } = program(gl);
	gl.useProgram(p);
	const data = new Float32Array([9, 9, 9, 9, 0.5, 0.25, 0.125, 1, 7, 7, 7, 7]);
	gl.uniform4fv(c, data, 4, 4);
	assert.ok(recorded(gl) > 0, 'recorded, not sent to native');
	assert.deepEqual(Array.from(gl.getUniform(p, c)), [0.5, 0.25, 0.125, 1]);
	gl.uniform4fv(c, data, 8);
	assert.deepEqual(Array.from(gl.getUniform(p, c)), [7, 7, 7, 7], 'srcLength 0 reads to the end');
	gl.uniform4fv(c, [1, 2, 3, 4, 0, 0.5, 0, 1], 4, 0);
	assert.deepEqual(Array.from(gl.getUniform(p, c)), [0, 0.5, 0, 1], 'from a plain array');
	const matrices = new Float32Array(32);
	matrices.set([2, 0, 0, 0, 0, 2, 0, 0, 0, 0, 2, 0, 0, 0, 0, 1], 16);
	gl.uniformMatrix4fv(m, false, matrices, 16, 16);
	assert.ok(recorded(gl) > 0);
	assert.deepEqual(Array.from(gl.getUniform(p, m)), Array.from(matrices.subarray(16)));
	assert.equal(gl.getError(), 0);
	gl.uniformMatrix4fv(m, false, matrices.subarray(16), 0);
	assert.ok(recorded(gl) > 0, 'an explicit srcOffset of 0 is recorded too');
	assert.equal(gl.getError(), 0);
});

test('WebGL 1 has no srcOffset, so extra arguments are ignored', () => {
	const gl = CanvasModule.createWebGLContext({ version: 1 }, SIZE, SIZE);
	const shader = (type, source) => {
		const s = gl.createShader(type);
		gl.shaderSource(s, source);
		gl.compileShader(s);
		return s;
	};
	const p = gl.createProgram();
	gl.attachShader(p, shader(gl.VERTEX_SHADER, 'void main() { gl_Position = vec4(0.0); }'));
	gl.attachShader(p, shader(gl.FRAGMENT_SHADER, 'precision mediump float; uniform vec4 c; void main() { gl_FragColor = c; }'));
	gl.linkProgram(p);
	gl.useProgram(p);
	const c = gl.getUniformLocation(p, 'c');
	gl.uniform4fv(c, new Float32Array([0.5, 0.25, 0.125, 1]), 2, 1);
	assert.ok(recorded(gl) > 0);
	assert.deepEqual(Array.from(gl.getUniform(p, c)), [0.5, 0.25, 0.125, 1]);
	assert.equal(gl.getError(), 0);
});

test('flushWebGLCommands runs what every context recorded', () => {
	const a = context();
	const b = CanvasModule.createWebGLContext({ version: 1 }, SIZE, SIZE);
	a.clearColor(1, 0, 0, 1);
	a.clear(a.COLOR_BUFFER_BIT);
	b.clearColor(0, 0, 1, 1);
	b.clear(b.COLOR_BUFFER_BIT);
	assert.ok(recorded(a) > 0 && recorded(b) > 0);
	CanvasModule.flushWebGLCommands();
	assert.equal(recorded(a), 0);
	assert.equal(recorded(b), 0);
	assert.equal(a.recordCommands, true, 'recording carries on');
	assert.deepEqual(Array.from(pixels(a).subarray(0, 4)), [255, 0, 0, 255]);
	CanvasModule.flushWebGLCommands();
});

test('turning recording off runs what is recorded, and calls go to native after', () => {
	const gl = context();
	gl.clearColor(1, 1, 0, 1);
	gl.recordCommands = false;
	assert.equal(recorded(gl), 0);
	gl.clear(gl.COLOR_BUFFER_BIT);
	assert.equal(recorded(gl), 0);
	assert.deepEqual(Array.from(pixels(gl).subarray(0, 4)), [255, 255, 0, 255]);
});

test('the class default applies to contexts that have not recorded yet', () => {
	WebGL2RenderingContext.recordCommands = false;
	try {
		assert.equal(WebGLRenderingContext.recordCommands, false, 'shared by WebGL 1 and 2');
		const gl = CanvasModule.createWebGL2Context({ version: 2 }, SIZE, SIZE);
		assert.equal(gl.recordCommands, false);
		gl.clearColor(0, 1, 1, 1);
		assert.equal(gl.__attachCommands()[0], 0);
	} finally {
		WebGL2RenderingContext.recordCommands = true;
	}
});

test('a context collected with calls recorded leaves the others working', { skip: typeof gc !== 'function' && 'needs --expose-gc' }, async () => {
	for (let i = 0; i < 8; i++) {
		const gl = context();
		gl.clearColor(1, 0, 0, 1);
		gl.clear(gl.COLOR_BUFFER_BIT);
	}
	await new Promise((resolve) => setImmediate(resolve));
	gc();
	await new Promise((resolve) => setImmediate(resolve));
	const gl = context();
	gl.clearColor(0, 1, 0, 1);
	gl.clear(gl.COLOR_BUFFER_BIT);
	assert.deepEqual(Array.from(pixels(gl).subarray(0, 4)), [0, 255, 0, 255]);
});

test('another context reading a canvas sees the calls recorded on it', () => {
	const source = CanvasModule.createWebGLContext({ version: 1 }, 4, 4);
	source.clearColor(0, 0, 1, 1);
	source.clear(source.COLOR_BUFFER_BIT);
	assert.ok(recorded(source) > 0);
	const gl = CanvasModule.createWebGLContext({ version: 1 }, 4, 4);
	const texture = gl.createTexture();
	gl.bindTexture(gl.TEXTURE_2D, texture);
	gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, source);
	gl.bindFramebuffer(gl.FRAMEBUFFER, gl.createFramebuffer());
	gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, texture, 0);
	const px = new Uint8Array(4);
	gl.readPixels(0, 0, 1, 1, gl.RGBA, gl.UNSIGNED_BYTE, px);
	assert.deepEqual(Array.from(px), [0, 0, 255, 255]);
});

// Windows: a view's WebGL context can run on the WebGL thread, where a batch is posted, not run.
const threadedSkip = process.platform !== 'win32' && 'threaded WebGL is a Windows/Linux host feature';

function threadedContext(record) {
	const host = new CanvasModule.NSCCanvas();
	host.setSurfaceSize(SIZE, SIZE);
	host.threadedWebGL = true;
	host.initContext('webgl2', true, false, true, false, 0, true, true, false, false, false, false, 0);
	const gl = CanvasModule.createWebGL2Context({ version: 2 }, BigInt(host.nativeContext), 1, -16777216, 160, 0);
	gl.recordCommands = record;
	return { host, gl };
}

test('threaded: a recorded frame draws what the same calls draw one by one', { skip: threadedSkip }, () => {
	const a = threadedContext(true);
	const b = threadedContext(false);
	scene(a.gl);
	assert.ok(recorded(a.gl) > 0);
	scene(b.gl);
	assert.deepEqual(pixels(a.gl), pixels(b.gl));
	assert.equal(a.gl.getError(), 0);
	assert.equal(b.gl.getError(), 0);
});

test('threaded: calls into other contexts and readbacks run what is recorded first', { skip: threadedSkip }, async () => {
	const { gl } = threadedContext(true);
	const other = context();
	gl.clearColor(1, 0, 1, 1);
	gl.clear(gl.COLOR_BUFFER_BIT);
	other.getError();
	assert.equal(recorded(gl), 0);
	assert.deepEqual(Array.from(pixels(gl).subarray(0, 4)), [255, 0, 255, 255]);
	gl.enable(0x1234);
	assert.equal(gl.getError(), gl.INVALID_ENUM);
	for (let i = 0; i < gl.__attachCommands().length; i++) {
		gl.clearColor(0, i & 1, 0, 1);
	}
	gl.clear(gl.COLOR_BUFFER_BIT);
	await null;
	assert.equal(recorded(gl), 0);
	assert.deepEqual(Array.from(pixels(gl).subarray(0, 4)), [0, 255, 0, 255]);
});

test('threaded: a context reading a threaded canvas sees the calls recorded on it', { skip: threadedSkip }, () => {
	const { gl: source } = threadedContext(true);
	source.clearColor(0, 0, 1, 1);
	source.clear(source.COLOR_BUFFER_BIT);
	const gl = CanvasModule.createWebGLContext({ version: 1 }, 4, 4);
	const texture = gl.createTexture();
	gl.bindTexture(gl.TEXTURE_2D, texture);
	gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, source);
	gl.bindFramebuffer(gl.FRAMEBUFFER, gl.createFramebuffer());
	gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, texture, 0);
	const px = new Uint8Array(4);
	gl.readPixels(0, 0, 1, 1, gl.RGBA, gl.UNSIGNED_BYTE, px);
	assert.deepEqual(Array.from(px), [0, 0, 255, 255]);
});
