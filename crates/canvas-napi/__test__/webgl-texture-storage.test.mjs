import assert from 'node:assert/strict';
import test from 'node:test';

import { CanvasModule } from './addon.mjs';

const SIZE = 32;
const LEVELS = 6;

function context() {
	const gl = CanvasModule.createWebGL2Context({ version: 2 }, SIZE, SIZE);
	assert.ok(gl);
	// Memory that is likely to be handed out again.
	for (let i = 0; i < 8; i++) {
		const texture = gl.createTexture();
		gl.bindTexture(gl.TEXTURE_2D, texture);
		gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA8, 128, 128, 0, gl.RGBA, gl.UNSIGNED_BYTE, new Uint8Array(128 * 128 * 4).fill(0xab));
		gl.deleteTexture(texture);
	}
	gl.finish();
	return gl;
}

const TARGETS = {
	TEXTURE_2D: ['sampler2D', 'ivec2(p)', 1],
	TEXTURE_CUBE_MAP: ['samplerCube', null, 6],
	TEXTURE_2D_ARRAY: ['sampler2DArray', 'ivec3(p, layer)', 4],
	TEXTURE_3D: ['sampler3D', 'ivec3(p, layer)', 4],
};
const FACES = 'vec3[6](vec3(1,0,0),vec3(-1,0,0),vec3(0,1,0),vec3(0,-1,0),vec3(0,0,1),vec3(0,0,-1))[layer]';

/** Every distinct texel of one level and layer, as [r, g, b, a] in 0..255. */
function texels(gl, target, kind, level, layer) {
	const [type, at] = TARGETS[target];
	const sampler = kind + type;
	const program = gl.createProgram();
	const attach = (stage, source) => {
		const shader = gl.createShader(stage);
		gl.shaderSource(shader, `#version 300 es\nprecision highp float;\nprecision highp int;\n${source}`);
		gl.compileShader(shader);
		assert.ok(gl.getShaderParameter(shader, gl.COMPILE_STATUS), gl.getShaderInfoLog(shader));
		gl.attachShader(program, shader);
	};
	attach(gl.VERTEX_SHADER, 'void main() { gl_Position = vec4(vec2(gl_VertexID & 1, gl_VertexID >> 1) * 4.0 - 1.0, 0.0, 1.0); }');
	attach(
		gl.FRAGMENT_SHADER,
		`uniform highp ${sampler} t; uniform int level; uniform int layer; out vec4 color;
		void main() { vec2 p = gl_FragCoord.xy; color = vec4(${at ? `texelFetch(t, ${at}, level)` : `textureLod(t, ${FACES}, float(level))`}); }`,
	);
	gl.linkProgram(program);
	gl.useProgram(program);
	gl.uniform1i(gl.getUniformLocation(program, 'level'), level);
	gl.uniform1i(gl.getUniformLocation(program, 'layer'), layer);
	gl.texParameteri(gl[target], gl.TEXTURE_MIN_FILTER, gl.getTexParameter(gl[target], gl.TEXTURE_IMMUTABLE_FORMAT) ? gl.NEAREST_MIPMAP_NEAREST : gl.NEAREST);
	gl.texParameteri(gl[target], gl.TEXTURE_MAG_FILTER, gl.NEAREST);

	const color = gl.createRenderbuffer();
	gl.bindRenderbuffer(gl.RENDERBUFFER, color);
	gl.renderbufferStorage(gl.RENDERBUFFER, gl.RGBA8, SIZE, SIZE);
	const framebuffer = gl.createFramebuffer();
	gl.bindFramebuffer(gl.FRAMEBUFFER, framebuffer);
	gl.framebufferRenderbuffer(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.RENDERBUFFER, color);
	const size = SIZE >> level;
	gl.viewport(0, 0, size, size);
	gl.drawArrays(gl.TRIANGLES, 0, 3);
	const px = new Uint8Array(size * size * 4);
	gl.readPixels(0, 0, size, size, gl.RGBA, gl.UNSIGNED_BYTE, px);
	gl.bindFramebuffer(gl.FRAMEBUFFER, null);
	return [...new Set(Array.from({ length: size * size }, (_, i) => px.subarray(i * 4, i * 4 + 4).join()))];
}

