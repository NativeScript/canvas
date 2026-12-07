/**
 * canvas-svg's async loaders: every call settles, on the JS thread, without a thread per call.
 */

import { Svg } from '@nativescript/canvas-svg';
import { Utils } from '@nativescript/core';
import { suite, test, ok, equal } from './harness';

function threadCount(): number {
	if (!__ANDROID__) return 0;
	return new java.io.File('/proc/self/task').list().length;
}

function within<T>(promise: Promise<T>, ms: number, what: string): Promise<T> {
	return new Promise<T>((resolve, reject) => {
		const timer = setTimeout(() => reject(new Error(`${what} did not settle within ${ms} ms`)), ms);
		promise.then(
			(value) => {
				clearTimeout(timer);
				resolve(value);
			},
			(error) => {
				clearTimeout(timer);
				reject(error);
			},
		);
	});
}

const MARKUP = '<svg width="64" height="64" viewBox="0 0 64 64"><circle cx="32" cy="32" r="24" fill="#00e5ff"/></svg>';

export function registerSvgSpec() {
	suite('svg.load', () => {
		test('45 concurrent fromSrc calls all resolve, without a thread each', async () => {
			const before = threadCount();
			const pending = Array.from({ length: 45 }, () => Svg.fromSrc(MARKUP));
			// Counted while the loads are in flight: idle executors are reclaimed by the next GC.
			const added = threadCount() - before;
			const results = await within(Promise.all(pending), 10000, 'Promise.all(fromSrc x45)');
			equal(results.length, 45, 'results');
			for (const data of results) {
				ok(data && data.width > 0 && data.height > 0, 'a result had no pixels');
			}
			if (__ANDROID__) {
				ok(added <= 4, `${added} threads were added`);
			}
		});

		test('the native loaders call back on the calling thread', async () => {
			if (!__ANDROID__) return;
			const caller = java.lang.Thread.currentThread();
			const context = Utils.android.getApplicationContext();
			const NSCSVG = (org as any).nativescript.canvas.svg.NSCSVG;
			const threads = await within(
				Promise.all(
					Array.from(
						{ length: 8 },
						() =>
							new Promise<string>((resolve) => {
								NSCSVG.fromString(
									context,
									64,
									64,
									MARKUP,
									new NSCSVG.Callback({
										onSuccess() {
											resolve(java.lang.Thread.currentThread().getName());
										},
									}),
								);
							}),
					),
				),
				5000,
				'NSCSVG.fromString x8',
			);
			const off = threads.filter((name) => name !== caller.getName());
			equal(off.length, 0, `called back on ${off.join(', ')} instead of ${caller.getName()}`);
		});

		test('fromSrc rejects a missing file', async () => {
			let rejected = false;
			try {
				await within(Svg.fromSrc('/no/such/file.svg'), 5000, 'fromSrc(missing)');
			} catch (e) {
				rejected = !/did not settle/.test(e?.message ?? '');
			}
			ok(rejected, 'expected a rejection');
		});
	});
}
