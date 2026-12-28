/**
 * WebGL 1 and 2: context attributes, the constant table, error reporting, object
 * lifecycle, and end-to-end draws whose pixels are read back.
 */

import { suite, test, ok, equal, notEqual, closeTo, oneOf, arrayEqual, throws, makeCanvas } from './harness';
import { ImageAsset, WebGLRenderingContext, WebGL2RenderingContext } from '@nativescript/canvas';

function makeGL(version: 1 | 2, options?: any) {
	const canvas = makeCanvas(64, 64);
	const gl = canvas.getContext(version === 1 ? 'webgl' : 'webgl2', options) as any;
	return { canvas, gl };
}

const VERTEX = `
attribute vec2 aPos;
void main() { gl_Position = vec4(aPos, 0.0, 1.0); }
`;

const FRAGMENT = `
precision mediump float;
uniform vec4 uColor;
void main() { gl_FragColor = uColor; }
`;

function buildProgram(gl: any, vertexSource = VERTEX, fragmentSource = FRAGMENT) {
	const vs = gl.createShader(gl.VERTEX_SHADER);
	gl.shaderSource(vs, vertexSource);
	gl.compileShader(vs);
	if (!gl.getShaderParameter(vs, gl.COMPILE_STATUS)) {
		throw new Error(`vertex shader: ${gl.getShaderInfoLog(vs)}`);
	}
	const fs = gl.createShader(gl.FRAGMENT_SHADER);
	gl.shaderSource(fs, fragmentSource);
	gl.compileShader(fs);
	if (!gl.getShaderParameter(fs, gl.COMPILE_STATUS)) {
		throw new Error(`fragment shader: ${gl.getShaderInfoLog(fs)}`);
	}
	const program = gl.createProgram();
	gl.attachShader(program, vs);
	gl.attachShader(program, fs);
	gl.linkProgram(program);
	if (!gl.getProgramParameter(program, gl.LINK_STATUS)) {
		throw new Error(`link: ${gl.getProgramInfoLog(program)}`);
	}
	return program;
}

/** Draws a white triangle on black and counts edge pixels that are neither: only multisampling makes them. */
export function antialiasedEdgePixels(gl: any): number {
	const w = gl.drawingBufferWidth;
	const h = gl.drawingBufferHeight;
	gl.viewport(0, 0, w, h);
	gl.clearColor(0, 0, 0, 1);
	gl.clear(gl.COLOR_BUFFER_BIT);
	const program = buildProgram(gl);
	gl.useProgram(program);
	const buffer = gl.createBuffer();
	gl.bindBuffer(gl.ARRAY_BUFFER, buffer);
	gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-0.9, -0.8, 0.9, -0.3, -0.2, 0.9]), gl.STATIC_DRAW);
	const pos = gl.getAttribLocation(program, 'aPos');
	gl.enableVertexAttribArray(pos);
	gl.vertexAttribPointer(pos, 2, gl.FLOAT, false, 0, 0);
	gl.uniform4f(gl.getUniformLocation(program, 'uColor'), 1, 1, 1, 1);
	gl.drawArrays(gl.TRIANGLES, 0, 3);
	const pixels = new Uint8Array(w * h * 4);
	gl.readPixels(0, 0, w, h, gl.RGBA, gl.UNSIGNED_BYTE, pixels);
	let partial = 0;
	for (let i = 0; i < pixels.length; i += 4) {
		if (pixels[i] > 8 && pixels[i] < 247) partial++;
	}
	gl.deleteBuffer(buffer);
	gl.deleteProgram(program);
	return partial;
}

/** antialias: as requested and as granted: SAMPLES, getContextAttributes, edge pixels, and reads. */
export function checkAntialias(gl: any, requested: boolean) {
	const samples = gl.getParameter(gl.SAMPLES);
	const granted = gl.getContextAttributes().antialias;
	equal(granted, samples > 0, `getContextAttributes().antialias is ${granted} with SAMPLES ${samples}`);
	if (requested) {
		ok(samples === 0 || samples === 4 || samples === 2, `SAMPLES is ${samples}, expected 4 (2 where the device has no 4x)`);
	} else {
		equal(samples, 0, 'SAMPLES');
	}
	const partial = antialiasedEdgePixels(gl);
	if (granted) {
		ok(partial > 0, 'an antialiased edge has no partially covered pixels');
	} else {
		equal(partial, 0, 'partially covered pixels without antialias');
	}
	equal(gl.getError(), gl.NO_ERROR, 'drawing and readPixels');

	gl.clearColor(0, 1, 0, 1);
	gl.clear(gl.COLOR_BUFFER_BIT);
	const texture = gl.createTexture();
	gl.bindTexture(gl.TEXTURE_2D, texture);
	gl.copyTexImage2D(gl.TEXTURE_2D, 0, gl.RGBA, 0, 0, 4, 4, 0);
	equal(gl.getError(), gl.NO_ERROR, 'copyTexImage2D from the drawing buffer');
	const fb = gl.createFramebuffer();
	gl.bindFramebuffer(gl.FRAMEBUFFER, fb);
	gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, texture, 0);
	const pixel = new Uint8Array(4);
	gl.readPixels(1, 1, 1, 1, gl.RGBA, gl.UNSIGNED_BYTE, pixel);
	arrayEqual(pixel, [0, 255, 0, 255], 'copied pixel');
	gl.bindFramebuffer(gl.FRAMEBUFFER, null);

	gl.clearColor(0, 0, 1, 1);
	gl.clear(gl.COLOR_BUFFER_BIT);
	gl.copyTexSubImage2D(gl.TEXTURE_2D, 0, 0, 0, 0, 0, 2, 2);
	equal(gl.getError(), gl.NO_ERROR, 'copyTexSubImage2D from the drawing buffer');
	gl.bindFramebuffer(gl.FRAMEBUFFER, fb);
	gl.readPixels(1, 1, 1, 1, gl.RGBA, gl.UNSIGNED_BYTE, pixel);
	arrayEqual(pixel, [0, 0, 255, 255], 'sub-copied pixel');
	gl.readPixels(3, 3, 1, 1, gl.RGBA, gl.UNSIGNED_BYTE, pixel);
	arrayEqual(pixel, [0, 255, 0, 255], 'pixel outside the sub-copy');
	gl.bindFramebuffer(gl.FRAMEBUFFER, null);
	gl.deleteFramebuffer(fb);
	gl.deleteTexture(texture);
}

const TEXTURED_VERTEX = `
attribute vec2 aPos;
varying vec2 vUv;
void main() { vUv = aPos * 0.5 + 0.5; gl_Position = vec4(aPos, 0.0, 1.0); }
`;

const TEXTURED_FRAGMENT = `
precision mediump float;
uniform sampler2D uTex;
varying vec2 vUv;
void main() { gl_FragColor = texture2D(uTex, vUv); }
`;

/** Packs `fields` ([value, bits], least significant first) into a 16-byte block. */
function packBlock(fields: [number, number][]): Uint8Array {
	const block = new Uint8Array(16);
	let bit = 0;
	for (const [value, bits] of fields) {
		for (let i = 0; i < bits; i++, bit++) {
			if ((value >> i) & 1) {
				block[bit >> 3] |= 1 << (bit & 7);
			}
		}
	}
	return block;
}

/** A 4x4 BC7 mode 6 block of one colour: endpoint 0 everywhere, each channel (c << 1) | 1. */
function bc7Solid(r7: number, g7: number, b7: number, a7: number): Uint8Array {
	return packBlock([
		[1 << 6, 7],
		[r7, 7],
		[r7, 7],
		[g7, 7],
		[g7, 7],
		[b7, 7],
		[b7, 7],
		[a7, 7],
		[a7, 7],
		[1, 1],
		[1, 1],
	]);
}

/** A 4x4 DXT1 block of one RGB565 colour (both endpoints equal, every index 0). */
function dxt1Solid(rgb565: number): Uint8Array {
	const block = new Uint8Array(8);
	block[0] = block[2] = rgb565 & 0xff;
	block[1] = block[3] = rgb565 >> 8;
	return block;
}

/** Uploads one compressed 4x4 block, draws it over the canvas and reads the centre pixel. */
function sampleCompressed(gl: any, format: number, data: Uint8Array): Uint8Array {
	gl.viewport(0, 0, gl.drawingBufferWidth, gl.drawingBufferHeight);
	const texture = gl.createTexture();
	gl.bindTexture(gl.TEXTURE_2D, texture);
	gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.NEAREST);
	gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.NEAREST);
	gl.compressedTexImage2D(gl.TEXTURE_2D, 0, format, 4, 4, 0, data);
	equal(gl.getError(), gl.NO_ERROR, 'compressedTexImage2D raised an error');
	const program = buildProgram(gl, TEXTURED_VERTEX, TEXTURED_FRAGMENT);
	gl.useProgram(program);
	const buffer = gl.createBuffer();
	gl.bindBuffer(gl.ARRAY_BUFFER, buffer);
	gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 1, -1, -1, 1, 1, 1]), gl.STATIC_DRAW);
	const pos = gl.getAttribLocation(program, 'aPos');
	gl.enableVertexAttribArray(pos);
	gl.vertexAttribPointer(pos, 2, gl.FLOAT, false, 0, 0);
	gl.uniform1i(gl.getUniformLocation(program, 'uTex'), 0);
	gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4);
	const pixel = new Uint8Array(4);
	gl.readPixels(32, 32, 1, 1, gl.RGBA, gl.UNSIGNED_BYTE, pixel);
	equal(gl.getError(), gl.NO_ERROR, 'drawing the compressed texture raised an error');
	return pixel;
}

function near(actual: ArrayLike<number>, expected: number[], tolerance: number, message: string) {
	for (let i = 0; i < expected.length; i++) {
		ok(Math.abs(actual[i] - expected[i]) <= tolerance, `${message}: got [${Array.from(actual)}], expected [${expected}]`);
	}
}

/**
 * Two 16 px wide strips, x in [-1, -0.5] and [0.5, 1], as two 4-vertex triangle strips after
 * one unused vertex; and the same strips as indexed triangles.
 */
function multiDrawScene(gl: any) {
	gl.viewport(0, 0, 64, 64);
	gl.clearColor(0, 0, 0, 1);
	gl.clear(gl.COLOR_BUFFER_BIT);
	const program = buildProgram(gl);
	gl.useProgram(program);
	const buffer = gl.createBuffer();
	gl.bindBuffer(gl.ARRAY_BUFFER, buffer);
	// prettier-ignore
	gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([
		0, 0,
		-1, -1, -0.5, -1, -1, 1, -0.5, 1,
		0.5, -1, 1, -1, 0.5, 1, 1, 1,
	]), gl.STATIC_DRAW);
	const pos = gl.getAttribLocation(program, 'aPos');
	gl.enableVertexAttribArray(pos);
	gl.vertexAttribPointer(pos, 2, gl.FLOAT, false, 0, 0);
	gl.uniform4f(gl.getUniformLocation(program, 'uColor'), 0, 1, 0, 1);
	const indices = gl.createBuffer();
	gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, indices);
	gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, new Uint16Array([1, 2, 3, 2, 3, 4, 5, 6, 7, 6, 7, 8]), gl.STATIC_DRAW);
}

/** Which of the left strip, the gap and the right strip were drawn. */
function multiDrawHits(gl: any): [boolean, boolean, boolean] {
	const pixel = new Uint8Array(4);
	const at = (x: number) => {
		gl.readPixels(x, 32, 1, 1, gl.RGBA, gl.UNSIGNED_BYTE, pixel);
		return pixel[1] > 128;
	};
	return [at(8), at(32), at(56)];
}

async function queryResult(gl: any, available: () => boolean, read: () => number): Promise<number> {
	gl.flush();
	for (let i = 0; i < 200 && !available(); i++) {
		await new Promise((resolve) => setTimeout(resolve, 10));
	}
	ok(available(), 'the query result never became available');
	return read();
}