const FORMATS = {
	RGBA8: ['', '0,0,0,0'],
	SRGB8_ALPHA8: ['', '0,0,0,0'],
	RGB8: ['', '0,0,0,255'],
	RGB565: ['', '0,0,0,255'],
	R8: ['', '0,0,0,255'],
	RGB10_A2: ['', '0,0,0,0'],
	SRGB8: ['', '0,0,0,255'],
	RGBA8_SNORM: ['', '0,0,0,0'],
	RGB9_E5: ['', '0,0,0,255'],
	R11F_G11F_B10F: ['', '0,0,0,255'],
	RGBA16F: ['', '0,0,0,0'],
	RGB16F: ['', '0,0,0,255'],
	RGBA8UI: ['u', '0,0,0,0'],
	RGB32I: ['i', '0,0,0,255'],
	R32UI: ['u', '0,0,0,255'],
	DEPTH_COMPONENT16: ['', '255,0,0,255'],
	DEPTH_COMPONENT24: ['', '255,0,0,255'],
	DEPTH_COMPONENT32F: ['', '255,0,0,255'],
	DEPTH24_STENCIL8: ['', '255,0,0,255'],
	DEPTH32F_STENCIL8: ['', '255,0,0,255'],
};

for (const [format, [kind, expected]] of Object.entries(FORMATS)) {
	for (const [target, [, , layers]] of Object.entries(TARGETS)) {
		if (format.startsWith('DEPTH') && target === 'TEXTURE_3D') continue;
		test(`texStorage: ${format} ${target} starts at ${expected}`, () => {
			const gl = context();
			gl.bindTexture(gl[target], gl.createTexture());
			if (layers === 4) gl.texStorage3D(gl[target], LEVELS, gl[format], SIZE, SIZE, 4);
			else gl.texStorage2D(gl[target], LEVELS, gl[format], SIZE, SIZE);
			assert.equal(gl.getError(), 0);
			for (let level = 0; level < LEVELS; level++) {
				const count = target === 'TEXTURE_3D' ? Math.max(1, layers >> level) : layers;
				for (let layer = 0; layer < count; layer++) {
					assert.deepEqual(texels(gl, target, kind, level, layer), [expected], `level ${level} layer ${layer}`);
				}
			}
			assert.equal(gl.getError(), 0);
		});
	}
}

const COMPRESSED = {
	WEBGL_compressed_texture_s3tc: { COMPRESSED_RGBA_S3TC_DXT1_EXT: '0,0,0,255', COMPRESSED_RGBA_S3TC_DXT5_EXT: '0,0,0,0' },
	EXT_texture_compression_rgtc: { COMPRESSED_RED_RGTC1_EXT: '0,0,0,255', COMPRESSED_RED_GREEN_RGTC2_EXT: '0,0,0,255' },
	WEBGL_compressed_texture_etc: { COMPRESSED_RGB8_ETC2: '2,2,2,255', COMPRESSED_RGBA8_ETC2_EAC: '2,2,2,0' },
};
for (const [extension, formats] of Object.entries(COMPRESSED)) {
	for (const [format, expected] of Object.entries(formats)) {
		test(`texStorage: ${format} starts as zero blocks`, (t) => {
			const gl = context();
			const ext = gl.getExtension(extension);
			if (!ext) return t.skip(`no ${extension}`);
			for (const target of ['TEXTURE_2D', 'TEXTURE_CUBE_MAP', 'TEXTURE_2D_ARRAY']) {
				gl.bindTexture(gl[target], gl.createTexture());
				if (target === 'TEXTURE_2D_ARRAY') gl.texStorage3D(gl[target], LEVELS, ext[format], SIZE, SIZE, 4);
				else gl.texStorage2D(gl[target], LEVELS, ext[format], SIZE, SIZE);
				assert.equal(gl.getError(), 0);
				for (const level of [0, 3, 5]) assert.deepEqual(texels(gl, target, '', level, 0), [expected], `${target} level ${level}`);
			}
		});
	}
}

test('texImage2D and texImage3D with no data start depth at 1', () => {
	for (const [internal, format, type] of [
		['DEPTH_COMPONENT16', 'DEPTH_COMPONENT', 'UNSIGNED_SHORT'],
		['DEPTH_COMPONENT24', 'DEPTH_COMPONENT', 'UNSIGNED_INT'],
		['DEPTH_COMPONENT32F', 'DEPTH_COMPONENT', 'FLOAT'],
		['DEPTH24_STENCIL8', 'DEPTH_STENCIL', 'UNSIGNED_INT_24_8'],
		['DEPTH32F_STENCIL8', 'DEPTH_STENCIL', 'FLOAT_32_UNSIGNED_INT_24_8_REV'],
	]) {
		const gl = context();
		gl.bindTexture(gl.TEXTURE_2D, gl.createTexture());
		gl.texImage2D(gl.TEXTURE_2D, 0, gl[internal], SIZE, SIZE, 0, gl[format], gl[type], null);
		assert.deepEqual(texels(gl, 'TEXTURE_2D', '', 0, 0), ['255,0,0,255'], internal);
		gl.bindTexture(gl.TEXTURE_2D_ARRAY, gl.createTexture());
		gl.texImage3D(gl.TEXTURE_2D_ARRAY, 0, gl[internal], SIZE, SIZE, 4, 0, gl[format], gl[type], null);
		assert.deepEqual(texels(gl, 'TEXTURE_2D_ARRAY', '', 0, 3), ['255,0,0,255'], `${internal} array`);
		assert.equal(gl.getError(), 0);
	}
});

