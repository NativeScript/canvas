import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import url from 'node:url';

const here = path.dirname(url.fileURLToPath(import.meta.url));
const root = path.resolve(here, '../../..');

const names = {
	win32: 'canvas_webxr_napi.dll',
	darwin: 'libcanvas_webxr_napi.dylib',
	linux: 'libcanvas_webxr_napi.so',
};
const file = names[process.platform];

const candidates = [
	process.env.CANVAS_WEBXR_NAPI_ADDON,
	path.join(root, 'target', 'debug', file),
	path.join(root, 'target', 'release-napi', file),
].filter(Boolean);

function loadAddon() {
	const found = candidates.find((f) => fs.existsSync(f));
	if (!found) {
		throw new Error(`canvas-webxr-napi addon not built (looked in ${candidates.join(', ')})`);
	}
	const mod = { exports: {} };
	process.dlopen(mod, found);
	return mod.exports;
}

const xr = loadAddon();

test('production mode defaults to non-emulated and supports inline without panicking', () => {
	xr.xrSetEmulated(false);
	const info = xr.xrRuntimeInfo();
	assert.equal(info.emulated, false);
	assert.equal(typeof info.openxrAvailable, 'boolean');
	assert.ok(['inline', 'openxr'].includes(info.backend));

	assert.equal(xr.xrIsSessionSupported('inline'), true);
	if (!info.openxrAvailable) {
		assert.equal(xr.xrIsSessionSupported('immersive-vr'), false);
		assert.equal(xr.xrIsSessionSupported('immersive-ar'), false);
	}

	const session = xr.xrRequestSession('inline', [], ['local'], null);
	assert.ok(session.sessionId > 0);
	assert.equal(session.mode, 'inline');
	assert.equal(session.environmentBlendMode, 'opaque');
	assert.equal(session.interactionMode, 'screen-space');
	assert.ok(session.enabledFeatures.includes('viewer'));
	assert.ok(session.enabledFeatures.includes('local'));

	xr.xrUpdateRenderState(session.sessionId, 0.2, 500.0, Math.PI / 3);
	xr.xrSetInlineOrientation(session.sessionId, 0, Math.SQRT1_2, 0, Math.SQRT1_2);

	const frame = xr.xrBeginFrame(session.sessionId);
	assert.ok(frame);
	assert.equal(frame.shouldRender, true);
	assert.equal(frame.views.length, 1);
	assert.equal(frame.views[0].eye, 'none');
	assert.equal(frame.views[0].projectionMatrix.length, 16);
	assert.ok(Math.abs(frame.viewerPose.orientation[1] - Math.SQRT1_2) < 1e-5);
	xr.xrEndFrame(session.sessionId, 0);

	// Unsupported required feature rejects
	assert.throws(
		() => xr.xrRequestSession('inline', ['bounded-floor'], [], null),
		/NotSupportedError/
	);

	xr.xrEndSession(session.sessionId);
	assert.equal(xr.xrBeginFrame(session.sessionId), null);
});

test('emulated mode supports immersive-vr/ar, stereo views, bounds, inputs, events, and concurrency', () => {
	xr.xrSetEmulated(true);
	try {
		const info = xr.xrRuntimeInfo();
		assert.equal(info.emulated, true);
		assert.equal(info.backend, 'emulated');
		assert.equal(xr.xrIsSessionSupported('immersive-vr'), true);
		assert.equal(xr.xrIsSessionSupported('immersive-ar'), true);

		const vr = xr.xrRequestSession(
			'immersive-vr',
			['local-floor', 'bounded-floor'],
			['unbounded', 'unknown-opt'],
			null
		);
		assert.equal(vr.mode, 'immersive-vr');
		assert.equal(vr.environmentBlendMode, 'opaque');
		assert.equal(vr.interactionMode, 'world-space');
		assert.equal(vr.frameRate, 90);
		assert.deepEqual(vr.supportedFrameRates, [72, 90, 120]);
		assert.ok(vr.enabledFeatures.includes('bounded-floor'));
		assert.ok(vr.enabledFeatures.includes('unbounded'));
		assert.ok(!vr.enabledFeatures.includes('unknown-opt'));

		// Concurrency: second immersive session throws InvalidStateError
		assert.throws(
			() => xr.xrRequestSession('immersive-ar', [], [], null),
			/InvalidStateError/
		);

		const bounds = xr.xrGetBoundsGeometry(vr.sessionId);
		assert.ok(Array.isArray(bounds));
		assert.equal(bounds.length, 16);

		const sc = xr.xrCreateSwapchain(vr.sessionId, 2048, 1024, 1, true, false, true);
		assert.ok(sc.swapchainId > 0);
		assert.equal(sc.width, 2048);
		assert.equal(sc.height, 1024);

		xr.xrEmulatedSetViewerPose(vr.sessionId, [0.5, 0.1, -1.0], [0, 0, 0, 1]);
		const srcId = xr.xrEmulatedAddInputSource(
			vr.sessionId,
			'left',
			'tracked-pointer',
			['oculus-touch-v3']
		);
		assert.ok(srcId > 0);

		xr.xrEmulatedTriggerSelect(vr.sessionId, srcId, false);
		xr.xrEmulatedTriggerSqueeze(vr.sessionId, srcId, true);
		xr.xrEmulatedTriggerReset(vr.sessionId);

		const frame = xr.xrBeginFrame(vr.sessionId);
		assert.ok(frame);
		assert.equal(frame.shouldRender, true);
		assert.equal(frame.floorOffsetY, 1.6);
		assert.equal(frame.views.length, 2);
		assert.equal(frame.views[0].eye, 'left');
		assert.equal(frame.views[1].eye, 'right');
		assert.equal(frame.views[0].viewport.width, 1024);
		assert.equal(frame.views[1].viewport.x, 1024);
		assert.ok(Math.abs(frame.views[1].position[0] - frame.views[0].position[0] - 0.064) < 1e-6);
		assert.equal(frame.inputSources.length, 1);
		assert.equal(frame.inputSources[0].handedness, 'left');
		assert.ok(frame.inputSources[0].gamepad.connected);
		xr.xrEndFrame(vr.sessionId, sc.swapchainId);

		const events = xr.xrPollEvents(vr.sessionId);
		assert.deepEqual(
			events.map((e) => e.kind),
			['inputsourceschange', 'selectstart', 'select', 'selectend', 'squeezestart', 'squeezeend', 'reset']
		);

		assert.equal(xr.xrUpdateTargetFrameRate(vr.sessionId, 120), 120);
		const rateEvents = xr.xrPollEvents(vr.sessionId);
		assert.equal(rateEvents.length, 1);
		assert.equal(rateEvents[0].kind, 'frameratechange');
		assert.equal(rateEvents[0].frameRate, 120);

		xr.xrEmulatedSetVisibility(vr.sessionId, 'hidden');
		const hidden = xr.xrBeginFrame(vr.sessionId);
		assert.equal(hidden.shouldRender, false);
		assert.equal(hidden.viewerPose ?? null, null);

		xr.xrEmulatedRemoveInputSource(vr.sessionId, srcId);
		xr.xrDestroySwapchain(vr.sessionId, sc.swapchainId);
		xr.xrEndSession(vr.sessionId);

		// Now immersive-ar succeeds with alpha-blend
		const ar = xr.xrRequestSession('immersive-ar', [], [], null);
		assert.equal(ar.environmentBlendMode, 'alpha-blend');
		xr.xrEndSession(ar.sessionId);
	} finally {
		xr.xrSetEmulated(false);
	}
});
