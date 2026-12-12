// WebGL extensions on ANGLE (Windows): what each WebGL version offers, enabling on getExtension,
// and the extension objects' members packages/canvas reads (ext_name, constants, methods).
import assert from 'node:assert/strict';
import test from 'node:test';

import { CanvasModule } from './addon.mjs';

const skip = process.platform !== 'win32' && 'ANGLE on Windows only';

const TEXTURE_2D = 0x0de1;
const RGBA = 0x1908;
const FLOAT = 0x1406;
const NO_ERROR = 0;

function webgl(version) {
	return version === 2 ? CanvasModule.createWebGL2Context({ version: 2 }, 16, 16) : CanvasModule.createWebGLContext({ version: 1 }, 16, 16);
}

test('getSupportedExtensions lists WebGL names, per version', { skip }, () => {
	const v1 = webgl(1).getSupportedExtensions();
	const v2 = webgl(2).getSupportedExtensions();
	assert.ok(v1.every((name) => !name.startsWith('GL_')), `GL names leaked: ${v1}`);
	for (const name of ['ANGLE_instanced_arrays', 'OES_vertex_array_object', 'OES_texture_float', 'WEBGL_lose_context']) {
		assert.ok(v1.includes(name), `${name} missing from WebGL 1`);
	}
	// WebGL 2 has these in core.
	for (const name of ['ANGLE_instanced_arrays', 'OES_vertex_array_object', 'OES_texture_float', 'WEBGL_draw_buffers']) {
		assert.ok(!v2.includes(name), `${name} offered on WebGL 2`);
	}
	assert.ok(v2.includes('EXT_color_buffer_float'));
	assert.ok(!v1.includes('EXT_color_buffer_float'));
	assert.ok(v1.includes('WEBGL_multi_draw') && v2.includes('WEBGL_multi_draw'), 'WEBGL_multi_draw');
	assert.ok(!v1.includes('EXT_disjoint_timer_query_webgl2'), 'the WebGL 2 timer extension on WebGL 1');
	assert.ok(!v2.includes('EXT_disjoint_timer_query'), 'the WebGL 1 timer extension on WebGL 2');
});

test('WEBGL_debug_renderer_info unmasks the vendor and renderer', { skip }, () => {
	for (const version of [1, 2]) {
		const gl = webgl(version);
		const ext = gl.getExtension('WEBGL_debug_renderer_info');
		assert.equal(ext.UNMASKED_RENDERER_WEBGL, 0x9246);
		const renderer = gl.getParameter(ext.UNMASKED_RENDERER_WEBGL);
		assert.ok(renderer.length > 0);
		assert.equal(renderer, gl.getParameter(0x1f01));
		assert.equal(gl.getParameter(ext.UNMASKED_VENDOR_WEBGL), gl.getParameter(0x1f00));
	}
});

test('every supported extension comes back with its ext_name', { skip }, () => {
	for (const version of [1, 2]) {
		const gl = webgl(version);
		for (const name of gl.getSupportedExtensions()) {
			assert.equal(gl.getExtension(name)?.ext_name, name, `WebGL ${version} ${name}`);
		}
		assert.equal(gl.getExtension('NOT_an_extension'), null);
	}
});

test('getExtension enables the extension (float textures after OES_texture_float)', { skip }, () => {
	const gl = webgl(1);
	gl.bindTexture(TEXTURE_2D, gl.createTexture());
	gl.texImage2D(TEXTURE_2D, 0, RGBA, 1, 1, 0, RGBA, FLOAT, new Float32Array(4));
	assert.notEqual(gl.getError(), NO_ERROR);
	assert.ok(gl.getExtension('OES_texture_float'));
	gl.texImage2D(TEXTURE_2D, 0, RGBA, 1, 1, 0, RGBA, FLOAT, new Float32Array(4));
	assert.equal(gl.getError(), NO_ERROR);
});

