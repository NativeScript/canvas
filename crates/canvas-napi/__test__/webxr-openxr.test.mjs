// Needs an OpenXR runtime, such as Monado with its simulated headset. Skipped without one.
import test from 'node:test';
import assert from 'node:assert/strict';
import { CanvasModule, backend, webxr } from './webxr-package.mjs';
import { clear, copyPixels, requestXRDevice, TextureUsage } from './webxr-gpu.mjs';

const { xr, XRGPUBinding, XRWebGLLayer } = webxr;
const supported = await xr.isSessionSupported('immersive-vr');
const { runtimeName } = backend.runtimeInfo();

/** Runs `count` frames of `session`. */
function frames(session, count, draw) {
	return new Promise((resolve, reject) => {
		const timer = setTimeout(() => reject(new Error(`Timed out with ${count} frames to go`)), 20000);
		session.requestAnimationFrame(function onFrame(time, frame) {
			try {
				draw(frame, time);
			} catch (error) {
				clearTimeout(timer);
				reject(error);
				return;
			}
			if (--count > 0) {
				session.requestAnimationFrame(onFrame);
			} else {
				clearTimeout(timer);
				resolve();
			}
		});
	});
}

test(`WebGL draws to ${runtimeName}`, { skip: !supported }, async () => {
	const gl = CanvasModule.createWebGL2Context({ version: 2 }, 64, 64);
	await gl.makeXRCompatible();
	const session = await xr.requestSession('immersive-vr', { optionalFeatures: ['local-floor'] });
	try {
		const space = await session.requestReferenceSpace('local');
		const layer = new XRWebGLLayer(session, gl, { antialias: false });
		session.updateRenderState({ baseLayer: layer });
		const times = [];
		const pixel = new Uint8Array(4);
		await frames(session, 30, (frame, time) => {
			times.push(time);
			gl.bindFramebuffer(gl.FRAMEBUFFER, layer.framebuffer);
			gl.enable(gl.SCISSOR_TEST);
			const pose = frame.getViewerPose(space);
			assert.equal(pose.views.length, 2);
			for (const view of pose.views) {
				const { x, y, width, height } = layer.getViewport(view);
				gl.scissor(x, y, width, height);
				gl.clearColor(view.eye === 'left' ? 1 : 0, 0, view.eye === 'left' ? 0 : 1, 1);
				gl.clear(gl.COLOR_BUFFER_BIT);
				gl.readPixels(x + width / 2, height / 2, 1, 1, gl.RGBA, gl.UNSIGNED_BYTE, pixel);
				assert.deepEqual([...pixel], view.eye === 'left' ? [255, 0, 0, 255] : [0, 0, 255, 255]);
			}
			assert.equal(gl.getError(), gl.NO_ERROR);
		});
		assert.ok(times.every((time, i) => i === 0 || time > times[i - 1]));
	} finally {
		await session.end();
	}
});

test(`${runtimeName} shows the room behind WebGL`, { skip: !(await xr.isSessionSupported('immersive-ar')) }, async () => {
	const gl = CanvasModule.createWebGL2Context({ version: 2 }, 64, 64);
	await gl.makeXRCompatible();
	const session = await xr.requestSession('immersive-ar');
	try {
		assert.notEqual(session.environmentBlendMode, 'opaque');
		const layer = new XRWebGLLayer(session, gl);
		session.updateRenderState({ baseLayer: layer });
		await frames(session, 30, () => {
			gl.bindFramebuffer(gl.FRAMEBUFFER, layer.framebuffer);
			gl.clearColor(0, 0, 0, 0);
			gl.clear(gl.COLOR_BUFFER_BIT);
			assert.equal(gl.getError(), gl.NO_ERROR);
		});
	} finally {
		await session.end();
	}
});

for (const { usage, readBack } of [
	{ usage: TextureUsage.RENDER_ATTACHMENT, readBack: false },
	{ usage: TextureUsage.RENDER_ATTACHMENT | TextureUsage.COPY_SRC, readBack: true },
]) {
	test(`WebGPU draws to ${runtimeName}${readBack ? ' and reads it back' : ''}`, { skip: !supported }, async () => {
		const device = await requestXRDevice();
		assert.ok(device, "expected the headset's GPU");
		const session = await xr.requestSession('immersive-vr', { requiredFeatures: ['webgpu'] });
		const reads = [];
		try {
			const space = await session.requestReferenceSpace('local');
			const binding = new XRGPUBinding(session, device);
			const layer = binding.createProjectionLayer({ colorFormat: binding.getPreferredColorFormat(), depthStencilFormat: 'depth24plus', textureUsage: usage });
			session.updateRenderState({ layers: [layer] });
			await frames(session, 30, (frame) => {
				const encoder = device.native.createCommandEncoder(undefined);
				const pose = frame.getViewerPose(space);
				assert.equal(pose.views.length, 2);
				let texture;
				for (const view of pose.views) {
					const image = binding.getViewSubImage(layer, view);
					texture = image.colorTexture;
					clear(encoder, image, view.eye === 'left' ? [1, 0, 0, 1] : [0, 0, 1, 1]);
				}
				if (readBack) {
					reads.push(copyPixels(device, encoder, texture));
				}
				device.native.queue.submit([encoder.finish(undefined)]);
			});
			for (const read of reads) {
				assert.deepEqual(await read(), [
					[255, 0, 0, 255],
					[0, 0, 255, 255],
				]);
			}
		} finally {
			await session.end();
		}
		assert.deepEqual(device.errors, []);
	});
}

test(`a WebGPU layer can replace another on ${runtimeName}`, { skip: !supported }, async () => {
	const device = await requestXRDevice();
	const session = await xr.requestSession('immersive-vr', { requiredFeatures: ['webgpu'] });
	try {
		const space = await session.requestReferenceSpace('local');
		const binding = new XRGPUBinding(session, device);
		for (const scaleFactor of [1, 0.5]) {
			const layer = binding.createProjectionLayer({ colorFormat: 'rgba8unorm', scaleFactor });
			session.updateRenderState({ layers: [layer] });
			await frames(session, 5, (frame) => {
				const encoder = device.native.createCommandEncoder(undefined);
				for (const view of frame.getViewerPose(space).views) {
					clear(encoder, binding.getViewSubImage(layer, view), [0, 1, 0, 1]);
				}
				device.native.queue.submit([encoder.finish(undefined)]);
			});
		}
	} finally {
		await session.end();
	}
	assert.deepEqual(device.errors, []);
});
