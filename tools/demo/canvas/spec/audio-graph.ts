import { AudioBuffer, AudioContext, OfflineAudioContext } from '@nativescript/audio-context';
import { suite, test, equal, closeTo, ok } from './harness';

// Graph routing in an OfflineAudioContext, frame-exact, against what Chrome does.

const RATE = 48000;
const Q = 128;

function constant(context: any, offset: number, when = 0) {
	const source = context.createConstantSource({ offset });
	source.start(when);
	return source;
}

function gain(context: any, value: number) {
	const node = context.createGain();
	node.gain.value = value;
	return node;
}

export function registerAudioGraphSpec() {
	suite('audio.graph', () => {
		test('a source fans out to two gains, each reaching the destination', async () => {
			const context = new OfflineAudioContext(1, Q * 2, RATE);
			const source = constant(context, 1);
			const half = gain(context, 0.5);
			const quarter = gain(context, 0.25);
			source.connect(half);
			source.connect(quarter);
			half.connect(context.destination);
			quarter.connect(context.destination);
			const samples = (await context.startRendering()).getChannelData(0);
			equal(samples[0], 0.75, 'both paths from the first frame');
			equal(samples[Q * 2 - 1], 0.75, 'to the last');
		});

		test('a source of a running context fans out to filters, and one can be taken off', async () => {
			const context: any = new AudioContext();
			await context.resume();
			const ear = context.createAnalyser();
			const samples = new Float32Array(ear.fftSize);
			const level = async () => {
				await new Promise((heard) => setTimeout(heard, 400));
				ear.getFloatTimeDomainData(samples);
				return samples[samples.length - 1];
			};
			const quiet = gain(context, 0);
			ear.connect(quiet);
			quiet.connect(context.destination);
			const source = constant(context, 0.25);
			const filters = [1, 2, 3].map(() => {
				const filter = context.createBiquadFilter();
				filter.frequency.value = 15000;
				filter.connect(ear);
				source.connect(filter);
				return filter;
			});
			const all = await level();
			source.disconnect(filters[0]);
			const two = await level();
			await context.close();
			closeTo(all, 0.75, 0.01, 'all three');
			closeTo(two, 0.5, 0.01, 'two left');
		});

		test('what a playing source feeds is kept while nothing refers to it', async () => {
			const context: any = new AudioContext();
			await context.resume();
			const ear = context.createAnalyser();
			const quiet = gain(context, 0);
			ear.connect(quiet);
			quiet.connect(context.destination);
			(() => {
				const source = constant(context, 0.5);
				const first = gain(context, 0.5);
				const second = context.createStereoPanner();
				source.connect(first);
				first.connect(second);
				second.connect(ear);
			})();
			const samples = new Float32Array(ear.fftSize);
			const level = async () => {
				await new Promise((heard) => setTimeout(heard, 400));
				ear.getFloatTimeDomainData(samples);
				return samples[samples.length - 1];
			};
			const before = await level();
			for (let i = 0; i < 4; i++) {
				(global as any).gc?.();
				// Without that, this is enough garbage for a collection of everything.
				const garbage: any[] = [];
				for (let n = 0; n < 400000; n++) garbage.push({ n, text: `${n}` });
				await level();
			}
			// What is new goes through the same analyser.
			constant(context, 0.25).connect(ear);
			const after = await level();
			await context.close();
			ok(before > 0.1, `it plays (${before})`);
			closeTo(after, before + 0.25, 0.01, 'and still does after a collection');
		});

		test('chained gains multiply', async () => {
			const context = new OfflineAudioContext(1, Q * 2, RATE);
			const first = gain(context, 0.5);
			const second = gain(context, 0.25);
			constant(context, 1).connect(first);
			first.connect(second);
			second.connect(context.destination);
			const samples = (await context.startRendering()).getChannelData(0);
			equal(samples[0], 0.125);
			equal(samples[Q], 0.125);
		});

		test('wiring renders the same in any order', async () => {
			const context = new OfflineAudioContext(1, Q * 2, RATE);
			const first = gain(context, 0.5);
			const second = gain(context, 0.25);
			// Downstream first, the source last.
			second.connect(context.destination);
			first.connect(second);
			const source = context.createConstantSource({ offset: 1 });
			source.connect(first);
			source.start(0);
			const samples = (await context.startRendering()).getChannelData(0);
			equal(samples[0], 0.125, 'through both gains');
			equal(samples[Q], 0.125, 'and only through them');
		});

		const FEEDBACK = 'a DelayNode in a feedback loop echoes, decaying by the loop gain';
		test(FEEDBACK, async () => {
			const context = new OfflineAudioContext(1, Q * 8, RATE);
			const delay = context.createDelay(1);
			delay.delayTime.value = (Q * 2) / RATE;
			const feedback = gain(context, 0.5);
			const source = constant(context, 1);
			source.stop(Q / RATE);
			source.connect(delay);
			delay.connect(feedback);
			feedback.connect(delay);
			delay.connect(context.destination);
			const samples = (await context.startRendering()).getChannelData(0);
			equal(samples[Q * 2 - 1], 0, 'silent for delayTime');
			equal(samples[Q * 2], 1, 'the first echo');
			equal(samples[Q * 3], 0, 'as long as the source');
			equal(samples[Q * 4], 0.5, 'the second, halved');
			equal(samples[Q * 6], 0.25, 'the third, halved again');
			equal(samples[Q * 7 - 1], 0.25, 'each a quantum long');
		});

		test('source.disconnect(node) in a chain silences the source', async () => {
			const context = new OfflineAudioContext(1, Q * 2, RATE);
			const first = gain(context, 0.5);
			const second = gain(context, 0.5);
			const source = constant(context, 1);
			source.connect(first);
			first.connect(second);
			second.connect(context.destination);
			source.disconnect(first);
			const samples = (await context.startRendering()).getChannelData(0);
			ok(
				samples.every((v) => v === 0),
				`first ${samples[0]}, last ${samples[Q * 2 - 1]}`,
			);
		});

		test('a node fans out into a delay and the destination', async () => {
			const context = new OfflineAudioContext(1, Q * 4, RATE);
			const half = gain(context, 0.5);
			const delay = context.createDelay(1);
			delay.delayTime.value = Q / RATE;
			constant(context, 1).connect(half);
			half.connect(context.destination);
			half.connect(delay);
			delay.connect(context.destination);
			const samples = (await context.startRendering()).getChannelData(0);
			equal(samples[0], 0.5, 'the direct path alone first');
			equal(samples[Q - 1], 0.5, 'until delayTime');
			equal(samples[Q], 1, 'then both paths');
		});

		const EXPLICIT = 'a gain with channelCount 1, explicit, mixes a stereo source down to mono';
		test(EXPLICIT, async () => {
			const context = new OfflineAudioContext(2, Q, RATE);
			const buffer = new AudioBuffer({ numberOfChannels: 2, length: Q, sampleRate: RATE });
			buffer.copyToChannel(new Float32Array(Q).fill(1), 0);
			buffer.copyToChannel(new Float32Array(Q).fill(0.5), 1);
			const source: any = context.createBufferSource();
			source.buffer = buffer;
			const node: any = gain(context, 1);
			node.channelCount = 1;
			node.channelCountMode = 'explicit';
			source.connect(node);
			node.connect(context.destination);
			source.start(0);
			const rendered = await context.startRendering();
			closeTo(rendered.getChannelData(0)[0], 0.75, 1e-6, 'left gets the mono mix');
			closeTo(rendered.getChannelData(1)[0], 0.75, 1e-6, 'and so does right');
		});

		async function pannerLevel(outputs: number) {
			const context = new OfflineAudioContext(1, Q * 2, RATE);
			const source = constant(context, 1);
			const quarter = gain(context, 0.25);
			quarter.connect(context.destination);
			source.connect(quarter);
			const panner = context.createPanner();
			source.connect(panner);
			for (let i = 0; i < outputs; i++) panner.connect(gain(context, 1)).connect(context.destination);
			const samples = (await context.startRendering()).getChannelData(0);
			return samples[Q];
		}

		test("connecting to a PannerNode keeps the source's and the panner's other connections", async () => {
			const one = await pannerLevel(1);
			const two = await pannerLevel(2);
			ok(one - 0.25 > 0.1, `the panner plays (${one})`);
			closeTo(two - 0.25, 2 * (one - 0.25), 1e-4, 'a second panner output adds to the first, beside the direct path');
		});
	});
}
