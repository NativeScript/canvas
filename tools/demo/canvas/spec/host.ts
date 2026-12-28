import { Canvas } from '@nativescript/canvas';
import { Application, GridLayout, Utils } from '@nativescript/core';
import { suite, test, ok, equal, throws, make2D, makeCanvas, getPageCanvas } from './harness';

const g = global as any;

const wait = (ms: number) => new Promise<void>((resolve) => setTimeout(resolve, ms));

const toBlob = (canvas: Canvas, type?: string, quality?: number) => new Promise<Blob | null>((resolve) => canvas.toBlob(resolve, type, quality));

function mount(size = 40): Canvas {
	const canvas = new Canvas();
	canvas.style.width = size;
	canvas.style.height = size;
	GridLayout.setRow(canvas, 1);
	(getPageCanvas().parent as GridLayout).addChild(canvas);
	return canvas;
}

function unmount(canvas: Canvas) {
	(canvas.parent as GridLayout)?.removeChild(canvas);
}

function send(canvas: Canvas, event: string, x: number, pointerType = 'touch') {
	const pointer = { ptrId: 7, x, y: 1, isPrimary: true, pointerType, buttons: 1 };
	(canvas as any)._handleEvents(event === 'move' ? { event, pointers: [pointer] } : { event, ...pointer });
}

