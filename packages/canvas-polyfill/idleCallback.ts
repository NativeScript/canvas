import { Utils } from '@nativescript/core';

declare const NSCIdleCallbacks: any, org: any;

type Callback = (deadline: { didTimeout: boolean; timeRemaining(): number }) => void;

interface Scheduler {
	request(id: number, timeout: number): void;
	cancel(id: number): void;
}

const FRAME = 1000 / 60;

const callbacks = new Map<number, Callback>();
let scheduler: Scheduler;
let nextHandle = 1;

const now = () => (typeof performance !== 'undefined' ? performance.now() : Date.now());

function onIdle(handle: number, remaining: number, didTimeout: boolean) {
	const callback = callbacks.get(handle);
	callbacks.delete(handle);
	const end = now() + remaining;
	try {
		callback?.({ didTimeout, timeRemaining: () => Math.max(0, end - now()) });
	} catch (error) {
		// Thrown into the native scheduler it would stop the callbacks behind it.
		setTimeout(() => {
			throw error;
		});
	}
}

/** For hosts whose timers and frames are plain functions, with nothing to cross into. */
class TimerScheduler implements Scheduler {
	private pending = new Map<number, { frame?: any; idle?: any; timeout?: any }>();

	request(id: number, timeout: number) {
		const entry: { frame?: any; idle?: any; timeout?: any } = {};
		const run = (remaining: number, didTimeout: boolean) => {
			this.cancel(id);
			onIdle(id, remaining, didTimeout);
		};
		const waitForFrame = () => {
			entry.frame = requestAnimationFrame(() => {
				const end = now() + FRAME;
				entry.idle = setTimeout(() => (end - now() >= 1 ? run(end - now(), false) : waitForFrame()), 0);
			});
		};
		this.pending.set(id, entry);
		waitForFrame();
		if (timeout > 0) {
			entry.timeout = setTimeout(() => run(0, true), timeout);
		}
	}

	cancel(id: number) {
		const entry = this.pending.get(id);
		if (entry) {
			this.pending.delete(id);
			cancelAnimationFrame(entry.frame);
			clearTimeout(entry.idle);
			clearTimeout(entry.timeout);
		}
	}
}

function createScheduler(): Scheduler {
	if (__APPLE__) {
		return new NSCIdleCallbacks({ callback: onIdle });
	}
	if (__ANDROID__) {
		return new org.nativescript.canvas.NSCIdleCallbacks(Utils.android.getApplicationContext(), new org.nativescript.canvas.NSCIdleCallbacks.Callback({ onIdle }));
	}
	return new TimerScheduler();
}

function requestIdleCallback(callback: Callback, options?: { timeout?: number }): number {
	const handle = nextHandle++;
	callbacks.set(handle, callback);
	scheduler ??= createScheduler();
	scheduler.request(handle, options?.timeout > 0 ? options.timeout : 0);
	return handle;
}

function cancelIdleCallback(handle: number) {
	if (callbacks.delete(handle)) {
		scheduler.cancel(handle);
	}
}

for (const host of new Set([global as any, (global as any).window])) {
	if (typeof host.requestIdleCallback !== 'function') {
		host.requestIdleCallback = requestIdleCallback;
		host.cancelIdleCallback = cancelIdleCallback;
	}
}
