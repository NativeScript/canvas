import { test } from 'node:test';
import assert from 'node:assert/strict';
import { fileURLToPath } from 'node:url';
import { build } from 'esbuild';

const entry = fileURLToPath(new URL('../index.ts', import.meta.url));
const { outputFiles } = await build({
	entryPoints: [entry],
	bundle: true,
	format: 'esm',
	write: false,
	platform: 'node',
	define: { __APPLE__: 'false', __ANDROID__: 'false' },
});
const webxr = await import('data:text/javascript;base64,' + Buffer.from(outputFiles[0].text).toString('base64'));

const { xr, createXRSystem, createDOMException, mapNativeError, InlineFallbackBackend, NativeBackend, installWebXRGlobals, __setXRBackendForTesting, XRSystem, XRSession, XRFrame, XRSpace, XRReferenceSpace, XRBoundedReferenceSpace, XRRigidTransform, XRPose, XRViewerPose, XRView, XRViewport, XRLayer, XRWebGLLayer, XRGPUBinding, XRRenderState, XRInputSource, XRInputSourceArray, XRSessionEvent, XRInputSourceEvent, XRInputSourcesChangeEvent, XRReferenceSpaceEvent, perspectiveFromVerticalFov } = webxr;

/**
 * Deterministic emulated XRBackend for comprehensive W3C WebXR testing.
 */
function createMockEmulatedBackend(opts = {}) {
	let nextSessionId = 1;
	let nextSwapchainId = 100;
	let nextSourceId = 1;
	const sessions = new Map();

	const supportedModes = new Set(opts.supportedModes ?? ['inline', 'immersive-vr', 'immersive-ar']);
	const supportedImmersiveFeatures = new Set(['viewer', 'local', 'local-floor', 'bounded-floor', 'unbounded']);
	const supportedInlineFeatures = new Set(['viewer', 'local']);

	return {
		sessions,
		createdSwapchains: [],
		destroyedSwapchains: [],
		endedFrames: [],

		runtimeInfo() {
			return {
				backend: 'mock-emulated',
				runtimeName: null,
			};
		},

		isSessionSupported(mode) {
			return supportedModes.has(mode);
		},

		requestSession(mode, requiredFeatures, optionalFeatures) {
			if (!supportedModes.has(mode)) {
				throw createDOMException(`Mode ${mode} unsupported`, 'NotSupportedError');
			}
			const allowed = mode === 'inline' ? supportedInlineFeatures : supportedImmersiveFeatures;
			for (const f of requiredFeatures) {
				if (!allowed.has(f)) {
					throw createDOMException(`Feature ${f} unsupported`, 'NotSupportedError');
				}
			}
			const enabled = new Set(requiredFeatures);
			for (const f of optionalFeatures) {
				if (allowed.has(f)) enabled.add(f);
			}
			const id = nextSessionId++;
			const state = {
				id,
				mode,
				visibilityState: 'visible',
				frameRate: mode === 'inline' ? null : 90,
				supportedFrameRates: mode === 'inline' ? null : [72, 90, 120],
				depthNear: 0.1,
				depthFar: 1000,
				inlineVerticalFov: mode === 'inline' ? Math.PI / 2 : null,
				viewerPos: [0, 0, 0],
				viewerOri: [0, 0, 0, 1],
				floorOffsetY: 1.6,
				inputSources: [],
				events: [],
				bounds: [-1, 0, -1, 1, 1, 0, -1, 1, 1, 0, 1, 1, -1, 0, 1, 1],
				frameCount: 0,
				activeSwapchainId: null,
				swapchainWidth: mode === 'inline' ? 1280 : 2048,
				swapchainHeight: mode === 'inline' ? 720 : 1024,
			};
			sessions.set(id, state);
			return {
				sessionId: id,
				mode,
				environmentBlendMode: mode === 'immersive-ar' ? 'alpha-blend' : 'opaque',
				interactionMode: mode === 'inline' ? 'screen-space' : 'world-space',
				visibilityState: 'visible',
				enabledFeatures: Array.from(enabled),
				recommendedWidth: mode === 'inline' ? 1280 : 2048,
				recommendedHeight: mode === 'inline' ? 720 : 1024,
				frameRate: state.frameRate,
				supportedFrameRates: state.supportedFrameRates,
			};
		},

		endSession(sessionId) {
			sessions.delete(sessionId);
		},

		updateRenderState(sessionId, depthNear, depthFar, inlineVerticalFov) {
			const s = sessions.get(sessionId);
			if (!s) return;
			s.depthNear = depthNear;
			s.depthFar = depthFar;
			s.inlineVerticalFov = inlineVerticalFov;
		},

		updateTargetFrameRate(sessionId, rate) {
			const s = sessions.get(sessionId);
			if (!s || !s.supportedFrameRates || !s.supportedFrameRates.includes(rate)) {
				throw createDOMException(`Unsupported frame rate ${rate}`, 'InvalidStateError');
			}
			s.frameRate = rate;
			return rate;
		},

		getBoundsGeometry(sessionId) {
			const s = sessions.get(sessionId);
			return s ? s.bounds.slice() : null;
		},

		createSwapchain(sessionId, width, height) {
			const id = nextSwapchainId++;
			const s = sessions.get(sessionId);
			if (s) {
				s.activeSwapchainId = id;
				s.swapchainWidth = width;
				s.swapchainHeight = height;
			}
			const info = {
				swapchainId: id,
				width,
				height,
			};
			this.createdSwapchains.push({ sessionId, ...info });
			return info;
		},

		destroySwapchain(sessionId, swapchainId) {
			const s = sessions.get(sessionId);
			if (s && s.activeSwapchainId === swapchainId) {
				s.activeSwapchainId = null;
				s.swapchainWidth = s.mode === 'inline' ? 1280 : 2048;
				s.swapchainHeight = s.mode === 'inline' ? 720 : 1024;
			}
			this.destroyedSwapchains.push({ sessionId, swapchainId });
		},

		beginFrame(sessionId) {
			const s = sessions.get(sessionId);
			if (!s) return null;
			s.frameCount++;
			const proj = Array.from(perspectiveFromVerticalFov(Math.PI / 2, 1, s.depthNear, s.depthFar));
			const isStereo = s.mode !== 'inline';
			const fbW = s.swapchainWidth;
			const fbH = s.swapchainHeight;
			const halfW = Math.max(1, Math.floor(fbW / 2));
			const views = isStereo
				? [
						{
							eye: 'left',
							position: [s.viewerPos[0] - 0.032, s.viewerPos[1], s.viewerPos[2]],
							orientation: s.viewerOri.slice(),
							projectionMatrix: proj,
							viewport: { x: 0, y: 0, width: halfW, height: fbH },
							recommendedViewportScale: 0.75,
						},
						{
							eye: 'right',
							position: [s.viewerPos[0] + 0.032, s.viewerPos[1], s.viewerPos[2]],
							orientation: s.viewerOri.slice(),
							projectionMatrix: proj,
							viewport: { x: halfW, y: 0, width: fbW - halfW, height: fbH },
							recommendedViewportScale: 0.75,
						},
					]
				: [
						{
							eye: 'none',
							position: s.viewerPos.slice(),
							orientation: s.viewerOri.slice(),
							projectionMatrix: proj,
							viewport: { x: 0, y: 0, width: fbW, height: fbH },
							recommendedViewportScale: null,
						},
					];

			return {
				predictedDisplayTime: s.frameCount * 11.111,
				shouldRender: true,
				visibilityState: s.visibilityState,
				viewerPose: {
					position: s.viewerPos.slice(),
					orientation: s.viewerOri.slice(),
					emulatedPosition: s.mode === 'inline',
					linearVelocity: [0.1, 0, 0],
					angularVelocity: [0, 0.2, 0],
				},
				floorOffsetY: s.floorOffsetY,
				views,
				inputSources: s.inputSources.map((src) => ({ ...src })),
				colorTexture: 1100,
			};
		},

		endFrame(sessionId, rendered) {
			this.endedFrames.push({ sessionId, rendered });
		},

		pollEvents(sessionId) {
			const s = sessions.get(sessionId);
			if (!s) return [];
			const out = s.events.splice(0, s.events.length);
			return out;
		},

		// Test mutation helpers
		setViewerPose(sessionId, pos, ori) {
			const s = sessions.get(sessionId);
			if (s) {
				s.viewerPos = pos.slice();
				s.viewerOri = ori.slice();
			}
		},

		addInputSource(sessionId, handedness, targetRayMode = 'tracked-pointer', profiles = ['generic-trigger-squeeze']) {
			const s = sessions.get(sessionId);
			const id = nextSourceId++;
			s.inputSources.push({
				id,
				handedness,
				targetRayMode,
				profiles,
				targetRayPose: { position: [0.3, -0.2, -0.5], orientation: [0, 0, 0, 1], emulatedPosition: false },
				gripPose: { position: [0.3, -0.25, -0.45], orientation: [0, 0, 0, 1], emulatedPosition: false },
				gamepad: {
					connected: true,
					buttons: [
						{ pressed: false, touched: false, value: 0 },
						{ pressed: true, touched: true, value: 1 },
					],
					axes: [0, 0, 0.5, -0.25],
				},
			});
			return id;
		},

		removeInputSource(sessionId, sourceId) {
			const s = sessions.get(sessionId);
			s.inputSources = s.inputSources.filter((src) => src.id !== sourceId);
		},

		triggerSelect(sessionId, sourceId, cancelled = false) {
			const s = sessions.get(sessionId);
			s.events.push({ kind: 'selectstart', inputSourceId: sourceId });
			if (!cancelled) {
				s.events.push({ kind: 'select', inputSourceId: sourceId });
			}
			s.events.push({ kind: 'selectend', inputSourceId: sourceId });
		},

		triggerSqueeze(sessionId, sourceId, cancelled = false) {
			const s = sessions.get(sessionId);
			s.events.push({ kind: 'squeezestart', inputSourceId: sourceId });
			if (!cancelled) {
				s.events.push({ kind: 'squeeze', inputSourceId: sourceId });
			}
			s.events.push({ kind: 'squeezeend', inputSourceId: sourceId });
		},

		setVisibility(sessionId, state) {
			const s = sessions.get(sessionId);
			s.visibilityState = state;
			s.events.push({ kind: 'visibilitychange', visibilityState: state });
		},

		triggerReset(sessionId, referenceSpaceType = null) {
			const s = sessions.get(sessionId);
			s.events.push({ kind: 'reset', referenceSpaceType });
		},
	};
}

