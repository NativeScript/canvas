import test from 'node:test';
import assert from 'node:assert/strict';
import { backend, webxr } from './webxr-package.mjs';

// The contexts here are mocks, which the addon refuses.
const { createSwapchain } = backend;
backend.createSwapchain = (session, width, height) => createSwapchain.call(backend, session, width, height, null);

function createMockWebGLContext({ xrCompatible = true, width = 1280, height = 720 } = {}) {
	const log = [];
	let nextFboId = 1;
	return {
		drawingBufferWidth: width,
		drawingBufferHeight: height,
		log,
		isContextLost() {
			return false;
		},
		getContextAttributes() {
			return { alpha: true, antialias: true, depth: true, stencil: false, xrCompatible };
		},
		__createXROpaqueFramebuffer(w, h, depth, stencil, antialias) {
			const fbo = { id: nextFboId++, opaque: true, width: w, height: h, depth, stencil, antialias, active: false };
			log.push(['createFbo', fbo.id, w, h]);
			return fbo;
		},
		__setXROpaqueFramebufferActive(fbo, active) {
			fbo.active = active;
			log.push(['setActive', fbo.id, active]);
		},
		__destroyXROpaqueFramebuffer(fbo) {
			log.push(['destroyFbo', fbo.id]);
		},
	};
}

function nextFrame(session, timeoutMs = 5000) {
	return new Promise((resolve, reject) => {
		const timer = setTimeout(() => reject(new Error('Timed out waiting for XRSession.requestAnimationFrame')), timeoutMs);
		session.requestAnimationFrame((time, frame) => {
			clearTimeout(timer);
			resolve({ time, frame });
		});
	});
}

const { xr, XRFrame, XRWebGLLayer, XRViewerPose, XRReferenceSpace, XRBoundedReferenceSpace, XRReferenceSpaceEvent, XRInputSourceEvent, XRInputSourcesChangeEvent, XRSessionEvent } = webxr;

test('inline sessions, and no immersive ones without a runtime', async () => {
	backend.setEmulated(false);

	const info = backend.runtimeInfo();
	assert.ok(['inline', 'openxr'].includes(info.backend));

	assert.equal(await xr.isSessionSupported('inline'), true);
	if (info.backend === 'inline') {
		assert.equal(await xr.isSessionSupported('immersive-vr'), false);
		assert.equal(await xr.isSessionSupported('immersive-ar'), false);
		await assert.rejects(
			() => xr.requestSession('immersive-vr'),
			(err) => err.name === 'NotSupportedError',
		);
	}

	const session = await xr.requestSession('inline', { optionalFeatures: ['local'] });
	assert.ok(session.enabledFeatures.includes('viewer'));
	assert.ok(session.enabledFeatures.includes('local'));
	assert.equal(session.environmentBlendMode, 'opaque');
	assert.equal(session.interactionMode, 'screen-space');

	const viewerSpace = await session.requestReferenceSpace('viewer');
	const localSpace = await session.requestReferenceSpace('local');
	assert.ok(viewerSpace instanceof XRReferenceSpace);

	const gl = createMockWebGLContext({ xrCompatible: false, width: 960, height: 540 });
	const layer = new XRWebGLLayer(session, gl);
	assert.equal(layer.framebuffer, null);
	assert.equal(layer.framebufferWidth, 960);
	assert.equal(layer.framebufferHeight, 540);
	session.updateRenderState({ baseLayer: layer, depthNear: 0.2, depthFar: 500, inlineVerticalFieldOfView: Math.PI / 3 });

	backend.setInlineOrientation(session.__sessionId, 0, Math.SQRT1_2, 0, Math.SQRT1_2);

	let poseChecked = false;
	await new Promise((resolve, reject) => {
		session.requestAnimationFrame((time, frame) => {
			try {
				assert.ok(typeof time === 'number' && Number.isFinite(time));
				const viewerPose = frame.getViewerPose(viewerSpace);
				assert.ok(viewerPose instanceof XRViewerPose);
				assert.equal(viewerPose.views.length, 1);
				assert.equal(viewerPose.views[0].eye, 'none');
				assert.equal(viewerPose.views[0].projectionMatrix.length, 16);
				const vp = layer.getViewport(viewerPose.views[0]);
				assert.deepEqual({ x: vp.x, y: vp.y, width: vp.width, height: vp.height }, { x: 0, y: 0, width: 960, height: 540 });

				const localPose = frame.getViewerPose(localSpace);
				assert.ok(localPose instanceof XRViewerPose);
				assert.ok(Math.abs(localPose.transform.orientation.y - Math.SQRT1_2) < 1e-5);
				poseChecked = true;
				resolve();
			} catch (err) {
				reject(err);
			}
		});
	});
	assert.equal(poseChecked, true);

	let endFired = 0;
	session.addEventListener('end', (ev) => {
		assert.ok(ev instanceof XRSessionEvent);
		endFired++;
	});
	await session.end();
	assert.equal(endFired, 1);
});

