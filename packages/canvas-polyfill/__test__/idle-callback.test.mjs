import { test } from 'node:test';
import assert from 'node:assert/strict';
import { load } from './fake-core.mjs';

globalThis.requestAnimationFrame = (fn) => setTimeout(fn, 5);
globalThis.cancelAnimationFrame = (id) => clearTimeout(id);

test('runs with time left, once, and can be cancelled', async () => {
	delete globalThis.requestIdleCallback;
	await load('idleCallback', { __LINUX__: 'true', __APPLE__: 'false' });
	const deadline = await new Promise((resolve) => requestIdleCallback(resolve));
	assert.equal(deadline.didTimeout, false);
	assert.ok(deadline.timeRemaining() > 0 && deadline.timeRemaining() <= 1000 / 60);
	let ran = false;
	cancelIdleCallback(requestIdleCallback(() => (ran = true)));
	await new Promise((resolve) => setTimeout(resolve, 40));
	assert.equal(ran, false);
});

test('the timeout runs it when no frame comes', async () => {
	const frame = globalThis.requestAnimationFrame;
	globalThis.requestAnimationFrame = () => 0;
	const deadline = await new Promise((resolve) => requestIdleCallback(resolve, { timeout: 10 }));
	assert.equal(deadline.didTimeout, true);
	assert.equal(deadline.timeRemaining(), 0);
	globalThis.requestAnimationFrame = frame;
});

test('iOS and Android make one native call for a request', async () => {
	const calls = [];
	let idle;
	class NSCIdleCallbacks {
		constructor(a, b) {
			idle = (b ?? a).onIdle ?? a.callback;
			calls.push('new');
		}
		request(id, timeout) {
			calls.push(`request ${timeout}`);
			this.id = NSCIdleCallbacks.last = id;
		}
		cancel() {
			calls.push('cancel');
		}
	}
	NSCIdleCallbacks.Callback = class {
		constructor(methods) {
			Object.assign(this, methods);
		}
	};
	globalThis.NSCIdleCallbacks = NSCIdleCallbacks;
	globalThis.org = { nativescript: { canvas: { NSCIdleCallbacks } } };
	for (const define of [{ __APPLE__: 'true' }, { __ANDROID__: 'true' }]) {
		calls.length = 0;
		delete globalThis.requestIdleCallback;
		await load('idleCallback', define);
		const deadlines = [];
		requestIdleCallback((deadline) => deadlines.push(deadline));
		idle(NSCIdleCallbacks.last, 8, false);
		requestIdleCallback((deadline) => deadlines.push(deadline), { timeout: 50 });
		idle(NSCIdleCallbacks.last, 0, true);
		cancelIdleCallback(requestIdleCallback(() => deadlines.push('cancelled')));
		idle(NSCIdleCallbacks.last, 8, false);
		assert.deepEqual(calls, ['new', 'request 0', 'request 50', 'request 0', 'cancel']);
		assert.deepEqual(
			deadlines.map((deadline) => deadline.didTimeout),
			[false, true],
		);
		assert.ok(deadlines[0].timeRemaining() <= 8);
	}
});
