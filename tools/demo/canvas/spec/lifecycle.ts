import { Canvas } from '@nativescript/canvas';
import { MouseEvent, TouchList } from '@nativescript/canvas/Canvas/common';
import { GridLayout, Utils } from '@nativescript/core';
import { suite, test, skip, ok, equal, getPageCanvas, pixelEqual } from './harness';
import { checkAntialias } from './webgl';

declare const __WINDOWS__: boolean, __LINUX__: boolean, __HARMONYOS__: boolean;

function wait(ms: number) {
	return new Promise<void>((resolve) => setTimeout(resolve, ms));
}

function frames(count: number) {
	return new Promise<void>((resolve) => {
		const step = () => (--count <= 0 ? resolve() : requestAnimationFrame(step));
		requestAnimationFrame(step);
	});
}

function add(): Canvas {
	const parent = getPageCanvas()?.parent as GridLayout;
	if (!parent) {
		throw new Error('no page layout to mount a canvas in');
	}
	const canvas = new Canvas();
	canvas.style.width = 32;
	canvas.style.height = 32;
	GridLayout.setRow(canvas, 1);
	parent.addChild(canvas);
	return canvas;
}

async function mount(): Promise<Canvas> {
	const canvas = add();
	await frames(3);
	return canvas;
}

function unmount(canvas: Canvas) {
	(canvas.parent as GridLayout)?.removeChild(canvas);
}

async function collect() {
	Utils.GC();
	await frames(3);
}

function shownGreen(canvas: Canvas): number {
	const bitmap = (canvas as any)._canvas.snapshot(false);
	return android.graphics.Color.green(bitmap.getPixel(bitmap.getWidth() / 2, bitmap.getHeight() / 2));
}

function glPixel(gl: any): number[] {
	const pixel = new Uint8Array(4);
	gl.readPixels(0, 0, 1, 1, gl.RGBA, gl.UNSIGNED_BYTE, pixel);
	return Array.from(pixel);
}

async function webglKeepsDrawing(type: 'webgl' | 'webgl2') {
	const canvas = await mount();
	const gl = canvas.getContext(type) as any;
	ok(gl, `no ${type} context`);
	gl.clearColor(1, 0, 0, 1);
	gl.clear(gl.COLOR_BUFFER_BIT);
	unmount(canvas);
	await frames(3);
	gl.clearColor(0, 1, 0, 1);
	gl.clear(gl.COLOR_BUFFER_BIT);
	equal(glPixel(gl).join(','), '0,255,0,255');
	await collect();
	gl.clear(gl.COLOR_BUFFER_BIT);
	equal(glPixel(gl).join(','), '0,255,0,255');
}

/** Not inlined into a test: an async test's locals outlive its awaits, and so would the canvas. */
function drawDetached(threaded: boolean, color: string, expected: [number, number, number, number]) {
	const canvas = new Canvas();
	canvas.width = 256;
	canvas.height = 256;
	const ctx = canvas.getContext('2d', { threaded }) as any;
	ok(ctx, 'no 2d context');
	ctx.fillStyle = color;
	ctx.fillRect(0, 0, 8, 8);
	pixelEqual(ctx, 4, 4, expected);
	(canvas as any).disposeNativeView();
}

function renderFrame(device: any, ctx: any) {
	const texture = ctx.getCurrentTexture();
	ok(texture, 'no current texture');
	const encoder = device.createCommandEncoder();
	const pass = encoder.beginRenderPass({
		colorAttachments: [{ view: texture.createView(), clearValue: { r: 0, g: 1, b: 0, a: 1 }, loadOp: 'clear', storeOp: 'store' }],
	});
	pass.end();
	device.queue.submit([encoder.finish()]);
	return texture;
}

