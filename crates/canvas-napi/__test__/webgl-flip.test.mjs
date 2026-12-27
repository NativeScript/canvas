import assert from 'node:assert/strict';
import test from 'node:test';

import { CanvasModule } from './addon.mjs';

const WIDTH = 5;

for (const version of [1, 2]) {
	test(`webgl${version}: uploads are flipped at even and odd heights`, () => {
		const gl = version === 1 ? CanvasModule.createWebGLContext({ version: 1 }, 8, 8) : CanvasModule.createWebGL2Context({ version: 2 }, 8, 8);
		gl.pixelStorei(gl.UNPACK_FLIP_Y_WEBGL, true);
		for (const height of [1, 2, 3, 7]) {
			const pixels = new Uint8Array(WIDTH * height * 4).map((_, i) => (i % 4 === 3 ? 255 : i));
			const flipped = [];
			for (let y = height - 1; y >= 0; y--) flipped.push(...pixels.subarray(y * WIDTH * 4, (y + 1) * WIDTH * 4));
			for (const sub of [false, true]) {
				const texture = gl.createTexture();
				gl.bindTexture(gl.TEXTURE_2D, texture);
				gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, WIDTH, height, 0, gl.RGBA, gl.UNSIGNED_BYTE, sub ? null : pixels);
				if (sub) gl.texSubImage2D(gl.TEXTURE_2D, 0, 0, 0, WIDTH, height, gl.RGBA, gl.UNSIGNED_BYTE, pixels);
				gl.bindFramebuffer(gl.FRAMEBUFFER, gl.createFramebuffer());
				gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, texture, 0);
				const read = new Uint8Array(pixels.length);
				gl.readPixels(0, 0, WIDTH, height, gl.RGBA, gl.UNSIGNED_BYTE, read);
				assert.deepEqual([...read], flipped, `${height} rows${sub ? ', texSubImage2D' : ''}`);
			}
		}
		assert.equal(gl.getError(), gl.NO_ERROR);
	});
}
