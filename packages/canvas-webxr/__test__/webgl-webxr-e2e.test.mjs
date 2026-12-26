import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { createRequire } from 'node:module';

const require = createRequire(import.meta.url);
const here = path.dirname(fileURLToPath(import.meta.url));
const pkgDir = path.resolve(here, '..');
const repoRoot = path.resolve(pkgDir, '../..');

function loadWebXRPackage() {
	const ts = require(path.join(repoRoot, 'node_modules', 'typescript'));
	const outDir = fs.mkdtempSync(path.join(os.tmpdir(), 'canvas-webxr-e2e-'));

	const copyAndTranspile = (srcRoot, relDir = '') => {
		const dir = path.join(srcRoot, relDir);
		for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
			if (entry.name === '__test__' || entry.name === 'platforms' || entry.name === 'typings' || entry.name === 'node_modules') {
				continue;
			}
			const relPath = path.join(relDir, entry.name);
			const fullPath = path.join(srcRoot, relPath);
			if (entry.isDirectory()) {
				copyAndTranspile(srcRoot, relPath);
			} else if (
				entry.name.endsWith('.ts') &&
				!entry.name.endsWith('.d.ts') &&
				!entry.name.endsWith('.android.ts') &&
				!entry.name.endsWith('.ios.ts') &&
				!entry.name.endsWith('.windows.ts') &&
				!entry.name.endsWith('.linux.ts')
			) {
				const source = fs.readFileSync(fullPath, 'utf8');
				const transpiled = ts.transpileModule(source, {
					fileName: fullPath,
					compilerOptions: {
						module: ts.ModuleKind.CommonJS,
						target: ts.ScriptTarget.ES2022,
						esModuleInterop: true,
						strict: false,
					},
				});
				const outPath = path.join(outDir, relPath.replace(/\.ts$/, '.js'));
				fs.mkdirSync(path.dirname(outPath), { recursive: true });
				fs.writeFileSync(outPath, transpiled.outputText, 'utf8');
			}
		}
	};

	copyAndTranspile(pkgDir);
	const loaded = require(path.join(outDir, 'index.js'));
	process.on('exit', () => {
		try {
			fs.rmSync(outDir, { recursive: true, force: true });
		} catch {
			// best-effort cleanup
		}
	});
	return loaded;
}

function loadCanvasNapiAddon() {
	const names = { win32: 'canvas_napi.dll', darwin: 'libcanvas_napi.dylib', linux: 'libcanvas_napi.so' };
	const file = names[process.platform];
	const candidates = [
		process.env.CANVAS_NAPI_ADDON,
		path.join(repoRoot, 'target', 'debug', file),
		path.join(repoRoot, 'target', 'release-napi', file),
	].filter(Boolean);

	if (process.platform === 'win32' && !process.env.CANVAS_ANGLE_DIR) {
		const angleCandidates = [
			path.join(repoRoot, '.angle-prebuilt', `angle-${process.arch}`, 'bin'),
			path.join(repoRoot, 'packages', 'canvas', 'platforms', 'windows', process.arch),
			path.join(repoRoot, 'dist', 'packages', 'canvas', 'platforms', 'windows', process.arch),
		];
		const angle = angleCandidates.find((dir) => fs.existsSync(path.join(dir, 'libGLESv2.dll')));
		if (angle) {
			process.env.CANVAS_ANGLE_DIR = angle;
		}
	}

	const addonPath = candidates.find((p) => fs.existsSync(p));
	if (!addonPath) {
		throw new Error(`canvas-napi addon not found. Checked:\n${candidates.join('\n')}`);
	}
	const mod = { exports: {} };
	process.dlopen(mod, addonPath);
	return { CanvasModule: mod.exports, addonPath };
}

function loadWebXRNapiAddon() {
	const arch = process.arch === 'arm64' ? 'arm64' : 'x64';
	const candidates = [process.env.CANVAS_WEBXR_NAPI_ADDON];
	if (process.platform === 'win32') {
		candidates.push(
			path.join(pkgDir, 'platforms', 'windows', arch, 'canvaswebxr.node'),
			path.join(repoRoot, 'target', 'release-napi', 'canvas_webxr_napi.dll'),
			path.join(repoRoot, 'target', 'debug', 'canvas_webxr_napi.dll')
		);
	} else if (process.platform === 'linux') {
		candidates.push(
			path.join(pkgDir, 'platforms', 'linux', 'lib', arch, 'canvaswebxr.node'),
			path.join(repoRoot, 'target', 'release-napi', 'libcanvas_webxr_napi.so'),
			path.join(repoRoot, 'target', 'debug', 'libcanvas_webxr_napi.so')
		);
	}
	const filtered = candidates.filter(Boolean);
	const addonPath = filtered.find((p) => fs.existsSync(p));
	if (!addonPath) {
		throw new Error(`canvas-webxr-napi addon not found. Checked:\n${filtered.join('\n')}`);
	}
	const mod = { exports: {} };
	process.dlopen(mod, addonPath);
	return { addon: mod.exports, addonPath };
}

