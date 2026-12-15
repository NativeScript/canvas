// WebGL constants are WebIDL constants: read-only, enumerable data properties on the class and its
// prototype, so reading one never calls into native.
import assert from 'node:assert/strict';
import test from 'node:test';

import { CanvasModule } from './addon.mjs';

function assertConstant(target, name, value) {
	const descriptor = Object.getOwnPropertyDescriptor(target, name);
	assert.ok(descriptor, `${name} missing`);
	assert.deepEqual(descriptor, { value, writable: false, enumerable: true, configurable: false }, name);
}

test('context constants are data properties on the class and prototype', () => {
	const { WebGLRenderingContext, WebGL2RenderingContext } = CanvasModule;
	for (const target of [WebGLRenderingContext, WebGLRenderingContext.prototype, WebGL2RenderingContext, WebGL2RenderingContext.prototype]) {
		assertConstant(target, 'TRIANGLES', 0x0004);
		assertConstant(target, 'COLOR_BUFFER_BIT', 0x4000);
		assertConstant(target, 'TEXTURE0', 0x84c0);
		assertConstant(target, 'UNPACK_FLIP_Y_WEBGL', 0x9240);
	}
	for (const target of [WebGL2RenderingContext, WebGL2RenderingContext.prototype]) {
		assertConstant(target, 'READ_BUFFER', 0x0c02);
		assertConstant(target, 'INVALID_INDEX', 0xffffffff);
		assertConstant(target, 'TIMEOUT_IGNORED', -1);
	}
	assert.equal(WebGLRenderingContext.READ_BUFFER, undefined, 'a WebGL 2 constant on WebGL 1');
});

test('extension constants are data properties', () => {
	assertConstant(CanvasModule.EXT_texture_filter_anisotropic.prototype, 'TEXTURE_MAX_ANISOTROPY_EXT', 0x84fe);
	assertConstant(CanvasModule.OES_vertex_array_object.prototype, 'VERTEX_ARRAY_BINDING_OES', 0x85b5);
	assertConstant(CanvasModule.WEBGL_compressed_texture_astc.prototype, 'COMPRESSED_RGBA_ASTC_4x4_KHR', 0x93b0);
	const drawBuffers = CanvasModule.WEBGL_draw_buffers.prototype;
	assertConstant(drawBuffers, 'MAX_DRAW_BUFFERS_EXT', 0x8824);
	assertConstant(drawBuffers, 'COLOR_ATTACHMENT0_EXT', 0x8ce0);
	assertConstant(drawBuffers, 'COLOR_ATTACHMENT15_EXT', 0x8cef);
	assertConstant(drawBuffers, 'DRAW_BUFFER15_EXT', 0x8834);
});