test('emulated immersive-vr and immersive-ar sessions', async () => {
	backend.setEmulated(true);
	try {
		assert.equal(backend.runtimeInfo().backend, 'emulated');
		assert.equal(await xr.isSessionSupported('immersive-vr'), true);
		assert.equal(await xr.isSessionSupported('immersive-ar'), true);

		const vr = await xr.requestSession('immersive-vr', {
			requiredFeatures: ['local-floor', 'bounded-floor'],
			optionalFeatures: ['unbounded', 'non-existent-optional'],
		});
		assert.equal(vr.environmentBlendMode, 'opaque');
		assert.equal(vr.interactionMode, 'world-space');
		assert.equal(vr.frameRate, 90);
		assert.deepEqual(Array.from(vr.supportedFrameRates), [72, 90, 120]);
		assert.ok(vr.enabledFeatures.includes('bounded-floor'));
		assert.ok(vr.enabledFeatures.includes('unbounded'));
		assert.ok(!vr.enabledFeatures.includes('non-existent-optional'));

		// Bounded reference space 4-point clockwise polygon
		const localSpace = await vr.requestReferenceSpace('local');
		const localFloorSpace = await vr.requestReferenceSpace('local-floor');
		const boundedSpace = await vr.requestReferenceSpace('bounded-floor');
		assert.ok(boundedSpace instanceof XRBoundedReferenceSpace);
		assert.equal(boundedSpace.boundsGeometry.length, 4);
		assert.deepEqual(
			boundedSpace.boundsGeometry.map((p) => [p.x, p.y, p.z, p.w]),
			[
				[-1, 0, -1, 1],
				[1, 0, -1, 1],
				[1, 0, 1, 1],
				[-1, 0, 1, 1],
			],
		);

		// XRWebGLLayer with opaque FBO
		const gl = createMockWebGLContext({ xrCompatible: true });
		const layer = new XRWebGLLayer(vr, gl);
		assert.ok(layer.framebuffer && layer.framebuffer.opaque === true);
		assert.equal(layer.framebufferWidth, 2048);
		assert.equal(layer.framebufferHeight, 1024);
		vr.updateRenderState({ baseLayer: layer, depthNear: 0.1, depthFar: 500 });

		// Viewer pose & stereo asymmetric projection matrices
		backend.emulatedSetViewerPose(vr.__sessionId, [0.5, 0.25, -1.0], [0, 0, 0, 1]);

		let activeDuringFrame = false;
		await new Promise((resolve, reject) => {
			vr.requestAnimationFrame((_time, frame) => {
				try {
					activeDuringFrame = layer.framebuffer.active;
					const pose = frame.getViewerPose(localSpace);
					assert.ok(pose instanceof XRViewerPose);
					assert.equal(pose.views.length, 2);
					const [left, right] = pose.views;
					assert.equal(left.eye, 'left');
					assert.equal(right.eye, 'right');

					// 64mm IPD separation
					assert.ok(Math.abs(right.transform.position.x - left.transform.position.x - 0.064) < 1e-5);

					// Asymmetric projection matrices: col 2, row 0 (index 8) is non-zero and opposite sign
					const lp = left.projectionMatrix;
					const rp = right.projectionMatrix;
					assert.equal(lp.length, 16);
					assert.equal(rp.length, 16);
					assert.ok(lp[8] < -0.01, `expected negative left projection asymmetry lp[8], got ${lp[8]}`);
					assert.ok(rp[8] > 0.01, `expected positive right projection asymmetry rp[8], got ${rp[8]}`);
					assert.ok(Math.abs(lp[8] + rp[8]) < 1e-5, `expected mirrored stereo asymmetry, got ${lp[8]} vs ${rp[8]}`);

					// Left/right side-by-side viewports
					const lvp = layer.getViewport(left);
					const rvp = layer.getViewport(right);
					assert.deepEqual({ x: lvp.x, y: lvp.y, width: lvp.width, height: lvp.height }, { x: 0, y: 0, width: 1024, height: 1024 });
					assert.deepEqual({ x: rvp.x, y: rvp.y, width: rvp.width, height: rvp.height }, { x: 1024, y: 0, width: 1024, height: 1024 });

					// local-floor elevates viewer by floorOffsetY (1.6m)
					const floorPose = frame.getViewerPose(localFloorSpace);
					assert.ok(Math.abs(floorPose.transform.position.y - 1.85) < 1e-5);
					resolve();
				} catch (err) {
					reject(err);
				}
			});
		});
		assert.equal(activeDuringFrame, true);
		assert.equal(layer.framebuffer.active, false);

		// Input source, xr-standard gamepad, selectstart -> select -> selectend, cancelled select skipping select
		const inputChanges = [];
		const selectEvents = [];
		vr.addEventListener('inputsourceschange', (ev) => {
			assert.ok(ev instanceof XRInputSourcesChangeEvent);
			inputChanges.push({ added: ev.added.length, removed: ev.removed.length });
		});
		for (const evName of ['selectstart', 'select', 'selectend']) {
			vr.addEventListener(evName, (ev) => {
				assert.ok(ev instanceof XRInputSourceEvent);
				const rayPose = ev.frame.getPose(ev.inputSource.targetRaySpace, localSpace);
				assert.ok(rayPose !== null);
				assert.throws(
					() => ev.frame.getViewerPose(localSpace),
					(err) => err.name === 'InvalidStateError',
				);
				selectEvents.push(evName);
			});
		}

		const srcId = backend.emulatedAddInputSource(vr.__sessionId, 'right', 'tracked-pointer', ['oculus-touch-v3']);
		assert.ok(srcId > 0);
		backend.emulatedTriggerSelect(vr.__sessionId, srcId, false); // normal select
		backend.emulatedTriggerSelect(vr.__sessionId, srcId, true); // cancelled select skips 'select'

		await nextFrame(vr);
		assert.deepEqual(inputChanges, [{ added: 1, removed: 0 }]);
		assert.deepEqual(selectEvents, ['selectstart', 'select', 'selectend', 'selectstart', 'selectend']);

		assert.equal(vr.inputSources.length, 1);
		const src = vr.inputSources[0];
		assert.equal(src.handedness, 'right');
		assert.equal(src.targetRayMode, 'tracked-pointer');
		assert.deepEqual(Array.from(src.profiles), ['oculus-touch-v3']);
		assert.ok(src.gamepad);
		assert.equal(src.gamepad.mapping, 'xr-standard');
		assert.equal(src.gamepad.id, '');
		assert.equal(src.gamepad.index, -1);
		assert.equal(src.gamepad.connected, true);
		assert.equal(src.gamepad.buttons.length, 4);
		assert.equal(src.gamepad.axes.length, 4);

		// updateTargetFrameRate
		const rateChanges = [];
		vr.addEventListener('frameratechange', (ev) => rateChanges.push(ev.session.frameRate));
		await vr.updateTargetFrameRate(120);
		assert.equal(vr.frameRate, 120);
		assert.deepEqual(rateChanges, [120]);

		// reset event (emulated backend targets 'local-floor')
		let resetCount = 0;
		localFloorSpace.addEventListener('reset', (ev) => {
			assert.ok(ev instanceof XRReferenceSpaceEvent);
			assert.equal(ev.referenceSpace, localFloorSpace);
			resetCount++;
		});
		backend.emulatedTriggerReset(vr.__sessionId);
		await nextFrame(vr);
		assert.equal(resetCount, 1);

		// visibilitychange -> hidden returning null pose
		const visStates = [];
		const waitVisibility = (targetState) =>
			new Promise((resolve, reject) => {
				const timer = setTimeout(() => reject(new Error(`Timed out waiting for visibilitychange -> ${targetState}`)), 3000);
				const handler = (ev) => {
					if (ev.session.visibilityState === targetState) {
						clearTimeout(timer);
						vr.removeEventListener('visibilitychange', handler);
						resolve();
					}
				};
				vr.addEventListener('visibilitychange', handler);
			});
		vr.addEventListener('visibilitychange', (ev) => visStates.push(ev.session.visibilityState));

		const hiddenPromise = waitVisibility('hidden');
		backend.emulatedSetVisibility(vr.__sessionId, 'hidden');
		// Trigger a native tick so visibilitychange is polled & dispatched
		vr.requestAnimationFrame(() => {});
		await hiddenPromise;

		assert.equal(vr.visibilityState, 'hidden');
		assert.deepEqual(visStates, ['hidden']);

		// Native hidden frame returns shouldRender=false & viewerPose=null
		const rawHiddenFrame = backend.beginFrame(vr.__sessionId);
		assert.ok(rawHiddenFrame);
		assert.equal(rawHiddenFrame.shouldRender, false);
		assert.equal(rawHiddenFrame.visibilityState, 'hidden');
		assert.equal(rawHiddenFrame.viewerPose, null);
		backend.endFrame(vr.__sessionId, false);

		// XRFrame on hidden session MUST return null for getViewerPose & getPose
		const hiddenXrFrame = new XRFrame(vr, rawHiddenFrame.predictedDisplayTime, rawHiddenFrame);
		hiddenXrFrame.__active = true;
		hiddenXrFrame.__animationFrame = true;
		assert.equal(hiddenXrFrame.getViewerPose(localSpace), null);
		assert.equal(hiddenXrFrame.getPose(localSpace, localFloorSpace), null);
		hiddenXrFrame.__active = false;

		// Restore visibility -> visible & verify rendering resumes
		const visiblePromise = waitVisibility('visible');
		backend.emulatedSetVisibility(vr.__sessionId, 'visible');
		let resumedPose = null;
		const resumedFramePromise = new Promise((resolve, reject) => {
			const timer = setTimeout(() => reject(new Error('Timed out waiting for visible rAF')), 3000);
			vr.requestAnimationFrame((_t, frame) => {
				clearTimeout(timer);
				resumedPose = frame.getViewerPose(localSpace);
				resolve();
			});
		});
		await Promise.all([visiblePromise, resumedFramePromise]);
		assert.equal(vr.visibilityState, 'visible');
		assert.ok(resumedPose instanceof XRViewerPose);
		assert.equal(resumedPose.views.length, 2);

		// End VR session (destroys opaque FBO & releases exclusive immersive slot)
		let vrEnded = 0;
		vr.addEventListener('end', () => vrEnded++);
		await vr.end();
		assert.equal(vrEnded, 1);
		assert.ok(gl.log.some((entry) => entry[0] === 'destroyFbo'));

		// Now immersive-ar succeeds with alpha-blend & stereo views
		const ar = await xr.requestSession('immersive-ar', { optionalFeatures: ['local-floor'] });
		assert.equal(ar.environmentBlendMode, 'alpha-blend');
		assert.equal(ar.interactionMode, 'world-space');
		const arLocal = await ar.requestReferenceSpace('local');
		let arViews = 0;
		await new Promise((resolve, reject) => {
			ar.requestAnimationFrame((_t, frame) => {
				try {
					const pose = frame.getViewerPose(arLocal);
					assert.ok(pose instanceof XRViewerPose);
					arViews = pose.views.length;
					resolve();
				} catch (err) {
					reject(err);
				}
			});
		});
		assert.equal(arViews, 2);
		await ar.end();
	} finally {
		backend.setEmulated(false);
	}
});
