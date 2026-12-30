import { test } from 'node:test';
import assert from 'node:assert/strict';
import { fileURLToPath } from 'node:url';
import { build } from 'esbuild';

const entry = fileURLToPath(new URL('../common.ts', import.meta.url));
const { outputFiles } = await build({ entryPoints: [entry], bundle: true, format: 'esm', write: false, platform: 'neutral' });
const common = await import('data:text/javascript;base64,' + Buffer.from(outputFiles[0].text).toString('base64'));
const { Gamepads, SLOT_STRIDE, SLOT_CONNECTED, SLOT_SEQUENCE, SLOT_MAPPING, SLOT_AXIS_COUNT, SLOT_BUTTON_COUNT, SLOT_AXES, SLOT_BUTTONS, SLOT_HAPTICS, BUTTON_PRESSED, BUTTON_TOUCHED, BUFFER_LENGTH } = common;

function fakeBackend() {
	const backend = {
		buffer: null,
		notify: null,
		polls: 0,
		start(buffer, onConnection) {
			backend.buffer = buffer;
			backend.notify = onConnection;
		},
		connect(index, id) {
			const base = index * SLOT_STRIDE;
			backend.buffer[base + SLOT_CONNECTED] = 1;
			backend.buffer[base + SLOT_MAPPING] = 1;
			backend.buffer[base + SLOT_AXIS_COUNT] = 4;
			backend.buffer[base + SLOT_BUTTON_COUNT] = 17;
			backend.notify(index, true, id);
		},
		disconnect(index) {
			backend.buffer.fill(0, index * SLOT_STRIDE, (index + 1) * SLOT_STRIDE);
			backend.notify(index, false, '');
		},
		write(index, axes, buttons) {
			const base = index * SLOT_STRIDE;
			axes.forEach((v, i) => (backend.buffer[base + SLOT_AXES + i] = v));
			for (const [i, value, flags] of buttons) {
				backend.buffer[base + SLOT_BUTTONS + i * 2] = value;
				backend.buffer[base + SLOT_BUTTONS + i * 2 + 1] = flags;
			}
			backend.buffer[base + SLOT_SEQUENCE] += 1;
		},
	};
	return backend;
}

test('layout fits the standard mapping', () => {
	assert.ok(SLOT_BUTTONS + 32 * 2 <= SLOT_HAPTICS);
	assert.ok(SLOT_HAPTICS < SLOT_STRIDE);
	assert.equal(BUFFER_LENGTH, 4 * SLOT_STRIDE);
});

test('does not start native until used', () => {
	const backend = fakeBackend();
	new Gamepads(backend);
	assert.equal(backend.buffer, null);
});

test('reports four slots, null until connected', () => {
	const backend = fakeBackend();
	const pads = new Gamepads(backend);
	assert.deepEqual(pads.getGamepads(), [null, null, null, null]);
	assert.equal(backend.buffer.length, BUFFER_LENGTH);
});

test('connect, read state, disconnect', () => {
	const backend = fakeBackend();
	const pads = new Gamepads(backend);
	const events = [];
	pads.addListener((e) => events.push([e.type, e.gamepad.index, e.gamepad.id]));

	backend.connect(1, 'Pad (STANDARD GAMEPAD)');
	assert.deepEqual(events, [['gamepadconnected', 1, 'Pad (STANDARD GAMEPAD)']]);

	let pad = pads.getGamepads()[1];
	assert.equal(pad.mapping, 'standard');
	assert.equal(pad.axes.length, 4);
	assert.equal(pad.buttons.length, 17);
	assert.equal(pad.buttons[0].pressed, false);

	backend.write(1, [0.5, -1, 0, 0.25], [
		[0, 1, BUTTON_PRESSED | BUTTON_TOUCHED],
		[7, 0.05, BUTTON_TOUCHED],
	]);
	pad = pads.getGamepads()[1];
	assert.deepEqual(pad.axes, [0.5, -1, 0, 0.25]);
	assert.deepEqual({ ...pad.buttons[0] }, { pressed: true, touched: true, value: 1 });
	assert.equal(pad.buttons[7].pressed, false);
	assert.equal(pad.buttons[7].touched, true);
	assert.ok(Math.abs(pad.buttons[7].value - 0.05) < 1e-6);

	backend.disconnect(1);
	assert.equal(pad.connected, false);
	assert.deepEqual(events.at(-1), ['gamepaddisconnected', 1, 'Pad (STANDARD GAMEPAD)']);
	assert.equal(pads.getGamepads()[1], null);
});