function createMockWebGLContext({ xrCompatible = true, lost = false, width = 800, height = 600 } = {}) {
	const log = [];
	let fboCounter = 1;
	return {
		drawingBufferWidth: width,
		drawingBufferHeight: height,
		log,
		isContextLost() {
			return lost;
		},
		getContextAttributes() {
			return { alpha: true, antialias: true, depth: true, stencil: false, xrCompatible };
		},
		__createXROpaqueFramebuffer(w, h, depth, stencil, antialias) {
			const fbo = { id: fboCounter++, width: w, height: h, opaque: true, active: false };
			log.push(['createFbo', fbo.id, w, h, depth, stencil, antialias]);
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

function nextFrame(session) {
	return new Promise((resolve) => {
		session.requestAnimationFrame((time, frame) => resolve({ time, frame }));
	});
}

function mat4Mul(a, b) {
	const out = new Float32Array(16);
	for (let col = 0; col < 4; col++) {
		for (let row = 0; row < 4; row++) {
			let sum = 0;
			for (let k = 0; k < 4; k++) {
				sum += a[k * 4 + row] * b[col * 4 + k];
			}
			out[col * 4 + row] = sum;
		}
	}
	return out;
}

// =============================================================================
// 1. Errors & DOMException
// =============================================================================

test('createDOMException and mapNativeError produce standard DOMException names', () => {
	for (const name of ['NotSupportedError', 'InvalidStateError', 'SecurityError']) {
		const err = createDOMException('msg', name);
		assert.equal(err.name, name);
		assert.equal(err.message, 'msg');
	}
	const fromJson = mapNativeError({ error: { name: 'NotSupportedError', message: 'no hmd' } });
	assert.equal(fromJson.name, 'NotSupportedError');
	assert.equal(fromJson.message, 'no hmd');

	const fromString = mapNativeError(new Error('InvalidStateError: session ended'));
	assert.equal(fromString.name, 'InvalidStateError');
	assert.equal(fromString.message, 'session ended');
});

// =============================================================================
// 2. XRRigidTransform math & invariants
// =============================================================================

test('XRRigidTransform defaults, validation, normalization, matrix, and inverse identity', () => {
	const id = new XRRigidTransform();
	assert.deepEqual([id.position.x, id.position.y, id.position.z, id.position.w], [0, 0, 0, 1]);
	assert.deepEqual([id.orientation.x, id.orientation.y, id.orientation.z, id.orientation.w], [0, 0, 0, 1]);
	assert.equal(id.matrix.length, 16);
	assert.equal(id.matrix, id.matrix); // cached Float32Array
	assert.equal(id.inverse.inverse, id);

	// position.w !== 1 -> TypeError
	assert.throws(() => new XRRigidTransform({ x: 0, y: 0, z: 0, w: 0 }), TypeError);
	assert.throws(() => new XRRigidTransform({ x: 0, y: 0, z: 0, w: 2 }), TypeError);

	// zero quaternion -> InvalidStateError
	assert.throws(
		() => new XRRigidTransform({ x: 0, y: 0, z: 0, w: 1 }, { x: 0, y: 0, z: 0, w: 0 }),
		(err) => err.name === 'InvalidStateError',
	);

	// Normalization + column-major rotation (+90 deg around Z) + translation
	const t = new XRRigidTransform({ x: 3, y: -2, z: 5, w: 1 }, { x: 0, y: 0, z: 2, w: 2 });
	const s = Math.SQRT1_2;
	assert.ok(Math.abs(t.orientation.z - s) < 1e-6);
	assert.ok(Math.abs(t.orientation.w - s) < 1e-6);

	// Column 0 should be (0, 1, 0, 0); Column 1 (-1, 0, 0, 0); Column 3 (3, -2, 5, 1)
	const m = t.matrix;
	assert.ok(Math.abs(m[0] - 0) < 1e-5 && Math.abs(m[1] - 1) < 1e-5 && Math.abs(m[2] - 0) < 1e-5);
	assert.ok(Math.abs(m[4] - -1) < 1e-5 && Math.abs(m[5] - 0) < 1e-5 && Math.abs(m[6] - 0) < 1e-5);
	assert.ok(Math.abs(m[12] - 3) < 1e-5 && Math.abs(m[13] - -2) < 1e-5 && Math.abs(m[14] - 5) < 1e-5 && m[15] === 1);

	// t.matrix * t.inverse.matrix === Identity
	const inv = t.inverse;
	assert.equal(inv.inverse, t);
	const prod = mat4Mul(t.matrix, inv.matrix);
	for (let r = 0; r < 4; r++) {
		for (let c = 0; c < 4; c++) {
			const expected = r === c ? 1 : 0;
			assert.ok(Math.abs(prod[c * 4 + r] - expected) < 1e-5, `Expected ${expected} at (${r},${c}), got ${prod[c * 4 + r]}`);
		}
	}
});

// =============================================================================
// 3. XRSystem: session support, concurrency, feature negotiation, devicechange
// =============================================================================

test('InlineFallbackBackend only supports inline and never falsely claims immersive', async () => {
	const system = createXRSystem(new InlineFallbackBackend());
	assert.equal(await system.isSessionSupported('inline'), true);
	assert.equal(await system.isSessionSupported('immersive-vr'), false);
	assert.equal(await system.isSessionSupported('immersive-ar'), false);
	await assert.rejects(() => system.isSessionSupported('bogus'), TypeError);

	await assert.rejects(
		() => system.requestSession('immersive-vr'),
		(err) => err.name === 'NotSupportedError',
	);

	// Multiple concurrent inline sessions allowed
	const s1 = await system.requestSession('inline');
	const s2 = await system.requestSession('inline', { optionalFeatures: ['local', 'bounded-floor'] });
	assert.deepEqual(Array.from(s1.enabledFeatures), ['viewer']);
	assert.deepEqual(Array.from(s2.enabledFeatures).sort(), ['local', 'viewer']);
	await s1.end();
	await s2.end();
});

test('XRSystem enforces max 1 active/pending immersive session and validates features', async () => {
	const backend = createMockEmulatedBackend();
	const system = createXRSystem(backend);

	assert.equal(await system.isSessionSupported('immersive-vr'), true);
	assert.equal(await system.isSessionSupported('immersive-ar'), true);

	// Unsupported required feature -> NotSupportedError
	await assert.rejects(
		() => system.requestSession('immersive-vr', { requiredFeatures: ['non-existent-feature'] }),
		(err) => err.name === 'NotSupportedError',
	);

	// Unsupported optional feature silently omitted
	const vr = await system.requestSession('immersive-vr', {
		requiredFeatures: ['local-floor'],
		optionalFeatures: ['bounded-floor', 'not-a-real-feature'],
	});
	assert.ok(vr.enabledFeatures.includes('viewer'));
	assert.ok(vr.enabledFeatures.includes('local'));
	assert.ok(vr.enabledFeatures.includes('local-floor'));
	assert.ok(vr.enabledFeatures.includes('bounded-floor'));
	assert.ok(!vr.enabledFeatures.includes('not-a-real-feature'));
	assert.equal(vr.environmentBlendMode, 'opaque');
	assert.equal(vr.interactionMode, 'world-space');

	// Second concurrent immersive session rejected with InvalidStateError
	await assert.rejects(
		() => system.requestSession('immersive-vr'),
		(err) => err.name === 'InvalidStateError',
	);
	await assert.rejects(
		() => system.requestSession('immersive-ar'),
		(err) => err.name === 'InvalidStateError',
	);

	// Concurrent inline session STILL allowed alongside immersive
	const inlineSession = await system.requestSession('inline');
	await inlineSession.end();

	// Ending VR releases exclusive slot so AR can start
	await vr.end();
	const ar = await system.requestSession('immersive-ar');
	assert.equal(ar.environmentBlendMode, 'alpha-blend');
	await ar.end();

	// Concurrent pending immersive requests: second must reject with InvalidStateError
	const p1 = system.requestSession('immersive-vr');
	const p2 = system.requestSession('immersive-vr');
	await assert.rejects(p2, (err) => err.name === 'InvalidStateError');
	const s = await p1;
	await s.end();
});

// =============================================================================
// 4. XRRenderState deferral & validation
// =============================================================================

test('updateRenderState validates inputs and defers updates atomically to next frame', async () => {
	const backend = createMockEmulatedBackend();
	const system = createXRSystem(backend);
	const vr = await system.requestSession('immersive-vr');
	const inline = await system.requestSession('inline');
	const gl = createMockWebGLContext({ xrCompatible: true });
	const vrLayer = new XRWebGLLayer(vr, gl);
	const inlineLayer = new XRWebGLLayer(inline, gl);

	// Initial defaults
	assert.equal(vr.renderState.depthNear, 0.1);
	assert.equal(vr.renderState.depthFar, 1000);
	assert.equal(vr.renderState.inlineVerticalFieldOfView, null);
	assert.equal(vr.renderState.baseLayer, null);
	assert.equal(inline.renderState.inlineVerticalFieldOfView, Math.PI / 2);

	// InvalidStateError: inlineVerticalFieldOfView on immersive session
	assert.throws(
		() => vr.updateRenderState({ inlineVerticalFieldOfView: 1.0 }),
		(err) => err.name === 'InvalidStateError',
	);

	// InvalidStateError: cross-session baseLayer
	assert.throws(
		() => vr.updateRenderState({ baseLayer: inlineLayer }),
		(err) => err.name === 'InvalidStateError',
	);

	// NotSupportedError: both baseLayer and layers
	assert.throws(
		() => vr.updateRenderState({ baseLayer: vrLayer, layers: [vrLayer] }),
		(err) => err.name === 'NotSupportedError',
	);

	// Deferred application: NOT visible immediately
	vr.updateRenderState({ depthNear: 0.25, depthFar: 250, baseLayer: vrLayer });
	assert.equal(vr.renderState.depthNear, 0.1);
	assert.equal(vr.renderState.baseLayer, null);

	// Applied right before next rAF callback
	let observedNear = 0;
	let observedLayer = null;
	await new Promise((resolve) => {
		vr.requestAnimationFrame(() => {
			observedNear = vr.renderState.depthNear;
			observedLayer = vr.renderState.baseLayer;
			resolve();
		});
	});
	assert.equal(observedNear, 0.25);
	assert.equal(vr.renderState.depthFar, 250);
	assert.equal(observedLayer, vrLayer);

	await vr.end();
	await inline.end();

	// InvalidStateError on ended session
	assert.throws(
		() => vr.updateRenderState({ depthNear: 0.2 }),
		(err) => err.name === 'InvalidStateError',
	);
});

// =============================================================================
// 5. Reference spaces, offsets, bounded geometry & reset events
// =============================================================================

test('reference spaces enforce enabledFeatures, compose offsets, transform boundsGeometry, and emit reset', async () => {
	const backend = createMockEmulatedBackend();
	const system = createXRSystem(backend);
	const session = await system.requestSession('immersive-vr', {
		requiredFeatures: ['local-floor', 'bounded-floor'],
	});

	await assert.rejects(() => session.requestReferenceSpace('invalid-space'), TypeError);
	await assert.rejects(
		() => session.requestReferenceSpace('unbounded'),
		(err) => err.name === 'NotSupportedError',
	);

	const localSpace = await session.requestReferenceSpace('local');
	const floorSpace = await session.requestReferenceSpace('local-floor');
	const boundedSpace = await session.requestReferenceSpace('bounded-floor');

	assert.ok(localSpace instanceof XRReferenceSpace);
	assert.ok(boundedSpace instanceof XRBoundedReferenceSpace);
	assert.equal(Object.isFrozen(boundedSpace.boundsGeometry), true);
	assert.equal(boundedSpace.boundsGeometry.length, 4);
	assert.equal(boundedSpace.boundsGeometry[0].x, -1);
	assert.equal(boundedSpace.boundsGeometry[0].z, -1);
	assert.equal(boundedSpace.boundsGeometry[0].w, 1);

	// Derived offset reference space
	const offset = new XRRigidTransform({ x: 2, y: 0, z: -3, w: 1 });
	const offsetLocal = localSpace.getOffsetReferenceSpace(offset);
	const offsetBounded = boundedSpace.getOffsetReferenceSpace(offset);
	assert.ok(offsetBounded instanceof XRBoundedReferenceSpace);
	// Point (-1, 0, -1) expressed in offset (+2, 0, -3) becomes (-3, 0, +2)
	assert.ok(Math.abs(offsetBounded.boundsGeometry[0].x - -3) < 1e-5);
	assert.ok(Math.abs(offsetBounded.boundsGeometry[0].z - 2) < 1e-5);

	backend.setViewerPose(session.__sessionId, [1, 0.5, 2], [0, 0, 0, 1]);

	const resetTargets = [];
	localSpace.addEventListener('reset', (ev) => {
		assert.ok(ev instanceof XRReferenceSpaceEvent);
		resetTargets.push(['local', ev.referenceSpace]);
	});
	offsetLocal.onreset = (ev) => resetTargets.push(['offsetLocal', ev.referenceSpace]);
	backend.triggerReset(session.__sessionId, 'local');

	await new Promise((resolve) => {
		session.requestAnimationFrame((_t, frame) => {
			// Viewer in local is (1, 0.5, 2)
			const localPose = frame.getViewerPose(localSpace);
			assert.ok(localPose instanceof XRViewerPose);
			assert.ok(Math.abs(localPose.transform.position.x - 1) < 1e-5);
			assert.ok(Math.abs(localPose.transform.position.y - 0.5) < 1e-5);

			// Viewer in local-floor is elevated by floorOffsetY (1.6) -> y = 2.1
			const floorPose = frame.getViewerPose(floorSpace);
			assert.ok(Math.abs(floorPose.transform.position.y - 2.1) < 1e-5);

			// Viewer in offsetLocal (+2, 0, -3) is (1-2, 0.5, 2-(-3)) = (-1, 0.5, 5)
			const offsetPose = frame.getViewerPose(offsetLocal);
			assert.ok(Math.abs(offsetPose.transform.position.x - -1) < 1e-5);
			assert.ok(Math.abs(offsetPose.transform.position.z - 5) < 1e-5);

			// getPose(offsetLocal, localSpace) === offset
			const rel = frame.getPose(offsetLocal, localSpace);
			assert.ok(Math.abs(rel.transform.position.x - 2) < 1e-5);
			assert.ok(Math.abs(rel.transform.position.z - -3) < 1e-5);
			resolve();
		});
	});

	assert.equal(resetTargets.length, 2);
	await session.end();
	await assert.rejects(
		() => session.requestReferenceSpace('local'),
		(err) => err.name === 'InvalidStateError',
	);
});

// =============================================================================
// 6. XRFrame active/animationFrame guards, visibilityState=hidden, viewport scale
// =============================================================================

test('XRFrame enforces active flag, cross-session check, visibility hidden, and next-frame viewport scale', async () => {
	const backend = createMockEmulatedBackend();
	const system = createXRSystem(backend);
	const session = await system.requestSession('immersive-vr');
	const otherSession = await system.requestSession('inline');
	const localSpace = await session.requestReferenceSpace('local');
	const otherSpace = await otherSession.requestReferenceSpace('viewer');
	const gl = createMockWebGLContext({ xrCompatible: true });
	const layer = new XRWebGLLayer(session, gl);
	session.updateRenderState({ baseLayer: layer });

	let leakedFrame = null;
	let leakedView = null;
	let firstFrameLeftWidth = 0;

	await new Promise((resolve) => {
		session.requestAnimationFrame((_t, frame) => {
			leakedFrame = frame;
			// Cross-session space throws InvalidStateError
			assert.throws(
				() => frame.getViewerPose(otherSpace),
				(err) => err.name === 'InvalidStateError',
			);
			assert.throws(
				() => frame.getPose(localSpace, otherSpace),
				(err) => err.name === 'InvalidStateError',
			);

			const pose = frame.getViewerPose(localSpace);
			assert.equal(pose.views.length, 2);
			assert.equal(pose.views[0].eye, 'left');
			assert.equal(pose.views[1].eye, 'right');
			leakedView = pose.views[0];
			const vp = layer.getViewport(pose.views[0]);
			firstFrameLeftWidth = vp.width;
			assert.equal(vp.width, 1024);

			// Request scale 0.1 -> clamped to 0.25, NOT applied until NEXT frame
			pose.views[0].requestViewportScale(0.1);
			assert.equal(layer.getViewport(pose.views[0]).width, 1024);
			resolve();
		});
	});

	// Outside callback: active === false -> InvalidStateError
	assert.throws(
		() => leakedFrame.getViewerPose(localSpace),
		(err) => err.name === 'InvalidStateError',
	);
	assert.throws(
		() => leakedFrame.getPose(localSpace, localSpace),
		(err) => err.name === 'InvalidStateError',
	);
	assert.throws(
		() => layer.getViewport(leakedView),
		(err) => err.name === 'InvalidStateError',
	);

	// Next frame applies clamped 0.25 viewport scale to left eye only
	await new Promise((resolve) => {
		session.requestAnimationFrame((_t, frame) => {
			const pose = frame.getViewerPose(localSpace);
			assert.equal(layer.getViewport(pose.views[0]).width, Math.floor(firstFrameLeftWidth * 0.25));
			assert.equal(layer.getViewport(pose.views[1]).width, 1024);
			resolve();
		});
	});

	// Visibility hidden -> getViewerPose & getPose return null + visibilitychange event
	const visEvents = [];
	session.addEventListener('visibilitychange', (e) => visEvents.push(e.session.visibilityState));
	backend.setVisibility(session.__sessionId, 'hidden');
	await new Promise((resolve) => {
		session.requestAnimationFrame((_t, frame) => {
			assert.equal(session.visibilityState, 'hidden');
			assert.equal(frame.getViewerPose(localSpace), null);
			assert.equal(frame.getPose(localSpace, localSpace), null);
			resolve();
		});
	});
	assert.deepEqual(visEvents, ['hidden']);

	await session.end();
	await otherSession.end();
});

// =============================================================================
// 7. XRWebGLLayer validation, opaque FBO lifecycle, fixedFoveation & static method
// =============================================================================

test('XRWebGLLayer validates context/session, manages opaque FBO lifecycle, and clamps fixedFoveation', async () => {
	const backend = createMockEmulatedBackend();
	const system = createXRSystem(backend);
	const vr = await system.requestSession('immersive-vr');
	const inline = await system.requestSession('inline');

	assert.throws(() => XRWebGLLayer.getNativeFramebufferScaleFactor({}), TypeError);
	assert.equal(XRWebGLLayer.getNativeFramebufferScaleFactor(vr), 1.0);

	// Context not xrCompatible rejected for immersive, allowed for inline
	const nonXrGl = createMockWebGLContext({ xrCompatible: false });
	assert.throws(
		() => new XRWebGLLayer(vr, nonXrGl),
		(err) => err.name === 'InvalidStateError',
	);
	const inlineLayer = new XRWebGLLayer(inline, nonXrGl);
	assert.equal(inlineLayer.framebuffer, null);
	assert.equal(inlineLayer.framebufferWidth, 800);
	assert.equal(inlineLayer.framebufferHeight, 600);

	// Lost context rejected
	const lostGl = createMockWebGLContext({ xrCompatible: true, lost: true });
	assert.throws(
		() => new XRWebGLLayer(vr, lostGl),
		(err) => err.name === 'InvalidStateError',
	);

	// Invalid framebufferScaleFactor rejected with TypeError
	const gl = createMockWebGLContext({ xrCompatible: true });
	assert.throws(() => new XRWebGLLayer(vr, gl, { framebufferScaleFactor: 0 }), TypeError);
	assert.throws(() => new XRWebGLLayer(vr, gl, { framebufferScaleFactor: -0.5 }), TypeError);
	assert.throws(() => new XRWebGLLayer(vr, gl, { framebufferScaleFactor: Number.NaN }), TypeError);
	assert.throws(() => new XRWebGLLayer(vr, gl, { framebufferScaleFactor: Number.POSITIVE_INFINITY }), TypeError);

	// Immersive layer creates swapchain & opaque FBO
	const vrLayer = new XRWebGLLayer(vr, gl, { framebufferScaleFactor: 0.5 });
	assert.ok(vrLayer.framebuffer && vrLayer.framebuffer.opaque === true);
	assert.equal(vrLayer.framebufferWidth, 1024);
	assert.equal(vrLayer.framebufferHeight, 512);
	assert.equal(backend.createdSwapchains.length, 1);

	// fixedFoveation clamping
	vrLayer.fixedFoveation = 2.5;
	assert.equal(vrLayer.fixedFoveation, 1);
	vrLayer.fixedFoveation = -1;
	assert.equal(vrLayer.fixedFoveation, 0);
	vrLayer.fixedFoveation = 0.5;
	assert.equal(vrLayer.fixedFoveation, 0.5);

	// FBO active toggled and flushed around rAF
	vr.updateRenderState({ baseLayer: vrLayer });
	let activeDuringCallback = false;
	await new Promise((resolve) => {
		vr.requestAnimationFrame(() => {
			activeDuringCallback = vrLayer.framebuffer.active;
			resolve();
		});
	});
	assert.equal(activeDuringCallback, true);
	assert.equal(vrLayer.framebuffer.active, false);
	assert.deepEqual(backend.endedFrames.at(-1), { sessionId: vr.__sessionId, rendered: true });

	// Session end destroys swapchain & opaque FBO and sets native scale factor to 0
	await vr.end();
	assert.equal(XRWebGLLayer.getNativeFramebufferScaleFactor(vr), 0.0);
	assert.equal(backend.destroyedSwapchains.length, 1);
	assert.ok(gl.log.some((entry) => entry[0] === 'destroyFbo'));

	// Creating layer on ended session -> InvalidStateError
	assert.throws(
		() => new XRWebGLLayer(vr, gl),
		(err) => err.name === 'InvalidStateError',
	);

	await inline.end();
});

// =============================================================================
// 8. Input sources, WebXR Gamepad shape & input event XRFrame guards
// =============================================================================

test('inputSources, WebXR Gamepad shape, select/squeeze ordering, and non-animationFrame XRFrame', async () => {
	const backend = createMockEmulatedBackend();
	const system = createXRSystem(backend);
	const session = await system.requestSession('immersive-vr');
	const localSpace = await session.requestReferenceSpace('local');

	const changeEvents = [];
	const actionLog = [];

	session.addEventListener('inputsourceschange', (ev) => {
		assert.ok(ev instanceof XRInputSourcesChangeEvent);
		changeEvents.push({ added: ev.added.length, removed: ev.removed.length });
	});

	for (const evType of ['selectstart', 'select', 'selectend', 'squeezestart', 'squeeze', 'squeezeend']) {
		session.addEventListener(evType, (ev) => {
			assert.ok(ev instanceof XRInputSourceEvent);
			// Input event frame MUST allow getPose() but FORBID getViewerPose()!
			const rayPose = ev.frame.getPose(ev.inputSource.targetRaySpace, localSpace);
			assert.ok(rayPose instanceof XRPose);
			assert.ok(Math.abs(rayPose.transform.position.x - 0.3) < 1e-5);
			assert.throws(
				() => ev.frame.getViewerPose(localSpace),
				(err) => err.name === 'InvalidStateError',
			);
			actionLog.push(evType);
		});
	}

	const rightId = backend.addInputSource(session.__sessionId, 'right', 'tracked-pointer', ['oculus-touch-v3']);
	backend.triggerSelect(session.__sessionId, rightId, false);
	backend.triggerSqueeze(session.__sessionId, rightId, true); // cancelled: squeeze skipped!

	await nextFrame(session);

	assert.deepEqual(changeEvents, [{ added: 1, removed: 0 }]);
	assert.deepEqual(actionLog, ['selectstart', 'select', 'selectend', 'squeezestart', 'squeezeend']);

	// XRInputSourceArray iteration & indexing
	assert.ok(session.inputSources instanceof XRInputSourceArray);
	assert.equal(session.inputSources.length, 1);
	const src = session.inputSources[0];
	assert.ok(src instanceof XRInputSource);
	assert.equal(src.handedness, 'right');
	assert.equal(src.targetRayMode, 'tracked-pointer');
	assert.ok(src.gripSpace instanceof XRSpace);
	assert.deepEqual(Array.from(src.profiles), ['oculus-touch-v3']);
	assert.deepEqual(Array.from(session.inputSources), [src]);
	assert.deepEqual(Array.from(session.inputSources.keys()), [0]);
	assert.deepEqual(Array.from(session.inputSources.values()), [src]);
	assert.deepEqual(Array.from(session.inputSources.entries()), [[0, src]]);

	// WebXR Gamepad Module shape
	assert.ok(src.gamepad);
	assert.equal(src.gamepad.id, '');
	assert.equal(src.gamepad.index, -1);
	assert.equal(src.gamepad.mapping, 'xr-standard');
	assert.equal(src.gamepad.connected, true);
	assert.equal(src.gamepad.buttons.length, 2);
	assert.equal(src.gamepad.buttons[1].pressed, true);
	assert.deepEqual(Array.from(src.gamepad.axes), [0, 0, 0.5, -0.25]);

	// Remove source -> inputsourceschange removed
	backend.removeInputSource(session.__sessionId, rightId);
	await nextFrame(session);
	assert.equal(session.inputSources.length, 0);
	assert.deepEqual(changeEvents[1], { added: 0, removed: 1 });

	await session.end();
});

// =============================================================================
// 9. Target frame rate, cancelAnimationFrame, end idempotency, N-API adapter, globals
// =============================================================================

test('updateTargetFrameRate, cancelAnimationFrame, end idempotency, NativeBackend, and globals', async () => {
	const backend = createMockEmulatedBackend();
	const system = createXRSystem(backend);
	const session = await system.requestSession('immersive-vr');

	// Frame rate update
	const rateChanges = [];
	session.onframeratechange = (ev) => rateChanges.push(ev.session.frameRate);
	assert.equal(session.frameRate, 90);
	await assert.rejects(
		() => session.updateTargetFrameRate(144),
		(err) => err.name === 'InvalidStateError',
	);
	await session.updateTargetFrameRate(120);
	assert.equal(session.frameRate, 120);
	assert.deepEqual(rateChanges, [120]);

	// cancelAnimationFrame skips cancelled callback
	let ranCancelled = false;
	let ranActive = false;
	const cancelId = session.requestAnimationFrame(() => {
		ranCancelled = true;
	});
	session.cancelAnimationFrame(cancelId);
	await new Promise((resolve) => {
		session.requestAnimationFrame(() => {
			ranActive = true;
			resolve();
		});
	});
	assert.equal(ranCancelled, false);
	assert.equal(ranActive, true);

	// end() is idempotent and fires 'end' exactly once
	let endCount = 0;
	session.addEventListener('end', (ev) => {
		assert.ok(ev instanceof XRSessionEvent);
		assert.equal(ev.session, session);
		endCount++;
	});
	const p1 = session.end();
	const p2 = session.end();
	assert.equal(p1, p2);
	await p1;
	assert.equal(endCount, 1);
	assert.equal(
		session.requestAnimationFrame(() => {}),
		0,
	);

	// NativeBackend decodes sessions and maps native error strings to DOMExceptions
	const nativeBackend = new NativeBackend({
		runtimeInfo: () => 'openxr\nMonado',
		isSessionSupported: (mode) => mode < 2,
		requestSession: (_mode, required) => {
			if (required & 0b1000) throw new Error('NotSupportedError: no bounds');
			return new Float64Array([7, 0, 1, 0, required, 1800, 1700, 0, 90, 72, 90]);
		},
		endSession: () => {},
	});
	assert.deepEqual(nativeBackend.runtimeInfo(), { backend: 'openxr', runtimeName: 'Monado' });
	const nativeSystem = createXRSystem(nativeBackend);
	for (const feature of ['bounded-floor', 'not-a-feature']) {
		await assert.rejects(
			() => nativeSystem.requestSession('immersive-vr', { requiredFeatures: [feature] }),
			(err) => err.name === 'NotSupportedError',
		);
	}
	const nativeSession = await nativeSystem.requestSession('immersive-vr', { requiredFeatures: ['local-floor'], optionalFeatures: ['not-a-feature'] });
	assert.deepEqual(nativeSession.enabledFeatures, ['viewer', 'local', 'local-floor']);
	assert.equal(nativeSession.interactionMode, 'world-space');
	assert.deepEqual(Array.from(nativeSession.supportedFrameRates), [72, 90]);
	await nativeSession.end();

	// __setXRBackendForTesting emits devicechange on singleton xr & installWebXRGlobals registers classes
	let deviceChanged = 0;
	xr.ondevicechange = () => deviceChanged++;
	__setXRBackendForTesting(new InlineFallbackBackend());
	assert.equal(deviceChanged, 1);

	const fakeTarget = { navigator: {} };
	installWebXRGlobals(fakeTarget);
	assert.equal(fakeTarget.navigator.xr, xr);
	assert.equal(fakeTarget.XRSystem, XRSystem);
	assert.equal(fakeTarget.XRRigidTransform, XRRigidTransform);
	assert.equal(fakeTarget.XRWebGLLayer, XRWebGLLayer);
	assert.equal(fakeTarget.XRBoundedReferenceSpace, XRBoundedReferenceSpace);
	assert.equal(fakeTarget.XRInputSourceArray, XRInputSourceArray);
});

// =============================================================================
// 10. Inline orientation, projection matrix FOV update, and DOMPointReadOnly fallback
// =============================================================================

test('inline session updates projectionMatrix from inlineVerticalFieldOfView and handles orientation', async () => {
	const backend = new InlineFallbackBackend();
	const system = createXRSystem(backend);
	const session = await system.requestSession('inline', { optionalFeatures: ['local'] });
	const gl = createMockWebGLContext({ xrCompatible: false, width: 1000, height: 500 });
	const layer = new XRWebGLLayer(session, gl);
	const localSpace = await session.requestReferenceSpace('local');
	const viewerSpace = await session.requestReferenceSpace('viewer');

	// Rotate viewer 90 deg around Y
	const s = Math.SQRT1_2;
	backend.setInlineOrientation(session.__sessionId, 0, s, 0, s);
	session.updateRenderState({ baseLayer: layer, inlineVerticalFieldOfView: Math.PI / 3 });

	await new Promise((resolve) => {
		session.requestAnimationFrame((_t, frame) => {
			const poseLocal = frame.getViewerPose(localSpace);
			assert.equal(poseLocal.views.length, 1);
			assert.equal(poseLocal.views[0].eye, 'none');
			assert.ok(Math.abs(poseLocal.transform.orientation.y - s) < 1e-5);

			// Expected f = 1 / tan(PI/6) = sqrt(3) ~ 1.73205, aspect = 1000/500 = 2
			const proj = poseLocal.views[0].projectionMatrix;
			const expectedF = 1 / Math.tan(Math.PI / 6);
			assert.ok(Math.abs(proj[5] - expectedF) < 1e-4);
			assert.ok(Math.abs(proj[0] - expectedF / 2) < 1e-4);

			const vp = layer.getViewport(poseLocal.views[0]);
			assert.deepEqual({ x: vp.x, y: vp.y, width: vp.width, height: vp.height }, { x: 0, y: 0, width: 1000, height: 500 });

			// In viewer space, viewer pose is identity
			const poseViewer = frame.getViewerPose(viewerSpace);
			assert.ok(Math.abs(poseViewer.transform.orientation.w - 1) < 1e-5);
			resolve();
		});
	});

	await session.end();
});

test('XRRigidTransform falls back cleanly when global DOMPointReadOnly is unavailable', () => {
	const orig = globalThis.DOMPointReadOnly;
	try {
		globalThis.DOMPointReadOnly = undefined;
		const t = new XRRigidTransform({ x: 1, y: 2, z: 3, w: 1 });
		assert.deepEqual(t.position.toJSON(), { x: 1, y: 2, z: 3, w: 1 });
		assert.deepEqual(t.orientation.toJSON(), { x: 0, y: 0, z: 0, w: 1 });
	} finally {
		globalThis.DOMPointReadOnly = orig;
	}
});

// =============================================================================
// 11. Regression: queued rAF callbacks survive hidden (shouldRender=false) ticks,
//     and __attachXRColorTexture ordering
// =============================================================================

test('queued rAF callbacks survive visibilityState === hidden (shouldRender === false) and fire when visible returns', async () => {
	const baseBackend = createMockEmulatedBackend();
	let hiddenTicks = 0;

	const backend = {
		...baseBackend,
		beginFrame(sessionId) {
			const frame = baseBackend.beginFrame(sessionId);
			if (!frame) return null;
			if (frame.visibilityState === 'hidden') {
				hiddenTicks++;
				return {
					...frame,
					shouldRender: false,
					viewerPose: null,
					views: [],
					colorTexture: 0,
				};
			}
			return frame;
		},
	};

	const gl = createMockWebGLContext({ xrCompatible: true });
	gl.__attachXRColorTexture = (fbo, tex) => {
		gl.log.push(['attachColorTex', fbo.id, tex]);
	};

	const system = createXRSystem(backend);
	const session = await system.requestSession('immersive-vr');

	const localSpace = await session.requestReferenceSpace('local');
	const layer = new XRWebGLLayer(session, gl);
	session.updateRenderState({ baseLayer: layer });

	const visEvents = [];
	let hiddenNotifiedResolve;
	const hiddenNotified = new Promise((resolve) => {
		hiddenNotifiedResolve = resolve;
	});
	session.addEventListener('visibilitychange', (ev) => {
		visEvents.push(ev.session.visibilityState);
		if (ev.session.visibilityState === 'hidden') {
			hiddenNotifiedResolve();
		}
	});

	// Transition to hidden BEFORE queueing rAF; callback MUST NOT fire while hidden
	// and MUST survive until visibility returns to 'visible'.
	backend.setVisibility(session.__sessionId, 'hidden');

	let callbackRan = false;
	let cancelledRan = false;
	let poseViewsCount = 0;
	let callbackDoneResolve;
	const callbackDone = new Promise((resolve) => {
		callbackDoneResolve = resolve;
	});

	const cancelledId = session.requestAnimationFrame(() => {
		cancelledRan = true;
	});
	session.requestAnimationFrame((_time, frame) => {
		callbackRan = true;
		const pose = frame.getViewerPose(localSpace);
		poseViewsCount = pose ? pose.views.length : 0;
		callbackDoneResolve();
	});

	// Wait for at least one hidden tick to process visibilitychange & endFrame
	await hiddenNotified;
	assert.equal(session.visibilityState, 'hidden');
	assert.ok(hiddenTicks >= 1, `expected at least 1 hidden tick, got ${hiddenTicks}`);
	assert.equal(callbackRan, false, 'rAF callback must not execute while shouldRender is false');
	assert.ok(backend.endedFrames.length >= 1, 'endFrame must still be called on hidden ticks');

	// Cancel one callback while hidden
	session.cancelAnimationFrame(cancelledId);

	// Restore visibility to visible — queued callback should fire automatically without re-registering rAF!
	backend.setVisibility(session.__sessionId, 'visible');
	await Promise.race([callbackDone, new Promise((_, reject) => setTimeout(() => reject(new Error('Queued rAF callback was dropped while hidden')), 3000))]);

	assert.equal(callbackRan, true);
	assert.equal(cancelledRan, false);
	assert.equal(session.visibilityState, 'visible');
	assert.equal(poseViewsCount, 2);
	assert.deepEqual(visEvents, ['hidden', 'visible']);

	// Verify __attachXRColorTexture was called BEFORE __setXROpaqueFramebufferActive(fbo, true)
	const attachIdx = gl.log.findIndex((e) => e[0] === 'attachColorTex' && e[2] === 1100);
	const activeIdx = gl.log.findIndex((e) => e[0] === 'setActive' && e[2] === true);
	assert.ok(attachIdx !== -1, 'expected __attachXRColorTexture to be called when colorTexture > 0');
	assert.ok(activeIdx !== -1, 'expected __setXROpaqueFramebufferActive(true) to be called');
	assert.ok(attachIdx < activeIdx, `expected attachColorTex (${attachIdx}) before setActive (${activeIdx})`);

	await session.end();
});

// =============================================================================
// 12. Phase 5C Regression Tests (Review Findings #3, #7, #8, #9, #10, #11)
// =============================================================================

test('XRWebGLLayer.getViewport does not double-scale for framebufferScaleFactor 0.5 and 1.5', async () => {
	const backend = createMockEmulatedBackend();
	const system = createXRSystem(backend);
	const session = await system.requestSession('immersive-vr');
	const localSpace = await session.requestReferenceSpace('local');
	const gl = createMockWebGLContext({ xrCompatible: true });

	// Scale factor 0.5: recommended 2048x1024 -> swapchain 1024x512 -> stereo viewports 512x512 (NOT 256x256!)
	const halfLayer = new XRWebGLLayer(session, gl, { framebufferScaleFactor: 0.5 });
	assert.equal(halfLayer.framebufferWidth, 1024);
	assert.equal(halfLayer.framebufferHeight, 512);
	session.updateRenderState({ baseLayer: halfLayer });

	await new Promise((resolve, reject) => {
		session.requestAnimationFrame((_t, frame) => {
			try {
				const pose = frame.getViewerPose(localSpace);
				const lvp = halfLayer.getViewport(pose.views[0]);
				const rvp = halfLayer.getViewport(pose.views[1]);
				assert.deepEqual({ x: lvp.x, y: lvp.y, width: lvp.width, height: lvp.height }, { x: 0, y: 0, width: 512, height: 512 });
				assert.deepEqual({ x: rvp.x, y: rvp.y, width: rvp.width, height: rvp.height }, { x: 512, y: 0, width: 512, height: 512 });
				resolve();
			} catch (err) {
				reject(err);
			}
		});
	});

	// Scale factor 1.5: recommended 2048x1024 -> swapchain 3072x1536 -> viewports stay within [0, framebufferWidth]
	const hiLayer = new XRWebGLLayer(session, gl, { framebufferScaleFactor: 1.5 });
	assert.equal(hiLayer.framebufferWidth, 3072);
	assert.equal(hiLayer.framebufferHeight, 1536);
	session.updateRenderState({ baseLayer: hiLayer });

	await new Promise((resolve, reject) => {
		session.requestAnimationFrame((_t, frame) => {
			try {
				const pose = frame.getViewerPose(localSpace);
				const lvp = hiLayer.getViewport(pose.views[0]);
				const rvp = hiLayer.getViewport(pose.views[1]);
				assert.deepEqual({ x: lvp.x, y: lvp.y, width: lvp.width, height: lvp.height }, { x: 0, y: 0, width: 1536, height: 1536 });
				assert.deepEqual({ x: rvp.x, y: rvp.y, width: rvp.width, height: rvp.height }, { x: 1536, y: 0, width: 1536, height: 1536 });
				assert.ok(lvp.x >= 0 && lvp.x + lvp.width <= hiLayer.framebufferWidth);
				assert.ok(rvp.x >= 0 && rvp.x + rvp.width <= hiLayer.framebufferWidth);
				assert.ok(lvp.y >= 0 && lvp.y + lvp.height <= hiLayer.framebufferHeight);
				assert.ok(rvp.y >= 0 && rvp.y + rvp.height <= hiLayer.framebufferHeight);
				resolve();
			} catch (err) {
				reject(err);
			}
		});
	});

	await session.end();
});

test('updateRenderState accepts depthFar: Infinity per W3C WebXR §8.2', async () => {
	const backend = createMockEmulatedBackend();
	const system = createXRSystem(backend);
	const session = await system.requestSession('immersive-vr');
	const localSpace = await session.requestReferenceSpace('local');

	session.updateRenderState({ depthNear: 0.25, depthFar: Number.POSITIVE_INFINITY });

	let observedFar = 0;
	let proj = null;
	await new Promise((resolve) => {
		session.requestAnimationFrame((_t, frame) => {
			observedFar = session.renderState.depthFar;
			const pose = frame.getViewerPose(localSpace);
			proj = pose.views[0].projectionMatrix;
			resolve();
		});
	});

	assert.equal(observedFar, Number.POSITIVE_INFINITY);
	assert.equal(session.renderState.depthFar, Number.POSITIVE_INFINITY);
	assert.equal(backend.sessions.get(session.__sessionId).depthFar, Number.POSITIVE_INFINITY);
	// Infinite far plane OpenGL perspective matrix has m[10] = -1, m[14] = -2 * depthNear
	assert.equal(proj[10], -1);
	assert.ok(Math.abs(proj[14] - -0.5) < 1e-5);

	await session.end();
});

test('updateTargetFrameRate rejects with InvalidStateError when backend returns NaN or <= 0', async () => {
	const baseBackend = createMockEmulatedBackend();
	let nextReturn = Number.NaN;
	const backend = {
		...baseBackend,
		updateTargetFrameRate() {
			return nextReturn;
		},
	};
	const system = createXRSystem(backend);
	const session = await system.requestSession('immersive-vr');

	const rateEvents = [];
	session.onframeratechange = (ev) => rateEvents.push(ev.session.frameRate);
	assert.equal(session.frameRate, 90);

	// Backend returns NaN (Android/iOS native rejection sentinel)
	nextReturn = Number.NaN;
	await assert.rejects(
		() => session.updateTargetFrameRate(120),
		(err) => err.name === 'InvalidStateError',
	);
	assert.equal(session.frameRate, 90);
	assert.deepEqual(rateEvents, []);

	// Backend returns 0
	nextReturn = 0;
	await assert.rejects(
		() => session.updateTargetFrameRate(120),
		(err) => err.name === 'InvalidStateError',
	);
	assert.equal(session.frameRate, 90);
	assert.deepEqual(rateEvents, []);

	// Backend returns negative value
	nextReturn = -60;
	await assert.rejects(
		() => session.updateTargetFrameRate(72),
		(err) => err.name === 'InvalidStateError',
	);
	assert.equal(session.frameRate, 90);
	assert.deepEqual(rateEvents, []);

	await session.end();
});

test('XRWebGLLayer.__destroy deactivates opaque FBO before marking destroyed', async () => {
	const backend = createMockEmulatedBackend();
	const system = createXRSystem(backend);
	const session = await system.requestSession('immersive-vr');
	const gl = createMockWebGLContext({ xrCompatible: true });
	const layer = new XRWebGLLayer(session, gl);

	layer.__beginFrame({ colorTexture: 0 });
	assert.equal(layer.framebuffer.active, true);
	gl.log.length = 0;

	layer.__destroy();
	assert.equal(layer.framebuffer.active, false);
	const deactivateIdx = gl.log.findIndex((e) => e[0] === 'setActive' && e[2] === false);
	const destroyIdx = gl.log.findIndex((e) => e[0] === 'destroyFbo');
	assert.ok(deactivateIdx !== -1, 'expected __setXROpaqueFramebufferActive(false) to be called during __destroy()');
	assert.ok(destroyIdx !== -1, 'expected __destroyXROpaqueFramebuffer to be called during __destroy()');
	assert.ok(deactivateIdx < destroyIdx, 'expected deactivation before FBO destruction');

	await session.end();
});

test('transient-pointer selectstart -> select -> selectend fires even when source is removed on the same frame', async () => {
	const backend = createMockEmulatedBackend();
	const system = createXRSystem(backend);
	const session = await system.requestSession('immersive-ar');

	const events = [];
	const seenSources = [];
	session.addEventListener('inputsourceschange', (ev) => {
		events.push(`change:+${ev.added.length}/-${ev.removed.length}`);
	});
	for (const kind of ['selectstart', 'select', 'selectend']) {
		session.addEventListener(kind, (ev) => {
			assert.ok(ev instanceof XRInputSourceEvent);
			assert.equal(ev.inputSource.targetRayMode, 'transient-pointer');
			events.push(kind);
			seenSources.push(ev.inputSource);
		});
	}

	// Frame 1: transient-pointer source appears
	const tapId = backend.addInputSource(session.__sessionId, 'none', 'transient-pointer', ['generic-touchscreen']);
	await nextFrame(session);
	assert.equal(session.inputSources.length, 1);

	// Frame 2: selectstart -> select -> selectend AND source removal occur on the same tick
	backend.triggerSelect(session.__sessionId, tapId, false);
	backend.removeInputSource(session.__sessionId, tapId);
	await nextFrame(session);

	assert.equal(session.inputSources.length, 0);
	assert.deepEqual(events, ['change:+1/-0', 'change:+0/-1', 'selectstart', 'select', 'selectend']);
	assert.equal(seenSources.length, 3);
	assert.equal(seenSources[0], seenSources[1]);
	assert.equal(seenSources[1], seenSources[2]);

	await session.end();
});

test('colorTextureD3D11 attaches D3D11 texture before activating opaque FBO when colorTexture === 0', async () => {
	const baseBackend = createMockEmulatedBackend();
	const backend = {
		...baseBackend,
		beginFrame(sessionId) {
			const frame = baseBackend.beginFrame(sessionId);
			if (!frame) return null;
			return {
				...frame,
				colorTexture: 0,
				colorTextureD3D11: 0x12345678,
			};
		},
	};

	const gl = createMockWebGLContext({ xrCompatible: true });
	gl.__attachXRColorTexture = (fbo, tex) => {
		gl.log.push(['attachColorTex', fbo.id, tex]);
	};
	gl.__attachXRD3D11Texture = (fbo, handle) => {
		gl.log.push(['attachD3D11Tex', fbo.id, handle]);
	};

	const system = createXRSystem(backend);
	const session = await system.requestSession('immersive-vr');
	const layer = new XRWebGLLayer(session, gl);
	session.updateRenderState({ baseLayer: layer });

	await nextFrame(session);

	const d3dIdx = gl.log.findIndex((e) => e[0] === 'attachD3D11Tex' && e[2] === 0x12345678);
	const glTexIdx = gl.log.findIndex((e) => e[0] === 'attachColorTex');
	const activeIdx = gl.log.findIndex((e) => e[0] === 'setActive' && e[2] === true);
	assert.equal(glTexIdx, -1, 'should not attach GL color texture when colorTexture === 0');
	assert.ok(d3dIdx !== -1, 'expected __attachXRD3D11Texture to be called with colorTextureD3D11');
	assert.ok(activeIdx !== -1, 'expected __setXROpaqueFramebufferActive(true) to be called');
	assert.ok(d3dIdx < activeIdx, `expected attachD3D11Tex (${d3dIdx}) before setActive (${activeIdx})`);

	await session.end();
});

test('rAF callbacks wait out frames the runtime has nothing for', async () => {
	const base = createMockEmulatedBackend();
	let empty = 3;
	const backend = { ...base, beginFrame: (sessionId) => (empty-- > 0 ? null : base.beginFrame(sessionId)) };
	const session = await createXRSystem(backend).requestSession('immersive-vr');
	const { frame } = await nextFrame(session);
	assert.ok(frame instanceof XRFrame);
	assert.ok(empty <= 0);
	await session.end();
});

test('an AR layer that is the canvas has no framebuffer, follows its size, and forwards touches', async () => {
	const base = createMockEmulatedBackend();
	const touches = [];
	const cameras = [];
	const backend = {
		...base,
		requestSession: (...args) => ({ ...base.requestSession(...args), rendersToCanvas: true }),
		touch: (sessionId, ...touch) => touches.push(touch),
		showCamera: (canvas) => cameras.push(canvas),
	};
	const session = await createXRSystem(backend).requestSession('immersive-ar');
	const listeners = new Map();
	const canvas = {
		clientWidth: 200,
		clientHeight: 100,
		addEventListener: (type, listener) => listeners.set(type, listener),
		removeEventListener: (type, listener) => listeners.get(type) === listener && listeners.delete(type),
	};
	const gl = Object.assign(createMockWebGLContext({ width: 400, height: 200 }), { canvas });
	const layer = new XRWebGLLayer(session, gl);
	assert.equal(layer.framebuffer, null);
	assert.deepEqual(cameras, [canvas]);

	gl.drawingBufferWidth = 200;
	gl.drawingBufferHeight = 400;
	assert.equal(layer.framebufferWidth, 200);
	session.updateRenderState({ baseLayer: layer });
	await nextFrame(session);
	const sizes = backend.createdSwapchains.map(({ width, height }) => [width, height]);
	assert.deepEqual(sizes, [
		[400, 200],
		[200, 400],
	]);

	listeners.get('pointerdown')({ pointerId: 3, clientX: 150, clientY: 25 });
	listeners.get('pointerup')({ pointerId: 3, clientX: 100, clientY: 50 });
	assert.deepEqual(touches, [
		[3, 0, 0.5, 0.5],
		[3, 2, 0, 0],
	]);
	await session.end();
	assert.equal(listeners.size, 0);
});

test('an immersive space is opened first, and only for sessions that can use it', async () => {
	const calls = [];
	let backendName = 'compositor-services';
	let opens = true;
	const module = {
		runtimeInfo: () => `${backendName}\n`,
		requestSession: (mode, required) => {
			calls.push(`request ${mode}`);
			return Float64Array.of(1, 0, 1, 0, required, 80, 30, 0, NaN);
		},
		endSession: () => calls.push('end'),
	};
	const openSpace = async () => {
		await new Promise((resolve) => setTimeout(resolve, 5));
		calls.push('open');
		if (!opens) throw new Error('It did not open');
	};
	const system = createXRSystem(new NativeBackend(module, { openSpace }));
	const request = async (features) => {
		calls.length = 0;
		const session = await system.requestSession('immersive-vr', { requiredFeatures: features });
		await session.end();
		return calls.slice();
	};
	assert.deepEqual(await request(['webgpu']), ['open', 'request 1', 'end']);
	assert.deepEqual(await request([]), ['request 1', 'end']);
	backendName = 'emulated';
	assert.deepEqual(await request(['webgpu']), ['request 1', 'end']);
	backendName = 'compositor-services';
	opens = false;
	await assert.rejects(request(['webgpu']), { name: 'NotSupportedError' });
	assert.deepEqual(calls, ['open']);
	opens = true;
	assert.deepEqual(await request(['webgpu']), ['open', 'request 1', 'end']);
});

test('a WebGPU layer has as many array layers as the headset draws views', async () => {
	for (const layers of [1, 2]) {
		const base = createMockEmulatedBackend();
		const backend = {
			...base,
			requestSession: (mode) => ({ ...base.requestSession(mode, [], []), enabledFeatures: ['viewer', 'local', 'webgpu'] }),
			createGPUSwapchain: () => ({ swapchainId: 9, width: 40, height: 30, layers }),
		};
		const session = await createXRSystem(backend).requestSession('immersive-vr', { requiredFeatures: ['webgpu'] });
		const binding = new XRGPUBinding(session, { __xrCompatible: true });
		assert.equal(binding.getPreferredColorFormat(), 'rgba8unorm');
		const layer = binding.createProjectionLayer({ colorFormat: 'rgba8unorm' });
		assert.deepEqual([layer.textureWidth, layer.textureHeight, layer.textureArrayLength], [40, 30, layers]);
		await session.end();
	}
});

test('a WebGPU AR layer draws to the canvas configured with its device', async () => {
	const base = createMockEmulatedBackend();
	const backend = {
		...base,
		preferredColorFormat: 'bgra8unorm',
		requestSession: (mode) => ({ ...base.requestSession(mode, [], []), enabledFeatures: ['viewer', 'local', 'webgpu'], rendersToCanvas: true }),
	};
	const session = await createXRSystem(backend).requestSession('immersive-ar', { requiredFeatures: ['webgpu'] });
	const device = {
		__xrCompatible: true,
		depths: [],
		createTexture({ size }) {
			const texture = { size, destroyed: false, destroy: () => (texture.destroyed = true) };
			this.depths.push(texture);
			return texture;
		},
	};
	const binding = new XRGPUBinding(session, device);
	const init = { colorFormat: binding.getPreferredColorFormat(), depthStencilFormat: 'depth24plus' };
	assert.throws(() => binding.createProjectionLayer(init), { name: 'InvalidStateError' });

	const canvas = { width: 400, height: 200 };
	device.__canvasContext = { canvas, getCurrentTexture: () => ({ format: 'bgra8unorm' }) };
	const layer = binding.createProjectionLayer(init);
	assert.equal(layer.textureArrayLength, 1);
	session.updateRenderState({ layers: [layer] });
	const space = await session.requestReferenceSpace('local');
	const draw = () => new Promise((resolve) => session.requestAnimationFrame((_time, frame) => resolve(binding.getViewSubImage(layer, frame.getViewerPose(space).views[0]))));

	const first = await draw();
	assert.equal(first.colorTexture.format, 'bgra8unorm');
	assert.deepEqual(first.depthStencilTexture.size, [400, 200, 1]);
	Object.assign(canvas, { width: 200, height: 400 });
	const second = await draw();
	assert.notEqual(second.colorTexture, first.colorTexture);
	assert.deepEqual(second.depthStencilTexture.size, [200, 400, 1]);
	assert.ok(first.depthStencilTexture.destroyed);
	await nextFrame(session);
	assert.deepEqual(
		base.endedFrames.map(({ rendered }) => rendered),
		[true, true, false],
	);
	await session.end();
	assert.ok(second.depthStencilTexture.destroyed);
});

test('bounded-floor is refused while no bounds are set up', async () => {
	const backend = { ...createMockEmulatedBackend(), getBoundsGeometry: () => null };
	const session = await createXRSystem(backend).requestSession('immersive-vr', { optionalFeatures: ['bounded-floor'] });
	await assert.rejects(
		() => session.requestReferenceSpace('bounded-floor'),
		(err) => err.name === 'NotSupportedError',
	);
	await session.end();
});