test('WebGL 1 extension objects work on an ES 2 context', { skip }, () => {
	const gl = webgl(1);
	const vao = gl.getExtension('OES_vertex_array_object');
	assert.equal(vao.VERTEX_ARRAY_BINDING_OES, 0x85b5);
	const array = vao.createVertexArrayOES();
	vao.bindVertexArrayOES(array);
	assert.equal(vao.isVertexArrayOES(array), true);
	vao.deleteVertexArrayOES(array);

	const instanced = gl.getExtension('ANGLE_instanced_arrays');
	assert.equal(instanced.VERTEX_ATTRIB_ARRAY_DIVISOR_ANGLE, 0x88fe);
	instanced.vertexAttribDivisorANGLE(0, 1);

	const drawBuffers = gl.getExtension('WEBGL_draw_buffers');
	assert.equal(drawBuffers.COLOR_ATTACHMENT1_EXT, 0x8ce1);
	assert.equal(drawBuffers.DRAW_BUFFER0_EXT, 0x8825);
	// The default framebuffer takes BACK (COLOR_ATTACHMENTi is for framebuffer objects).
	drawBuffers.drawBuffersWEBGL([0x0405]);

	const minmax = gl.getExtension('EXT_blend_minmax');
	assert.deepEqual([minmax.MIN_EXT, minmax.MAX_EXT], [0x8007, 0x8008]);
	assert.equal(gl.getExtension('OES_texture_half_float').HALF_FLOAT_OES, 0x8d61);
	assert.equal(gl.getExtension('EXT_texture_filter_anisotropic').TEXTURE_MAX_ANISOTROPY_EXT, 0x84fe);
	assert.equal(gl.getError(), NO_ERROR);
});

const VERTEX_SHADER = 0x8b31;
const FRAGMENT_SHADER = 0x8b30;
const INVALID_ENUM = 0x500;
const INVALID_VALUE = 0x501;

function linked(gl, vertex, fragment) {
	const program = gl.createProgram();
	for (const [kind, source] of [
		[VERTEX_SHADER, vertex],
		[FRAGMENT_SHADER, fragment],
	]) {
		const shader = gl.createShader(kind);
		gl.shaderSource(shader, source);
		gl.compileShader(shader);
		gl.attachShader(program, shader);
	}
	gl.linkProgram(program);
	return program;
}

test('null and other non-number arguments convert like WebIDL', { skip }, () => {
	const gl = webgl(2);
	gl.bindTexture(TEXTURE_2D, gl.createTexture());
	gl.texStorage2D(TEXTURE_2D, 1, null, 4, 4);
	assert.equal(gl.getError(), INVALID_ENUM);
	gl.texStorage2D(TEXTURE_2D, null, 0x8058, 4, 4);
	assert.equal(gl.getError(), INVALID_VALUE);
	gl.texStorage2D(TEXTURE_2D, 1, 0x8058, '4', undefined);
	assert.equal(gl.getError(), INVALID_VALUE);
	gl.texParameteri(TEXTURE_2D, 0x2801, null);
	assert.equal(gl.getError(), INVALID_ENUM);
	gl.depthMask(0);
	gl.colorMask(1, 1, 1, null);
	assert.equal(gl.getError(), NO_ERROR);

	const program = linked(gl, 'uniform vec4 u; uniform ivec2 i; void main() { gl_Position = u + vec4(i, 0, 0); }', 'precision mediump float; void main() { gl_FragColor = vec4(1); }');
	gl.useProgram(program);
	const u = gl.getUniformLocation(program, 'u');
	gl.uniform4fv(u, [1, null, NaN, '2']);
	gl.uniform2iv(gl.getUniformLocation(program, 'i'), [null, 3.7]);
	assert.equal(gl.getError(), NO_ERROR);
	assert.deepEqual(Array.from(gl.getUniform(program, u)).slice(0, 2), [1, 0]);
	assert.deepEqual(Array.from(gl.getUniform(program, gl.getUniformLocation(program, 'i'))), [0, 3]);
	// Not a sequence: a TypeError, as in browsers.
	assert.throws(() => gl.uniform4fv(u, null));
});

