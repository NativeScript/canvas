// When dirty contexts are flushed: once per task, however often the task awaits.
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import test from 'node:test';
import url from 'node:url';

// The scheduler picks its hook when the addon loads, so count calls before importing it.
const scheduled = { setImmediate: 0, queueMicrotask: 0 };
for (const name of Object.keys(scheduled)) {
	const original = globalThis[name];
	globalThis[name] = function (callback, ...args) {
		if (callback?.name === '__canvasFlush') scheduled[name]++;
		return original.call(this, callback, ...args);
	};
}
if (process.env.CANVAS_FRAME_TEST_RAF) globalThis.requestAnimationFrame = (callback) => setTimeout(callback, 16);

const { CanvasModule } = await import('./addon.mjs');

async function drawAwaiting(calls) {
	const ctx = CanvasModule.CanvasRenderingContext2D.withCpu(8, 8, 1, true, 0, 96, 0);
	for (let i = 0; i < calls; i++) {
		ctx.fillRect(0, 0, 8, 8);
		await Promise.resolve();
	}
	await new Promise((resolve) => setImmediate(resolve));
	return { ...scheduled };
}

if (process.env.CANVAS_FRAME_TEST_RAF) {
	process.stdout.write(JSON.stringify(await drawAwaiting(50)));
} else {
	test('without requestAnimationFrame, an awaiting loop flushes once, after the task', async () => {
		assert.deepEqual(await drawAwaiting(50), { setImmediate: 1, queueMicrotask: 0 });
	});

	test('with requestAnimationFrame, the flush stays a microtask', () => {
		const result = spawnSync(process.execPath, [url.fileURLToPath(import.meta.url)], {
			env: { ...process.env, CANVAS_FRAME_TEST_RAF: '1' },
			encoding: 'utf8',
		});
		assert.equal(result.status, 0, result.stderr);
		const counts = JSON.parse(result.stdout);
		assert.equal(counts.setImmediate, 0);
		assert.ok(counts.queueMicrotask > 1, `queueMicrotask ${counts.queueMicrotask}`);
	});
}