test('texStorage2D leaves the state of the context alone', () => {
	const gl = context();
	const framebuffer = gl.createFramebuffer();
	const unpack = gl.createBuffer();
	gl.bindFramebuffer(gl.FRAMEBUFFER, framebuffer);
	gl.bindBuffer(gl.PIXEL_UNPACK_BUFFER, unpack);
	gl.bufferData(gl.PIXEL_UNPACK_BUFFER, 16, gl.STATIC_DRAW);
	gl.clearColor(1, 0.5, 0.25, 1);
	gl.clearDepth(0.5);
	gl.colorMask(true, false, true, false);
	gl.depthMask(false);
	gl.scissor(1, 2, 3, 4);
	gl.enable(gl.SCISSOR_TEST);
	gl.enable(gl.RASTERIZER_DISCARD);
	gl.pixelStorei(gl.UNPACK_ALIGNMENT, 8);
	gl.pixelStorei(gl.UNPACK_ROW_LENGTH, 7);
	gl.pixelStorei(gl.UNPACK_SKIP_ROWS, 3);
	const read = () => {
		const state = ['COLOR_CLEAR_VALUE', 'DEPTH_CLEAR_VALUE', 'COLOR_WRITEMASK', 'DEPTH_WRITEMASK', 'SCISSOR_BOX', 'UNPACK_ALIGNMENT', 'UNPACK_ROW_LENGTH', 'UNPACK_SKIP_ROWS'].map((name) => [name, String(gl.getParameter(gl[name]))]);
		return [...state, gl.isEnabled(gl.SCISSOR_TEST), gl.isEnabled(gl.RASTERIZER_DISCARD), gl.getParameter(gl.DRAW_FRAMEBUFFER_BINDING) === framebuffer, gl.getParameter(gl.PIXEL_UNPACK_BUFFER_BINDING) === unpack];
	};
	const before = read();
	const formats = ['RGBA8', 'SRGB8', 'DEPTH_COMPONENT24'];
	const textures = formats.map((format) => {
		const texture = gl.createTexture();
		gl.bindTexture(gl.TEXTURE_2D, texture);
		gl.texStorage2D(gl.TEXTURE_2D, LEVELS, gl[format], SIZE, SIZE);
		assert.equal(gl.getError(), 0, format);
		assert.deepEqual(read(), before, format);
		return texture;
	});
	gl.disable(gl.SCISSOR_TEST);
	gl.disable(gl.RASTERIZER_DISCARD);
	gl.colorMask(true, true, true, true);
	formats.forEach((format, i) => {
		gl.bindTexture(gl.TEXTURE_2D, textures[i]);
		assert.deepEqual(texels(gl, 'TEXTURE_2D', '', 0, 0), [FORMATS[format][1]], format);
	});
});

test('a refused texStorage2D raises its error and keeps the contents', () => {
	const gl = context();
	gl.bindTexture(gl.TEXTURE_2D, gl.createTexture());
	gl.texStorage2D(gl.TEXTURE_2D, LEVELS, gl.RGBA8, SIZE, SIZE);
	gl.texSubImage2D(gl.TEXTURE_2D, 0, 0, 0, SIZE, SIZE, gl.RGBA, gl.UNSIGNED_BYTE, new Uint8Array(SIZE * SIZE * 4).fill(9));
	gl.texStorage2D(gl.TEXTURE_2D, LEVELS, gl.RGBA8, SIZE, SIZE);
	assert.equal(gl.getError(), gl.INVALID_OPERATION);
	assert.deepEqual(texels(gl, 'TEXTURE_2D', '', 0, 0), ['9,9,9,9']);
	gl.bindTexture(gl.TEXTURE_2D, gl.createTexture());
	gl.texStorage2D(gl.TEXTURE_2D, 0, gl.RGBA8, SIZE, SIZE);
	assert.equal(gl.getError(), gl.INVALID_VALUE);
	assert.equal(gl.getError(), 0);
});