export function registerHostSpec() {
	suite('host.toblob', () => {
		test('a 2d canvas encodes to a PNG that decodes to its pixels', async () => {
			const { canvas, ctx } = make2D(8, 6) as any;
			ctx.fillStyle = '#ff0000';
			ctx.fillRect(0, 0, 8, 6);
			const pending = toBlob(canvas);
			ctx.fillStyle = '#0000ff';
			ctx.fillRect(0, 0, 8, 6);
			const blob = await pending;
			equal(blob.type, 'image/png');
			const bytes = new Uint8Array(await blob.arrayBuffer());
			equal(Array.from(bytes.slice(0, 4)).join(), '137,80,78,71', 'signature');
			const bitmap = await g.createImageBitmap(blob);
			equal(bitmap.width, 8);
			equal(bitmap.height, 6);
			const copy = make2D(8, 6).ctx as any;
			copy.drawImage(bitmap, 0, 0);
			equal(Array.from(copy.getImageData(2, 2, 1, 1).data).join(), '255,0,0,255', 'pixels at the call');
		});

		test('jpeg is honoured, an unknown type is PNG', async () => {
			const { canvas, ctx } = make2D(16, 16) as any;
			ctx.fillRect(0, 0, 16, 16);
			equal((await toBlob(canvas, 'image/jpeg', 0.5)).type, 'image/jpeg');
			equal((await toBlob(canvas, 'image/tiff')).type, 'image/png');
		});

		test('an empty canvas gives null, later', async () => {
			let done = false;
			const pending = toBlob(makeCanvas(0, 10)).then((blob) => {
				done = true;
				return blob;
			});
			equal(done, false);
			equal(await pending, null);
			throws(() => (makeCanvas() as any).toBlob(), 'TypeError');
		});

		test('document canvases have it', async () => {
			const canvas = document.createElement('canvas');
			canvas.width = canvas.height = 4;
			canvas.getContext('2d').fillRect(0, 0, 4, 4);
			const blob = await new Promise<Blob>((resolve) => canvas.toBlob(resolve));
			ok(blob.size > 0);
		});
	});

	suite('host.capture', () => {
		test('a touch is captured from its pointerdown to its pointerup', () => {
			const canvas = makeCanvas();
			const seen: string[] = [];
			for (const type of ['pointerdown', 'pointermove', 'pointerup', 'gotpointercapture', 'lostpointercapture']) {
				canvas.addEventListener(type, (event) => seen.push(`${event.type} ${event.pointerId} ${canvas.hasPointerCapture(7)}`));
			}
			send(canvas, 'down', 1);
			send(canvas, 'move', 2);
			send(canvas, 'up', 2);
			equal(seen.join('|'), 'pointerdown 7 true|gotpointercapture 7 true|pointermove 7 true|pointerup 7 true|lostpointercapture 7 false');
		});

		test('a mouse is captured when asked, and can be released', () => {
			const canvas = makeCanvas();
			const seen: string[] = [];
			canvas.addEventListener('pointerdown', (event) => {
				seen.push(`${canvas.hasPointerCapture(7)}`);
				canvas.setPointerCapture(event.pointerId);
				seen.push(`${canvas.hasPointerCapture(7)}`);
			});
			canvas.addEventListener('gotpointercapture', () => seen.push('got'));
			canvas.addEventListener('lostpointercapture', () => seen.push('lost'));
			send(canvas, 'down', 1, 'mouse');
			send(canvas, 'move', 2, 'mouse');
			canvas.releasePointerCapture(7);
			send(canvas, 'move', 3, 'mouse');
			send(canvas, 'up', 3, 'mouse');
			equal(seen.join(), 'false,true,got,lost');
		});

		test('an unknown pointer throws NotFoundError', () => {
			const canvas = makeCanvas();
			throws(() => canvas.setPointerCapture(99), 'NotFoundError');
			throws(() => canvas.releasePointerCapture(99), 'NotFoundError');
			equal(canvas.hasPointerCapture(99), false);
		});
	});

	suite('host.observers', () => {
		test('ResizeObserver follows a canvas', async () => {
			const canvas = mount(40);
			const sizes: string[] = [];
			const observer = new ResizeObserver((entries) => sizes.push(`${Math.round(entries[0].contentRect.width)}x${Math.round(entries[0].contentRect.height)}`));
			try {
				observer.observe(canvas as any);
				await wait(200);
				canvas.style.width = 60;
				await wait(200);
				observer.unobserve(canvas as any);
				canvas.style.width = 80;
				await wait(200);
				equal(sizes.join(), '40x40,60x40');
			} finally {
				observer.disconnect();
				unmount(canvas);
			}
		});

		test('ResizeObserver reports the window for the document', async () => {
			const entry = await new Promise<ResizeObserverEntry>((resolve) => {
				const observer = new ResizeObserver((entries) => {
					observer.disconnect();
					resolve(entries[0]);
				});
				observer.observe(document.documentElement);
			});
			equal(entry.contentRect.width, window.innerWidth);
			equal(entry.contentRect.height, window.innerHeight);
		});

		test('IntersectionObserver sees a canvas come and go', async () => {
			const canvas = mount(40);
			const seen: string[] = [];
			const observer = new IntersectionObserver((entries) => entries.forEach((e) => seen.push(`${e.isIntersecting} ${e.intersectionRatio}`)));
			try {
				observer.observe(canvas as any);
				await wait(200);
				unmount(canvas);
				await wait(200);
				equal(seen.join(), 'true 1,false 0');
			} finally {
				observer.disconnect();
				unmount(canvas);
			}
		});
	});

	suite('host.window', () => {
		test('the window metrics are the app window', () => {
			const root = Application.getRootView().getActualSize();
			console.log(`SPEC|info|window ${window.innerWidth}x${window.innerHeight} root ${root.width}x${root.height} dpr ${window.devicePixelRatio}`);
			ok(window.innerWidth > 0 && Math.abs(window.innerWidth - root.width) <= 1, `width ${window.innerWidth} root ${root.width}`);
			ok(window.innerHeight >= root.height - 1, `height ${window.innerHeight} root ${root.height}`);
		});

		test('matchMedia answers', () => {
			ok(window.matchMedia('(min-width: 1px)').matches, 'min-width');
			ok(window.matchMedia(`(orientation: ${window.innerWidth > window.innerHeight ? 'landscape' : 'portrait'})`).matches, 'orientation');
			ok(window.matchMedia(`(resolution: ${window.devicePixelRatio}dppx)`).matches, 'resolution');
			ok(!window.matchMedia('(resolution: 17dppx)').matches, 'other resolution');
			equal(window.matchMedia('(pointer: coarse)').matches, !window.matchMedia('(pointer: fine)').matches);
			ok(window.matchMedia('(prefers-color-scheme: light)').matches !== window.matchMedia('(prefers-color-scheme: dark)').matches, 'colour scheme');
		});

		test('navigator', () => {
			equal(typeof navigator.language, 'string');
			ok(/^[a-z]{2,3}(-|$)/.test(navigator.language), navigator.language);
			equal(navigator.languages[0], navigator.language);
			equal(typeof navigator.onLine, 'boolean');
			ok(navigator.hardwareConcurrency >= 1);
		});

		test('requestIdleCallback leaves time', async () => {
			const deadline = await new Promise<IdleDeadline>((resolve) => requestIdleCallback(resolve));
			equal(deadline.didTimeout, false);
			ok(deadline.timeRemaining() >= 0);
		});

		test('idle callbacks run in order and share a frame', async () => {
			const order: number[] = [];
			await new Promise<void>((resolve) => {
				for (let i = 0; i < 50; i++) {
					requestIdleCallback(() => order.push(i) === 50 && resolve());
				}
			});
			equal(order.join(), Array.from({ length: 50 }, (_, i) => i).join());
		});

		test('an idle callback whose timeout has passed runs with no time left', async () => {
			const idle = new Promise<IdleDeadline>((resolve) => requestIdleCallback(resolve, { timeout: 50 }));
			const end = performance.now() + 150;
			while (performance.now() < end) {}
			const deadline = await idle;
			equal(deadline.didTimeout, true);
			equal(deadline.timeRemaining(), 0);
		});

		test('idle callbacks can be chained, nested and cancelled', async () => {
			let ran = 0;
			let cancelled = 0;
			for (let i = 0; i < 40; i++) {
				const dropped = requestIdleCallback(() => cancelled++);
				await new Promise<void>((resolve) => {
					const handle = requestIdleCallback(() => {
						ran++;
						cancelIdleCallback(handle);
						cancelIdleCallback(dropped);
						requestIdleCallback(() => {
							ran++;
							resolve();
						});
					});
					if (i % 2 === 0) {
						cancelIdleCallback(dropped);
					}
				});
			}
			equal(ran, 80);
			ok(cancelled <= 20, `${cancelled} cancelled callbacks ran`);
			g.gc?.();
			await wait(300);
		});

		test('visibilitychange, blur and focus follow the app', () => {
			const seen: string[] = [];
			const visibility = () => seen.push(document.visibilityState);
			const blur = () => seen.push('blur');
			const focus = () => seen.push('focus');
			document.addEventListener('visibilitychange', visibility);
			window.addEventListener('blur', blur);
			window.addEventListener('focus', focus);
			const activity = __ANDROID__ ? Application.android.foregroundActivity : undefined;
			const raise = (eventName: string) => Application.notify({ eventName, object: Application } as any);
			raise('suspend');
			__ANDROID__ ? Application.android.notify({ eventName: 'activityStopped', object: Application.android, activity } as any) : raise('background');
			__ANDROID__ ? Application.android.notify({ eventName: 'activityStarted', object: Application.android, activity } as any) : raise('foreground');
			raise('resume');
			document.removeEventListener('visibilitychange', visibility);
			window.removeEventListener('blur', blur);
			window.removeEventListener('focus', focus);
			equal(seen.join(), 'blur,hidden,visible,focus');
		});
	});

	// Logged for a run that backgrounds or rotates the app from outside.
	suite('host.live', () => {
		test('logs window events for 20 seconds', async () => {
			const log = (event: any) => console.log(`SPEC|live|${event.type} ${document.visibilityState} ${window.innerWidth}x${window.innerHeight}`);
			document.addEventListener('visibilitychange', log);
			for (const type of ['resize', 'orientationchange', 'blur', 'focus']) {
				window.addEventListener(type, log);
			}
			if (__IOS__) {
				// simctl can't rotate the simulator.
				const scene = Utils.ios.getWindow().windowScene;
				Utils.ios.getWindow().rootViewController.setNeedsUpdateOfSupportedInterfaceOrientations();
				await wait(500);
				for (const orientations of [UIInterfaceOrientationMask.LandscapeRight, UIInterfaceOrientationMask.Portrait]) {
					scene.requestGeometryUpdateWithPreferencesErrorHandler(UIWindowSceneGeometryPreferencesIOS.alloc().initWithInterfaceOrientations(orientations), (error) => console.log(`SPEC|live|${error.localizedDescription}`));
					await wait(3000);
				}
			}
			await wait(20000);
			document.removeEventListener('visibilitychange', log);
			for (const type of ['resize', 'orientationchange', 'blur', 'focus']) {
				window.removeEventListener(type, log);
			}
		});
	});
}
