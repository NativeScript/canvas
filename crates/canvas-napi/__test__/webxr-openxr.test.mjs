// Needs an OpenXR runtime, such as Monado with its simulated headset. Skipped without one.
import test from 'node:test';
import assert from 'node:assert/strict';
import { CanvasModule, backend, webxr } from './webxr-package.mjs';

const { xr, XRWebGLLayer } = webxr;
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
