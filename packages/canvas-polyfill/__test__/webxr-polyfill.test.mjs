import { test } from 'node:test';
import assert from 'node:assert/strict';
import { fileURLToPath } from 'node:url';
import { build } from 'esbuild';

async function loadModule(relPath, plugins = []) {
	const entry = fileURLToPath(new URL(relPath, import.meta.url));
	const { outputFiles } = await build({
		entryPoints: [entry],
		bundle: true,
		format: 'esm',
		write: false,
		platform: 'neutral',
		plugins,
	});
	return import('data:text/javascript;base64,' + Buffer.from(outputFiles[0].text).toString('base64') + '#' + Math.random());
}

test('DOMPointReadOnly.fromPoint and DOMPoint.fromPoint preserve w coordinate', async () => {
	const { DOMPointReadOnly, DOMPoint } = await loadModule('../DOM/DOMPointReadOnly.ts');

	const fromInit = DOMPointReadOnly.fromPoint({ x: 1, y: 2, z: 3, w: 4 });
	assert.equal(fromInit.x, 1);
	assert.equal(fromInit.y, 2);
	assert.equal(fromInit.z, 3);
	assert.equal(fromInit.w, 4);

	const fromInstance = DOMPointReadOnly.fromPoint(new DOMPointReadOnly(1, 2, 3, 4));
	assert.equal(fromInstance.x, 1);
	assert.equal(fromInstance.y, 2);
	assert.equal(fromInstance.z, 3);
	assert.equal(fromInstance.w, 4);

	const pointFromInstance = DOMPoint.fromPoint(new DOMPoint(5, 6, 7, 8));
	assert.equal(pointFromInstance.x, 5);
	assert.equal(pointFromInstance.y, 6);
	assert.equal(pointFromInstance.z, 7);
	assert.equal(pointFromInstance.w, 8);
});

test('webxr polyfill lazily loads @nativescript/canvas-webxr singleton XRSystem', async () => {
	const fakeWebXR = `
export class XRSystem {}
export const xr = new XRSystem();
`;
	const { getXRSystem } = await loadModule('../webxr.ts', [
		{
			name: 'fake-canvas-webxr',
			setup(b) {
				b.onResolve({ filter: /^@nativescript\/canvas-webxr$/ }, () => ({ path: 'fake-webxr', namespace: 'fake-webxr' }));
				b.onLoad({ filter: /.*/, namespace: 'fake-webxr' }, () => ({ contents: fakeWebXR, loader: 'js' }));
			},
		},
	]);

	const first = getXRSystem();
	const second = getXRSystem();
	assert.ok(first, 'expected singleton XRSystem instance');
	assert.strictEqual(first, second);
});