function registerExtensions(version: 1 | 2) {
	const label = version === 1 ? 'webgl' : 'webgl2';

	suite(`${label}.extensions`, () => {
		test('getSupportedExtensions lists WebGL names, each one getExtension returns', () => {
			const { gl } = makeGL(version);
			const list: string[] = gl.getSupportedExtensions();
			console.log(`WEBGL_EXT|${label}|${list.join(',')}`);
			for (const name of list) {
				ok(!name.startsWith('GL_'), `${name} is a GL extension name`);
				const ext = gl.getExtension(name);
				ok(ext != null, `${name} is listed but getExtension returns null`);
			}
			ok(list.includes('WEBGL_multi_draw'), 'WEBGL_multi_draw is not listed');
			const timer = version === 1 ? 'EXT_disjoint_timer_query' : 'EXT_disjoint_timer_query_webgl2';
			const other = version === 1 ? 'EXT_disjoint_timer_query_webgl2' : 'EXT_disjoint_timer_query';
			ok(!list.includes(other), `${other} is listed on ${label}`);
			equal(list.includes(timer), gl.getExtension(timer) != null, `${timer} listing`);
		});

		test('multiDrawArraysWEBGL draws every range, from an offset into the lists', () => {
			const { gl } = makeGL(version);
			const ext = gl.getExtension('WEBGL_multi_draw');
			ok(ext, 'WEBGL_multi_draw is not offered');
			multiDrawScene(gl);
			ext.multiDrawArraysWEBGL(gl.TRIANGLE_STRIP, new Int32Array([99, 1, 5]), 1, new Int32Array([99, 4, 4]), 1, 2);
			equal(gl.getError(), gl.NO_ERROR, 'multiDrawArraysWEBGL raised an error');
			arrayEqual(multiDrawHits(gl).map(Number), [1, 0, 1], 'left, gap, right');
		});

		test('multiDrawArraysWEBGL takes plain arrays and draws only drawcount ranges', () => {
			const { gl } = makeGL(version);
			const ext = gl.getExtension('WEBGL_multi_draw');
			multiDrawScene(gl);
			ext.multiDrawArraysWEBGL(gl.TRIANGLE_STRIP, [5, 1], 0, [4, 4], 0, 1);
			equal(gl.getError(), gl.NO_ERROR, 'multiDrawArraysWEBGL raised an error');
			arrayEqual(multiDrawHits(gl).map(Number), [0, 0, 1], 'left, gap, right');
		});

		test('multiDrawElementsWEBGL draws every range at its byte offset', () => {
			const { gl } = makeGL(version);
			const ext = gl.getExtension('WEBGL_multi_draw');
			multiDrawScene(gl);
			ext.multiDrawElementsWEBGL(gl.TRIANGLES, new Int32Array([6, 6]), 0, gl.UNSIGNED_SHORT, new Int32Array([0, 12]), 0, 2);
			equal(gl.getError(), gl.NO_ERROR, 'multiDrawElementsWEBGL raised an error');
			arrayEqual(multiDrawHits(gl).map(Number), [1, 0, 1], 'left, gap, right');
		});

		test('multiDrawArraysInstancedWEBGL skips a range with no instances', () => {
			const { gl } = makeGL(version);
			const ext = gl.getExtension('WEBGL_multi_draw');
			multiDrawScene(gl);
			ext.multiDrawArraysInstancedWEBGL(gl.TRIANGLE_STRIP, new Int32Array([1, 5]), 0, new Int32Array([4, 4]), 0, new Int32Array([1, 0]), 0, 2);
			equal(gl.getError(), gl.NO_ERROR, 'multiDrawArraysInstancedWEBGL raised an error');
			arrayEqual(multiDrawHits(gl).map(Number), [1, 0, 0], 'left, gap, right');
		});

		test('multiDrawElementsInstancedWEBGL skips a range with no instances', () => {
			const { gl } = makeGL(version);
			const ext = gl.getExtension('WEBGL_multi_draw');
			multiDrawScene(gl);
			ext.multiDrawElementsInstancedWEBGL(gl.TRIANGLES, new Int32Array([6, 6]), 0, gl.UNSIGNED_SHORT, new Int32Array([0, 12]), 0, new Int32Array([0, 2]), 0, 2);
			equal(gl.getError(), gl.NO_ERROR, 'multiDrawElementsInstancedWEBGL raised an error');
			arrayEqual(multiDrawHits(gl).map(Number), [0, 0, 1], 'left, gap, right');
		});

		test('shaders that enable GL_ANGLE_multi_draw read gl_DrawID', () => {
			const { gl } = makeGL(version);
			const ext = gl.getExtension('WEBGL_multi_draw');
			multiDrawScene(gl);
			const [header, attr, out, frag, color] = version === 2 ? ['#version 300 es\n', 'in', 'out', 'in', 'outColor'] : ['', 'attribute', 'varying', 'varying', 'gl_FragColor'];
			const vertex = `${header}#extension GL_ANGLE_multi_draw : require\n${attr} vec2 aPos;\n${out} float id;\nvoid main() { id = float(gl_DrawID); gl_Position = vec4(aPos, 0.0, 1.0); }\n`;
			const fragment = `${header}precision mediump float;\n${version === 2 ? 'out vec4 outColor;\n' : ''}${frag} float id;\nvoid main() { ${color} = vec4(1.0 - id, id, 0.0, 1.0); }\n`;
			const vs = gl.createShader(gl.VERTEX_SHADER);
			gl.shaderSource(vs, vertex);
			gl.compileShader(vs);
			ok(gl.getShaderParameter(vs, gl.COMPILE_STATUS), `compile: ${gl.getShaderInfoLog(vs)}`);
			equal(gl.getShaderSource(vs), vertex, 'getShaderSource');
			const fs = gl.createShader(gl.FRAGMENT_SHADER);
			gl.shaderSource(fs, fragment);
			gl.compileShader(fs);
			const program = gl.createProgram();
			gl.attachShader(program, vs);
			gl.attachShader(program, fs);
			gl.bindAttribLocation(program, 0, 'aPos');
			gl.linkProgram(program);
			ok(gl.getProgramParameter(program, gl.LINK_STATUS), `link: ${gl.getProgramInfoLog(program)}`);
			gl.useProgram(program);
			gl.enableVertexAttribArray(0);
			gl.vertexAttribPointer(0, 2, gl.FLOAT, false, 0, 0);

			const pixel = new Uint8Array(4);
			const at = (x: number) => {
				gl.readPixels(x, 32, 1, 1, gl.RGBA, gl.UNSIGNED_BYTE, pixel);
				return Array.from(pixel);
			};
			ext.multiDrawElementsInstancedWEBGL(gl.TRIANGLES, new Int32Array([6, 6]), 0, gl.UNSIGNED_SHORT, new Int32Array([0, 12]), 0, new Int32Array([1, 1]), 0, 2);
			equal(gl.getError(), gl.NO_ERROR, 'multiDrawElementsInstancedWEBGL raised an error');
			arrayEqual(at(8), [255, 0, 0, 255], 'draw 0');
			arrayEqual(at(56), [0, 255, 0, 255], 'draw 1');
			gl.drawArrays(gl.TRIANGLE_STRIP, 5, 4);
			arrayEqual(at(56), [255, 0, 0, 255], 'a plain draw is draw 0');
		});

		test('multi-draw lists are range checked', () => {
			const { gl } = makeGL(version);
			const ext = gl.getExtension('WEBGL_multi_draw');
			multiDrawScene(gl);
			ext.multiDrawArraysWEBGL(gl.TRIANGLE_STRIP, new Int32Array([1, 5]), 1, new Int32Array([4, 4]), 0, 2);
			equal(gl.getError(), gl.INVALID_OPERATION, 'a range past the end of a list');
			ext.multiDrawArraysWEBGL(gl.TRIANGLE_STRIP, new Int32Array([1, 5]), 0, new Int32Array([4, 4]), 0, -1);
			equal(gl.getError(), gl.INVALID_VALUE, 'a negative drawcount');
			ext.multiDrawElementsWEBGL(gl.TRIANGLES, new Int32Array([6]), -1, gl.UNSIGNED_SHORT, new Int32Array([0]), 0, 1);
			equal(gl.getError(), gl.INVALID_VALUE, 'a negative offset');
			arrayEqual(multiDrawHits(gl).map(Number), [0, 0, 0], 'nothing is drawn');
		});

		test('EXT_texture_compression_bptc decodes a BC7 block', () => {
			const { gl } = makeGL(version);
			const ext = gl.getExtension('EXT_texture_compression_bptc');
			if (!ext) {
				return;
			}
			equal(ext.COMPRESSED_RGBA_BPTC_UNORM_EXT, 0x8e8c);
			equal(ext.COMPRESSED_SRGB_ALPHA_BPTC_UNORM_EXT, 0x8e8d);
			equal(ext.COMPRESSED_RGB_BPTC_SIGNED_FLOAT_EXT, 0x8e8e);
			equal(ext.COMPRESSED_RGB_BPTC_UNSIGNED_FLOAT_EXT, 0x8e8f);
			const pixel = sampleCompressed(gl, ext.COMPRESSED_RGBA_BPTC_UNORM_EXT, bc7Solid(127, 0, 63, 127));
			near(pixel, [255, 1, 127, 255], 2, 'BC7 texel');
		});

		test('WEBGL_compressed_texture_astc decodes a constant-colour block', () => {
			const { gl } = makeGL(version);
			const ext = gl.getExtension('WEBGL_compressed_texture_astc');
			if (!ext) {
				return;
			}
			equal(ext.COMPRESSED_RGBA_ASTC_4x4_KHR, 0x93b0);
			equal(ext.COMPRESSED_SRGB8_ALPHA8_ASTC_12x12_KHR, 0x93dd);
			ok(ext.getSupportedProfiles().includes('ldr'), 'ldr profile');
			// Void-extent header, then RGBA as UNORM16.
			const block = new Uint8Array([0xfc, 0xfd, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0x00, 0x00, 0x00, 0x80, 0xff, 0xff]);
			near(sampleCompressed(gl, ext.COMPRESSED_RGBA_ASTC_4x4_KHR, block), [255, 0, 128, 255], 2, 'ASTC texel');
		});

		test('WEBGL_debug_renderer_info unmasks the vendor and renderer', () => {
			const { gl } = makeGL(version);
			const ext = gl.getExtension('WEBGL_debug_renderer_info');
			ok(ext, 'WEBGL_debug_renderer_info is not offered');
			equal(ext.UNMASKED_VENDOR_WEBGL, 0x9245);
			equal(ext.UNMASKED_RENDERER_WEBGL, 0x9246);
			const renderer = gl.getParameter(ext.UNMASKED_RENDERER_WEBGL);
			console.log(`WEBGL_RENDERER|${label}|${gl.getParameter(ext.UNMASKED_VENDOR_WEBGL)}|${renderer}`);
			ok(typeof renderer === 'string' && renderer.length > 0, 'renderer string');
			equal(renderer, gl.getParameter(gl.RENDERER));
		});

		test('WEBGL_clip_cull_distance clips by gl_ClipDistance (WebGL 2 only)', () => {
			const { gl } = makeGL(version);
			const ext = gl.getExtension('WEBGL_clip_cull_distance');
			if (version === 1) {
				equal(ext, null, 'offered on WebGL 1');
				return;
			}
			if (!ext) {
				return;
			}
			equal(ext.CLIP_DISTANCE0_WEBGL, 0x3000);
			equal(ext.CLIP_DISTANCE7_WEBGL, 0x3007);
			ok(gl.getParameter(ext.MAX_CLIP_DISTANCES_WEBGL) >= 8, 'MAX_CLIP_DISTANCES_WEBGL');
			const program = buildProgram(gl, '#version 300 es\n#extension GL_ANGLE_clip_cull_distance : enable\nin vec2 aPos;\nvoid main() { gl_ClipDistance[0] = aPos.x; gl_Position = vec4(aPos, 0.0, 1.0); }\n', '#version 300 es\nprecision mediump float;\nout vec4 color;\nvoid main() { color = vec4(0.0, 1.0, 0.0, 1.0); }\n');
			gl.useProgram(program);
			gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer());
			gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 1, -1, -1, 1, 1, 1]), gl.STATIC_DRAW);
			const position = gl.getAttribLocation(program, 'aPos');
			gl.enableVertexAttribArray(position);
			gl.vertexAttribPointer(position, 2, gl.FLOAT, false, 0, 0);
			gl.clearColor(0, 0, 0, 1);
			gl.clear(gl.COLOR_BUFFER_BIT);
			gl.enable(ext.CLIP_DISTANCE0_WEBGL);
			equal(gl.isEnabled(ext.CLIP_DISTANCE0_WEBGL), true);
			gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4);
			const pixel = (x: number) => {
				const out = new Uint8Array(4);
				gl.readPixels(x, 32, 1, 1, gl.RGBA, gl.UNSIGNED_BYTE, out);
				return Array.from(out);
			};
			arrayEqual(pixel(8), [0, 0, 0, 255], 'x < 0 is clipped');
			arrayEqual(pixel(56), [0, 255, 0, 255], 'x > 0 is drawn');
			equal(gl.getError(), gl.NO_ERROR);
		});

		test('WEBGL_compressed_texture_s3tc_srgb decodes from sRGB', () => {
			const { gl } = makeGL(version);
			const srgb = gl.getExtension('WEBGL_compressed_texture_s3tc_srgb');
			const s3tc = gl.getExtension('WEBGL_compressed_texture_s3tc');
			if (!srgb) {
				return;
			}
			equal(srgb.COMPRESSED_SRGB_S3TC_DXT1_EXT, 0x8c4c);
			equal(srgb.COMPRESSED_SRGB_ALPHA_S3TC_DXT1_EXT, 0x8c4d);
			equal(srgb.COMPRESSED_SRGB_ALPHA_S3TC_DXT3_EXT, 0x8c4e);
			equal(srgb.COMPRESSED_SRGB_ALPHA_S3TC_DXT5_EXT, 0x8c4f);
			// Red 16 of 31 expands to 132, which is 59 once decoded from sRGB.
			const block = dxt1Solid(16 << 11);
			const decoded = sampleCompressed(gl, srgb.COMPRESSED_SRGB_S3TC_DXT1_EXT, block);
			near(decoded, [59, 0, 0, 255], 3, 'sRGB DXT1 texel');
			if (s3tc) {
				const plain = sampleCompressed(gl, s3tc.COMPRESSED_RGB_S3TC_DXT1_EXT, block);
				near(plain, [132, 0, 0, 255], 2, 'linear DXT1 texel');
			}
		});

		test(`${version === 1 ? 'EXT_disjoint_timer_query' : 'EXT_disjoint_timer_query_webgl2'} times a draw`, async () => {
			const { gl } = makeGL(version);
			const ext = gl.getExtension(version === 1 ? 'EXT_disjoint_timer_query' : 'EXT_disjoint_timer_query_webgl2');
			if (!ext) {
				return;
			}
			equal(ext.TIME_ELAPSED_EXT, 0x88bf);
			equal(ext.TIMESTAMP_EXT, 0x8e28);
			equal(ext.GPU_DISJOINT_EXT, 0x8fbb);
			equal(ext.QUERY_COUNTER_BITS_EXT, 0x8864);
			const bits = version === 1 ? ext.getQueryEXT(ext.TIME_ELAPSED_EXT, ext.QUERY_COUNTER_BITS_EXT) : gl.getQuery(ext.TIME_ELAPSED_EXT, ext.QUERY_COUNTER_BITS_EXT);
			equal(typeof bits, 'number', 'QUERY_COUNTER_BITS_EXT');
			ok(bits > 0, 'TIME_ELAPSED_EXT has no counter bits');
			equal(typeof gl.getParameter(ext.GPU_DISJOINT_EXT), 'boolean', 'GPU_DISJOINT_EXT');

			const query = version === 1 ? ext.createQueryEXT() : gl.createQuery();
			if (version === 1) {
				ext.beginQueryEXT(ext.TIME_ELAPSED_EXT, query);
			} else {
				gl.beginQuery(ext.TIME_ELAPSED_EXT, query);
			}
			multiDrawScene(gl);
			gl.drawArrays(gl.TRIANGLE_STRIP, 1, 4);
			if (version === 1) {
				ext.endQueryEXT(ext.TIME_ELAPSED_EXT);
			} else {
				gl.endQuery(ext.TIME_ELAPSED_EXT);
			}
			equal(gl.getError(), gl.NO_ERROR, 'timing a draw raised an error');
			const elapsed =
				version === 1
					? await queryResult(
							gl,
							() => ext.getQueryObjectEXT(query, ext.QUERY_RESULT_AVAILABLE_EXT),
							() => ext.getQueryObjectEXT(query, ext.QUERY_RESULT_EXT),
						)
					: await queryResult(
							gl,
							() => gl.getQueryParameter(query, gl.QUERY_RESULT_AVAILABLE),
							() => gl.getQueryParameter(query, gl.QUERY_RESULT),
						);
			equal(typeof elapsed, 'number', 'QUERY_RESULT');
			ok(elapsed >= 0 && elapsed < 1e10, `elapsed ${elapsed} ns`);
			console.log(`WEBGL_TIMER|${label}|elapsed=${elapsed}`);
		});

		test(`${version === 1 ? 'EXT_disjoint_timer_query' : 'EXT_disjoint_timer_query_webgl2'} queryCounterEXT records a timestamp`, async () => {
			const { gl } = makeGL(version);
			const ext = gl.getExtension(version === 1 ? 'EXT_disjoint_timer_query' : 'EXT_disjoint_timer_query_webgl2');
			if (!ext) {
				return;
			}
			const bits = version === 1 ? ext.getQueryEXT(ext.TIMESTAMP_EXT, ext.QUERY_COUNTER_BITS_EXT) : gl.getQuery(ext.TIMESTAMP_EXT, ext.QUERY_COUNTER_BITS_EXT);
			if (!bits) {
				// Timestamps are optional: a driver with no counter bits for them has none.
				return;
			}
			const query = version === 1 ? ext.createQueryEXT() : gl.createQuery();
			ext.queryCounterEXT(query, ext.TIMESTAMP_EXT);
			equal(gl.getError(), gl.NO_ERROR, 'queryCounterEXT raised an error');
			const stamp =
				version === 1
					? await queryResult(
							gl,
							() => ext.getQueryObjectEXT(query, ext.QUERY_RESULT_AVAILABLE_EXT),
							() => ext.getQueryObjectEXT(query, ext.QUERY_RESULT_EXT),
						)
					: await queryResult(
							gl,
							() => gl.getQueryParameter(query, gl.QUERY_RESULT_AVAILABLE),
							() => gl.getQueryParameter(query, gl.QUERY_RESULT),
						);
			ok(stamp > 0, `timestamp ${stamp}`);
			equal(typeof gl.getParameter(ext.TIMESTAMP_EXT), 'number', 'getParameter(TIMESTAMP_EXT)');
			console.log(`WEBGL_TIMER|${label}|bits=${bits} stamp=${stamp}`);
		});
	});
}