function readPixel(gl, x, y) {
	const out = new Uint8Array(4);
	gl.readPixels(x, y, 1, 1, gl.RGBA, gl.UNSIGNED_BYTE, out);
	return Array.from(out);
}

const { CanvasModule, addonPath: canvasAddonPath } = loadCanvasNapiAddon();
const { addon: xrAddon, addonPath: xrAddonPath } = loadWebXRNapiAddon();
const webxr = loadWebXRPackage();
const { xr, loadNativeNapiBackend, __setXRBackendForTesting, XRWebGLLayer, XRViewerPose } = webxr;

const napiBackend = loadNativeNapiBackend(xrAddon);
__setXRBackendForTesting(napiBackend);

test(`Real WebGL2 + WebXR GPU E2E (${path.basename(canvasAddonPath)} + ${path.basename(xrAddonPath)})`, async () => {
	// a. Create a real ANGLE/D3D11 WebGL2 context via canvas-napi
	const gl = CanvasModule.createWebGL2Context({ version: 2 }, 512, 256);
	assert.ok(gl, 'expected real WebGL2RenderingContext from canvas-napi');
	assert.equal(gl.getError(), gl.NO_ERROR);

	// b. Verify xrCompatible starts false, makeXRCompatible() transitions it to true
	assert.equal(gl.getContextAttributes().xrCompatible, false);
	await gl.makeXRCompatible();
	assert.equal(gl.getContextAttributes().xrCompatible, true);

	// c. Verify __getXRGraphicsBinding() returns valid JSON-serializable binding with non-zero handles
	const rawBinding = gl.__getXRGraphicsBinding();
	const bindingJson = typeof rawBinding === 'string' ? rawBinding : JSON.stringify(rawBinding);
	const parsedBinding = JSON.parse(bindingJson);
	assert.ok(parsedBinding && typeof parsedBinding === 'object', 'graphics binding must be valid JSON object');
	assert.ok(
		typeof parsedBinding.eglDisplayPtr === 'number' && parsedBinding.eglDisplayPtr > 0,
		`expected non-zero eglDisplayPtr, got ${parsedBinding.eglDisplayPtr}`
	);
	assert.ok(
		typeof parsedBinding.eglContextPtr === 'number' && parsedBinding.eglContextPtr > 0,
		`expected non-zero eglContextPtr, got ${parsedBinding.eglContextPtr}`
	);
	if (process.platform === 'win32') {
		assert.ok(
			typeof parsedBinding.d3d11DevicePtr === 'number' && parsedBinding.d3d11DevicePtr > 0,
			`expected non-zero d3d11DevicePtr on Windows ANGLE/D3D11, got ${parsedBinding.d3d11DevicePtr}`
		);
	}

	// d. Production check: inline supported, immersive-vr false without OpenXR runtime
	napiBackend.setEmulated(false);
	const prodInfo = napiBackend.runtimeInfo();
	assert.equal(prodInfo.emulated, false);
	assert.equal(await xr.isSessionSupported('inline'), true);
	if (!prodInfo.openxrAvailable) {
		assert.equal(await xr.isSessionSupported('immersive-vr'), false);
	}

	// e. Emulated immersive VR full GPU stereo rendering E2E
	napiBackend.setEmulated(true);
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
		const layer = new XRWebGLLayer(session, gl);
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
					assert.equal(
						gl.getError(),
						gl.INVALID_OPERATION,
						'framebufferRenderbuffer on opaque FBO must yield INVALID_OPERATION'
					);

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
			'leaked XRFrame outside rAF must throw InvalidStateError'
		);
		gl.bindFramebuffer(gl.FRAMEBUFFER, layer.framebuffer);
		assert.equal(
			gl.getError(),
			gl.INVALID_OPERATION,
			'bindFramebuffer(opaque) after rAF exits must yield INVALID_OPERATION'
		);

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

		napiBackend.emulatedSetVisibility(session.__sessionId, 'hidden');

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

		await Promise.race([
			hiddenSeen,
			new Promise((_, reject) => setTimeout(() => reject(new Error('Timed out waiting for visibilityState === hidden')), 3000)),
		]);
		assert.equal(session.visibilityState, 'hidden');
		assert.equal(resumedRan, false, 'queued rAF callback must remain paused while hidden');

		napiBackend.emulatedSetVisibility(session.__sessionId, 'visible');
		await Promise.race([
			resumedDone,
			new Promise((_, reject) => setTimeout(() => reject(new Error('Timed out waiting for queued rAF to resume on visible')), 3000)),
		]);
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
		napiBackend.setEmulated(false);
	}
});
