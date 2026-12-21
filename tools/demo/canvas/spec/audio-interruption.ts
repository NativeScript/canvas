import { AudioContext } from '@nativescript/audio-context';
import { suite, test, ok, equal, rejects, skipTest } from './harness';

declare const __APPLE__: boolean, __ANDROID__: boolean;

const wait = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));

const pausesOutput = () => (typeof __APPLE__ !== 'undefined' && __APPLE__) || (typeof __ANDROID__ !== 'undefined' && __ANDROID__);

// The hook the platform watchers call.
const interrupt = (context: AudioContext, began: boolean) => (context as any)._interruption(began);

function recordStates(context: AudioContext): string[] {
	const states: string[] = [];
	context.addEventListener('statechange', () => states.push(context.state));
	return states;
}

async function waitForState(context: AudioContext, state: string, ms: number) {
	const end = Date.now() + ms;
	while (context.state !== state && Date.now() < end) await wait(50);
	equal(context.state, state, `state after ${ms} ms`);
}

function postSessionInterruption(began: boolean) {
	const info = NSMutableDictionary.new();
	info.setObjectForKey(began ? AVAudioSessionInterruptionType.Began : AVAudioSessionInterruptionType.Ended, AVAudioSessionInterruptionTypeKey);
	if (!began) info.setObjectForKey(AVAudioSessionInterruptionOptions.ShouldResume, AVAudioSessionInterruptionOptionKey);
	NSNotificationCenter.defaultCenter.postNotificationNameObjectUserInfo(AVAudioSessionInterruptionNotification, AVAudioSession.sharedInstance(), info);
}

export function registerAudioInterruptionSpec(withCall = false) {
	suite('audio.interruption', () => {
		test('a running context goes interrupted and back to running', async () => {
			const context = new AudioContext();
			try {
				await wait(200);
				const states = recordStates(context);
				interrupt(context, true);
				equal(context.state, 'interrupted');
				await wait(300);
				if (pausesOutput()) {
					const t = context.currentTime;
					await wait(300);
					ok(context.currentTime - t < 0.05, `currentTime advanced ${context.currentTime - t}s while interrupted`);
				}
				interrupt(context, false);
				await waitForState(context, 'running', 2000);
				if (pausesOutput()) {
					const t = context.currentTime;
					await wait(300);
					ok(context.currentTime - t > 0.1, 'currentTime advances after the interruption');
				}
				equal(states.join(','), 'interrupted,running', 'statechange sequence');
			} finally {
				await context.close();
			}
		});

		test('a suspended context stays suspended without a statechange', async () => {
			const context = new AudioContext();
			try {
				await context.suspend();
				const states = recordStates(context);
				interrupt(context, true);
				equal(context.state, 'suspended');
				interrupt(context, false);
				await wait(100);
				equal(context.state, 'suspended');
				equal(states.length, 0, 'no statechange');
			} finally {
				await context.close();
			}
		});

		test('suspend() then resume() without an interruption', async () => {
			const context = new AudioContext();
			try {
				await context.suspend();
				await context.resume();
				equal(context.state, 'running');
			} finally {
				await context.close();
			}
		});

		test('resume() on a suspended, interrupted context rejects and reports interrupted', async () => {
			const context = new AudioContext();
			try {
				await context.suspend();
				interrupt(context, true);
				const states = recordStates(context);
				const error = await rejects(context.resume());
				equal(error?.name, 'InvalidStateError');
				await waitForState(context, 'interrupted', 500);
				interrupt(context, false);
				await waitForState(context, 'running', 2000);
				equal(states.join(','), 'interrupted,running', 'statechange sequence');
			} finally {
				await context.close();
			}
		});

		test('suspend() during an interruption wins when it ends', async () => {
			const context = new AudioContext();
			try {
				await wait(100);
				interrupt(context, true);
				await context.suspend();
				equal(context.state, 'suspended');
				interrupt(context, false);
				await wait(300);
				equal(context.state, 'suspended');
			} finally {
				await context.close();
			}
		});

		test('close() during an interruption closes', async () => {
			const context = new AudioContext();
			interrupt(context, true);
			await context.close();
			equal(context.state, 'closed');
			interrupt(context, false);
			await wait(100);
			equal(context.state, 'closed');
		});

		test('an AVAudioSession interruption drives the state', async () => {
			if (typeof __APPLE__ === 'undefined' || !__APPLE__) skipTest('AVAudioSession only');
			const context = new AudioContext();
			try {
				await wait(200);
				postSessionInterruption(true);
				equal(context.state, 'interrupted');
				postSessionInterruption(false);
				await waitForState(context, 'running', 2000);
			} finally {
				await context.close();
			}
		});
	});

	// Opt-in: run `adb emu gsm call <number>` then `adb emu gsm cancel <number>` while it waits.
	if (withCall) {
		suite('audio.interruption.call', () => {
			test('a phone call interrupts and its end resumes', async () => {
				const context = new AudioContext();
				try {
					console.log('SPEC|audio.interruption.call|waiting for a call');
					await waitForState(context, 'interrupted', 60000);
					console.log('SPEC|audio.interruption.call|interrupted, waiting for hang-up');
					await waitForState(context, 'running', 60000);
				} finally {
					await context.close();
				}
			});
		});
	}
}