function registerCommon(version: 1 | 2) {
	const label = version === 1 ? 'webgl' : 'webgl2';

	suite(`${label}.context`, () => {
		test('the context is available', () => {
			const { gl } = makeGL(version);
			ok(gl, `no ${label} context`);
		});

		test('getContext is idempotent', () => {
			const canvas = makeCanvas(32, 32);
			const name = version === 1 ? 'webgl' : 'webgl2';
			equal(canvas.getContext(name as any), canvas.getContext(name as any));
		});

		test('gl.canvas points back at the canvas', () => {
			const { canvas, gl } = makeGL(version);
			equal(gl.canvas, canvas);
		});

		test('drawingBufferWidth/Height match the canvas', () => {
			const { gl } = makeGL(version);
			equal(gl.drawingBufferWidth, 64, 'width');
			equal(gl.drawingBufferHeight, 64, 'height');
		});

		test('getContextAttributes reflects the request', () => {
			const canvas = makeCanvas(32, 32);
			const gl = canvas.getContext(version === 1 ? 'webgl' : ('webgl2' as any), { alpha: false, stencil: true, antialias: false }) as any;
			const attrs = gl.getContextAttributes();
			ok(attrs, 'getContextAttributes() returned nothing');
			equal(attrs.alpha, false, 'alpha');
			equal(attrs.stencil, true, 'stencil');
			equal(attrs.antialias, false, 'antialias');
		});

		test('the constant table has the spec values', () => {
			const { gl } = makeGL(version);
			const expected: Array<[string, number]> = [
				['DEPTH_BUFFER_BIT', 0x00000100],
				['STENCIL_BUFFER_BIT', 0x00000400],
				['COLOR_BUFFER_BIT', 0x00004000],
				['POINTS', 0x0000],
				['TRIANGLES', 0x0004],
				['ARRAY_BUFFER', 0x8892],
				['ELEMENT_ARRAY_BUFFER', 0x8893],
				['STATIC_DRAW', 0x88e4],
				['FLOAT', 0x1406],
				['UNSIGNED_BYTE', 0x1401],
				['RGBA', 0x1908],
				['TEXTURE_2D', 0x0de1],
				['TEXTURE0', 0x84c0],
				['VERTEX_SHADER', 0x8b31],
				['FRAGMENT_SHADER', 0x8b30],
				['COMPILE_STATUS', 0x8b81],
				['LINK_STATUS', 0x8b82],
				['NO_ERROR', 0],
				['INVALID_ENUM', 0x0500],
				['INVALID_VALUE', 0x0501],
				['INVALID_OPERATION', 0x0502],
				['BLEND', 0x0be2],
				['DEPTH_TEST', 0x0b71],
				['CULL_FACE', 0x0b44],
				['SRC_ALPHA', 0x0302],
				['ONE_MINUS_SRC_ALPHA', 0x0303],
			];
			if (version === 2) {
				expected.push(['CURRENT_QUERY', 0x8865], ['QUERY_RESULT', 0x8866], ['QUERY_RESULT_AVAILABLE', 0x8867]);
			}
			const wrong: string[] = [];
			for (const [name, value] of expected) {
				if (gl[name] !== value) {
					wrong.push(`${name}=${gl[name]} (expected 0x${value.toString(16)})`);
				}
			}
			equal(wrong.length, 0, wrong.join(', '));
		});

		test('getError starts at NO_ERROR', () => {
			const { gl } = makeGL(version);
			equal(gl.getError(), gl.NO_ERROR);
		});

		test('a bad enum sets INVALID_ENUM', () => {
			const { gl } = makeGL(version);
			gl.getError();
			gl.enable(0x1234);
			equal(gl.getError(), gl.INVALID_ENUM);
		});

		test('getError clears the flag', () => {
			const { gl } = makeGL(version);
			gl.enable(0x1234);
			gl.getError();
			equal(gl.getError(), gl.NO_ERROR, 'the error flag was not cleared by the read');
		});

		test('getParameter returns the string parameters', () => {
			const { gl } = makeGL(version);
			for (const name of ['VERSION', 'VENDOR', 'RENDERER', 'SHADING_LANGUAGE_VERSION']) {
				const value = gl.getParameter(gl[name]);
				equal(typeof value, 'string', `${name} should be a string, got ${typeof value}`);
				ok((value as string).length > 0, `${name} is empty`);
			}
			const version_ = gl.getParameter(gl.VERSION) as string;
			ok(version_.indexOf('WebGL') === 0, `VERSION should start with "WebGL", got ${version_}`);
		});

		test('getParameter returns the numeric limits', () => {
			const { gl } = makeGL(version);
			for (const name of ['MAX_TEXTURE_SIZE', 'MAX_VERTEX_ATTRIBS', 'MAX_TEXTURE_IMAGE_UNITS', 'MAX_RENDERBUFFER_SIZE']) {
				const value = gl.getParameter(gl[name]);
				equal(typeof value, 'number', `${name} should be a number, got ${typeof value}`);
				ok(value > 0, `${name} is ${value}`);
			}
		});

		test('getParameter(VIEWPORT) returns an Int32Array of 4', () => {
			const { gl } = makeGL(version);
			const viewport = gl.getParameter(gl.VIEWPORT);
			ok(viewport, 'no viewport');
			equal(viewport.length, 4, 'length');
			arrayEqual(viewport, [0, 0, 64, 64]);
		});

		test('getParameter(COLOR_CLEAR_VALUE) round trips clearColor', () => {
			const { gl } = makeGL(version);
			gl.clearColor(0.25, 0.5, 0.75, 1);
			const value = gl.getParameter(gl.COLOR_CLEAR_VALUE);
			equal(value.length, 4, 'length');
			closeTo(value[0], 0.25, 1e-3, 'r');
			closeTo(value[1], 0.5, 1e-3, 'g');
			closeTo(value[2], 0.75, 1e-3, 'b');
		});

		test('isEnabled tracks enable/disable', () => {
			const { gl } = makeGL(version);
			equal(gl.isEnabled(gl.DEPTH_TEST), false, 'DEPTH_TEST is off by default');
			gl.enable(gl.DEPTH_TEST);
			equal(gl.isEnabled(gl.DEPTH_TEST), true, 'after enable');
			gl.disable(gl.DEPTH_TEST);
			equal(gl.isEnabled(gl.DEPTH_TEST), false, 'after disable');
		});

		test('getSupportedExtensions returns a list of strings', () => {
			const { gl } = makeGL(version);
			const list = gl.getSupportedExtensions();
			ok(Array.isArray(list), 'not an array');
			ok(list.length > 0, 'no extensions reported');
			for (const name of list) {
				equal(typeof name, 'string', 'extension names must be strings');
			}
		});

		test('getExtension returns null for an unknown extension', () => {
			const { gl } = makeGL(version);
			equal(gl.getExtension('NOT_A_REAL_EXTENSION'), null);
		});
	});

	suite(`${label}.antialias`, () => {
		for (const requested of [false, true]) {
			test(`antialias: ${requested}`, () => {
				const { gl } = makeGL(version, { antialias: requested });
				checkAntialias(gl, requested);
			});
		}

		test('antialias defaults to true', () => {
			const { gl } = makeGL(version);
			const samples = gl.getParameter(gl.SAMPLES);
			equal(gl.getContextAttributes().antialias, samples > 0, `SAMPLES ${samples}`);
			ok(samples === 0 || samples === 4 || samples === 2, `SAMPLES is ${samples}`);
		});
	});

	suite(`${label}.objects`, () => {
		test('getParameter(FRAMEBUFFER_BINDING) returns the bound framebuffer', () => {
			const { gl } = makeGL(version);
			equal(gl.getParameter(gl.FRAMEBUFFER_BINDING), null, 'nothing bound yet');
			const framebuffer = gl.createFramebuffer();
			gl.bindFramebuffer(gl.FRAMEBUFFER, framebuffer);
			equal(gl.getParameter(gl.FRAMEBUFFER_BINDING), framebuffer);
			gl.bindFramebuffer(gl.FRAMEBUFFER, null);
			equal(gl.getParameter(gl.FRAMEBUFFER_BINDING), null, 'after unbinding');
		});

		test('a framebuffer from getParameter binds again', () => {
			const { gl } = makeGL(version);
			const texture = gl.createTexture();
			gl.bindTexture(gl.TEXTURE_2D, texture);
			gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, 4, 4, 0, gl.RGBA, gl.UNSIGNED_BYTE, null);
			const framebuffer = gl.createFramebuffer();
			gl.bindFramebuffer(gl.FRAMEBUFFER, framebuffer);
			gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, texture, 0);
			// Save, draw to the canvas, restore: the usual state-preserving pattern.
			const saved = gl.getParameter(gl.FRAMEBUFFER_BINDING);
			gl.bindFramebuffer(gl.FRAMEBUFFER, null);
			gl.clearColor(0, 0, 0, 0);
			gl.clear(gl.COLOR_BUFFER_BIT);
			gl.bindFramebuffer(gl.FRAMEBUFFER, saved);
			gl.clearColor(1, 0, 0, 1);
			gl.clear(gl.COLOR_BUFFER_BIT);
			const pixel = new Uint8Array(4);
			gl.readPixels(0, 0, 1, 1, gl.RGBA, gl.UNSIGNED_BYTE, pixel);
			arrayEqual(pixel, [255, 0, 0, 255], 'the clear should land in the texture');
			gl.bindFramebuffer(gl.FRAMEBUFFER, null);
			gl.readPixels(0, 0, 1, 1, gl.RGBA, gl.UNSIGNED_BYTE, pixel);
			arrayEqual(pixel, [0, 0, 0, 0], 'the drawing buffer should be untouched');
		});

		test('deleting the bound framebuffer unbinds it', () => {
			const { gl } = makeGL(version);
			const framebuffer = gl.createFramebuffer();
			gl.bindFramebuffer(gl.FRAMEBUFFER, framebuffer);
			gl.deleteFramebuffer(framebuffer);
			equal(gl.getParameter(gl.FRAMEBUFFER_BINDING), null);
		});

		test('getParameter(CURRENT_PROGRAM) returns a usable program', () => {
			const { gl } = makeGL(version);
			equal(gl.getParameter(gl.CURRENT_PROGRAM), null, 'nothing in use yet');
			const program = buildProgram(gl);
			gl.useProgram(program);
			const current = gl.getParameter(gl.CURRENT_PROGRAM);
			equal(current, program);
			equal(gl.getProgramParameter(current, gl.LINK_STATUS), true, 'LINK_STATUS on the read back program');
			equal(gl.getAttachedShaders(current).length, 2, 'attached shaders on the read back program');
			gl.useProgram(null);
			equal(gl.getParameter(gl.CURRENT_PROGRAM), null, 'after useProgram(null)');
			gl.useProgram(current);
			equal(gl.getParameter(gl.CURRENT_PROGRAM), program, 'the read back program binds again');
			// A deleted program stays current until something else is used.
			gl.deleteProgram(program);
			equal(gl.getParameter(gl.CURRENT_PROGRAM), program, 'after deleteProgram');
			equal(gl.getError(), gl.NO_ERROR);
		});

		test('getParameter returns the bound buffers', () => {
			const { gl } = makeGL(version);
			equal(gl.getParameter(gl.ARRAY_BUFFER_BINDING), null, 'no array buffer yet');
			equal(gl.getParameter(gl.ELEMENT_ARRAY_BUFFER_BINDING), null, 'no element buffer yet');
			const vertices = gl.createBuffer();
			const indices = gl.createBuffer();
			gl.bindBuffer(gl.ARRAY_BUFFER, vertices);
			gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, indices);
			equal(gl.getParameter(gl.ARRAY_BUFFER_BINDING), vertices);
			equal(gl.getParameter(gl.ELEMENT_ARRAY_BUFFER_BINDING), indices);
			gl.bindBuffer(gl.ARRAY_BUFFER, null);
			equal(gl.getParameter(gl.ARRAY_BUFFER_BINDING), null, 'after unbinding');
			gl.deleteBuffer(indices);
			equal(gl.getParameter(gl.ELEMENT_ARRAY_BUFFER_BINDING), null, 'deleting unbinds');
		});

		test('getParameter returns the texture bound to the active unit', () => {
			const { gl } = makeGL(version);
			const a = gl.createTexture();
			const b = gl.createTexture();
			const cube = gl.createTexture();
			gl.activeTexture(gl.TEXTURE0);
			gl.bindTexture(gl.TEXTURE_2D, a);
			gl.bindTexture(gl.TEXTURE_CUBE_MAP, cube);
			gl.activeTexture(gl.TEXTURE1);
			equal(gl.getParameter(gl.TEXTURE_BINDING_2D), null, 'unit 1 starts empty');
			gl.bindTexture(gl.TEXTURE_2D, b);
			equal(gl.getParameter(gl.TEXTURE_BINDING_2D), b, 'unit 1');
			gl.activeTexture(gl.TEXTURE0);
			equal(gl.getParameter(gl.TEXTURE_BINDING_2D), a, 'unit 0');
			equal(gl.getParameter(gl.TEXTURE_BINDING_CUBE_MAP), cube, 'unit 0 cube map');
			gl.deleteTexture(b);
			gl.activeTexture(gl.TEXTURE1);
			equal(gl.getParameter(gl.TEXTURE_BINDING_2D), null, 'deleting unbinds from every unit');
			gl.activeTexture(gl.TEXTURE0);
		});

		test('getParameter(RENDERBUFFER_BINDING) returns the bound renderbuffer', () => {
			const { gl } = makeGL(version);
			equal(gl.getParameter(gl.RENDERBUFFER_BINDING), null, 'nothing bound yet');
			const renderbuffer = gl.createRenderbuffer();
			gl.bindRenderbuffer(gl.RENDERBUFFER, renderbuffer);
			equal(gl.getParameter(gl.RENDERBUFFER_BINDING), renderbuffer);
			gl.deleteRenderbuffer(renderbuffer);
			equal(gl.getParameter(gl.RENDERBUFFER_BINDING), null, 'deleting unbinds');
		});

		test('createBuffer / isBuffer / deleteBuffer', () => {
			const { gl } = makeGL(version);
			const buffer = gl.createBuffer();
			ok(buffer, 'createBuffer returned nothing');
			equal(gl.isBuffer(buffer), false, 'a buffer is not a buffer until it is bound');
			gl.bindBuffer(gl.ARRAY_BUFFER, buffer);
			equal(gl.isBuffer(buffer), true, 'after bind');
			gl.deleteBuffer(buffer);
			equal(gl.isBuffer(buffer), false, 'after delete');
		});

		test('bufferData sets BUFFER_SIZE', () => {
			const { gl } = makeGL(version);
			const buffer = gl.createBuffer();
			gl.bindBuffer(gl.ARRAY_BUFFER, buffer);
			gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([0, 1, 2, 3, 4, 5]), gl.STATIC_DRAW);
			equal(gl.getBufferParameter(gl.ARRAY_BUFFER, gl.BUFFER_SIZE), 24, 'BUFFER_SIZE');
			equal(gl.getBufferParameter(gl.ARRAY_BUFFER, gl.BUFFER_USAGE), gl.STATIC_DRAW, 'BUFFER_USAGE');
		});

		test('bufferData with a size allocates', () => {
			const { gl } = makeGL(version);
			const buffer = gl.createBuffer();
			gl.bindBuffer(gl.ARRAY_BUFFER, buffer);
			gl.bufferData(gl.ARRAY_BUFFER, 64, gl.STATIC_DRAW);
			equal(gl.getBufferParameter(gl.ARRAY_BUFFER, gl.BUFFER_SIZE), 64);
		});

		test('a broken shader reports COMPILE_STATUS false and a log', () => {
			const { gl } = makeGL(version);
			const shader = gl.createShader(gl.FRAGMENT_SHADER);
			gl.shaderSource(shader, 'this is not glsl');
			gl.compileShader(shader);
			equal(gl.getShaderParameter(shader, gl.COMPILE_STATUS), false, 'COMPILE_STATUS');
			const log = gl.getShaderInfoLog(shader);
			equal(typeof log, 'string', 'getShaderInfoLog');
			ok(log.length > 0, 'a failed compile must produce an info log');
		});

		test('getShaderSource round trips', () => {
			const { gl } = makeGL(version);
			const shader = gl.createShader(gl.VERTEX_SHADER);
			gl.shaderSource(shader, VERTEX);
			equal(gl.getShaderSource(shader), VERTEX);
		});

		test('a program links and reports its attributes and uniforms', () => {
			const { gl } = makeGL(version);
			const program = buildProgram(gl);
			equal(gl.getProgramParameter(program, gl.LINK_STATUS), true, 'LINK_STATUS');
			equal(gl.getProgramParameter(program, gl.ACTIVE_ATTRIBUTES), 1, 'ACTIVE_ATTRIBUTES');
			equal(gl.getProgramParameter(program, gl.ACTIVE_UNIFORMS), 1, 'ACTIVE_UNIFORMS');
			ok(gl.getAttribLocation(program, 'aPos') >= 0, 'aPos should have a location');
			equal(gl.getAttribLocation(program, 'nope'), -1, 'an unknown attribute must be -1');
			ok(gl.getUniformLocation(program, 'uColor'), 'uColor should have a location');
			equal(gl.getUniformLocation(program, 'nope'), null, 'an unknown uniform must be null');
		});

		test('deleteProgram deletes the program and nothing else', () => {
			const { gl } = makeGL(version);
			// A fresh context's first program shares its name with the first framebuffer, which is
			// the canvas's own on iOS.
			const program = gl.createProgram();
			gl.deleteProgram(program);
			equal(gl.isProgram(program), false, 'the program should be gone');
			gl.clearColor(0, 1, 0, 1);
			gl.clear(gl.COLOR_BUFFER_BIT);
			const pixel = new Uint8Array(4);
			gl.readPixels(32, 32, 1, 1, gl.RGBA, gl.UNSIGNED_BYTE, pixel);
			arrayEqual(pixel, [0, 255, 0, 255], 'the canvas should still take the clear');
			equal(gl.getError(), gl.NO_ERROR, 'getError');
		});

		test('getActiveAttrib / getActiveUniform describe the program', () => {
			const { gl } = makeGL(version);
			const program = buildProgram(gl);
			const attrib = gl.getActiveAttrib(program, 0);
			ok(attrib, 'no active attrib');
			equal(attrib.name, 'aPos', 'name');
			equal(attrib.size, 1, 'size');
			equal(attrib.type, gl.FLOAT_VEC2, 'type');

			const uniform = gl.getActiveUniform(program, 0);
			ok(uniform, 'no active uniform');
			equal(uniform.name, 'uColor', 'name');
			equal(uniform.type, gl.FLOAT_VEC4, 'type');
		});

		test('getUniform reads back what uniform4f wrote', () => {
			const { gl } = makeGL(version);
			const program = buildProgram(gl);
			gl.useProgram(program);
			const loc = gl.getUniformLocation(program, 'uColor');
			gl.uniform4f(loc, 0.1, 0.2, 0.3, 0.4);
			const value = gl.getUniform(program, loc);
			equal(value.length, 4, 'length');
			closeTo(value[0], 0.1, 1e-3, 'x');
			closeTo(value[3], 0.4, 1e-3, 'w');
		});

		test('uniform setters ignore a null location', () => {
			const { gl } = makeGL(version);
			gl.useProgram(buildProgram(gl));
			gl.uniform1f(null, 1);
			gl.uniform2f(null, 1, 2);
			gl.uniform3f(null, 1, 2, 3);
			gl.uniform4f(null, 1, 2, 3, 4);
			gl.uniform1i(null, 1);
			gl.uniform4fv(null, [1, 2, 3, 4]);
			gl.uniformMatrix4fv(null, false, new Float32Array(16));
			gl.uniform4f(gl.getUniformLocation(gl.getParameter(gl.CURRENT_PROGRAM), 'nope'), 1, 2, 3, 4);
			equal(gl.getError(), gl.NO_ERROR);
		});

		test('delete and is accept null', () => {
			const { gl } = makeGL(version);
			for (const name of ['Buffer', 'Framebuffer', 'Program', 'Renderbuffer', 'Shader', 'Texture']) {
				gl[`delete${name}`](null);
				equal(gl[`is${name}`](null), false, `is${name}(null)`);
			}
			equal(gl.getError(), gl.NO_ERROR);
		});

		test('createTexture / isTexture / deleteTexture', () => {
			const { gl } = makeGL(version);
			const texture = gl.createTexture();
			gl.bindTexture(gl.TEXTURE_2D, texture);
			equal(gl.isTexture(texture), true, 'after bind');
			gl.deleteTexture(texture);
			equal(gl.isTexture(texture), false, 'after delete');
		});

		test('objects made back to back are distinct and usable at once', () => {
			const { gl } = makeGL(version);
			const textures = Array.from({ length: 64 }, () => gl.createTexture());
			const pixel = new Uint8Array([10, 20, 30, 255]);
			for (const texture of textures) {
				gl.bindTexture(gl.TEXTURE_2D, texture);
				gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, 1, 1, 0, gl.RGBA, gl.UNSIGNED_BYTE, pixel);
				pixel[0]++;
			}
			const framebuffer = gl.createFramebuffer();
			gl.bindFramebuffer(gl.FRAMEBUFFER, framebuffer);
			const read = new Uint8Array(4);
			textures.forEach((texture, i) => {
				gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, texture, 0);
				gl.readPixels(0, 0, 1, 1, gl.RGBA, gl.UNSIGNED_BYTE, read);
				equal(read[0], 10 + i, `texture ${i}`);
			});
			gl.bindFramebuffer(gl.FRAMEBUFFER, null);
			textures.forEach((texture) => gl.deleteTexture(texture));
			gl.deleteFramebuffer(framebuffer);
			equal(gl.getError(), gl.NO_ERROR);
		});

		test('a deleted object is an error to use, and deleting it again is not', () => {
			const { gl } = makeGL(version);
			const texture = gl.createTexture();
			gl.deleteTexture(texture);
			gl.deleteTexture(texture);
			equal(gl.getError(), gl.NO_ERROR, 'deleting twice');
			gl.bindTexture(gl.TEXTURE_2D, texture);
			equal(gl.getError(), gl.INVALID_OPERATION, 'bindTexture');

			const buffer = gl.createBuffer();
			gl.deleteBuffer(buffer);
			gl.bindBuffer(gl.ARRAY_BUFFER, buffer);
			equal(gl.getError(), gl.INVALID_OPERATION, 'bindBuffer');

			const program = buildProgram(gl);
			gl.deleteProgram(program);
			gl.useProgram(program);
			equal(gl.getError(), gl.INVALID_VALUE, 'useProgram');
			gl.getProgramParameter(program, gl.LINK_STATUS);
			equal(gl.getError(), gl.INVALID_VALUE, 'getProgramParameter');
		});

		test('getAttachedShaders returns shaders the context takes back', () => {
			const { gl } = makeGL(version);
			const program = buildProgram(gl);
			const sources = gl
				.getAttachedShaders(program)
				.map((shader) => gl.getShaderSource(shader))
				.sort();
			arrayEqual(sources, [FRAGMENT, VERTEX].sort());
			equal(gl.getError(), gl.NO_ERROR);
		});

		test('getFramebufferAttachmentParameter returns the attached texture', () => {
			const { gl } = makeGL(version);
			const texture = gl.createTexture();
			gl.bindTexture(gl.TEXTURE_2D, texture);
			gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, 4, 4, 0, gl.RGBA, gl.UNSIGNED_BYTE, null);
			const framebuffer = gl.createFramebuffer();
			gl.bindFramebuffer(gl.FRAMEBUFFER, framebuffer);
			gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, texture, 0);
			const attached = gl.getFramebufferAttachmentParameter(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.FRAMEBUFFER_ATTACHMENT_OBJECT_NAME);
			ok(attached && typeof attached === 'object', `not an object: ${attached}`);
			equal(gl.isTexture(attached), true, 'isTexture');
			gl.deleteTexture(texture);
			equal(gl.isTexture(attached), false, 'after deleting the original');

			const renderbuffer = gl.createRenderbuffer();
			gl.bindRenderbuffer(gl.RENDERBUFFER, renderbuffer);
			gl.renderbufferStorage(gl.RENDERBUFFER, gl.DEPTH_COMPONENT16, 4, 4);
			gl.framebufferRenderbuffer(gl.FRAMEBUFFER, gl.DEPTH_ATTACHMENT, gl.RENDERBUFFER, renderbuffer);
			const depth = gl.getFramebufferAttachmentParameter(gl.FRAMEBUFFER, gl.DEPTH_ATTACHMENT, gl.FRAMEBUFFER_ATTACHMENT_OBJECT_NAME);
			equal(gl.isRenderbuffer(depth), true, 'isRenderbuffer');
			gl.bindFramebuffer(gl.FRAMEBUFFER, null);
			equal(gl.getError(), gl.NO_ERROR);
		});

		test('createShader with an unknown type is INVALID_ENUM', () => {
			const { gl } = makeGL(version);
			gl.createShader(gl.TEXTURE_2D);
			equal(gl.getError(), gl.INVALID_ENUM);
		});

		test('getShaderPrecisionFormat describes the precision', () => {
			const { gl } = makeGL(version);
			const format = gl.getShaderPrecisionFormat(gl.FRAGMENT_SHADER, gl.MEDIUM_FLOAT);
			ok(format, 'no precision format');
			equal(typeof format.rangeMin, 'number', 'rangeMin');
			equal(typeof format.rangeMax, 'number', 'rangeMax');
			equal(typeof format.precision, 'number', 'precision');
		});
	});

	suite(`${label}.draw`, () => {
		test('clear honours colorMask and leaves the masks and clear values alone', () => {
			const { gl } = makeGL(version);
			gl.clearColor(1, 1, 1, 1);
			gl.clear(gl.COLOR_BUFFER_BIT);
			gl.colorMask(true, false, false, false);
			gl.depthMask(false);
			gl.clearDepth(0.25);
			gl.clearColor(0, 0, 0, 0);
			gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
			const pixels = new Uint8Array(4);
			gl.readPixels(0, 0, 1, 1, gl.RGBA, gl.UNSIGNED_BYTE, pixels);
			arrayEqual(Array.from(pixels), [0, 255, 255, 255]);
			arrayEqual(Array.from(gl.getParameter(gl.COLOR_WRITEMASK)), [true, false, false, false]);
			equal(gl.getParameter(gl.DEPTH_WRITEMASK), false, 'depthMask');
			equal(gl.getParameter(gl.DEPTH_CLEAR_VALUE), 0.25, 'clearDepth');
			equal(gl.getError(), gl.NO_ERROR);
		});

		test('clear + readPixels round trip an exact colour', () => {
			const { gl } = makeGL(version);
			gl.clearColor(1, 0, 0, 1);
			gl.clear(gl.COLOR_BUFFER_BIT);
			const pixels = new Uint8Array(4);
			gl.readPixels(32, 32, 1, 1, gl.RGBA, gl.UNSIGNED_BYTE, pixels);
			arrayEqual(pixels, [255, 0, 0, 255]);
		});

		test('scissor limits the clear', () => {
			const { gl } = makeGL(version);
			gl.clearColor(0, 0, 1, 1);
			gl.clear(gl.COLOR_BUFFER_BIT);
			gl.enable(gl.SCISSOR_TEST);
			gl.scissor(0, 0, 10, 10);
			gl.clearColor(0, 1, 0, 1);
			gl.clear(gl.COLOR_BUFFER_BIT);
			gl.disable(gl.SCISSOR_TEST);

			const inside = new Uint8Array(4);
			gl.readPixels(5, 5, 1, 1, gl.RGBA, gl.UNSIGNED_BYTE, inside);
			arrayEqual(inside, [0, 255, 0, 255], 'inside the scissor rect');

			const outside = new Uint8Array(4);
			gl.readPixels(40, 40, 1, 1, gl.RGBA, gl.UNSIGNED_BYTE, outside);
			arrayEqual(outside, [0, 0, 255, 255], 'outside the scissor rect');
		});

		test('drawArrays paints the fragment colour', () => {
			const { gl } = makeGL(version);
			gl.viewport(0, 0, 64, 64);
			gl.clearColor(0, 0, 0, 1);
			gl.clear(gl.COLOR_BUFFER_BIT);

			const program = buildProgram(gl);
			gl.useProgram(program);
			const buffer = gl.createBuffer();
			gl.bindBuffer(gl.ARRAY_BUFFER, buffer);
			// A full-screen triangle pair as one strip.
			gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 1, -1, -1, 1, 1, 1]), gl.STATIC_DRAW);
			const pos = gl.getAttribLocation(program, 'aPos');
			gl.enableVertexAttribArray(pos);
			gl.vertexAttribPointer(pos, 2, gl.FLOAT, false, 0, 0);
			gl.uniform4f(gl.getUniformLocation(program, 'uColor'), 0, 1, 0, 1);
			gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4);

			equal(gl.getError(), gl.NO_ERROR, 'the draw raised an error');
			const pixels = new Uint8Array(4);
			gl.readPixels(32, 32, 1, 1, gl.RGBA, gl.UNSIGNED_BYTE, pixels);
			arrayEqual(pixels, [0, 255, 0, 255]);
		});

		test('drawElements paints the fragment colour', () => {
			const { gl } = makeGL(version);
			gl.viewport(0, 0, 64, 64);
			gl.clearColor(0, 0, 0, 1);
			gl.clear(gl.COLOR_BUFFER_BIT);

			const program = buildProgram(gl);
			gl.useProgram(program);
			const buffer = gl.createBuffer();
			gl.bindBuffer(gl.ARRAY_BUFFER, buffer);
			gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 1, -1, -1, 1, 1, 1]), gl.STATIC_DRAW);
			const pos = gl.getAttribLocation(program, 'aPos');
			gl.enableVertexAttribArray(pos);
			gl.vertexAttribPointer(pos, 2, gl.FLOAT, false, 0, 0);

			const indices = gl.createBuffer();
			gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, indices);
			gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, new Uint16Array([0, 1, 2, 2, 1, 3]), gl.STATIC_DRAW);

			gl.uniform4f(gl.getUniformLocation(program, 'uColor'), 0, 0, 1, 1);
			gl.drawElements(gl.TRIANGLES, 6, gl.UNSIGNED_SHORT, 0);

			equal(gl.getError(), gl.NO_ERROR, 'the draw raised an error');
			const pixels = new Uint8Array(4);
			gl.readPixels(32, 32, 1, 1, gl.RGBA, gl.UNSIGNED_BYTE, pixels);
			arrayEqual(pixels, [0, 0, 255, 255]);
		});

		test('texImage2D from a typed array then sample it', () => {
			const { gl } = makeGL(version);
			gl.viewport(0, 0, 64, 64);
			const texture = gl.createTexture();
			gl.bindTexture(gl.TEXTURE_2D, texture);
			gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, 1, 1, 0, gl.RGBA, gl.UNSIGNED_BYTE, new Uint8Array([255, 128, 0, 255]));
			gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.NEAREST);
			gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.NEAREST);
			equal(gl.getError(), gl.NO_ERROR, 'texImage2D raised an error');

			const program = buildProgram(gl, `attribute vec2 aPos; void main() { gl_Position = vec4(aPos, 0.0, 1.0); }`, `precision mediump float; uniform sampler2D uTex; void main() { gl_FragColor = texture2D(uTex, vec2(0.5)); }`);
			gl.useProgram(program);
			const buffer = gl.createBuffer();
			gl.bindBuffer(gl.ARRAY_BUFFER, buffer);
			gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 1, -1, -1, 1, 1, 1]), gl.STATIC_DRAW);
			const pos = gl.getAttribLocation(program, 'aPos');
			gl.enableVertexAttribArray(pos);
			gl.vertexAttribPointer(pos, 2, gl.FLOAT, false, 0, 0);
			gl.activeTexture(gl.TEXTURE0);
			gl.uniform1i(gl.getUniformLocation(program, 'uTex'), 0);
			gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4);

			const pixels = new Uint8Array(4);
			gl.readPixels(32, 32, 1, 1, gl.RGBA, gl.UNSIGNED_BYTE, pixels);
			arrayEqual(pixels, [255, 128, 0, 255]);
		});

		test('texImage2D accepts an ImageData', () => {
			const { gl } = makeGL(version);
			const data = new ImageData(2, 2);
			for (let i = 0; i < data.data.length; i += 4) {
				data.data[i] = 200;
				data.data[i + 3] = 255;
			}
			const texture = gl.createTexture();
			gl.bindTexture(gl.TEXTURE_2D, texture);
			gl.getError();
			gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, data);
			equal(gl.getError(), gl.NO_ERROR, 'texImage2D(ImageData) raised an error');
		});

		test('a framebuffer round trips its attachment', () => {
			const { gl } = makeGL(version);
			const framebuffer = gl.createFramebuffer();
			gl.bindFramebuffer(gl.FRAMEBUFFER, framebuffer);
			const texture = gl.createTexture();
			gl.bindTexture(gl.TEXTURE_2D, texture);
			gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, 16, 16, 0, gl.RGBA, gl.UNSIGNED_BYTE, null);
			gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.NEAREST);
			gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, texture, 0);
			equal(gl.checkFramebufferStatus(gl.FRAMEBUFFER), gl.FRAMEBUFFER_COMPLETE, 'FRAMEBUFFER_COMPLETE');

			gl.viewport(0, 0, 16, 16);
			gl.clearColor(1, 1, 0, 1);
			gl.clear(gl.COLOR_BUFFER_BIT);
			const pixels = new Uint8Array(4);
			gl.readPixels(8, 8, 1, 1, gl.RGBA, gl.UNSIGNED_BYTE, pixels);
			arrayEqual(pixels, [255, 255, 0, 255]);
			gl.bindFramebuffer(gl.FRAMEBUFFER, null);
		});

		test('blending composites source over destination', () => {
			const { gl } = makeGL(version);
			gl.viewport(0, 0, 64, 64);
			gl.clearColor(0, 0, 0, 1);
			gl.clear(gl.COLOR_BUFFER_BIT);
			gl.enable(gl.BLEND);
			gl.blendFunc(gl.SRC_ALPHA, gl.ONE_MINUS_SRC_ALPHA);

			const program = buildProgram(gl);
			gl.useProgram(program);
			const buffer = gl.createBuffer();
			gl.bindBuffer(gl.ARRAY_BUFFER, buffer);
			gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 1, -1, -1, 1, 1, 1]), gl.STATIC_DRAW);
			const pos = gl.getAttribLocation(program, 'aPos');
			gl.enableVertexAttribArray(pos);
			gl.vertexAttribPointer(pos, 2, gl.FLOAT, false, 0, 0);
			gl.uniform4f(gl.getUniformLocation(program, 'uColor'), 1, 0, 0, 0.5);
			gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4);

			const pixels = new Uint8Array(4);
			gl.readPixels(32, 32, 1, 1, gl.RGBA, gl.UNSIGNED_BYTE, pixels);
			ok(Math.abs(pixels[0] - 128) <= 2, `expected a half-blended red, got [${Array.from(pixels).join(', ')}]`);
		});
	});

	suite(`${label}.sources`, () => {
		const RED = [255, 0, 0, 255];
		const BLUE = [0, 0, 255, 255];

		/** 4x2: red left half, blue right half. */
		function halves() {
			const image = new ImageData(4, 2);
			for (let i = 0; i < 8; i++) {
				image.data.set(i % 4 < 2 ? RED : BLUE, i * 4);
			}
			return image;
		}

		/** The texel at (x, y) of `texture` (layer `layer` of a TEXTURE_2D_ARRAY when given). */
		function texel(gl: any, texture: any, x: number, y: number, layer?: number) {
			const framebuffer = gl.createFramebuffer();
			gl.bindFramebuffer(gl.FRAMEBUFFER, framebuffer);
			if (layer === undefined) {
				gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, texture, 0);
			} else {
				gl.framebufferTextureLayer(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, texture, 0, layer);
			}
			const out = new Uint8Array(4);
			gl.readPixels(x, y, 1, 1, gl.RGBA, gl.UNSIGNED_BYTE, out);
			gl.bindFramebuffer(gl.FRAMEBUFFER, null);
			gl.deleteFramebuffer(framebuffer);
			return Array.from(out);
		}

		/** The corners of the bound 2D texture, sampled: not every format can be read back. */
		function sampledCorners(gl: any, size: number) {
			const program = gl.createProgram();
			for (const [type, source] of [
				[gl.VERTEX_SHADER, 'void main() { gl_Position = vec4(vec2(gl_VertexID & 1, gl_VertexID >> 1) * 4.0 - 1.0, 0.0, 1.0); }'],
				[gl.FRAGMENT_SHADER, `precision highp float; uniform highp sampler2D t; out vec4 color; void main() { color = texelFetch(t, ivec2(gl_FragCoord.xy) * ${size - 1}, 0); }`],
			]) {
				const shader = gl.createShader(type);
				gl.shaderSource(shader, `#version 300 es\n${source}`);
				gl.compileShader(shader);
				gl.attachShader(program, shader);
			}
			gl.linkProgram(program);
			gl.useProgram(program);
			gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.NEAREST);
			gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.NEAREST);
			const renderbuffer = gl.createRenderbuffer();
			gl.bindRenderbuffer(gl.RENDERBUFFER, renderbuffer);
			gl.renderbufferStorage(gl.RENDERBUFFER, gl.RGBA8, 2, 2);
			const framebuffer = gl.createFramebuffer();
			gl.bindFramebuffer(gl.FRAMEBUFFER, framebuffer);
			gl.framebufferRenderbuffer(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.RENDERBUFFER, renderbuffer);
			gl.viewport(0, 0, 2, 2);
			gl.drawArrays(gl.TRIANGLES, 0, 3);
			const out = new Uint8Array(16);
			gl.readPixels(0, 0, 2, 2, gl.RGBA, gl.UNSIGNED_BYTE, out);
			gl.bindFramebuffer(gl.FRAMEBUFFER, null);
			gl.deleteFramebuffer(framebuffer);
			gl.deleteRenderbuffer(renderbuffer);
			return Array.from(out);
		}

		function texture2D(gl: any) {
			const texture = gl.createTexture();
			gl.bindTexture(gl.TEXTURE_2D, texture);
			return texture;
		}

		test('texImage2D uploads an ImageBitmap', async () => {
			const { gl } = makeGL(version);
			const bitmap = await createImageBitmap(halves());
			const texture = texture2D(gl);
			gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, bitmap);
			equal(gl.getError(), gl.NO_ERROR);
			arrayEqual(texel(gl, texture, 0, 0), RED, 'left');
			arrayEqual(texel(gl, texture, 3, 1), BLUE, 'right');
		});

		test('texSubImage2D uploads an ImageBitmap at an offset', async () => {
			const { gl } = makeGL(version);
			const bitmap = await createImageBitmap(halves());
			const texture = texture2D(gl);
			gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, 8, 8, 0, gl.RGBA, gl.UNSIGNED_BYTE, null);
			gl.texSubImage2D(gl.TEXTURE_2D, 0, 4, 4, gl.RGBA, gl.UNSIGNED_BYTE, bitmap);
			equal(gl.getError(), gl.NO_ERROR);
			arrayEqual(texel(gl, texture, 4, 4), RED, 'left');
			arrayEqual(texel(gl, texture, 7, 5), BLUE, 'right');
		});

		test('texImage2D uploads an ImageBitmap the same each time', async () => {
			const { gl } = makeGL(version);
			const bitmap = await createImageBitmap(halves());
			const texture = texture2D(gl);
			for (let i = 0; i < 8; i++) {
				gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, bitmap);
			}
			equal(gl.getError(), gl.NO_ERROR);
			arrayEqual(texel(gl, texture, 0, 1), RED, 'left');
			arrayEqual(texel(gl, texture, 2, 0), BLUE, 'right');
		});

		/** Fills and deletes a few `size` x `size` textures so the next allocation may reuse their memory. */
		function dirty(gl: any, size: number) {
			const white = new Uint8Array(size * size * 4).fill(255);
			for (let i = 0; i < 4; i++) {
				const texture = texture2D(gl);
				gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, size, size, 0, gl.RGBA, gl.UNSIGNED_BYTE, white);
				gl.finish();
				gl.deleteTexture(texture);
			}
		}

		test('pixelStorei sets the pack and unpack alignment', () => {
			const { gl } = makeGL(version);
			gl.pixelStorei(gl.UNPACK_ALIGNMENT, 8);
			gl.pixelStorei(gl.PACK_ALIGNMENT, 2);
			equal(gl.getError(), gl.NO_ERROR);
			equal(gl.getParameter(gl.UNPACK_ALIGNMENT), 8, 'UNPACK_ALIGNMENT');
			equal(gl.getParameter(gl.PACK_ALIGNMENT), 2, 'PACK_ALIGNMENT');
		});

		test('EXT_texture_filter_anisotropic gives its maximum', () => {
			const { gl } = makeGL(version);
			const ext = gl.getExtension('EXT_texture_filter_anisotropic');
			if (!ext) return;
			const max = gl.getParameter(ext.MAX_TEXTURE_MAX_ANISOTROPY_EXT);
			ok(max >= 2, `maximum ${max}`);
			gl.bindTexture(gl.TEXTURE_2D, gl.createTexture());
			gl.texParameterf(gl.TEXTURE_2D, ext.TEXTURE_MAX_ANISOTROPY_EXT, max);
			equal(gl.getError(), gl.NO_ERROR);
		});

		test('UNPACK_PREMULTIPLY_ALPHA_WEBGL reads back', () => {
			const { gl } = makeGL(version);
			equal(gl.getParameter(gl.UNPACK_PREMULTIPLY_ALPHA_WEBGL), false, 'initially');
			gl.pixelStorei(gl.UNPACK_PREMULTIPLY_ALPHA_WEBGL, true);
			equal(gl.getParameter(gl.UNPACK_PREMULTIPLY_ALPHA_WEBGL), true, 'set');
		});

		test('shader variables start at zero', () => {
			const { gl } = makeGL(version);
			const source = `precision mediump float;
uniform vec4 uColor;
vec3 light;
float total;
void add() { light += uColor.rgb; total += 1.0; }
void main() {
	vec3 local;
	local += light;
	add();
	gl_FragColor = vec4(local + light, total);
}`;
			const program = buildProgram(gl, VERTEX, source);
			gl.useProgram(program);
			gl.uniform4f(gl.getUniformLocation(program, 'uColor'), 0, 1, 0, 1);
			gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer());
			gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 3, -1, -1, 3]), gl.STATIC_DRAW);
			gl.enableVertexAttribArray(0);
			gl.vertexAttribPointer(0, 2, gl.FLOAT, false, 0, 0);
			gl.drawArrays(gl.TRIANGLES, 0, 3);
			const px = new Uint8Array(4);
			gl.readPixels(32, 32, 1, 1, gl.RGBA, gl.UNSIGNED_BYTE, px);
			arrayEqual(Array.from(px), [0, 255, 0, 255]);
			const shader = gl.getAttachedShaders(program).find((s: any) => gl.getShaderParameter(s, gl.SHADER_TYPE) === gl.FRAGMENT_SHADER);
			equal(gl.getShaderSource(shader), source, 'getShaderSource');
		});

		test('an RGB image upload ignores UNPACK_ALIGNMENT', () => {
			const { gl } = makeGL(version);
			const [width, height] = [3, 3];
			const pixels = new Uint8Array(width * height * 4).map((_, i) => (i % 4 === 3 ? 255 : i * 5));
			const image = new ImageAsset();
			ok(image.loadFromBytesSync(width, height, pixels), 'loadFromBytesSync');
			const check = (name: string) => {
				equal(gl.getError(), gl.NO_ERROR, name);
				gl.bindFramebuffer(gl.FRAMEBUFFER, gl.createFramebuffer());
				gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, gl.getParameter(gl.TEXTURE_BINDING_2D), 0);
				const read = new Uint8Array(pixels.length);
				gl.readPixels(0, 0, width, height, gl.RGBA, gl.UNSIGNED_BYTE, read);
				arrayEqual(Array.from(read), Array.from(pixels), name);
				equal(gl.getParameter(gl.UNPACK_ALIGNMENT), 4, 'UNPACK_ALIGNMENT');
			};
			gl.bindTexture(gl.TEXTURE_2D, gl.createTexture());
			gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGB, gl.RGB, gl.UNSIGNED_BYTE, image);
			check('texImage2D');
			gl.bindTexture(gl.TEXTURE_2D, gl.createTexture());
			gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGB, width, height, 0, gl.RGB, gl.UNSIGNED_BYTE, null);
			gl.texSubImage2D(gl.TEXTURE_2D, 0, 0, 0, gl.RGB, gl.UNSIGNED_BYTE, image);
			check('texSubImage2D');
		});

		test('UNPACK_FLIP_Y_WEBGL turns every row over, at odd heights too', () => {
			const { gl } = makeGL(version);
			const width = 5;
			for (const height of [1, 2, 3, 7]) {
				const pixels = new Uint8Array(width * height * 4).map((_, i) => (i % 4 === 3 ? 255 : i));
				const flipped: number[] = [];
				for (let y = height - 1; y >= 0; y--) flipped.push(...Array.from(pixels.subarray(y * width * 4, (y + 1) * width * 4)));
				const upload = (name: string, run: () => void) => {
					gl.bindTexture(gl.TEXTURE_2D, gl.createTexture());
					gl.pixelStorei(gl.UNPACK_FLIP_Y_WEBGL, true);
					run();
					gl.bindFramebuffer(gl.FRAMEBUFFER, gl.createFramebuffer());
					gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, gl.getParameter(gl.TEXTURE_BINDING_2D), 0);
					const read = new Uint8Array(pixels.length);
					gl.readPixels(0, 0, width, height, gl.RGBA, gl.UNSIGNED_BYTE, read);
					arrayEqual(Array.from(read), flipped, `${name}, ${height} rows`);
				};
				const image = new ImageData(new Uint8ClampedArray(pixels), width, height);
				upload('texImage2D', () => gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, width, height, 0, gl.RGBA, gl.UNSIGNED_BYTE, pixels));
				upload('texImage2D with ImageData', () => gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, image));
				upload('texSubImage2D', () => {
					gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, width, height, 0, gl.RGBA, gl.UNSIGNED_BYTE, null);
					gl.texSubImage2D(gl.TEXTURE_2D, 0, 0, 0, width, height, gl.RGBA, gl.UNSIGNED_BYTE, pixels);
				});
			}
			equal(gl.getError(), gl.NO_ERROR);
		});

		test('a vertex array keeps its attributes', () => {
			const { gl } = makeGL(version);
			const ext = version === 1 ? gl.getExtension('OES_vertex_array_object') : null;
			ok(version === 2 || ext, 'OES_vertex_array_object');
			const bind = (array: any) => (ext ? ext.bindVertexArrayOES(array) : gl.bindVertexArray(array));
			const program = buildProgram(gl);
			gl.useProgram(program);
			gl.uniform4f(gl.getUniformLocation(program, 'uColor'), 1, 1, 0, 1);
			const array = ext ? ext.createVertexArrayOES() : gl.createVertexArray();
			bind(array);
			gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer());
			gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 3, -1, -1, 3]), gl.STATIC_DRAW);
			gl.enableVertexAttribArray(0);
			gl.vertexAttribPointer(0, 2, gl.FLOAT, false, 0, 0);
			bind(null);
			equal(gl.getVertexAttrib(0, gl.VERTEX_ATTRIB_ARRAY_ENABLED), false, 'the default array');
			bind(array);
			gl.drawArrays(gl.TRIANGLES, 0, 3);
			const px = new Uint8Array(4);
			gl.readPixels(32, 32, 1, 1, gl.RGBA, gl.UNSIGNED_BYTE, px);
			arrayEqual(Array.from(px), [255, 255, 0, 255]);
			equal(gl.getError(), gl.NO_ERROR);
		});

		test('instances step through an attribute with a divisor', () => {
			const { gl } = makeGL(version);
			const ext = version === 1 ? gl.getExtension('ANGLE_instanced_arrays') : null;
			ok(version === 2 || ext, 'ANGLE_instanced_arrays');
			const program = buildProgram(gl, 'attribute vec2 aPos; attribute vec2 aOffset; void main() { gl_Position = vec4(aPos + aOffset, 0.0, 1.0); }');
			gl.useProgram(program);
			gl.uniform4f(gl.getUniformLocation(program, 'uColor'), 0, 1, 1, 1);
			const attribute = (name: string, data: number[], divisor: number) => {
				const location = gl.getAttribLocation(program, name);
				gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer());
				gl.bufferData(gl.ARRAY_BUFFER, new Float32Array(data), gl.STATIC_DRAW);
				gl.enableVertexAttribArray(location);
				gl.vertexAttribPointer(location, 2, gl.FLOAT, false, 0, 0);
				if (ext) ext.vertexAttribDivisorANGLE(location, divisor);
				else gl.vertexAttribDivisor(location, divisor);
			};
			attribute('aPos', [-1, -1, 0, -1, -1, 0, 0, 0], 0);
			attribute('aOffset', [0, 0, 1, 1], 1);
			gl.clearColor(0, 0, 0, 1);
			gl.clear(gl.COLOR_BUFFER_BIT);
			if (ext) ext.drawArraysInstancedANGLE(gl.TRIANGLE_STRIP, 0, 4, 2);
			else gl.drawArraysInstanced(gl.TRIANGLE_STRIP, 0, 4, 2);
			equal(gl.getError(), gl.NO_ERROR);
			const at = (x: number, y: number) => {
				const px = new Uint8Array(4);
				gl.readPixels(x, y, 1, 1, gl.RGBA, gl.UNSIGNED_BYTE, px);
				return Array.from(px);
			};
			arrayEqual(at(16, 16), [0, 255, 255, 255], 'first instance');
			arrayEqual(at(48, 48), [0, 255, 255, 255], 'second instance');
			arrayEqual(at(48, 16), [0, 0, 0, 255], 'between them');
		});

		test('getVertexAttrib and getVertexAttribOffset give the pointer', () => {
			const { gl } = makeGL(version);
			gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer());
			gl.bufferData(gl.ARRAY_BUFFER, 64, gl.STATIC_DRAW);
			gl.vertexAttribPointer(1, 3, gl.SHORT, true, 8, 24);
			equal(gl.getVertexAttrib(1, gl.VERTEX_ATTRIB_ARRAY_TYPE), gl.SHORT, 'type');
			equal(gl.getVertexAttrib(1, gl.VERTEX_ATTRIB_ARRAY_STRIDE), 8, 'stride');
			equal(gl.getVertexAttribOffset(1, gl.VERTEX_ATTRIB_ARRAY_POINTER), 24, 'offset');
		});

		test('the constants are on the class too', () => {
			const { gl } = makeGL(version);
			const type: any = version === 1 ? WebGLRenderingContext : WebGL2RenderingContext;
			const names = ['TEXTURE_2D', 'COLOR_BUFFER_BIT', ...(version === 2 ? ['SRGB8', 'SRGB8_ALPHA8', 'RGBA8'] : [])];
			for (const name of names) {
				equal(type[name], gl[name], name);
			}
			equal('SRGB8_ALPHA8' in WebGLRenderingContext, false, 'WebGL1');
		});

		test('a new depth renderbuffer starts at 1, whatever the clear state', () => {
			const { gl } = makeGL(version);
			gl.bindTexture(gl.TEXTURE_2D, gl.createTexture());
			gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, 4, 4, 0, gl.RGBA, gl.UNSIGNED_BYTE, null);
			const texture = gl.getParameter(gl.TEXTURE_BINDING_2D);
			const framebuffer = gl.createFramebuffer();
			gl.bindFramebuffer(gl.FRAMEBUFFER, framebuffer);
			gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, texture, 0);
			gl.viewport(0, 0, 4, 4);
			const program = buildProgram(gl);
			gl.useProgram(program);
			gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer());
			gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 3, -1, -1, 3]), gl.STATIC_DRAW);
			const pos = gl.getAttribLocation(program, 'aPos');
			gl.enableVertexAttribArray(pos);
			gl.vertexAttribPointer(pos, 2, gl.FLOAT, false, 0, 0);
			gl.uniform4f(gl.getUniformLocation(program, 'uColor'), 1, 1, 1, 1);
			gl.enable(gl.DEPTH_TEST);

			gl.clearDepth(0);
			gl.depthMask(false);
			gl.scissor(0, 0, 1, 1);
			gl.enable(gl.SCISSOR_TEST);
			const formats =
				version === 1
					? [[gl.DEPTH_COMPONENT16, gl.DEPTH_ATTACHMENT]]
					: [
							[gl.DEPTH_COMPONENT16, gl.DEPTH_ATTACHMENT],
							[gl.DEPTH_COMPONENT24, gl.DEPTH_ATTACHMENT],
							[gl.DEPTH24_STENCIL8, gl.DEPTH_STENCIL_ATTACHMENT],
						];
			for (const [format, attachment] of formats) {
				const renderbuffer = gl.createRenderbuffer();
				gl.bindRenderbuffer(gl.RENDERBUFFER, renderbuffer);
				gl.renderbufferStorage(gl.RENDERBUFFER, format, 4, 4);
				equal(gl.getParameter(gl.FRAMEBUFFER_BINDING), framebuffer, 'framebuffer binding');
				equal(gl.getParameter(gl.DEPTH_CLEAR_VALUE), 0, 'clearDepth');
				equal(gl.getParameter(gl.DEPTH_WRITEMASK), false, 'depthMask');
				equal(gl.isEnabled(gl.SCISSOR_TEST), true, 'scissor');
				gl.framebufferRenderbuffer(gl.FRAMEBUFFER, attachment, gl.RENDERBUFFER, renderbuffer);
				gl.disable(gl.SCISSOR_TEST);
				gl.clearColor(0, 0, 0, 0);
				gl.clear(gl.COLOR_BUFFER_BIT);
				gl.drawArrays(gl.TRIANGLES, 0, 3);
				const pixels = new Uint8Array(4 * 4 * 4);
				gl.readPixels(0, 0, 4, 4, gl.RGBA, gl.UNSIGNED_BYTE, pixels);
				ok(
					pixels.every((v) => v === 255),
					`format 0x${format.toString(16)}: ${pixels.subarray(0, 8)}`,
				);
				gl.enable(gl.SCISSOR_TEST);
				gl.framebufferRenderbuffer(gl.FRAMEBUFFER, attachment, gl.RENDERBUFFER, null);
			}
			equal(gl.getError(), gl.NO_ERROR);
		});

		test('texImage2D with no data starts transparent black', () => {
			const { gl } = makeGL(version);
			dirty(gl, 64);
			const framebuffer = gl.createFramebuffer();
			gl.bindFramebuffer(gl.FRAMEBUFFER, framebuffer);
			gl.clearColor(1, 0, 0, 1);
			gl.enable(gl.SCISSOR_TEST);
			const texture = texture2D(gl);
			gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, 64, 64, 0, gl.RGBA, gl.UNSIGNED_BYTE, null);
			equal(gl.getError(), gl.NO_ERROR);
			arrayEqual(Array.from(gl.getParameter(gl.COLOR_CLEAR_VALUE)), [1, 0, 0, 1], 'clear colour kept');
			equal(gl.isEnabled(gl.SCISSOR_TEST), true, 'scissor test kept');
			equal(gl.getParameter(gl.FRAMEBUFFER_BINDING), framebuffer, 'framebuffer binding kept');
			gl.disable(gl.SCISSOR_TEST);
			arrayEqual(texel(gl, texture, 0, 0), [0, 0, 0, 0], 'first texel');
			arrayEqual(texel(gl, texture, 63, 63), [0, 0, 0, 0], 'last texel');
		});

		if (version === 2) {
			test('texImage2D uploads ImageData as it was at the call', () => {
				const { gl } = makeGL(version);
				const image = halves();
				const texture = texture2D(gl);
				gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, 4, 2, 0, gl.RGBA, gl.UNSIGNED_BYTE, image);
				image.data.fill(0);
				equal(gl.getError(), gl.NO_ERROR);
				arrayEqual(texel(gl, texture, 0, 0), RED, 'left');
				arrayEqual(texel(gl, texture, 3, 1), BLUE, 'right');
			});

			test('texImage2D with no data starts zeroed in a format it uploads zeros for', () => {
				const { gl } = makeGL(version);
				dirty(gl, 64);
				const texture = texture2D(gl);
				gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGB8, 64, 64, 0, gl.RGB, gl.UNSIGNED_BYTE, null);
				equal(gl.getError(), gl.NO_ERROR);
				arrayEqual(texel(gl, texture, 0, 0), [0, 0, 0, 255], 'first texel');
				arrayEqual(texel(gl, texture, 63, 63), [0, 0, 0, 255], 'last texel');
			});

			test('texStorage starts zeroed, and depth at 1', () => {
				const { gl } = makeGL(version);
				dirty(gl, 64);
				for (const [format, expected] of [
					[gl.RGBA8, [0, 0, 0, 0]],
					[gl.SRGB8, [0, 0, 0, 255]],
					[gl.RGBA16F, [0, 0, 0, 0]],
					[gl.DEPTH_COMPONENT24, [255, 0, 0, 255]],
					[gl.DEPTH24_STENCIL8, [255, 0, 0, 255]],
				]) {
					texture2D(gl);
					gl.texStorage2D(gl.TEXTURE_2D, 3, format, 64, 64);
					equal(gl.getError(), gl.NO_ERROR, `format 0x${format.toString(16)}`);
					arrayEqual(sampledCorners(gl, 64), [expected, expected, expected, expected].flat(), `format 0x${format.toString(16)}`);
				}
				const array = gl.createTexture();
				gl.bindTexture(gl.TEXTURE_2D_ARRAY, array);
				gl.texStorage3D(gl.TEXTURE_2D_ARRAY, 1, gl.RGBA8, 64, 64, 2);
				equal(gl.getError(), gl.NO_ERROR, 'texStorage3D');
				arrayEqual(texel(gl, array, 0, 0, 0), [0, 0, 0, 0], 'layer 0');
				arrayEqual(texel(gl, array, 63, 63, 1), [0, 0, 0, 0], 'layer 1');
			});

			test('texImage2D with no data starts depth at 1', () => {
				const { gl } = makeGL(version);
				dirty(gl, 64);
				texture2D(gl);
				gl.texImage2D(gl.TEXTURE_2D, 0, gl.DEPTH_COMPONENT16, 64, 64, 0, gl.DEPTH_COMPONENT, gl.UNSIGNED_SHORT, null);
				equal(gl.getError(), gl.NO_ERROR);
				const one = [255, 0, 0, 255];
				arrayEqual(sampledCorners(gl, 64), [one, one, one, one].flat());
			});

			test('texImage3D with no data starts transparent black', () => {
				const { gl } = makeGL(version);
				dirty(gl, 64);
				const texture = gl.createTexture();
				gl.bindTexture(gl.TEXTURE_2D_ARRAY, texture);
				gl.pixelStorei(gl.UNPACK_ALIGNMENT, 8);
				gl.texImage3D(gl.TEXTURE_2D_ARRAY, 0, gl.RGBA8, 64, 64, 2, 0, gl.RGBA, gl.UNSIGNED_BYTE, null);
				equal(gl.getError(), gl.NO_ERROR);
				equal(gl.getParameter(gl.UNPACK_ALIGNMENT), 8, 'unpack alignment kept');
				arrayEqual(texel(gl, texture, 0, 0, 0), [0, 0, 0, 0], 'layer 0');
				arrayEqual(texel(gl, texture, 63, 63, 1), [0, 0, 0, 0], 'layer 1');
			});

			test('texImage3D and texSubImage3D upload an ImageBitmap into a layer', async () => {
				const { gl } = makeGL(version);
				const bitmap = await createImageBitmap(halves());
				const texture = gl.createTexture();
				gl.bindTexture(gl.TEXTURE_2D_ARRAY, texture);
				gl.texImage3D(gl.TEXTURE_2D_ARRAY, 0, gl.RGBA8, 4, 2, 2, 0, gl.RGBA, gl.UNSIGNED_BYTE, null);
				gl.texSubImage3D(gl.TEXTURE_2D_ARRAY, 0, 0, 0, 1, 4, 2, 1, gl.RGBA, gl.UNSIGNED_BYTE, bitmap);
				equal(gl.getError(), gl.NO_ERROR, 'texSubImage3D');
				arrayEqual(texel(gl, texture, 0, 0, 1), RED, 'layer 1 left');
				arrayEqual(texel(gl, texture, 3, 1, 1), BLUE, 'layer 1 right');

				gl.texImage3D(gl.TEXTURE_2D_ARRAY, 0, gl.RGBA8, 4, 2, 1, 0, gl.RGBA, gl.UNSIGNED_BYTE, bitmap);
				equal(gl.getError(), gl.NO_ERROR, 'texImage3D');
				arrayEqual(texel(gl, texture, 0, 1, 0), RED, 'texImage3D left');
				arrayEqual(texel(gl, texture, 2, 0, 0), BLUE, 'texImage3D right');
			});
		}
	});
}

