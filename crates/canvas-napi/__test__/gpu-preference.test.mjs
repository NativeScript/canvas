// The process's GPU preference (Windows): set before the first device, fixed after it.
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import test from 'node:test';
import url from 'node:url';

const skip = process.platform !== 'win32' && 'Direct3D on Windows only';
const file = url.fileURLToPath(import.meta.url);

// Each case needs a process of its own: the preference is process-wide.
function run(scenario, env = {}) {
	const result = spawnSync(process.execPath, [file], {
		env: { ...process.env, ...env, CANVAS_GPU_PREFERENCE_SCENARIO: scenario },
		encoding: 'utf8',
	});
	assert.equal(result.status, 0, result.stdout + result.stderr);
	return JSON.parse(result.stdout.trim().split('\n').pop());
}

const scenario = process.env.CANVAS_GPU_PREFERENCE_SCENARIO;
if (scenario) {
	const { CanvasModule } = await import('./addon.mjs');
	const renderer = () => {
		const gl = CanvasModule.createWebGL2Context({ version: 2 }, 4, 4);
		gl.getExtension('WEBGL_debug_renderer_info');
		return gl.getParameter(0x9246);
	};
	const out = {};
	if (scenario === 'set') {
		out.before = CanvasModule.setGPUPreference('high-performance');
		out.renderer = renderer();
		out.same = CanvasModule.setGPUPreference('high-performance');
		out.other = CanvasModule.setGPUPreference('low-power');
		try {
			CanvasModule.setGPUPreference('fastest');
		} catch (e) {
			out.invalid = e.message;
		}
	} else if (scenario === 'env') {
		out.renderer = renderer();
		out.same = CanvasModule.setGPUPreference('low-power');
		out.other = CanvasModule.setGPUPreference('default');
	} else if (scenario === 'default') {
		out.renderer = renderer();
	}
	console.log(JSON.stringify(out));
} else {
	test('setGPUPreference before the first device; fixed after it', { skip }, () => {
		const out = run('set');
		assert.equal(out.before, true);
		assert.ok(out.renderer, 'renderer');
		assert.equal(out.same, true);
		assert.equal(out.other, false);
		assert.match(out.invalid, /not 'default', 'low-power' or 'high-performance'/);
	});

	test('CANVAS_GPU_PREFERENCE sets it from the environment', { skip }, () => {
		const out = run('env', { CANVAS_GPU_PREFERENCE: 'low-power' });
		assert.ok(out.renderer, 'renderer');
		assert.equal(out.same, true);
		assert.equal(out.other, false);
	});

	test('every preference lands on a hardware adapter', { skip }, (t) => {
		const software = /Microsoft Basic Render|WARP/i;
		const renderers = ['default', 'low-power', 'high-performance'].map((preference) =>
			run(preference === 'default' ? 'default' : 'env', preference === 'default' ? {} : { CANVAS_GPU_PREFERENCE: preference }).renderer,
		);
		console.log(`renderers: ${renderers.join(' | ')}`);
		// Hosted CI runners have no GPU, so every adapter is WARP.
		if (software.test(renderers[0])) {
			t.skip('no hardware adapter');
			return;
		}
		for (const renderer of renderers) {
			assert.doesNotMatch(renderer, software, renderer);
		}
	});
}
