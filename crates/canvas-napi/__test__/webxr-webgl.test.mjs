import test from 'node:test';
import assert from 'node:assert/strict';
import { CanvasModule, backend, webxr } from './webxr-package.mjs';

const { xr, XRWebGLLayer, XRViewerPose } = webxr;

function readPixel(gl, x, y) {
	const out = new Uint8Array(4);
	gl.readPixels(x, y, 1, 1, gl.RGBA, gl.UNSIGNED_BYTE, out);
	return Array.from(out);
}

test('an emulated immersive session draws into its opaque framebuffer', async () => {
	const gl = CanvasModule.createWebGL2Context({ version: 2 }, 512, 256);
	assert.ok(gl, 'expected real WebGL2RenderingContext from canvas-napi');
	assert.equal(gl.getError(), gl.NO_ERROR);

	assert.equal(gl.getContextAttributes().xrCompatible, false);
	await gl.makeXRCompatible();
	assert.equal(gl.getContextAttributes().xrCompatible, true);

	backend.setEmulated(true);
	let session = null;
	try {
		assert.equal(await xr.isSessionSupported('immersive-vr'), true);

		session = await xr.requestSession('immersive-vr', {
			requiredFeatures: ['local-floor'],
			optionalFeatures: ['bounded-floor'],
		});
		assert.ok(session.enabledFeatures.includes('local-floor'));
		assert.ok(session.enabledFeatures.includes('bounded-floor'));

		const refSpace = await session.requestReferenceSpace('local-floor');

		// Create XRWebGLLayer backed by real native opaque WebGLFramebuffer
		// readPixels can't read a multisampled framebuffer.
		const layer = new XRWebGLLayer(session, gl, { antialias: false });
		assert.notEqual(layer.framebuffer, null, 'immersive XRWebGLLayer must have a non-null native opaque framebuffer');
		assert.equal(layer.framebufferWidth, 2048);
		assert.equal(layer.framebufferHeight, 1024);

		// Outside rAF: bindFramebuffer and deleteFramebuffer on opaque FBO MUST return INVALID_OPERATION
		gl.bindFramebuffer(gl.FRAMEBUFFER, layer.framebuffer);
		assert.equal(gl.getError(), gl.INVALID_OPERATION, 'bindFramebuffer(opaque) outside rAF must yield INVALID_OPERATION');

		gl.deleteFramebuffer(layer.framebuffer);
		assert.equal(gl.getError(), gl.INVALID_OPERATION, 'deleteFramebuffer(opaque) must yield INVALID_OPERATION');

		session.updateRenderState({ baseLayer: layer });

		let leakedFrame = null;
		let leftPixel = null;
		let rightPixel = null;

		await new Promise((resolve, reject) => {
			const timer = setTimeout(() => reject(new Error('Timed out waiting for stereo rAF')), 5000);
			session.requestAnimationFrame((time, frame) => {
				clearTimeout(timer);
				try {
					leakedFrame = frame;
					assert.ok(typeof time === 'number' && Number.isFinite(time));

					const pose = frame.getViewerPose(refSpace);
					assert.ok(pose instanceof XRViewerPose, 'expected XRViewerPose');
					assert.equal(pose.views.length, 2, 'expected 2 stereo views');
					assert.equal(pose.views[0].eye, 'left');
					assert.equal(pose.views[1].eye, 'right');

					// Inside rAF: binding opaque FBO succeeds with NO_ERROR
					gl.bindFramebuffer(gl.FRAMEBUFFER, layer.framebuffer);
					assert.equal(gl.getError(), gl.NO_ERROR, 'bindFramebuffer(opaque) inside rAF must succeed');

					// Mutating opaque FBO attachments MUST be blocked with INVALID_OPERATION
					gl.framebufferRenderbuffer(gl.FRAMEBUFFER, gl.DEPTH_ATTACHMENT, gl.RENDERBUFFER, null);
					assert.equal(gl.getError(), gl.INVALID_OPERATION, 'framebufferRenderbuffer on opaque FBO must yield INVALID_OPERATION');

					// Stereo render pass: clear left viewport red, right viewport blue using real GPU scissor + viewport
					gl.enable(gl.SCISSOR_TEST);
					let leftCenter = null;
					let rightCenter = null;
					for (const view of pose.views) {
						const vp = layer.getViewport(view);
						assert.ok(vp, 'expected viewport for view');
						gl.viewport(vp.x, vp.y, vp.width, vp.height);
						gl.scissor(vp.x, vp.y, vp.width, vp.height);
						if (view.eye === 'left') {
							gl.clearColor(1, 0, 0, 1);
							leftCenter = [vp.x + Math.floor(vp.width / 2), vp.y + Math.floor(vp.height / 2)];
						} else {
							gl.clearColor(0, 0, 1, 1);
							rightCenter = [vp.x + Math.floor(vp.width / 2), vp.y + Math.floor(vp.height / 2)];
						}
						gl.clear(gl.COLOR_BUFFER_BIT);
					}
					gl.disable(gl.SCISSOR_TEST);
					assert.equal(gl.getError(), gl.NO_ERROR, 'stereo clear pass must produce NO_ERROR');

					// Read back real GPU pixels from center of left and right stereo viewports
					leftPixel = readPixel(gl, leftCenter[0], leftCenter[1]);
					rightPixel = readPixel(gl, rightCenter[0], rightCenter[1]);
					assert.equal(gl.getError(), gl.NO_ERROR, 'readPixels must produce NO_ERROR');

					resolve();
				} catch (err) {
					reject(err);
				}
			});
		});

		assert.deepEqual(leftPixel, [255, 0, 0, 255], `expected red pixel in left viewport, got ${JSON.stringify(leftPixel)}`);
		assert.deepEqual(rightPixel, [0, 0, 255, 255], `expected blue pixel in right viewport, got ${JSON.stringify(rightPixel)}`);

		// Immediately after rAF exits: frame is inactive and opaque FBO is locked again
		assert.throws(
			() => leakedFrame.getViewerPose(refSpace),
			(err) => err.name === 'InvalidStateError',
			'leaked XRFrame outside rAF must throw InvalidStateError',
		);
		gl.bindFramebuffer(gl.FRAMEBUFFER, layer.framebuffer);
		assert.equal(gl.getError(), gl.INVALID_OPERATION, 'bindFramebuffer(opaque) after rAF exits must yield INVALID_OPERATION');

		// Visibility hidden preserves queued rAF callback and resumes when restored to visible
		const visEvents = [];
		let resolveHidden;
		const hiddenSeen = new Promise((resolve) => {
			resolveHidden = resolve;
		});
		session.addEventListener('visibilitychange', (ev) => {
			visEvents.push(ev.session.visibilityState);
			if (ev.session.visibilityState === 'hidden') {
				resolveHidden();
			}
		});

		backend.emulatedSetVisibility(session.__sessionId, 'hidden');

		let resumedRan = false;
		let resumedViews = 0;
		let resolveResumed;
		const resumedDone = new Promise((resolve) => {
			resolveResumed = resolve;
		});

		session.requestAnimationFrame((_t, frame) => {
			resumedRan = true;
			const pose = frame.getViewerPose(refSpace);
			resumedViews = pose ? pose.views.length : 0;
			resolveResumed();
		});

		await Promise.race([hiddenSeen, new Promise((_, reject) => setTimeout(() => reject(new Error('Timed out waiting for visibilityState === hidden')), 3000))]);
		assert.equal(session.visibilityState, 'hidden');
		assert.equal(resumedRan, false, 'queued rAF callback must remain paused while hidden');

		backend.emulatedSetVisibility(session.__sessionId, 'visible');
		await Promise.race([resumedDone, new Promise((_, reject) => setTimeout(() => reject(new Error('Timed out waiting for queued rAF to resume on visible')), 3000))]);
		assert.equal(resumedRan, true);
		assert.equal(session.visibilityState, 'visible');
		assert.equal(resumedViews, 2);
		assert.deepEqual(visEvents, ['hidden', 'visible']);

		await session.end();
		session = null;
	} finally {
		if (session && !session.__ended) {
			await session.end();
		}
		backend.setEmulated(false);
	}
});