/** Calls the context records and runs in batches, against what each must still do in order. */
function registerCommands(version: 1 | 2) {
	const label = version === 1 ? 'webgl' : 'webgl2';

	/** A full-canvas strip drawn with `uColor`, and the pixel at (x, y). */
	function setup(gl: any) {
		const program = buildProgram(gl);
		gl.useProgram(program);
		const buffer = gl.createBuffer();
		gl.bindBuffer(gl.ARRAY_BUFFER, buffer);
		gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 1, -1, -1, 1, 1, 1]), gl.STATIC_DRAW);
		const pos = gl.getAttribLocation(program, 'aPos');
		gl.enableVertexAttribArray(pos);
		gl.vertexAttribPointer(pos, 2, gl.FLOAT, false, 0, 0);
		return { program, buffer, color: gl.getUniformLocation(program, 'uColor') };
	}
	function pixel(gl: any, x: number, y: number) {
		const out = new Uint8Array(4);
		gl.readPixels(x, y, 1, 1, gl.RGBA, gl.UNSIGNED_BYTE, out);
		return Array.from(out);
	}

	suite(`${label}.commands`, () => {
		test('the context records calls where native runs them in batches', () => {
			const { gl } = makeGL(version);
			const native = gl._context;
			if (typeof native?.__runCommands !== 'function') {
				ok(gl._commands === null, 'records without __runCommands');
				return;
			}
			ok(gl._commands, 'not recording');
			gl.clearColor(0, 0, 1, 1);
			ok(gl._commands.length > 0, 'clearColor was not recorded');
			gl.getError();
			equal(gl._commands.length, 0, 'getError ran the recorded calls');
		});

		test('recordCommands switches one context, and the default for new ones', () => {
			const { gl } = makeGL(version);
			if (typeof gl._context?.__runCommands !== 'function') {
				equal(gl.recordCommands, false, 'records without __runCommands');
				return;
			}
			equal(gl.recordCommands, true, 'on by default');
			gl.clearColor(0, 0, 1, 1);
			gl.recordCommands = false;
			equal(gl.recordCommands, false, 'switched off');
			equal(gl._commands, null, 'still recording');
			gl.clearColor(1, 0, 0, 1);
			arrayEqual(Array.from(gl.getParameter(gl.COLOR_CLEAR_VALUE)), [1, 0, 0, 1], 'calls before and after ran in order');
			gl.recordCommands = true;
			equal(gl.recordCommands, true, 'switched back on');

			const other = version === 1 ? WebGL2RenderingContext : WebGLRenderingContext;
			try {
				other.recordCommands = false;
				equal(WebGLRenderingContext.recordCommands, false, 'WebGLRenderingContext.recordCommands');
				equal(WebGL2RenderingContext.recordCommands, false, 'WebGL2RenderingContext.recordCommands');
				equal(makeGL(version).gl.recordCommands, false, 'a new context records');
				equal(gl.recordCommands, true, 'an existing context changed');
			} finally {
				other.recordCommands = true;
			}
			equal(makeGL(version).gl.recordCommands, true, 'a new context after switching back');
		});

		test('recorded and unrecorded calls run in the order they were made', () => {
			const { gl } = makeGL(version);
			gl.viewport(0, 0, 64, 64);
			const { buffer, color } = setup(gl);
			gl.uniform4f(color, 1, 0, 0, 1);
			gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4);
			// Unrecorded: moves the strip to the right half before the second draw.
			gl.bindBuffer(gl.ARRAY_BUFFER, buffer);
			gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([0, -1, 1, -1, 0, 1, 1, 1]), gl.STATIC_DRAW);
			gl.uniform4f(color, 0, 1, 0, 1);
			gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4);
			arrayEqual(pixel(gl, 16, 32), [255, 0, 0, 255], 'left half, first draw');
			arrayEqual(pixel(gl, 48, 32), [0, 255, 0, 255], 'right half, second draw');
		});

		test('getError reports what a recorded call raised', () => {
			const { gl } = makeGL(version);
			gl.getError();
			gl.enable(0x1234);
			equal(gl.getError(), gl.INVALID_ENUM, 'enable(bad cap)');
			gl.blendFunc(gl.ONE, 0x1234);
			equal(gl.getError(), gl.INVALID_ENUM, 'blendFunc(bad factor)');
			equal(gl.getError(), gl.NO_ERROR, 'reported once');
		});

		test('an offset the buffer cannot hold goes to native, as it would unrecorded', () => {
			const run = (record: boolean) => {
				const { gl } = makeGL(version);
				gl.recordCommands = record;
				setup(gl);
				const indices = gl.createBuffer();
				gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, indices);
				gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, new Uint16Array([0, 1, 2]), gl.STATIC_DRAW);
				gl.getError();
				gl.drawElements(gl.TRIANGLES, 3, gl.UNSIGNED_SHORT, -2);
				const draw = gl.getError();
				gl.vertexAttribPointer(0, 2, gl.FLOAT, false, 0, -4);
				return [draw, gl.getError()];
			};
			arrayEqual(run(true), run(false), 'drawElements(offset -2), vertexAttribPointer(offset -4)');
		});

		test('uniforms set in a batch read back', () => {
			const { gl } = makeGL(version);
			const { program, color } = setup(gl);
			gl.uniform4fv(color, [0.25, 0.5, 0.75, 1]);
			const value = gl.getUniform(program, color);
			arrayEqual(Array.from(value), [0.25, 0.5, 0.75, 1], 'uniform4fv from an array');
			gl.uniform4f(color, 1, 0.5, 0, 0.25);
			arrayEqual(Array.from(gl.getUniform(program, color)), [1, 0.5, 0, 0.25], 'uniform4f');
		});

		test('more calls than one batch holds all run, in order', () => {
			const { gl } = makeGL(version);
			gl.viewport(0, 0, 64, 64);
			const { color } = setup(gl);
			for (let i = 0; i < 20000; i++) {
				gl.uniform4f(color, (i % 256) / 255, 0, 0, 1);
			}
			gl.uniform4f(color, 0, 0, 1, 1);
			gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4);
			arrayEqual(pixel(gl, 32, 32), [0, 0, 255, 255], 'the last uniform drew');
		});

		test('recorded state calls leave the state unrecorded ones do', () => {
			const read = (record: boolean) => {
				const { gl } = makeGL(version);
				gl.recordCommands = record;
				gl.enable(gl.BLEND);
				gl.blendFuncSeparate(gl.SRC_ALPHA, gl.ONE_MINUS_SRC_ALPHA, gl.ONE, gl.ZERO);
				gl.blendEquationSeparate(gl.FUNC_ADD, gl.FUNC_SUBTRACT);
				gl.blendColor(0.25, 0.5, 0.75, 1);
				gl.depthMask(false);
				gl.depthFunc(gl.GEQUAL);
				gl.depthRange(0.25, 0.75);
				gl.colorMask(true, false, true, false);
				gl.viewport(1, 2, 30, 40);
				gl.scissor(3, 4, 10, 20);
				gl.cullFace(gl.FRONT);
				gl.frontFace(gl.CW);
				gl.lineWidth(1);
				gl.polygonOffset(1.5, 2);
				gl.sampleCoverage(0.5, true);
				gl.clearColor(0.1, 0.2, 0.3, 0.4);
				gl.clearDepth(0.5);
				gl.clearStencil(7);
				gl.stencilFuncSeparate(gl.BACK, gl.LEQUAL, 3, 0x0f);
				gl.stencilMaskSeparate(gl.FRONT, 0x3c);
				gl.stencilOpSeparate(gl.FRONT, gl.KEEP, gl.INCR, gl.DECR);
				gl.hint(gl.GENERATE_MIPMAP_HINT, gl.NICEST);
				gl.activeTexture(gl.TEXTURE3);
				const names = [
					'BLEND',
					'BLEND_SRC_RGB',
					'BLEND_DST_RGB',
					'BLEND_SRC_ALPHA',
					'BLEND_DST_ALPHA',
					'BLEND_EQUATION_RGB',
					'BLEND_EQUATION_ALPHA',
					'BLEND_COLOR',
					'DEPTH_WRITEMASK',
					'DEPTH_FUNC',
					'DEPTH_RANGE',
					'COLOR_WRITEMASK',
					'VIEWPORT',
					'SCISSOR_BOX',
					'CULL_FACE_MODE',
					'FRONT_FACE',
					'LINE_WIDTH',
					'POLYGON_OFFSET_FACTOR',
					'POLYGON_OFFSET_UNITS',
					'SAMPLE_COVERAGE_VALUE',
					'SAMPLE_COVERAGE_INVERT',
					'COLOR_CLEAR_VALUE',
					'DEPTH_CLEAR_VALUE',
					'STENCIL_CLEAR_VALUE',
					'STENCIL_BACK_FUNC',
					'STENCIL_BACK_REF',
					'STENCIL_BACK_VALUE_MASK',
					'STENCIL_WRITEMASK',
					'STENCIL_FAIL',
					'STENCIL_PASS_DEPTH_FAIL',
					'STENCIL_PASS_DEPTH_PASS',
					'GENERATE_MIPMAP_HINT',
					'ACTIVE_TEXTURE',
				];
				const out: Record<string, string> = {};
				for (const name of names) {
					const value = gl.getParameter(gl[name]);
					out[name] = JSON.stringify(ArrayBuffer.isView(value) ? Array.from(value as any) : value);
				}
				out.error = String(gl.getError());
				return out;
			};
			const recorded = read(true);
			const direct = read(false);
			for (const name of Object.keys(direct)) {
				equal(recorded[name], direct[name], name);
			}
		});

		test('a 2D context drawing this canvas sees recorded draws', () => {
			const { canvas, gl } = makeGL(version);
			gl.clearColor(0, 1, 0, 1);
			gl.clear(gl.COLOR_BUFFER_BIT);
			const target = makeCanvas(64, 64);
			const ctx = target.getContext('2d') as any;
			ctx.drawImage(canvas, 0, 0);
			const data = ctx.getImageData(32, 32, 1, 1).data;
			arrayEqual(Array.from(data), [0, 255, 0, 255]);
		});

		test('recorded calls run by the end of the task', async () => {
			const { gl } = makeGL(version);
			if (!gl._commands) {
				return;
			}
			gl.clearColor(1, 0, 0, 1);
			gl.clear(gl.COLOR_BUFFER_BIT);
			ok(gl._commands.length > 0, 'clear was not recorded');
			await Promise.resolve();
			equal(gl._commands.length, 0, 'still recorded after the task');
		});

		if (version === 2) {
			test('WebGL 2 calls record too: vertex arrays, instancing, integer uniforms, clearBuffer', () => {
				const { gl } = makeGL(version);
				gl.viewport(0, 0, 64, 64);
				const { buffer, color } = setup(gl);
				const vao = gl.createVertexArray();
				gl.bindVertexArray(vao);
				gl.bindBuffer(gl.ARRAY_BUFFER, buffer);
				gl.enableVertexAttribArray(0);
				gl.vertexAttribPointer(0, 2, gl.FLOAT, false, 0, 0);
				gl.vertexAttribDivisor(1, 0);
				gl.bindVertexArray(null);
				gl.clearBufferfv(gl.COLOR, 0, [0, 0, 0, 1]);
				gl.uniform4f(color, 1, 1, 0, 1);
				gl.bindVertexArray(vao);
				gl.drawArraysInstanced(gl.TRIANGLE_STRIP, 0, 4, 1);
				gl.bindVertexArray(null);
				equal(gl.getError(), gl.NO_ERROR, 'no error');
				arrayEqual(pixel(gl, 32, 32), [255, 255, 0, 255], 'instanced draw from the vertex array');
				equal(gl.getParameter(gl.VERTEX_ARRAY_BINDING), null, 'VERTEX_ARRAY_BINDING');
				gl.clearBufferfv(gl.COLOR, 0, new Float32Array([0, 0, 1, 1]));
				arrayEqual(pixel(gl, 32, 32), [0, 0, 255, 255], 'clearBufferfv');
			});
		}
	});
}