test('timestamp only moves when the sequence changes', async () => {
	const backend = fakeBackend();
	const pads = new Gamepads(backend);
	pads.start();
	backend.connect(0, 'Pad');
	const first = pads.getGamepads()[0].timestamp;
	await new Promise((r) => setTimeout(r, 5));
	assert.equal(pads.getGamepads()[0].timestamp, first);
	backend.write(0, [1], []);
	assert.ok(pads.getGamepads()[0].timestamp > first);
});

test('poll-only backends are polled on every getGamepads', () => {
	const backend = fakeBackend();
	backend.poll = () => backend.polls++;
	const pads = new Gamepads(backend);
	pads.getGamepads();
	pads.getGamepads();
	assert.equal(backend.polls, 2);
});

test('a listener that throws does not stop the others', () => {
	const backend = fakeBackend();
	const pads = new Gamepads(backend);
	let called = false;
	const error = console.error;
	console.error = () => {};
	try {
		pads.addListener(() => {
			throw new Error('boom');
		});
		pads.addListener(() => (called = true));
		backend.connect(0, 'Pad');
	} finally {
		console.error = error;
	}
	assert.ok(called);
});

function vibratingPad(haptics = 1) {
	const backend = fakeBackend();
	const calls = [];
	backend.vibrate = (...args) => calls.push(args);
	const pads = new Gamepads(backend);
	pads.start();
	backend.buffer[SLOT_HAPTICS] = haptics;
	backend.connect(0, 'Pad');
	return { backend, calls, actuator: pads.getGamepads()[0].vibrationActuator };
}

test('no actuator without motors, or on a platform without vibration', () => {
	assert.equal(vibratingPad(0).actuator, null);
	const backend = fakeBackend();
	const pads = new Gamepads(backend);
	pads.start();
	backend.buffer[SLOT_HAPTICS] = 1;
	backend.connect(0, 'Pad');
	assert.equal(pads.getGamepads()[0].vibrationActuator, null);
});

test('an effect runs for its duration', async () => {
	const { calls, actuator } = vibratingPad();
	assert.deepEqual(actuator.effects, ['dual-rumble']);
	const done = actuator.playEffect('dual-rumble', { duration: 20, strongMagnitude: 1, weakMagnitude: 0.5, leftTrigger: 1 });
	assert.deepEqual(calls, [[0, 1, 0.5, 0, 0, 20]]);
	assert.equal(await done, 'complete');
	assert.deepEqual(calls.at(-1), [0, 0, 0, 0, 0, 0]);
});

test('a new effect takes over without a gap', async () => {
	const { calls, actuator } = vibratingPad(3);
	const first = actuator.playEffect('dual-rumble', { duration: 1000, strongMagnitude: 1 });
	const second = actuator.playEffect('trigger-rumble', { duration: 10, leftTrigger: 0.25, rightTrigger: 1 });
	assert.equal(await first, 'preempted');
	assert.equal(await second, 'complete');
	assert.deepEqual(calls, [
		[0, 1, 0, 0, 0, 1000],
		[0, 0, 0, 0.25, 1, 10],
		[0, 0, 0, 0, 0, 0],
	]);
});

test('startDelay waits, and reset stops', async () => {
	const { calls, actuator } = vibratingPad();
	const effect = actuator.playEffect('dual-rumble', { duration: 1000, startDelay: 1000, strongMagnitude: 1 });
	assert.equal(await actuator.reset(), 'complete');
	assert.equal(await effect, 'preempted');
	assert.ok(calls.every(([, strong]) => strong === 0));
});

test('unplugging ends the effect', async () => {
	const { backend, calls, actuator } = vibratingPad();
	const effect = actuator.playEffect('dual-rumble', { duration: 1000, strongMagnitude: 1 });
	backend.disconnect(0);
	assert.equal(await effect, 'preempted');
	assert.equal(calls.length, 1);
	await actuator.reset();
	assert.equal(calls.length, 1);
});

test('refuses bad parameters', async () => {
	const { calls, actuator } = vibratingPad();
	await assert.rejects(actuator.playEffect('dual-rumble', { duration: 10, strongMagnitude: 1.5 }), TypeError);
	await assert.rejects(actuator.playEffect('dual-rumble', { duration: 5001 }), TypeError);
	await assert.rejects(actuator.playEffect('dual-rumble', { duration: NaN }), TypeError);
	await assert.rejects(actuator.playEffect('buzz', { duration: 10 }), TypeError);
	await assert.rejects(actuator.playEffect('trigger-rumble', { duration: 10 }), /no trigger-rumble/);
	assert.equal(calls.length, 0);
});