export function registerLifecycleSpec() {
	suite('lifecycle.events', () => {
		test('MouseEvent keeps each modifier key separate', () => {
			const ev = new MouseEvent('mousedown', { shiftKey: true, altKey: false, metaKey: true, ctrlKey: false });
			equal(ev.ctrlKey, false, 'ctrlKey');
			equal(ev.shiftKey, true, 'shiftKey');
			equal(ev.altKey, false, 'altKey');
			equal(ev.metaKey, true, 'metaKey');
		});

		test('TouchList length and item', () => {
			equal(TouchList.empty().length, 0, 'empty');
			const list = TouchList.fromList([{ identifier: 1 }, { identifier: 2 }] as any);
			equal(list.length, 2, 'fromList');
			equal(list.item(1).identifier, 2, 'item(1)');
			ok(!Object.getOwnPropertyDescriptor(TouchList.prototype, 'length'), 'TouchList.prototype must not shadow Array length');
		});
	});

	suite('lifecycle', () => {
		test('a 2d context draws as soon as its canvas is added, and keeps it once shown', async () => {
			const canvas = add();
			const ctx = canvas.getContext('2d') as any;
			ok(ctx, 'no 2d context');
			ctx.fillStyle = '#00ff00';
			ctx.fillRect(0, 0, 16, 16);
			pixelEqual(ctx, 4, 4, [0, 255, 0, 255]);
			await frames(5);
			pixelEqual(ctx, 4, 4, [0, 255, 0, 255], 2, 'lost when the surface attached');
			unmount(canvas);
		});

		// Metal takes a new drawable on a frame's first draw, so contents must carry across presents
		// and survive frames that draw nothing.
		for (const threaded of [true, false]) {
			test(`a 2d context keeps earlier frames' drawing (${threaded ? 'threaded' : 'direct'})`, async () => {
				const canvas = await mount();
				const ctx = canvas.getContext('2d', { threaded }) as any;
				ok(ctx, 'no 2d context');
				ctx.fillStyle = '#ff0000';
				ctx.fillRect(0, 0, 8, 8);
				await frames(3);
				ctx.fillStyle = '#0000ff';
				ctx.fillRect(16, 16, 8, 8);
				await frames(3);
				pixelEqual(ctx, 4, 4, [255, 0, 0, 255], 2, 'first frame lost');
				pixelEqual(ctx, 20, 20, [0, 0, 255, 255], 2, 'second frame lost');
				await frames(3);
				pixelEqual(ctx, 4, 4, [255, 0, 0, 255], 2, 'lost over frames with no draws');
				ctx.fillStyle = '#00ff00';
				ctx.fillRect(16, 0, 8, 8);
				await frames(3);
				pixelEqual(ctx, 4, 4, [255, 0, 0, 255], 2, 'lost after drawing again');
				pixelEqual(ctx, 20, 20, [0, 0, 255, 255], 2, 'lost after drawing again');
				pixelEqual(ctx, 20, 4, [0, 255, 0, 255], 2, 'third frame lost');
				unmount(canvas);
			});

			// Libraries draw text into canvases that are never shown, then read them every frame.
			test(`a 2d canvas outside the view tree keeps its drawing and reads back without waiting for the display (${threaded ? 'threaded' : 'direct'})`, async () => {
				const canvas = new Canvas();
				canvas.width = 32;
				canvas.height = 32;
				const ctx = canvas.getContext('2d', { threaded }) as any;
				ok(ctx, 'no 2d context');
				ctx.fillStyle = '#ff0000';
				ctx.fillRect(0, 0, 8, 8);
				await frames(3);
				ctx.fillStyle = '#0000ff';
				ctx.fillRect(16, 16, 8, 8);
				await frames(3);
				pixelEqual(ctx, 4, 4, [255, 0, 0, 255], 2, 'first frame lost');
				pixelEqual(ctx, 20, 20, [0, 0, 255, 255], 2, 'second frame lost');

				const reads = 20;
				const start = performance.now();
				for (let i = 0; i < reads; i++) {
					ctx.fillStyle = i % 2 ? '#00ff00' : '#ffff00';
					ctx.fillRect(16, 0, 8, 8);
					ctx.getImageData(20, 4, 1, 1);
				}
				const perRead = (performance.now() - start) / reads;
				pixelEqual(ctx, 20, 4, [0, 255, 0, 255], 2, 'last draw lost');
				// A display waits at least one vsync (8.3 ms at 120 Hz).
				ok(perRead < 4, `each draw + readback took ${perRead.toFixed(2)} ms`);
			});
		}

		for (const type of ['webgl', 'webgl2'] as const) {
			test(`a ${type} context draws as soon as its canvas is added`, async () => {
				const canvas = add();
				const gl = canvas.getContext(type) as any;
				ok(gl, `no ${type} context`);
				gl.clearColor(0, 1, 0, 1);
				gl.clear(gl.COLOR_BUFFER_BIT);
				equal(glPixel(gl).join(','), '0,255,0,255');
				await frames(5);
				gl.clear(gl.COLOR_BUFFER_BIT);
				equal(glPixel(gl).join(','), '0,255,0,255');
				unmount(canvas);
			});
		}

		if (__ANDROID__) {
			for (const type of ['webgl', 'webgl2'] as const) {
				test(`a ${type} frame drawn before the surface exists is shown once it does`, async () => {
					const canvas = add();
					const gl = canvas.getContext(type) as any;
					gl.clearColor(0, 1, 0, 1);
					gl.clear(gl.COLOR_BUFFER_BIT);
					await frames(5);
					equal(shownGreen(canvas), 255);
					unmount(canvas);
				});
			}

			test('a webgpu frame drawn before the surface exists is shown once it does', async () => {
				const adapter = await navigator.gpu.requestAdapter();
				const device = await adapter.requestDevice();
				const canvas = add();
				const ctx = canvas.getContext('webgpu') as any;
				ctx.configure({ device, format: navigator.gpu.getPreferredCanvasFormat(), alphaMode: 'premultiplied' });
				renderFrame(device, ctx);
				await frames(5);
				equal(shownGreen(canvas), 255);
				unmount(canvas);
			});
		} else {
			skip('frames drawn before the surface exists', 'Android only: other views have their surface from the start');
		}

		test('a webgpu context renders as soon as its canvas is added', async () => {
			const adapter = await navigator.gpu.requestAdapter();
			const device = await adapter.requestDevice();
			const canvas = add();
			const ctx = canvas.getContext('webgpu') as any;
			ok(ctx, 'no webgpu context');
			ok(ctx.getCapabilities(adapter)?.format?.length, 'no formats before the surface');
			ctx.configure({ device, format: navigator.gpu.getPreferredCanvasFormat(), alphaMode: 'premultiplied' });
			renderFrame(device, ctx);
			await frames(5);
			renderFrame(device, ctx);
			await frames(1);
			unmount(canvas);
		});

		test('a 2d context keeps drawing after its canvas leaves the page', async () => {
			const canvas = await mount();
			const ctx = canvas.getContext('2d') as any;
			ok(ctx, 'no 2d context');
			ctx.fillStyle = '#ff0000';
			ctx.fillRect(0, 0, 16, 16);
			unmount(canvas);
			await frames(3);
			ctx.fillStyle = '#00ff00';
			ctx.fillRect(0, 0, 16, 16);
			pixelEqual(ctx, 4, 4, [0, 255, 0, 255]);
			await collect();
			ctx.fillStyle = '#0000ff';
			ctx.fillRect(0, 0, 16, 16);
			pixelEqual(ctx, 4, 4, [0, 0, 255, 255]);
		});

		for (const type of ['webgl', 'webgl2'] as const) {
			for (const requested of [false, true]) {
				test(`an on-screen ${type} canvas honours antialias: ${requested}`, async () => {
					const canvas = await mount();
					const gl = canvas.getContext(type, { antialias: requested }) as any;
					ok(gl, `no ${type} context`);
					await frames(2);
					checkAntialias(gl, requested);
					unmount(canvas);
				});
			}
		}

		test('a webgl context keeps drawing after its canvas leaves the page', () => webglKeepsDrawing('webgl'));

		test('a webgl2 context keeps drawing after its canvas leaves the page', () => webglKeepsDrawing('webgl2'));

		test('a webgpu context keeps rendering after its canvas leaves the page', async () => {
			const adapter = await navigator.gpu.requestAdapter();
			const device = await adapter.requestDevice();
			const format = navigator.gpu.getPreferredCanvasFormat();
			const canvas = await mount();
			const ctx = canvas.getContext('webgpu') as any;
			ok(ctx, 'no webgpu context');
			ctx.configure({ device, format, alphaMode: 'premultiplied' });
			renderFrame(device, ctx);
			await frames(1);
			const width = (canvas as any).width;
			unmount(canvas);
			for (let i = 0; i < 3; i++) {
				equal(renderFrame(device, ctx).width, width, 'width');
				await frames(1);
			}
			ok(ctx.getCapabilities(adapter)?.format?.length, 'no formats once detached');
			ctx.configure({ device, format, alphaMode: 'premultiplied' });
			renderFrame(device, ctx);
			await collect();
			renderFrame(device, ctx);
		});

		test('a webgpu context survives its surface going away and coming back', async () => {
			const adapter = await navigator.gpu.requestAdapter();
			const device = await adapter.requestDevice();
			const canvas = await mount();
			const ctx = canvas.getContext('webgpu') as any;
			ctx.configure({ device, format: navigator.gpu.getPreferredCanvasFormat(), alphaMode: 'premultiplied' });
			renderFrame(device, ctx);
			canvas.visibility = 'collapse';
			await frames(3);
			renderFrame(device, ctx);
			await frames(1);
			canvas.visibility = 'visible';
			await frames(3);
			renderFrame(device, ctx);
			await frames(1);
			unmount(canvas);
		});

		// A browser presents right after the frame's callbacks, not at the next vsync.
		async function presentedWithinFrame(wrapper: any, draw: () => void) {
			const ctx = wrapper.native ?? wrapper;
			ok(typeof ctx.__presentPending === 'boolean', 'no __presentPending getter');
			const frameTimes: number[] = [];
			const delays: number[] = [];
			await new Promise<void>((resolve) => {
				let frame = 0;
				const tick = (time: number) => {
					frameTimes.push(time);
					draw();
					const drawn = performance.now();
					// The display link is still starting during the first two frames.
					if (frame >= 2) {
						const poll = () => {
							const waited = performance.now() - drawn;
							if (ctx.__presentPending === false) {
								delays.push(waited);
							} else if (waited < 100) {
								setTimeout(poll, 0);
							} else {
								delays.push(Infinity);
							}
						};
						setTimeout(poll, 0);
					}
					frame++;
					requestAnimationFrame(frame < 12 ? tick : () => setTimeout(resolve, 150));
				};
				requestAnimationFrame(() => requestAnimationFrame(tick));
			});
			const intervals = frameTimes
				.slice(1)
				.map((time, i) => time - frameTimes[i])
				.sort((a, b) => a - b);
			const interval = intervals[intervals.length >> 1];
			const late = delays.filter((delay) => !(delay < interval / 2));
			equal(late.length, 0, `presents later than half a frame (${interval.toFixed(1)} ms) after drawing: ${delays.map((d) => d.toFixed(1)).join(', ')}`);
		}

		const napiHost = (typeof __WINDOWS__ !== 'undefined' && __WINDOWS__) || (typeof __LINUX__ !== 'undefined' && __LINUX__) || (typeof __HARMONYOS__ !== 'undefined' && __HARMONYOS__);

		for (const type of ['2d', 'webgl', 'webgl2'] as const) {
			const name = `a ${type} frame drawn in requestAnimationFrame is presented within the same frame`;
			if (napiHost) {
				skip(name, 'Node-API hosts do not expose the present state');
				continue;
			}
			test(name, async () => {
				const canvas = await mount();
				const ctx = canvas.getContext(type) as any;
				ok(ctx, `no ${type} context`);
				let frame = 0;
				const draw =
					type === '2d'
						? () => {
								ctx.fillStyle = frame++ & 1 ? '#ff0000' : '#00ff00';
								ctx.fillRect(0, 0, 32, 32);
							}
						: () => {
								ctx.clearColor(frame++ & 1, 0, 0, 1);
								ctx.clear(ctx.COLOR_BUFFER_BIT);
							};
				try {
					await presentedWithinFrame(ctx, draw);
				} finally {
					unmount(canvas);
				}
			});
		}

		test('contexts dropped with their canvas are collected safely', async () => {
			for (const type of ['2d', 'webgl', 'webgl2']) {
				const canvas = await mount();
				const ctx = canvas.getContext(type) as any;
				ok(ctx, `no ${type} context`);
				unmount(canvas);
			}
			await collect();
			await wait(200);
			await collect();
		});

		// Android: detached 2D canvases share one GL context, freed with the last of them.
		for (const threaded of [true, false]) {
			test(`a detached 2d canvas draws after every earlier one was collected (${threaded ? 'threaded' : 'direct'})`, async () => {
				for (let i = 0; i < 3; i++) {
					drawDetached(threaded, '#ff0000', [255, 0, 0, 255]);
				}
				for (let i = 0; i < 3; i++) {
					await collect();
					await wait(100);
				}
				drawDetached(threaded, '#00ff00', [0, 255, 0, 255]);
			});
		}
	});
}