function registerLoseContext(version: 1 | 2) {
	const label = version === 1 ? 'webgl' : 'webgl2';
	const CONTEXT_LOST_WEBGL = 0x9242;
	const next = (canvas: any, type: string) => new Promise<any>((resolve) => canvas.addEventListener(type, resolve));
	const tick = () => new Promise<void>((resolve) => setTimeout(resolve, 50));
	const pixel = (gl: any) => {
		const out = new Uint8Array(4);
		gl.readPixels(8, 8, 1, 1, gl.RGBA, gl.UNSIGNED_BYTE, out);
		return Array.from(out);
	};
	const DEFAULTS = ['BLEND', 'SCISSOR_TEST', 'DEPTH_TEST', 'DITHER', 'COLOR_CLEAR_VALUE', 'COLOR_WRITEMASK', 'BLEND_SRC_RGB', 'DEPTH_FUNC', 'CULL_FACE_MODE', 'UNPACK_ALIGNMENT', 'ACTIVE_TEXTURE', 'CURRENT_PROGRAM', 'ARRAY_BUFFER_BINDING', 'TEXTURE_BINDING_2D', 'UNPACK_FLIP_Y_WEBGL'];
	const snapshot = (gl: any) =>
		JSON.stringify(
			DEFAULTS.map((name) => {
				const value = gl.getParameter(gl[name]);
				return ArrayBuffer.isView(value) ? Array.from(value as any) : value;
			}),
		);

	suite(`${label}.losecontext`, () => {
		test('a lost context answers with the values WebGL gives', () => {
			const { gl } = makeGL(version);
			const program = buildProgram(gl);
			const ext = gl.getExtension('WEBGL_lose_context');
			ok(ext, 'no WEBGL_lose_context');
			equal(gl.getExtension('WEBGL_lose_context'), ext, 'the same object each time');
			ext.loseContext();
			equal(gl.isContextLost(), true);
			equal(gl.getError(), CONTEXT_LOST_WEBGL);
			equal(gl.getError(), gl.NO_ERROR, 'reported once');
			equal(gl.createBuffer(), null);
			equal(gl.createTexture(), null);
			equal(gl.createProgram(), null);
			equal(gl.getAttribLocation(program, 'aPos'), -1);
			equal(gl.getUniformLocation(program, 'uColor'), null);
			equal(gl.getProgramParameter(program, gl.LINK_STATUS), null);
			equal(gl.getParameter(gl.VIEWPORT), null);
			equal(gl.getParameter(gl.CURRENT_PROGRAM), null);
			equal(gl.getSupportedExtensions(), null);
			equal(gl.getExtension('OES_texture_float'), null);
			equal(gl.getContextAttributes(), null);
			equal(gl.checkFramebufferStatus(gl.FRAMEBUFFER), gl.FRAMEBUFFER_UNSUPPORTED);
			equal(gl.drawingBufferWidth, 0);
			gl.clearColor(1, 0, 0, 1);
			gl.clear(gl.COLOR_BUFFER_BIT);
			gl.drawArrays(gl.TRIANGLES, 0, 3);
			equal(gl.getError(), gl.NO_ERROR);
			if (version === 2) {
				equal(gl.createVertexArray(), null);
				equal(gl.fenceSync(gl.SYNC_GPU_COMMANDS_COMPLETE, 0), null);
				equal(gl.getUniformBlockIndex(program, 'block'), gl.INVALID_INDEX);
			}
		});

		test('webglcontextlost fires later; without preventDefault the context stays lost', async () => {
			const { canvas, gl } = makeGL(version);
			const ext = gl.getExtension('WEBGL_lose_context');
			const lost = next(canvas, 'webglcontextlost');
			let restored = 0;
			canvas.addEventListener('webglcontextrestored', () => restored++);
			ext.loseContext();
			const event = await lost;
			equal(event.type, 'webglcontextlost');
			equal(event.cancelable, true);
			ext.restoreContext();
			await tick();
			equal(restored, 0);
			equal(gl.isContextLost(), true);
		});

		test('a restored context is a new one', async () => {
			const { canvas, gl } = makeGL(version);
			const fresh = snapshot(gl);
			const ext = gl.getExtension('WEBGL_lose_context');
			const program = buildProgram(gl);
			const buffer = gl.createBuffer();
			gl.useProgram(program);
			gl.bindBuffer(gl.ARRAY_BUFFER, buffer);
			gl.bindTexture(gl.TEXTURE_2D, gl.createTexture());
			gl.enable(gl.BLEND);
			gl.enable(gl.SCISSOR_TEST);
			gl.disable(gl.DITHER);
			gl.clearColor(0.5, 0.5, 0.5, 1);
			gl.colorMask(true, false, true, false);
			gl.blendFunc(gl.ONE, gl.ONE);
			gl.depthFunc(gl.GREATER);
			gl.cullFace(gl.FRONT);
			gl.pixelStorei(gl.UNPACK_ALIGNMENT, 1);
			gl.pixelStorei(gl.UNPACK_FLIP_Y_WEBGL, true);
			gl.activeTexture(gl.TEXTURE3);
			notEqual(snapshot(gl), fresh);

			const lost = next(canvas, 'webglcontextlost');
			canvas.addEventListener('webglcontextlost', (event: any) => event.preventDefault());
			ext.loseContext();
			await lost;
			const restored = next(canvas, 'webglcontextrestored');
			ext.restoreContext();
			equal(gl.isContextLost(), true, 'restored in a later task');
			await restored;
			equal(gl.isContextLost(), false);
			equal(gl.getError(), gl.NO_ERROR);
			equal(snapshot(gl), fresh);
			ok(gl.drawingBufferWidth > 0);

			gl.bindBuffer(gl.ARRAY_BUFFER, buffer);
			equal(gl.getError(), gl.INVALID_OPERATION, 'a buffer from before the loss');
			gl.useProgram(program);
			equal(gl.getError(), gl.INVALID_OPERATION, 'a program from before the loss');

			ok(gl.getProgramParameter(buildProgram(gl), gl.LINK_STATUS));
			gl.clearColor(0, 1, 0, 1);
			gl.clear(gl.COLOR_BUFFER_BIT);
			arrayEqual(pixel(gl), [0, 255, 0, 255]);
		});

		test('restoreContext on a live context is INVALID_OPERATION', () => {
			const { gl } = makeGL(version);
			gl.getExtension('WEBGL_lose_context').restoreContext();
			equal(gl.getError(), gl.INVALID_OPERATION);
			equal(gl.isContextLost(), false);
		});
	});
}

