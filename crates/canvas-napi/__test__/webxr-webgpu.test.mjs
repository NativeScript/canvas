// WebGPU layers of an emulated headset.
import test from 'node:test';
import assert from 'node:assert/strict';
import { CanvasModule, backend, webxr } from './webxr-package.mjs';
import { clear, copyPixels, requestXRDevice, TextureUsage } from './webxr-gpu.mjs';

const { xr, XRGPUBinding, XRWebGLLayer } = webxr;
const device = await requestXRDevice();
const skip = !device;

async function withSession(features, run) {
	backend.setEmulated(true);
	const session = await xr.requestSession('immersive-vr', { requiredFeatures: features });
	try {
		await run(session);
	} finally {
		await session.end();
		backend.setEmulated(false);
	}
}

function nextFrame(session, draw) {
	return new Promise((resolve, reject) => {
		const timer = setTimeout(() => reject(new Error('Timed out waiting for a frame')), 5000);
		session.requestAnimationFrame((_time, frame) => {
			clearTimeout(timer);
			try {
				resolve(draw(frame));
			} catch (error) {
				reject(error);
			}
		});
	});
}

const named = (name) => (error) => error.name === name;

test('draws each eye into its layer of a texture that lasts a frame', { skip }, async () => {
	await withSession(['webgpu'], async (session) => {
		assert.ok(session.enabledFeatures.includes('webgpu'));
		const space = await session.requestReferenceSpace('local');
		const binding = new XRGPUBinding(session, device);
		const layer = binding.createProjectionLayer({ colorFormat: 'rgba8unorm', depthStencilFormat: 'depth24plus', textureUsage: TextureUsage.RENDER_ATTACHMENT | TextureUsage.COPY_SRC });
		assert.deepEqual([layer.textureWidth, layer.textureHeight, layer.textureArrayLength], [1024, 1024, 2]);
		session.updateRenderState({ layers: [layer], depthNear: 0.5, depthFar: 100 });

		const textures = [];
		for (let i = 0; i < 3; i++) {
			const read = await nextFrame(session, (frame) => {
				const encoder = device.native.createCommandEncoder(undefined);
				const views = frame.getViewerPose(space).views;
				const images = views.map((view) => binding.getViewSubImage(layer, view));
				assert.equal(images[0].colorTexture, images[1].colorTexture);
				assert.deepEqual(
					images.map((image) => image.getViewDescriptor().baseArrayLayer),
					[0, 1],
				);
				const { x, y, width, height } = images[1].viewport;
				assert.deepEqual([x, y, width, height], [0, 0, 1024, 1024]);
				const m = views[0].projectionMatrix;
				assert.ok(Math.abs((m[10] * -0.5 + m[14]) / 0.5) < 1e-5, 'the near plane is at depth 0');
				clear(encoder, images[0], [1, 0, 0, 1]);
				clear(encoder, images[1], [0, 0, 1, 1]);
				const { colorTexture } = images[0];
				textures.push(colorTexture);
				const read = copyPixels(device, encoder, colorTexture);
				device.native.queue.submit([encoder.finish(undefined)]);
				return read;
			});
			assert.deepEqual(await read(), [
				[255, 0, 0, 255],
				[0, 0, 255, 255],
			]);
		}
		assert.equal(new Set(textures).size, 3);
		assert.deepEqual(device.errors, []);

		device.native.pushErrorScope('validation');
		const encoder = device.native.createCommandEncoder(undefined);
		copyPixels(device, encoder, textures[0]);
		device.native.queue.submit([encoder.finish(undefined)]);
		const message = await new Promise((resolve) => device.native.popErrorScope((_type, message) => resolve(message)));
		assert.match(message ?? '', /destroyed/, 'a texture kept after its frame is destroyed');
	});
});

test('WebGPU and WebGL sessions take their own layers', { skip }, async () => {
	await withSession(['webgpu'], async (session) => {
		const gl = CanvasModule.createWebGL2Context({ version: 2 }, 16, 16);
		assert.throws(() => new XRWebGLLayer(session, gl), named('InvalidStateError'));
		assert.throws(() => new XRGPUBinding(session, { ...device, __xrCompatible: false }), named('InvalidStateError'));
		const binding = new XRGPUBinding(session, device);
		assert.throws(() => binding.createProjectionLayer({ colorFormat: 'rgba32float' }), named('NotSupportedError'));
		assert.throws(() => binding.createProjectionLayer({ colorFormat: 'rgba8unorm', depthStencilFormat: 'rgba8unorm' }), named('NotSupportedError'));
	});
	await withSession([], async (session) => {
		assert.ok(!session.enabledFeatures.includes('webgpu'));
		assert.throws(() => new XRGPUBinding(session, device), named('InvalidStateError'));
	});
	await assert.rejects(xr.requestSession('inline', { requiredFeatures: ['webgpu'] }), named('NotSupportedError'));
});

test('a sub-image needs a layer the session shows, during a frame', { skip }, async () => {
	await withSession(['webgpu'], async (session) => {
		const space = await session.requestReferenceSpace('local');
		const binding = new XRGPUBinding(session, device);
		const shown = binding.createProjectionLayer({ colorFormat: 'bgra8unorm' });
		session.updateRenderState({ layers: [shown] });
		const view = await nextFrame(session, (frame) => frame.getViewerPose(space).views[0]);
		assert.throws(() => binding.getViewSubImage(shown, view), named('InvalidStateError'));
		session.updateRenderState({ layers: [] });
		await nextFrame(session, (frame) => assert.throws(() => binding.getViewSubImage(shown, frame.getViewerPose(space).views[0]), named('InvalidStateError')));
	});
});