test('a null uniform location is ignored, without an error', { skip }, () => {
	const gl = webgl(2);
	const calls = [
		() => gl.uniform1f(null, 1),
		() => gl.uniform2i(null, 1, 2),
		() => gl.uniform3fv(null, [1, 2, 3]),
		() => gl.uniform4iv(undefined, new Int32Array(4)),
		() => gl.uniformMatrix3fv(null, false, new Float32Array(9)),
		() => gl.uniformMatrix4fv(null, false, new Float32Array(16)),
		() => gl.uniform2ui(null, 1, 2),
		() => gl.uniform4uiv(null, new Uint32Array(4)),
		() => gl.uniformMatrix2x3fv(null, false, new Float32Array(6)),
	];
	for (const call of calls) {
		assert.doesNotThrow(call, call.toString());
		assert.equal(gl.getError(), NO_ERROR, call.toString());
	}
});

test('WEBGL_clip_cull_distance: WebGL 2 only, constants, limits', { skip }, () => {
	assert.equal(webgl(1).getExtension('WEBGL_clip_cull_distance'), null);
	const gl = webgl(2);
	const ext = gl.getExtension('WEBGL_clip_cull_distance');
	assert.ok(ext, 'WEBGL_clip_cull_distance');
	assert.equal(ext.ext_name, 'WEBGL_clip_cull_distance');
	assert.equal(ext.CLIP_DISTANCE0_WEBGL, 0x3000);
	assert.equal(ext.CLIP_DISTANCE7_WEBGL, 0x3007);
	assert.ok(gl.getParameter(ext.MAX_CLIP_DISTANCES_WEBGL) >= 8);
	assert.equal(typeof gl.getParameter(ext.MAX_CULL_DISTANCES_WEBGL), 'number');
	gl.enable(ext.CLIP_DISTANCE0_WEBGL);
	assert.equal(gl.isEnabled(ext.CLIP_DISTANCE0_WEBGL), true);
	assert.equal(gl.getError(), NO_ERROR);
});

test('WEBGL_multi_draw shaders read gl_DrawID', { skip }, () => {
	for (const version of [1, 2]) {
		const gl = webgl(version);
		const ext = gl.getExtension('WEBGL_multi_draw');
		const vertex = '#extension GL_ANGLE_multi_draw : require\nattribute vec2 p;\nvarying float id;\nvoid main() { id = float(gl_DrawID); gl_Position = vec4(p, 0.0, 1.0); }';
		const program = linked(gl, vertex, 'precision mediump float;\nvarying float id;\nvoid main() { gl_FragColor = vec4(1.0 - id, id, 0.0, 1.0); }');
		assert.equal(gl.getProgramParameter(program, 0x8b82), true, `link, WebGL ${version}`);
		gl.useProgram(program);
		const buffer = gl.createBuffer();
		gl.bindBuffer(0x8892, buffer);
		gl.bufferData(0x8892, new Float32Array([-1, -1, 0, -1, -1, 1, 0, 1, 0, -1, 1, -1, 0, 1, 1, 1]), 0x88e4);
		const p = gl.getAttribLocation(program, 'p');
		gl.enableVertexAttribArray(p);
		gl.vertexAttribPointer(p, 2, FLOAT, false, 0, 0);
		ext.multiDrawArraysWEBGL(0x0005, new Int32Array([0, 4]), 0, new Int32Array([4, 4]), 0, 2);
		const pixels = new Uint8Array(16 * 4);
		gl.readPixels(0, 8, 16, 1, RGBA, 0x1401, pixels);
		assert.deepEqual(Array.from(pixels.slice(0, 4)), [255, 0, 0, 255], `draw 0, WebGL ${version}`);
		assert.deepEqual(Array.from(pixels.slice(60, 64)), [0, 255, 0, 255], `draw 1, WebGL ${version}`);
		assert.equal(gl.getError(), NO_ERROR);
	}
});