export function registerWebGLSpec() {
	registerCommon(1);
	registerCommon(2);
	registerCommands(1);
	registerCommands(2);
	registerExtensions(1);
	registerExtensions(2);
	registerLoseContext(1);
	registerLoseContext(2);

	suite('webgl1.only', () => {
		const RGBA8 = 0x8058;

		test('texImage2D rejects a sized internal format', () => {
			const { gl } = makeGL(1);
			gl.bindTexture(gl.TEXTURE_2D, gl.createTexture());
			gl.texImage2D(gl.TEXTURE_2D, 0, RGBA8, 1, 1, 0, gl.RGBA, gl.UNSIGNED_BYTE, new Uint8Array(4));
			equal(gl.getError(), gl.INVALID_ENUM, 'RGBA8 from a typed array');
			const source = makeCanvas(4, 4);
			source.getContext('2d');
			gl.texImage2D(gl.TEXTURE_2D, 0, RGBA8, gl.RGBA, gl.UNSIGNED_BYTE, source);
			equal(gl.getError(), gl.INVALID_ENUM, 'RGBA8 from a canvas');
			equal(gl.getError(), gl.NO_ERROR, 'getError clears the error');
		});

		test('texImage2D rejects an internal format other than format', () => {
			const { gl } = makeGL(1);
			gl.bindTexture(gl.TEXTURE_2D, gl.createTexture());
			gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGB, 1, 1, 0, gl.RGBA, gl.UNSIGNED_BYTE, new Uint8Array(4));
			equal(gl.getError(), gl.INVALID_OPERATION);
		});

		test('copyTexImage2D rejects a sized internal format', () => {
			const { gl } = makeGL(1);
			gl.bindTexture(gl.TEXTURE_2D, gl.createTexture());
			gl.copyTexImage2D(gl.TEXTURE_2D, 0, RGBA8, 0, 0, 1, 1, 0);
			equal(gl.getError(), gl.INVALID_ENUM);
		});
	});

	suite('webgl2.only', () => {
		function coloured(gl: any, target: number, color: number[], samples = 0) {
			const framebuffer = gl.createFramebuffer();
			gl.bindFramebuffer(gl.FRAMEBUFFER, framebuffer);
			gl.bindRenderbuffer(gl.RENDERBUFFER, gl.createRenderbuffer());
			gl.renderbufferStorageMultisample(gl.RENDERBUFFER, samples, gl.RGBA8, 64, 64);
			gl.framebufferRenderbuffer(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.RENDERBUFFER, gl.getParameter(gl.RENDERBUFFER_BINDING));
			gl.clearColor(...color);
			gl.clear(gl.COLOR_BUFFER_BIT);
			gl.bindFramebuffer(gl.FRAMEBUFFER, null);
			gl.bindFramebuffer(target, framebuffer);
			return framebuffer;
		}

		function pixel(gl: any): number[] {
			const px = new Uint8Array(4);
			gl.readPixels(32, 32, 1, 1, gl.RGBA, gl.UNSIGNED_BYTE, px);
			return Array.from(px);
		}

		test('getIndexedParameter gives the buffer range', () => {
			const { gl } = makeGL(2);
			equal(gl.getIndexedParameter(gl.UNIFORM_BUFFER_BINDING, 1), null, 'unbound');
			const buffer = gl.createBuffer();
			gl.bindBuffer(gl.UNIFORM_BUFFER, buffer);
			gl.bufferData(gl.UNIFORM_BUFFER, new Float32Array(1024).fill(7), gl.STATIC_DRAW);
			gl.bindBufferRange(gl.UNIFORM_BUFFER, 1, buffer, 1024, 256);
			equal(gl.getIndexedParameter(gl.UNIFORM_BUFFER_START, 1), 1024, 'start');
			equal(gl.getIndexedParameter(gl.UNIFORM_BUFFER_SIZE, 1), 256, 'size');
			gl.bindBuffer(gl.COPY_READ_BUFFER, gl.getIndexedParameter(gl.UNIFORM_BUFFER_BINDING, 1));
			const data = new Float32Array(1);
			gl.getBufferSubData(gl.COPY_READ_BUFFER, 1024, data);
			equal(data[0], 7, 'contents');
			equal(gl.getError(), gl.NO_ERROR);
		});

		test('a multisampled framebuffer resolves to the canvas', () => {
			const { gl } = makeGL(2, { antialias: false });
			coloured(gl, gl.READ_FRAMEBUFFER, [0, 1, 0, 1], 4);
			gl.bindFramebuffer(gl.DRAW_FRAMEBUFFER, null);
			gl.blitFramebuffer(0, 0, 64, 64, 0, 0, 64, 64, gl.COLOR_BUFFER_BIT, gl.NEAREST);
			equal(gl.getError(), gl.NO_ERROR);
			gl.bindFramebuffer(gl.READ_FRAMEBUFFER, null);
			arrayEqual(pixel(gl), [0, 255, 0, 255]);
		});

		test('binding null for reading keeps the framebuffer drawn to', () => {
			const { gl } = makeGL(2, { antialias: false });
			gl.clearColor(1, 0, 0, 1);
			gl.clear(gl.COLOR_BUFFER_BIT);
			coloured(gl, gl.DRAW_FRAMEBUFFER, [0, 0, 0, 1]);
			gl.bindFramebuffer(gl.READ_FRAMEBUFFER, null);
			gl.clearColor(0, 0, 1, 1);
			gl.clear(gl.COLOR_BUFFER_BIT);
			arrayEqual(pixel(gl), [255, 0, 0, 255], 'canvas');
			equal(gl.getError(), gl.NO_ERROR);
		});

		test('the canvas is drawn to once the framebuffer bound is deleted', () => {
			const { gl } = makeGL(2, { antialias: false });
			gl.deleteFramebuffer(coloured(gl, gl.FRAMEBUFFER, [0, 0, 0, 1]));
			gl.clearColor(1, 1, 0, 1);
			gl.clear(gl.COLOR_BUFFER_BIT);
			arrayEqual(pixel(gl), [255, 255, 0, 255]);
			equal(gl.getError(), gl.NO_ERROR);
		});

		test("the canvas's buffers go by BACK, COLOR, DEPTH and STENCIL", () => {
			const { gl } = makeGL(2, { antialias: false, depth: true, stencil: true });
			gl.drawBuffers([gl.NONE]);
			gl.drawBuffers([gl.BACK]);
			gl.readBuffer(gl.BACK);
			equal(gl.getError(), gl.NO_ERROR, 'drawBuffers and readBuffer');
			gl.clearColor(0, 1, 1, 1);
			gl.clear(gl.COLOR_BUFFER_BIT);
			arrayEqual(pixel(gl), [0, 255, 255, 255]);
			equal(gl.getFramebufferAttachmentParameter(gl.FRAMEBUFFER, gl.BACK, gl.FRAMEBUFFER_ATTACHMENT_RED_SIZE), 8, 'red bits');
			gl.invalidateFramebuffer(gl.FRAMEBUFFER, [gl.DEPTH, gl.STENCIL]);
			gl.invalidateSubFramebuffer(gl.FRAMEBUFFER, [gl.COLOR], 0, 0, 8, 8);
			equal(gl.getError(), gl.NO_ERROR, 'invalidate');
		});

		test('the WebGL2 setters ignore a null location; delete and is accept null', () => {
			const { gl } = makeGL(2);
			gl.useProgram(buildProgram(gl));
			gl.uniform1ui(null, 1);
			gl.uniform4uiv(null, [1, 2, 3, 4]);
			gl.uniformMatrix2x3fv(null, false, new Float32Array(6));
			for (const name of ['Query', 'Sampler', 'Sync', 'TransformFeedback', 'VertexArray']) {
				gl[`delete${name}`](null);
				equal(gl[`is${name}`](null), false, `is${name}(null)`);
			}
			equal(gl.getError(), gl.NO_ERROR);
		});

		test('texImage2D takes a sized internal format', () => {
			const { gl } = makeGL(2);
			gl.bindTexture(gl.TEXTURE_2D, gl.createTexture());
			gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA8, 1, 1, 0, gl.RGBA, gl.UNSIGNED_BYTE, new Uint8Array(4));
			equal(gl.getError(), gl.NO_ERROR);
		});

		test('uniform*v honours srcOffset and srcLength', () => {
			const { gl } = makeGL(2);
			const program = buildProgram(gl);
			gl.useProgram(program);
			const color = gl.getUniformLocation(program, 'uColor');
			gl.uniform4fv(color, new Float32Array([9, 9, 0.1, 0.2, 0.3, 0.4, 9]), 2, 4);
			arrayEqual(
				Array.from(gl.getUniform(program, color) as Float32Array).map((v) => Math.round(v * 10)),
				[1, 2, 3, 4],
				'with an offset',
			);
			gl.uniform4fv(color, new Float32Array([0.5, 0.6, 0.7, 0.8]));
			arrayEqual(
				Array.from(gl.getUniform(program, color) as Float32Array).map((v) => Math.round(v * 10)),
				[5, 6, 7, 8],
				'without an offset',
			);
			gl.uniform4fv(color, new Float32Array([9, 0.1, 0.2, 0.3, 0.4]), 1);
			arrayEqual(
				Array.from(gl.getUniform(program, color) as Float32Array).map((v) => Math.round(v * 10)),
				[1, 2, 3, 4],
				'offset to the end',
			);
			equal(gl.getError(), gl.NO_ERROR);
		});

		test('bufferData honours srcOffset and length', () => {
			const { gl } = makeGL(2);
			gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer());
			gl.bufferData(gl.ARRAY_BUFFER, new Uint8Array(8), gl.STATIC_DRAW, 2, 4);
			equal(gl.getBufferParameter(gl.ARRAY_BUFFER, gl.BUFFER_SIZE), 4, 'with a length');
			gl.bufferData(gl.ARRAY_BUFFER, new Float32Array(8), gl.STATIC_DRAW, 3);
			equal(gl.getBufferParameter(gl.ARRAY_BUFFER, gl.BUFFER_SIZE), 20, 'offset to the end, in elements');
			gl.bufferData(gl.ARRAY_BUFFER, new Float32Array(8), gl.STATIC_DRAW);
			equal(gl.getBufferParameter(gl.ARRAY_BUFFER, gl.BUFFER_SIZE), 32, 'without an offset');
			equal(gl.getError(), gl.NO_ERROR);
		});

		test('texImage2D and readPixels honour their offsets', () => {
			const { gl } = makeGL(2);
			gl.bindTexture(gl.TEXTURE_2D, gl.createTexture());
			gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA8, 1, 1, 0, gl.RGBA, gl.UNSIGNED_BYTE, new Uint8Array([0, 0, 0, 0, 10, 20, 30, 40]), 4);
			const fb = gl.createFramebuffer();
			gl.bindFramebuffer(gl.FRAMEBUFFER, fb);
			gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, gl.getParameter(gl.TEXTURE_BINDING_2D), 0);
			const out = new Uint8Array(8);
			gl.readPixels(0, 0, 1, 1, gl.RGBA, gl.UNSIGNED_BYTE, out, 4);
			arrayEqual(out, [0, 0, 0, 0, 10, 20, 30, 40]);
			equal(gl.getError(), gl.NO_ERROR);
		});

		test('getUniform returns every element of each uniform type', () => {
			const { gl } = makeGL(2);
			const vs = `#version 300 es
in vec2 aPos;
uniform mat2 uM2;
uniform mat3 uM3;
uniform mat4 uM4;
uniform mat2x3 uM23;
uniform uint uU;
uniform uvec3 uUV;
uniform bvec2 uB;
void main() {
	float k = uM2[0][0] + uM3[0][0] + uM4[0][0] + uM23[0][0] + float(uU) + float(uUV.x) + (uB.y ? 1.0 : 0.0);
	gl_Position = vec4(aPos * k, 0.0, 1.0);
}`;
			const fs = `#version 300 es\nprecision mediump float;\nout vec4 fragColor;\nvoid main() { fragColor = vec4(1.0); }`;
			const program = buildProgram(gl, vs, fs);
			gl.useProgram(program);
			const seq = (n: number) => Float32Array.from({ length: n }, (_, i) => i + 1);
			const loc = (name: string) => gl.getUniformLocation(program, name);
			gl.uniformMatrix2fv(loc('uM2'), false, seq(4));
			gl.uniformMatrix3fv(loc('uM3'), false, seq(9));
			gl.uniformMatrix4fv(loc('uM4'), false, seq(16));
			gl.uniformMatrix2x3fv(loc('uM23'), false, seq(6));
			gl.uniform1ui(loc('uU'), 7);
			gl.uniform3ui(loc('uUV'), 1, 2, 3);
			gl.uniform2i(loc('uB'), 1, 1);
			arrayEqual(gl.getUniform(program, loc('uM2')), seq(4), 'mat2');
			arrayEqual(gl.getUniform(program, loc('uM3')), seq(9), 'mat3');
			arrayEqual(gl.getUniform(program, loc('uM4')), seq(16), 'mat4');
			arrayEqual(gl.getUniform(program, loc('uM23')), seq(6), 'mat2x3');
			equal(gl.getUniform(program, loc('uU')), 7, 'uint');
			const uv = gl.getUniform(program, loc('uUV'));
			ok(uv instanceof Uint32Array, 'uvec3 is a Uint32Array');
			arrayEqual(uv, [1, 2, 3], 'uvec3');
			const b = gl.getUniform(program, loc('uB'));
			equal(b.length, 2, 'bvec2 length');
			ok(b[0] === true && b[1] === true, `bvec2 is ${JSON.stringify(b)}`);
			equal(gl.getError(), gl.NO_ERROR);
		});

		test('getUniform reads a uniform whose location is not its index, and array elements', () => {
			const { gl } = makeGL(2);
			const vs = `#version 300 es
in vec2 aPos;
uniform float uScale[3];
uniform vec2 uOffset;
void main() { gl_Position = vec4(aPos * uScale[0] * uScale[1] * uScale[2] + uOffset, 0.0, 1.0); }`;
			const fs = `#version 300 es\nprecision mediump float;\nuniform vec4 uColor;\nout vec4 fragColor;\nvoid main() { fragColor = uColor; }`;
			const program = buildProgram(gl, vs, fs);
			gl.useProgram(program);
			gl.uniform1fv(gl.getUniformLocation(program, 'uScale'), [2, 3, 4]);
			gl.uniform2f(gl.getUniformLocation(program, 'uOffset'), 0.25, 0.5);
			gl.uniform4f(gl.getUniformLocation(program, 'uColor'), 0.1, 0.2, 0.3, 0.4);
			equal(gl.getUniform(program, gl.getUniformLocation(program, 'uScale[2]')), 4, 'uScale[2]');
			equal(gl.getUniform(program, gl.getUniformLocation(program, 'uScale[1]')), 3, 'uScale[1]');
			arrayEqual(gl.getUniform(program, gl.getUniformLocation(program, 'uOffset')), [0.25, 0.5], 'uOffset');
			const color = gl.getUniform(program, gl.getUniformLocation(program, 'uColor'));
			arrayEqual(
				Array.from(color as Float32Array).map((v) => Math.round(v * 10)),
				[1, 2, 3, 4],
				'uColor',
			);
		});

		test('getBufferSubData reads back, honouring dstOffset and length', () => {
			const { gl } = makeGL(2);
			gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer());
			gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([1, 2, 3, 4]), gl.STATIC_DRAW);
			const all = new Float32Array(4);
			gl.getBufferSubData(gl.ARRAY_BUFFER, 0, all);
			arrayEqual(all, [1, 2, 3, 4], 'whole buffer');
			const part = new Float32Array([9, 9, 9, 9]);
			gl.getBufferSubData(gl.ARRAY_BUFFER, 4, part, 1, 2);
			arrayEqual(part, [9, 2, 3, 9], 'srcByteOffset 4, dstOffset 1, length 2');
			const backing = new Float32Array([9, 9, 9, 9, 9, 9]);
			gl.getBufferSubData(gl.ARRAY_BUFFER, 8, backing.subarray(2, 4));
			arrayEqual(backing, [9, 9, 3, 4, 9, 9], 'into a view that does not start at byte 0');
			equal(gl.getError(), gl.NO_ERROR);
			gl.getBufferSubData(gl.ARRAY_BUFFER, 0, new Float32Array(2), 1, 2);
			equal(gl.getError(), gl.INVALID_VALUE, 'dstOffset + length past the end');
		});

		test('uniformMatrix*fv honours srcOffset', () => {
			const { gl } = makeGL(2);
			const program = buildProgram(gl, `#version 300 es\nin vec2 aPos;\nuniform mat2 uM;\nvoid main() { gl_Position = vec4(uM * aPos, 0.0, 1.0); }`, `#version 300 es\nprecision mediump float;\nout vec4 fragColor;\nvoid main() { fragColor = vec4(1.0); }`);
			gl.useProgram(program);
			const m = gl.getUniformLocation(program, 'uM');
			gl.uniformMatrix2fv(m, false, new Float32Array([9, 1, 2, 3, 4]), 1);
			arrayEqual(Array.from(gl.getUniform(program, m) as Float32Array), [1, 2, 3, 4]);
			equal(gl.getError(), gl.NO_ERROR);
		});

		test('bufferSubData honours srcOffset and length', () => {
			const { gl } = makeGL(2);
			gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer());
			gl.bufferData(gl.ARRAY_BUFFER, new Uint8Array([0, 1, 2, 3, 4, 5, 6, 7]), gl.STATIC_DRAW, 2, 4);
			gl.bufferSubData(gl.ARRAY_BUFFER, 1, new Uint8Array([10, 11, 12, 13]), 2, 2);
			const out = new Uint8Array(4);
			gl.getBufferSubData(gl.ARRAY_BUFFER, 0, out);
			arrayEqual(out, [2, 12, 13, 5]);
			gl.bufferSubData(gl.ARRAY_BUFFER, 0, new Uint8Array([20]));
			gl.getBufferSubData(gl.ARRAY_BUFFER, 0, out);
			arrayEqual(out, [20, 12, 13, 5], 'without an offset');
			equal(gl.getError(), gl.NO_ERROR);
		});

		test('program queries follow a relink', () => {
			const { gl } = makeGL(2);
			const vs = (extra: string) => `#version 300 es\nin vec2 aPos;\nin vec4 aColor;\n${extra}\nout vec4 vColor;\nvoid main() { vColor = aColor; gl_Position = vec4(aPos, 0.0, 1.0); }`;
			const fs = `#version 300 es\nprecision mediump float;\nin vec4 vColor;\nuniform vec4 uTint;\nout vec4 fragColor;\nvoid main() { fragColor = vColor * uTint; }`;
			const program = gl.createProgram();
			const vertex = gl.createShader(gl.VERTEX_SHADER);
			gl.shaderSource(vertex, vs(''));
			gl.compileShader(vertex);
			const fragment = gl.createShader(gl.FRAGMENT_SHADER);
			gl.shaderSource(fragment, fs);
			gl.compileShader(fragment);
			gl.attachShader(program, vertex);
			gl.attachShader(program, fragment);
			gl.linkProgram(program);
			equal(gl.getProgramParameter(program, gl.ACTIVE_ATTRIBUTES), 2, 'ACTIVE_ATTRIBUTES');
			gl.bindAttribLocation(program, 5, 'aColor');
			gl.linkProgram(program);
			equal(gl.getAttribLocation(program, 'aColor'), 5, 'bindAttribLocation takes effect at the relink');

			gl.shaderSource(vertex, vs('uniform float uScale[4];').replace('vec4(aPos, 0.0, 1.0)', 'vec4(aPos * (uScale[0] + uScale[3]), 0.0, 1.0)'));
			gl.compileShader(vertex);
			gl.linkProgram(program);
			equal(gl.getProgramParameter(program, gl.LINK_STATUS), true, 'LINK_STATUS');
			const names = Array.from({ length: gl.getProgramParameter(program, gl.ACTIVE_UNIFORMS) }, (_, i) => gl.getActiveUniform(program, i).name).sort();
			equal(names.join(','), 'uScale[0],uTint', 'active uniforms after the relink');
			ok(gl.getUniformLocation(program, 'uScale'), 'uScale');
			ok(gl.getUniformLocation(program, 'uScale[3]'), 'uScale[3]');
			equal(gl.getUniformLocation(program, 'uScale[4]'), null, 'past the end of the array');
			equal(gl.getUniformLocation(program, 'nope'), null, 'an unknown name');
			equal(gl.getAttribLocation(program, 'nope'), -1, 'an unknown attribute');
			gl.useProgram(program);
			gl.uniform1fv(gl.getUniformLocation(program, 'uScale'), [1, 2, 3, 4]);
			equal(gl.getUniform(program, gl.getUniformLocation(program, 'uScale[3]')), 4, 'uScale[3] reads back');
			equal(gl.getError(), gl.NO_ERROR);
		});

		test('program queries on a program that is not linked', () => {
			const { gl } = makeGL(2);
			const program = gl.createProgram();
			equal(gl.getProgramParameter(program, gl.LINK_STATUS), false, 'LINK_STATUS');
			equal(gl.getProgramParameter(program, gl.ACTIVE_UNIFORMS), 0, 'ACTIVE_UNIFORMS');
			gl.getError();
			equal(gl.getUniformLocation(program, 'uTint'), null, 'getUniformLocation');
			equal(gl.getError(), gl.INVALID_OPERATION, 'getUniformLocation raises INVALID_OPERATION');
			const linked = buildProgram(gl);
			ok(gl.getUniformLocation(linked, 'uColor'), 'a linked program in the same context');
			gl.deleteProgram(linked);
			equal(gl.isProgram(linked), false, 'deleted');
		});

		test('the read and draw framebuffer bindings are separate', () => {
			const { gl } = makeGL(2);
			const read = gl.createFramebuffer();
			const draw = gl.createFramebuffer();
			gl.bindFramebuffer(gl.READ_FRAMEBUFFER, read);
			gl.bindFramebuffer(gl.DRAW_FRAMEBUFFER, draw);
			equal(gl.getParameter(gl.READ_FRAMEBUFFER_BINDING), read);
			equal(gl.getParameter(gl.DRAW_FRAMEBUFFER_BINDING), draw);
			gl.bindFramebuffer(gl.FRAMEBUFFER, null);
			equal(gl.getParameter(gl.READ_FRAMEBUFFER_BINDING), null, 'FRAMEBUFFER sets both');
			equal(gl.getParameter(gl.DRAW_FRAMEBUFFER_BINDING), null, 'FRAMEBUFFER sets both');
		});

		test('the element array buffer belongs to the vertex array', () => {
			const { gl } = makeGL(2);
			const outside = gl.createBuffer();
			gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, outside);
			const vao = gl.createVertexArray();
			gl.bindVertexArray(vao);
			equal(gl.getParameter(gl.ELEMENT_ARRAY_BUFFER_BINDING), null, 'a new vertex array has none');
			const inside = gl.createBuffer();
			gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, inside);
			gl.bindVertexArray(null);
			equal(gl.getParameter(gl.ELEMENT_ARRAY_BUFFER_BINDING), outside, 'the default vertex array kept its own');
			gl.bindVertexArray(vao);
			equal(gl.getParameter(gl.ELEMENT_ARRAY_BUFFER_BINDING), inside, 'back on the vertex array');
			gl.deleteVertexArray(vao);
			equal(gl.getParameter(gl.ELEMENT_ARRAY_BUFFER_BINDING), outside, 'deleting the bound vertex array reverts to the default');
		});

		test('WebGL2 reports a WebGL 2.0 version string', () => {
			const { gl } = makeGL(2);
			const version = gl.getParameter(gl.VERSION) as string;
			ok(version.indexOf('WebGL 2') === 0, `expected a WebGL 2 version string, got ${version}`);
		});

		test('getQueryParameter: availability is a boolean, the result a number', async () => {
			const { gl } = makeGL(2);
			const query = gl.createQuery();
			gl.beginQuery(gl.ANY_SAMPLES_PASSED, query);
			gl.endQuery(gl.ANY_SAMPLES_PASSED);
			gl.finish();
			let available = gl.getQueryParameter(query, gl.QUERY_RESULT_AVAILABLE);
			equal(typeof available, 'boolean', `QUERY_RESULT_AVAILABLE is ${available}`);
			for (let i = 0; !available && i < 60; i++) {
				await new Promise((resolve) => setTimeout(resolve, 16));
				available = gl.getQueryParameter(query, gl.QUERY_RESULT_AVAILABLE);
			}
			equal(available, true, 'available');
			// Nothing was drawn: 0, not null.
			equal(gl.getQueryParameter(query, gl.QUERY_RESULT), 0, 'QUERY_RESULT');
			gl.deleteQuery(query);
			equal(gl.getError(), gl.NO_ERROR);
		});

		test('vertex array objects', () => {
			const { gl } = makeGL(2);
			const vao = gl.createVertexArray();
			ok(vao, 'createVertexArray returned nothing');
			gl.bindVertexArray(vao);
			equal(gl.isVertexArray(vao), true, 'after bind');
			gl.bindVertexArray(null);
			gl.deleteVertexArray(vao);
			equal(gl.isVertexArray(vao), false, 'after delete');
		});

		test('uniform buffer objects report their limits', () => {
			const { gl } = makeGL(2);
			const max = gl.getParameter(gl.MAX_UNIFORM_BUFFER_BINDINGS);
			equal(typeof max, 'number', 'MAX_UNIFORM_BUFFER_BINDINGS');
			ok(max > 0, `MAX_UNIFORM_BUFFER_BINDINGS is ${max}`);
		});

		test('drawArraysInstanced draws without error', () => {
			const { gl } = makeGL(2);
			gl.viewport(0, 0, 64, 64);
			gl.clearColor(0, 0, 0, 1);
			gl.clear(gl.COLOR_BUFFER_BIT);
			const program = buildProgram(gl, `#version 300 es\nin vec2 aPos;\nvoid main() { gl_Position = vec4(aPos, 0.0, 1.0); }`, `#version 300 es\nprecision mediump float;\nuniform vec4 uColor;\nout vec4 fragColor;\nvoid main() { fragColor = uColor; }`);
			gl.useProgram(program);
			const buffer = gl.createBuffer();
			gl.bindBuffer(gl.ARRAY_BUFFER, buffer);
			gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 1, -1, -1, 1, 1, 1]), gl.STATIC_DRAW);
			const pos = gl.getAttribLocation(program, 'aPos');
			gl.enableVertexAttribArray(pos);
			gl.vertexAttribPointer(pos, 2, gl.FLOAT, false, 0, 0);
			gl.uniform4f(gl.getUniformLocation(program, 'uColor'), 1, 0, 1, 1);
			gl.drawArraysInstanced(gl.TRIANGLE_STRIP, 0, 4, 1);
			equal(gl.getError(), gl.NO_ERROR, 'drawArraysInstanced raised an error');
			const pixels = new Uint8Array(4);
			gl.readPixels(32, 32, 1, 1, gl.RGBA, gl.UNSIGNED_BYTE, pixels);
			arrayEqual(pixels, [255, 0, 255, 255]);
		});

		test('getFragDataLocation resolves an output', () => {
			const { gl } = makeGL(2);
			const program = buildProgram(gl, `#version 300 es\nin vec2 aPos;\nvoid main() { gl_Position = vec4(aPos, 0.0, 1.0); }`, `#version 300 es\nprecision mediump float;\nout vec4 fragColor;\nvoid main() { fragColor = vec4(1.0); }`);
			equal(gl.getFragDataLocation(program, 'fragColor'), 0, 'fragColor should be output 0');
			equal(gl.getFragDataLocation(program, 'nope'), -1, 'an unknown output must be -1');
		});

		test('texStorage2D allocates immutable storage', () => {
			const { gl } = makeGL(2);
			const texture = gl.createTexture();
			gl.bindTexture(gl.TEXTURE_2D, texture);
			gl.getError();
			gl.texStorage2D(gl.TEXTURE_2D, 1, gl.RGBA8, 16, 16);
			equal(gl.getError(), gl.NO_ERROR, 'texStorage2D raised an error');
		});

		const sampleLayer = (gl: any, layer: number) => {
			const program = buildProgram(gl, `#version 300 es\nin vec2 aPos;\nvoid main() { gl_Position = vec4(aPos, 0.0, 1.0); }`, `#version 300 es\nprecision mediump float;\nprecision mediump sampler2DArray;\nuniform sampler2DArray uTexture;\nuniform float uLayer;\nout vec4 fragColor;\nvoid main() { fragColor = texture(uTexture, vec3(0.5, 0.5, uLayer)); }`);
			gl.useProgram(program);
			gl.viewport(0, 0, 64, 64);
			gl.texParameteri(gl.TEXTURE_2D_ARRAY, gl.TEXTURE_MIN_FILTER, gl.NEAREST);
			gl.texParameteri(gl.TEXTURE_2D_ARRAY, gl.TEXTURE_MAG_FILTER, gl.NEAREST);
			gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer());
			gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 1, -1, -1, 1, 1, 1]), gl.STATIC_DRAW);
			const pos = gl.getAttribLocation(program, 'aPos');
			gl.enableVertexAttribArray(pos);
			gl.vertexAttribPointer(pos, 2, gl.FLOAT, false, 0, 0);
			gl.uniform1f(gl.getUniformLocation(program, 'uLayer'), layer);
			gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4);
			const pixels = new Uint8Array(4);
			gl.readPixels(32, 32, 1, 1, gl.RGBA, gl.UNSIGNED_BYTE, pixels);
			return Array.from(pixels);
		};

		const near = (actual: number[], expected: number[], message: string) => ok(actual.every((value, index) => Math.abs(value - expected[index]) <= 4), `${message}: ${actual}`);

		const RGBA8_ETC2 = 0x9278;
		const alpha = [0xff, 0x10, 0x92, 0x49, 0x24, 0x92, 0x49, 0x24];
		const red = [...alpha, 0xff, 0, 0, 0, 0, 0, 0, 0];
		const green = [...alpha, 0, 0xff, 0, 0, 0, 0, 0, 0];

		test('compressedTexImage3D uploads each layer', () => {
			const { gl } = makeGL(2);
			gl.bindTexture(gl.TEXTURE_2D_ARRAY, gl.createTexture());
			gl.compressedTexImage3D(gl.TEXTURE_2D_ARRAY, 0, RGBA8_ETC2, 4, 4, 2, 0, new Uint8Array([...red, ...green]));
			equal(gl.getError(), gl.NO_ERROR);
			near(sampleLayer(gl, 0), [255, 0, 0, 255], 'layer 0');
			near(sampleLayer(gl, 1), [0, 255, 0, 255], 'layer 1');
		});

		test('compressedTexSubImage3D honours srcOffset and srcLengthOverride', () => {
			const { gl } = makeGL(2);
			gl.bindTexture(gl.TEXTURE_2D_ARRAY, gl.createTexture());
			gl.texStorage3D(gl.TEXTURE_2D_ARRAY, 1, RGBA8_ETC2, 4, 4, 2);
			const data = new Uint8Array([...red, ...green, ...red]);
			gl.compressedTexSubImage3D(gl.TEXTURE_2D_ARRAY, 0, 0, 0, 0, 4, 4, 1, RGBA8_ETC2, data, 16, 16);
			gl.compressedTexSubImage3D(gl.TEXTURE_2D_ARRAY, 0, 0, 0, 1, 4, 4, 1, RGBA8_ETC2, new Uint32Array(data.buffer), 8);
			equal(gl.getError(), gl.NO_ERROR);
			near(sampleLayer(gl, 0), [0, 255, 0, 255], 'layer 0');
			near(sampleLayer(gl, 1), [255, 0, 0, 255], 'layer 1');
		});

		test('compressed 3D uploads reject a range past the end of the data', () => {
			const { gl } = makeGL(2);
			gl.bindTexture(gl.TEXTURE_2D_ARRAY, gl.createTexture());
			gl.compressedTexImage3D(gl.TEXTURE_2D_ARRAY, 0, RGBA8_ETC2, 4, 4, 1, 0, new Uint8Array(red), 8, 16);
			equal(gl.getError(), gl.INVALID_VALUE, 'offset and length');
			gl.compressedTexImage3D(gl.TEXTURE_2D_ARRAY, 0, RGBA8_ETC2, 4, 4, 1, 0, new Uint8Array(red), 17);
			equal(gl.getError(), gl.INVALID_VALUE, 'offset');
		});

		test('texImage3D and texSubImage3D count srcOffset in elements', () => {
			const { gl } = makeGL(2);
			gl.bindTexture(gl.TEXTURE_2D_ARRAY, gl.createTexture());
			const texel = (r: number, g: number, b: number) => new Uint8Array([r, g, b, 255]);
			const bytes = new Uint8Array([...texel(255, 0, 0), ...texel(0, 255, 0), ...texel(0, 0, 255)]);
			gl.texImage3D(gl.TEXTURE_2D_ARRAY, 0, gl.RGBA8, 1, 1, 2, 0, gl.RGBA, gl.UNSIGNED_BYTE, bytes, 4);
			equal(gl.getError(), gl.NO_ERROR, 'texImage3D');
			near(sampleLayer(gl, 0), [0, 255, 0, 255], 'layer 0');
			near(sampleLayer(gl, 1), [0, 0, 255, 255], 'layer 1');
			gl.texSubImage3D(gl.TEXTURE_2D_ARRAY, 0, 0, 0, 1, 1, 1, 1, gl.RGBA, gl.UNSIGNED_BYTE, bytes, 4);
			equal(gl.getError(), gl.NO_ERROR, 'texSubImage3D');
			near(sampleLayer(gl, 1), [0, 255, 0, 255], 'layer 1 after texSubImage3D');
		});
	});
}
