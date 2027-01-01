/**
 * WebGPU: adapter/device acquisition, canvas context configuration, and render
 * passes read back through a buffer. Every test is async and needs a device.
 */

import { ImageAsset } from '@nativescript/canvas';
import { suite, test, ok, equal, notEqual, arrayEqual, rejects, makeCanvas, getPageCanvas, make2D, pixelAt } from './harness';

declare const navigator: any;
declare const java: any;

/** Null where there is no such list. */
function openFiles(): number | null {
	return __ANDROID__ ? new java.io.File('/proc/self/fd').list().length : null;
}

let devicePromise: Promise<any> | null = null;

async function getDevice() {
	if (!devicePromise) {
		devicePromise = (async () => {
			if (!navigator?.gpu) {
				throw new Error('navigator.gpu is missing');
			}
			const adapter = await navigator.gpu.requestAdapter();
			if (!adapter) {
				throw new Error('requestAdapter() returned null');
			}
			const device = await adapter.requestDevice();
			if (!device) {
				throw new Error('requestDevice() returned null');
			}
			return { adapter, device };
		})();
	}
	return devicePromise;
}

export function registerWebGPUSpec() {
	suite('webgpu.adapter', () => {
		test('navigator.gpu exists', () => {
			ok(navigator?.gpu, 'navigator.gpu is missing');
		});

		test('getPreferredCanvasFormat returns a spec format', () => {
			const format = navigator.gpu.getPreferredCanvasFormat();
			ok(format === 'bgra8unorm' || format === 'rgba8unorm', `unexpected preferred format: ${format}`);
		});

		test('GPUColorWrite is a global with the spec flags', () => {
			const flags = (global as any).GPUColorWrite;
			ok(flags, 'GPUColorWrite is missing');
			equal(flags.RED, 0x1, 'RED');
			equal(flags.GREEN, 0x2, 'GREEN');
			equal(flags.BLUE, 0x4, 'BLUE');
			equal(flags.ALPHA, 0x8, 'ALPHA');
			equal(flags.ALL, 0xf, 'ALL');
		});

		test('requestAdapter resolves to an adapter', async () => {
			const { adapter } = await getDevice();
			ok(adapter, 'no adapter');
			ok(adapter.limits, 'adapter.limits is missing');
			ok(adapter.features, 'adapter.features is missing');
		});

		test('adapter.limits reports the required minimums', async () => {
			const { adapter } = await getDevice();
			// Every WebGPU implementation must meet at least the default limits.
			ok(adapter.limits.maxTextureDimension2D >= 8192, `maxTextureDimension2D is ${adapter.limits.maxTextureDimension2D}`);
			ok(adapter.limits.maxBindGroups >= 4, `maxBindGroups is ${adapter.limits.maxBindGroups}`);
			ok(adapter.limits.maxBufferSize >= 268435456, `maxBufferSize is ${adapter.limits.maxBufferSize}`);
		});

		test('adapter.features is a set-like', async () => {
			const { adapter } = await getDevice();
			equal(typeof adapter.features.has, 'function', 'features.has');
			equal(adapter.features.has('not-a-real-feature'), false, 'an unknown feature must not be present');
		});

		test('adapter.info names the vendor', async () => {
			const { adapter } = await getDevice();
			const info = adapter.info;
			ok(info, 'adapter.info is missing');
			equal(adapter.info, info, 'the same object each time');
			equal(typeof info.vendor, 'string', 'vendor');
		});

		test('requestDevice resolves to a device with a queue', async () => {
			const { device } = await getDevice();
			ok(device, 'no device');
			ok(device.queue, 'device.queue is missing');
			equal(typeof device.queue.submit, 'function', 'queue.submit');
			equal(typeof device.createBuffer, 'function', 'createBuffer');
		});
	});

	// A WebGPU surface needs a real window, so these run against the page's own
	// canvas rather than an offscreen one. That canvas can only hand out one
	// context, so the whole group shares it.
	suite('webgpu.canvas', () => {
		function surfaceCanvas() {
			const canvas = getPageCanvas();
			if (!canvas) {
				throw new Error('no on-screen canvas: WebGPU needs a real surface');
			}
			return canvas;
		}

		test('getContext("webgpu") returns a context', async () => {
			await getDevice();
			const ctx = surfaceCanvas().getContext('webgpu') as any;
			ok(ctx, 'no webgpu context');
			equal(typeof ctx.configure, 'function', 'configure');
			equal(typeof ctx.getCurrentTexture, 'function', 'getCurrentTexture');
		});

		test('getContext("webgpu") is idempotent', async () => {
			await getDevice();
			const canvas = surfaceCanvas();
			equal(canvas.getContext('webgpu'), canvas.getContext('webgpu'));
		});

		test('a webgpu canvas refuses a 2d context', async () => {
			await getDevice();
			const canvas = surfaceCanvas();
			ok(canvas.getContext('webgpu'), 'precondition');
			equal(canvas.getContext('2d'), null);
		});

		test('getCapabilities lists the surface formats', async () => {
			const { adapter } = await getDevice();
			const ctx = surfaceCanvas().getContext('webgpu') as any;
			const caps = ctx.getCapabilities(adapter);
			ok(caps, 'no capabilities');
			ok(Array.isArray(caps.format) || Array.isArray(caps.formats), 'formats should be a list');
		});

		test('configure then getCurrentTexture returns a texture of the canvas size', async () => {
			const { device } = await getDevice();
			const canvas = surfaceCanvas();
			const ctx = canvas.getContext('webgpu') as any;
			ctx.configure({ device, format: navigator.gpu.getPreferredCanvasFormat(), alphaMode: 'premultiplied' });
			const texture = ctx.getCurrentTexture();
			ok(texture, 'no current texture');
			equal(texture.width, (canvas as any).width, 'width');
			equal(texture.height, (canvas as any).height, 'height');
			ok(texture.createView(), 'createView');
		});

		test('getCurrentTexture returns the same texture until the frame is presented or reconfigured', async () => {
			const { device } = await getDevice();
			const ctx = surfaceCanvas().getContext('webgpu') as any;
			const config = { device, format: navigator.gpu.getPreferredCanvasFormat(), alphaMode: 'premultiplied' };
			ctx.configure(config);
			const first = ctx.getCurrentTexture();
			equal(ctx.getCurrentTexture(), first, 'same texture within a frame');
			ctx.presentSurface();
			const second = ctx.getCurrentTexture();
			notEqual(second, first, 'a new texture after present');
			ctx.configure(config);
			notEqual(ctx.getCurrentTexture(), second, 'a new texture after configure');
		});

		test('toDataURL reads back the current frame', async () => {
			const { device } = await getDevice();
			const canvas = surfaceCanvas() as any;
			const ctx = canvas.getContext('webgpu') as any;
			ctx.configure({ device, format: navigator.gpu.getPreferredCanvasFormat(), alphaMode: 'opaque' });
			const encoder = device.createCommandEncoder();
			const pass = encoder.beginRenderPass({
				colorAttachments: [{ view: ctx.getCurrentTexture().createView(), clearValue: { r: 0, g: 0, b: 1, a: 1 }, loadOp: 'clear', storeOp: 'store' }],
			});
			pass.end();
			device.queue.submit([encoder.finish()]);

			const url: string = canvas.toDataURL('image/png');
			const comma = url.indexOf(',');
			ok(url.startsWith('data:image/png') && comma > 0 && comma < url.length - 1, `not a png: ${url.substring(0, 32)}`);
			const [, buffer] = (global as any).CanvasModule.__base64Decode(url.substring(comma + 1));
			const asset = new ImageAsset();
			ok(asset.loadFromEncodedBytesSync(new Uint8Array(buffer)), 'the data URL did not decode');
			equal(asset.width, canvas.width, 'width');
			equal(asset.height, canvas.height, 'height');
			const { ctx: c2d } = make2D(canvas.width, canvas.height);
			c2d.drawImage(asset, 0, 0);
			const [r, g, b, a] = pixelAt(c2d, canvas.width >> 1, canvas.height >> 1);
			ok(r < 8 && g < 8 && b > 247 && a > 247, `expected blue, got [${r}, ${g}, ${b}, ${a}]`);
		});

		function clearTo(device: any, ctx: any, color: { r: number; g: number; b: number; a: number }) {
			const encoder = device.createCommandEncoder();
			const pass = encoder.beginRenderPass({
				colorAttachments: [{ view: ctx.getCurrentTexture().createView(), clearValue: color, loadOp: 'clear', storeOp: 'store' }],
			});
			pass.end();
			device.queue.submit([encoder.finish()]);
		}

		/**
		 * Runs `draw` in `frames` consecutive animation frames, each requested from inside the last as
		 * a game loop does (a request from outside a frame runs straight away, not at the next vsync).
		 */
		function animate(frames: number, draw: (frame: number) => void): Promise<void> {
			return new Promise((resolve) => {
				let frame = 0;
				const tick = () => {
					draw(frame);
					frame++;
					requestAnimationFrame(frame < frames ? tick : () => setTimeout(resolve, 0));
				};
				requestAnimationFrame(() => requestAnimationFrame(tick));
			});
		}

		const nextTask = () => new Promise<void>((resolve) => setTimeout(resolve, 0));

		test('a frame drawn in requestAnimationFrame is presented within the same frame', async () => {
			const { device } = await getDevice();
			const ctx = surfaceCanvas().getContext('webgpu') as any;
			ctx.configure({ device, format: navigator.gpu.getPreferredCanvasFormat(), alphaMode: 'opaque' });
			const frameTimes: number[] = [];
			const delays: number[] = [];
			await new Promise<void>((resolve) => {
				let frame = 0;
				const tick = (time: number) => {
					frameTimes.push(time);
					clearTo(device, ctx, { r: 0, g: 1, b: 0, a: 1 });
					const drawn = performance.now();
					// The first two frames are left out: the display link is still starting.
					if (frame >= 2) {
						// Timed from the first poll: NativeScript Windows runs timers once a frame, so the first poll can
						// itself land a frame after drawing. A present at the next vsync still shows on a later poll.
						let first = 0;
						const poll = () => {
							const now = performance.now();
							first ||= now;
							if (ctx.native.hasCurrentTexture === false) {
								delays.push(now - first);
							} else if (now - drawn < 100) {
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
			// A browser presents right after the frame's callbacks; a present at the next vsync is a frame late.
			const late = delays.filter((delay) => !(delay < interval / 2));
			equal(late.length, 0, `presents later than half a frame (${interval.toFixed(1)} ms) after drawing: ${delays.map((d) => d.toFixed(1)).join(', ')}`);
		});

		test('per-frame texture wrappers are released once the frame is presented', async () => {
			const { device } = await getDevice();
			const ctx = surfaceCanvas().getContext('webgpu') as any;
			ctx.configure({ device, format: navigator.gpu.getPreferredCanvasFormat(), alphaMode: 'opaque' });
			await animate(30, () => clearTo(device, ctx, { r: 0, g: 1, b: 0, a: 1 }));
			ok(ctx._swapchainTextures.length <= 1, `${ctx._swapchainTextures.length} textures retained`);
			ok(ctx._swapchainViews.length <= 1, `${ctx._swapchainViews.length} views retained`);
		});

		test('toDataURL after the frame is presented still reads it', async () => {
			const { device } = await getDevice();
			const canvas = surfaceCanvas() as any;
			const ctx = canvas.getContext('webgpu') as any;
			ctx.configure({ device, format: navigator.gpu.getPreferredCanvasFormat(), alphaMode: 'opaque' });
			await animate(1, () => clearTo(device, ctx, { r: 1, g: 0, b: 0, a: 1 }));
			await nextTask();
			const url: string = canvas.toDataURL('image/png');
			const comma = url.indexOf(',');
			ok(url.startsWith('data:image/png') && comma > 0, `not a png: ${url.substring(0, 32)}`);
			const [, buffer] = (global as any).CanvasModule.__base64Decode(url.substring(comma + 1));
			const asset = new ImageAsset();
			ok(asset.loadFromEncodedBytesSync(new Uint8Array(buffer)), 'the data URL did not decode');
			const { ctx: c2d } = make2D(canvas.width, canvas.height);
			c2d.drawImage(asset, 0, 0);
			const [r, g, b, a] = pixelAt(c2d, canvas.width >> 1, canvas.height >> 1);
			ok(r > 247 && g < 8 && b < 8 && a > 247, `expected red, got [${r}, ${g}, ${b}, ${a}]`);
		});

		test('every canvas format and alpha mode presents without errors', async () => {
			const { device } = await getDevice();
			const canvas = surfaceCanvas() as any;
			const ctx = canvas.getContext('webgpu') as any;
			const errors: string[] = [];
			const onError = (event: any) => errors.push(String(event?.error?.message ?? event?.error));
			device.addEventListener('uncapturederror', onError);
			try {
				for (const format of ['bgra8unorm', 'rgba8unorm', 'rgba16float']) {
					for (const alphaMode of ['opaque', 'premultiplied']) {
						ctx.configure({ device, format, alphaMode });
						equal(ctx.getCurrentTexture().format, format, `${format} ${alphaMode}: getCurrentTexture().format`);
						await animate(4, () => clearTo(device, ctx, { r: 1, g: 0.5, b: 0, a: 1 }));
					}
				}
			} finally {
				device.removeEventListener('uncapturederror', onError);
			}
			equal(errors.length, 0, `uncaptured errors: ${errors.join(' | ')}`);
		});

		test('an rgba8unorm canvas reads back in channel order', async () => {
			const { device } = await getDevice();
			const canvas = surfaceCanvas() as any;
			const ctx = canvas.getContext('webgpu') as any;
			ctx.configure({ device, format: 'rgba8unorm', alphaMode: 'opaque' });
			await animate(3, () => clearTo(device, ctx, { r: 1, g: 0.5, b: 0, a: 1 }));
			clearTo(device, ctx, { r: 1, g: 0.5, b: 0, a: 1 });
			const url: string = canvas.toDataURL('image/png');
			const [, buffer] = (global as any).CanvasModule.__base64Decode(url.substring(url.indexOf(',') + 1));
			const asset = new ImageAsset();
			ok(asset.loadFromEncodedBytesSync(new Uint8Array(buffer)), 'the data URL did not decode');
			const { ctx: c2d } = make2D(canvas.width, canvas.height);
			c2d.drawImage(asset, 0, 0);
			const [r, g, b, a] = pixelAt(c2d, canvas.width >> 1, canvas.height >> 1);
			ok(r > 247 && g > 120 && g < 136 && b < 8 && a > 247, `expected orange, got [${r}, ${g}, ${b}, ${a}]`);
		});
	});

	suite('webgpu.device', () => {
		test('createBuffer reports its size and usage', async () => {
			const { device } = await getDevice();
			const buffer = device.createBuffer({ size: 256, usage: GPUBufferUsage.COPY_DST | GPUBufferUsage.MAP_READ });
			ok(buffer, 'no buffer');
			equal(Number(buffer.size), 256, 'size');
			buffer.destroy();
		});

		test('writeBuffer then map reads the bytes back', async () => {
			const { device } = await getDevice();
			const size = 16;
			const upload = device.createBuffer({ size, usage: GPUBufferUsage.COPY_SRC | GPUBufferUsage.COPY_DST });
			const readback = device.createBuffer({ size, usage: GPUBufferUsage.COPY_DST | GPUBufferUsage.MAP_READ });

			const source = new Uint8Array(size);
			for (let i = 0; i < size; i++) {
				source[i] = i * 3;
			}
			device.queue.writeBuffer(upload, 0, source);

			const encoder = device.createCommandEncoder();
			encoder.copyBufferToBuffer(upload, 0, readback, 0, size);
			device.queue.submit([encoder.finish()]);

			await readback.mapAsync(GPUMapMode.READ);
			const mapped = new Uint8Array(readback.getMappedRange().slice(0));
			readback.unmap();
			arrayEqual(mapped, Array.from(source) as any);
		});

		async function readBytes(device: any, buffer: any, size: number) {
			const readback = device.createBuffer({ size, usage: GPUBufferUsage.COPY_DST | GPUBufferUsage.MAP_READ });
			const encoder = device.createCommandEncoder();
			encoder.copyBufferToBuffer(buffer, 0, readback, 0, size);
			device.queue.submit([encoder.finish()]);
			await readback.mapAsync(GPUMapMode.READ);
			const bytes = Array.from(new Uint8Array(readback.getMappedRange().slice(0)));
			readback.unmap();
			readback.destroy();
			return bytes;
		}

		function makeTarget(device: any, size: number) {
			return device.createBuffer({ size, usage: GPUBufferUsage.COPY_SRC | GPUBufferUsage.COPY_DST });
		}

		test('writeBuffer offsets and sizes count elements for a TypedArray', async () => {
			const { device } = await getDevice();
			const target = makeTarget(device, 32);
			device.queue.writeBuffer(target, 4, new Uint32Array([10, 11, 12, 13, 14, 15]), 2, 3);
			const words = new Uint32Array(new Uint8Array(await readBytes(device, target, 32)).buffer);
			arrayEqual(Array.from(words), [0, 12, 13, 14, 0, 0, 0, 0]);
		});

		test('writeBuffer offsets and sizes count bytes for an ArrayBuffer, DataView and Array', async () => {
			const { device } = await getDevice();
			const source = new Uint8Array([1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12]);
			const fromBuffer = makeTarget(device, 8);
			device.queue.writeBuffer(fromBuffer, 0, source.buffer, 4, 8);
			arrayEqual(await readBytes(device, fromBuffer, 8), [5, 6, 7, 8, 9, 10, 11, 12]);

			const fromView = makeTarget(device, 8);
			device.queue.writeBuffer(fromView, 0, new DataView(source.buffer, 2, 8), 4);
			arrayEqual(await readBytes(device, fromView, 8), [7, 8, 9, 10, 0, 0, 0, 0]);

			const fromArray = makeTarget(device, 8);
			device.queue.writeBuffer(fromArray, 0, [21, 22, 23, 24, 25, 26, 27, 28] as any, 4);
			arrayEqual(await readBytes(device, fromArray, 8), [25, 26, 27, 28, 0, 0, 0, 0]);
		});

		test('writeBuffer pads an unaligned size with zeros and clamps a size past the data', async () => {
			const { device } = await getDevice();
			const target = makeTarget(device, 16);
			device.queue.writeBuffer(target, 0, new Uint8Array(16).fill(255));
			device.queue.writeBuffer(target, 0, new Uint8Array([1, 2, 3]));
			device.queue.writeBuffer(target, 8, new Uint8Array([4, 5, 6, 7]), 0, 100);
			arrayEqual(await readBytes(device, target, 16), [1, 2, 3, 0, 255, 255, 255, 255, 4, 5, 6, 7, 255, 255, 255, 255]);
		});

		test('writeBuffer in a hot loop keeps every write in order', async () => {
			const { device } = await getDevice();
			const small = makeTarget(device, 64);
			const large = makeTarget(device, 512);
			const floats = new Float32Array(4);
			const words = new Uint32Array(32);
			const iterations = 20000;
			for (let i = 0; i < iterations; i++) {
				floats[0] = i;
				floats[1] = i + 1;
				floats[2] = i + 2;
				floats[3] = i + 3;
				device.queue.writeBuffer(small, (i & 3) * 16, floats);
				words.fill(i);
				device.queue.writeBuffer(large, (i & 3) * 128, words, 1, 30);
			}
			const smallFloats = Array.from(new Float32Array(new Uint8Array(await readBytes(device, small, 64)).buffer));
			const expected: number[] = [];
			for (let slot = 0; slot < 4; slot++) {
				const last = iterations - 4 + slot;
				expected.push(last, last + 1, last + 2, last + 3);
			}
			arrayEqual(smallFloats, expected);
			const largeWords = Array.from(new Uint32Array(new Uint8Array(await readBytes(device, large, 512)).buffer));
			for (let slot = 0; slot < 4; slot++) {
				const last = iterations - 4 + slot;
				const row = largeWords.slice(slot * 32, slot * 32 + 32);
				arrayEqual(row, [...new Array(30).fill(last), 0, 0]);
			}
		});

		test('copyBufferToBuffer copies a range between offsets, in a hot loop too', async () => {
			const { device } = await getDevice();
			const source = makeTarget(device, 64);
			const target = makeTarget(device, 64);
			const bytes = new Uint8Array(64);
			for (let i = 0; i < 64; i++) {
				bytes[i] = i;
			}
			device.queue.writeBuffer(source, 0, bytes);
			const encoder = device.createCommandEncoder();
			for (let i = 0; i < 5000; i++) {
				encoder.copyBufferToBuffer(source, 8, target, 16, 8);
			}
			encoder.copyBufferToBuffer(source, 32, target, 40, 4);
			device.queue.submit([encoder.finish()]);
			const result = await readBytes(device, target, 64);
			const expected = new Array(64).fill(0);
			for (let i = 0; i < 8; i++) {
				expected[16 + i] = 8 + i;
			}
			for (let i = 0; i < 4; i++) {
				expected[40 + i] = 32 + i;
			}
			arrayEqual(result, expected);
		});

		test('a shader module compiles', async () => {
			const { device } = await getDevice();
			const module = device.createShaderModule({
				code: `
@vertex fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
  var p = array(vec2f(-1.0, -1.0), vec2f(3.0, -1.0), vec2f(-1.0, 3.0));
  return vec4f(p[i], 0.0, 1.0);
}
@fragment fn fs() -> @location(0) vec4f { return vec4f(0.0, 1.0, 0.0, 1.0); }
`,
			});
			ok(module, 'no shader module');
			const info = await module.getCompilationInfo?.();
			if (info) {
				const errors = (info.messages ?? []).filter((m: any) => m.type === 'error');
				equal(errors.length, 0, errors.map((m: any) => m.message).join('; '));
			}
		});

		test('a render pass clears a texture to an exact colour', async () => {
			const { device } = await getDevice();
			const size = 4;
			const texture = device.createTexture({
				size: { width: size, height: size, depthOrArrayLayers: 1 },
				format: 'rgba8unorm',
				usage: GPUTextureUsage.RENDER_ATTACHMENT | GPUTextureUsage.COPY_SRC,
			});

			const encoder = device.createCommandEncoder();
			const pass = encoder.beginRenderPass({
				colorAttachments: [
					{
						view: texture.createView(),
						clearValue: { r: 1, g: 0, b: 0, a: 1 },
						loadOp: 'clear',
						storeOp: 'store',
					},
				],
			});
			pass.end();

			// 256-byte row alignment is required by copyTextureToBuffer.
			const bytesPerRow = 256;
			const readback = device.createBuffer({ size: bytesPerRow * size, usage: GPUBufferUsage.COPY_DST | GPUBufferUsage.MAP_READ });
			encoder.copyTextureToBuffer({ texture }, { buffer: readback, bytesPerRow }, { width: size, height: size, depthOrArrayLayers: 1 });
			device.queue.submit([encoder.finish()]);

			await readback.mapAsync(GPUMapMode.READ);
			const pixels = new Uint8Array(readback.getMappedRange().slice(0));
			readback.unmap();
			arrayEqual(pixels.subarray(0, 4), [255, 0, 0, 255]);
		});

		test('a full render pipeline draws a green triangle', async () => {
			const { device } = await getDevice();
			const size = 4;
			const module = device.createShaderModule({
				code: `
@vertex fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
  var p = array(vec2f(-1.0, -1.0), vec2f(3.0, -1.0), vec2f(-1.0, 3.0));
  return vec4f(p[i], 0.0, 1.0);
}
@fragment fn fs() -> @location(0) vec4f { return vec4f(0.0, 1.0, 0.0, 1.0); }
`,
			});

			const pipeline = device.createRenderPipeline({
				layout: 'auto',
				vertex: { module, entryPoint: 'vs' },
				fragment: { module, entryPoint: 'fs', targets: [{ format: 'rgba8unorm' }] },
				primitive: { topology: 'triangle-list' },
			});
			ok(pipeline, 'no pipeline');

			const texture = device.createTexture({
				size: { width: size, height: size, depthOrArrayLayers: 1 },
				format: 'rgba8unorm',
				usage: GPUTextureUsage.RENDER_ATTACHMENT | GPUTextureUsage.COPY_SRC,
			});

			const encoder = device.createCommandEncoder();
			const pass = encoder.beginRenderPass({
				colorAttachments: [
					{
						view: texture.createView(),
						clearValue: { r: 0, g: 0, b: 0, a: 1 },
						loadOp: 'clear',
						storeOp: 'store',
					},
				],
			});
			pass.setPipeline(pipeline);
			pass.draw(3);
			pass.end();

			const bytesPerRow = 256;
			const readback = device.createBuffer({ size: bytesPerRow * size, usage: GPUBufferUsage.COPY_DST | GPUBufferUsage.MAP_READ });
			encoder.copyTextureToBuffer({ texture }, { buffer: readback, bytesPerRow }, { width: size, height: size, depthOrArrayLayers: 1 });
			device.queue.submit([encoder.finish()]);

			await readback.mapAsync(GPUMapMode.READ);
			const pixels = new Uint8Array(readback.getMappedRange().slice(0));
			readback.unmap();
			arrayEqual(pixels.subarray(0, 4), [0, 255, 0, 255]);
		});

		test('an invalid pipeline surfaces through popErrorScope', async () => {
			const { device } = await getDevice();
			if (typeof device.pushErrorScope !== 'function') {
				throw new Error('device.pushErrorScope is missing');
			}
			device.pushErrorScope('validation');
			try {
				device.createRenderPipeline({
					layout: 'auto',
					vertex: { module: device.createShaderModule({ code: `@vertex fn vs() -> @builtin(position) vec4f { return vec4f(0.0); }` }), entryPoint: 'nope' },
					fragment: undefined,
				});
			} catch (e) {
				// Some implementations throw immediately; either is acceptable.
			}
			const error = await device.popErrorScope();
			ok(error, 'a validation error was expected from an unknown entry point');
		});

		test('onSubmittedWorkDone, mapAsync and async pipelines settle in a hot loop and leave no files open', async () => {
			const { device } = await getDevice();
			const module = device.createShaderModule({ code: '@compute @workgroup_size(1) fn main() {}' });
			const buffer = device.createBuffer({ size: 16, usage: GPUBufferUsage.COPY_DST | GPUBufferUsage.MAP_READ });
			const round = async () => {
				const waits = Array.from({ length: 8 }, () => device.queue.onSubmittedWorkDone());
				device.queue.submit([device.createCommandEncoder().finish()]);
				await Promise.all([...waits, device.createComputePipelineAsync({ layout: 'auto', compute: { module, entryPoint: 'main' } })]);
				await buffer.mapAsync(GPUMapMode.READ);
				buffer.unmap();
			};
			await round();
			const before = openFiles();
			for (let i = 0; i < 40; i++) {
				await round();
			}
			const after = openFiles();
			buffer.destroy();
			if (before !== null) {
				ok(after! - before < 20, `${after! - before} more files are open after 400 callbacks`);
			}
		});

		test('destroy() resolves lost, and using the device after it is harmless', async () => {
			const { adapter } = await getDevice();
			const device = await adapter.requestDevice();
			let reason: string | null = null;
			device.lost.then((info: any) => (reason = info.reason));
			device.destroy();
			for (let i = 0; i < 50; i++) {
				device.createBuffer({ size: 16, usage: GPUBufferUsage.COPY_DST });
				device.queue.submit([device.createCommandEncoder().finish()]);
				await new Promise((resolve) => setTimeout(resolve, 2));
			}
			equal(reason, 'destroyed', 'reason');
		});

		test('unmap aborts a pending mapAsync and the buffer maps again', async () => {
			const { device } = await getDevice();
			const buffer = device.createBuffer({ size: 16, usage: GPUBufferUsage.COPY_DST | GPUBufferUsage.MAP_READ });
			const pending = buffer.mapAsync(GPUMapMode.READ);
			buffer.unmap();
			await rejects(pending, 'unmap must abort the pending mapAsync');
			await buffer.mapAsync(GPUMapMode.READ);
			equal(buffer.mapState, 'mapped', 'mapState');
			buffer.unmap();
			buffer.destroy();
		});

		test('submitting a destroyed buffer reports into the open scope', async () => {
			const { device } = await getDevice();
			const source = device.createBuffer({ size: 16, usage: GPUBufferUsage.COPY_SRC });
			const target = device.createBuffer({ size: 16, usage: GPUBufferUsage.COPY_DST });
			source.destroy();
			device.pushErrorScope('validation');
			const encoder = device.createCommandEncoder();
			encoder.copyBufferToBuffer(source, 0, target, 0, 16);
			device.queue.submit([encoder.finish()]);
			const error = await device.popErrorScope();
			ok(error, 'a validation error was expected from a destroyed buffer');
			target.destroy();
		});

		test('nested popErrorScope calls resolve in call order', async () => {
			const { device } = await getDevice();
			const order: string[] = [];
			const source = device.createBuffer({ size: 16, usage: GPUBufferUsage.COPY_SRC });
			const target = device.createBuffer({ size: 16, usage: GPUBufferUsage.COPY_DST });
			source.destroy();

			device.pushErrorScope('validation');
			device.pushErrorScope('validation');
			// Raised on the queue: the inner scope's answer follows the submit.
			const encoder = device.createCommandEncoder();
			encoder.copyBufferToBuffer(source, 0, target, 0, 16);
			device.queue.submit([encoder.finish()]);
			const inner = device.popErrorScope().then((error) => {
				order.push('inner');
				return error;
			});
			// Raised during the call itself.
			try {
				device.createRenderPipeline({
					layout: 'auto',
					vertex: { module: device.createShaderModule({ code: `@vertex fn vs() -> @builtin(position) vec4f { return vec4f(0.0); }` }), entryPoint: 'nope' },
				});
			} catch (e) {}
			const outer = device.popErrorScope().then((error) => {
				order.push('outer');
				return error;
			});

			const [innerError, outerError] = await Promise.all([inner, outer]);
			arrayEqual(order as any, ['inner', 'outer'] as any);
			ok(innerError, 'inner scope: destroyed buffer');
			ok(outerError, 'outer scope: unknown entry point');
			target.destroy();
		});

		test('copies take origins as arrays', async () => {
			const { device } = await getDevice();
			const make = () => device.createTexture({ size: [4, 4, 2], format: 'rgba8unorm', usage: GPUTextureUsage.COPY_SRC | GPUTextureUsage.COPY_DST });
			const [first, second] = [make(), make()];
			const readback = device.createBuffer({ size: 256, usage: GPUBufferUsage.COPY_DST | GPUBufferUsage.MAP_READ });
			device.queue.writeTexture({ texture: first, origin: [1, 2, 1] }, new Uint8Array([10, 20, 30, 40]), { bytesPerRow: 4 }, [1, 1, 1]);
			const encoder = device.createCommandEncoder();
			encoder.copyTextureToTexture({ texture: first, origin: [1, 2, 1] }, { texture: second, origin: [3, 0, 1] }, [1, 1, 1]);
			encoder.copyTextureToBuffer({ texture: second, origin: [3, 0, 1] }, { buffer: readback, bytesPerRow: 256 }, [1, 1, 1]);
			device.queue.submit([encoder.finish()]);
			await readback.mapAsync(GPUMapMode.READ);
			arrayEqual(new Uint8Array(readback.getMappedRange()).slice(0, 4), [10, 20, 30, 40], 'the texel');
			readback.unmap();
		});
	});

	suite('webgpu.video', () => {
		/** A colour no frame of the test clip contains, so "unchanged" is unambiguous. */
		const SENTINEL = [255, 0, 255, 255];

		/**
		 * Upload the video's current frame until one lands, then report what arrived.
		 *
		 * The destination is cleared to a sentinel before each attempt, so a frame counts
		 * as having arrived when the pixels stop being the sentinel. Testing for
		 * "not black" instead would hang on a clip that opens on a dark frame.
		 */
		async function uploadUntilFrame(device: any, video: any, size = 64) {
			const texture = device.createTexture({
				size: [size, size, 1],
				format: 'rgba8unorm',
				// RENDER_ATTACHMENT is required of copyExternalImageToTexture destinations
				// by the spec, and is what lets the zero-copy path blit into this texture.
				usage: GPUTextureUsage.COPY_DST | GPUTextureUsage.COPY_SRC | GPUTextureUsage.RENDER_ATTACHMENT,
			});

			const bytesPerRow = 256;
			const readback = device.createBuffer({
				size: bytesPerRow * size,
				usage: GPUBufferUsage.COPY_DST | GPUBufferUsage.MAP_READ,
			});

			for (let attempt = 0; attempt < 150; attempt++) {
				const clear = device.createCommandEncoder();
				clear
					.beginRenderPass({
						colorAttachments: [
							{
								view: texture.createView(),
								clearValue: { r: 1, g: 0, b: 1, a: 1 },
								loadOp: 'clear',
								storeOp: 'store',
							},
						],
					})
					.end();
				device.queue.submit([clear.finish()]);

				device.queue.copyExternalImageToTexture({ source: video }, { texture }, [size, size, 1]);

				const encoder = device.createCommandEncoder();
				encoder.copyTextureToBuffer({ texture }, { buffer: readback, bytesPerRow }, { width: size, height: size, depthOrArrayLayers: 1 });
				device.queue.submit([encoder.finish()]);

				await readback.mapAsync(GPUMapMode.READ);
				const pixels = new Uint8Array(readback.getMappedRange().slice(0));
				readback.unmap();

				for (let i = 0; i < pixels.length; i += 4) {
					if (pixels[i] !== SENTINEL[0] || pixels[i + 1] !== SENTINEL[1] || pixels[i + 2] !== SENTINEL[2]) {
						return { pixels, attempt };
					}
				}

				await new Promise((resolve) => setTimeout(resolve, 32));
			}

			return null;
		}

		async function makeVideo() {
			const video: any = document.createElement('video');
			video.loop = true;
			video.muted = true;
			video.autoplay = true;
			video.src = '~/assets/file-assets/webgpu/pano.mp4';
			try {
				await video.play();
			} catch (e) {
				// Playback may resolve late or not at all on some devices; the upload
				// loop below is what actually decides whether frames arrive.
			}
			return video;
		}

		/** Say exactly which link in the zero-copy chain is missing, not just that it is. */
		function reportPath(device: any, video: any) {
			const inner = video._video;
			let detail = '';

			if (__ANDROID__) {
				let utils: any;
				try {
					utils = (global as any).org?.nativescript?.canvas?.Utils;
				} catch (e) {}
				detail = ` Utils=${!!utils} bridge=${typeof utils?.hardwareBufferPointer} helper=${typeof inner?._instance?.supportsGPUFrames}`;
				try {
					detail += ` helperSays=${inner?._instance?.supportsGPUFrames()}`;
				} catch (e) {
					detail += ` helperSays=threw:${e}`;
				}
			} else {
				detail = ` frameDevice=${device.__frameDevice ?? 0}`;
			}

			const zeroCopy = !!inner?.supportsGPUFrames?.(device.__frameDevice ?? 0);
			console.log(`SPEC|info|webgpu.video zero-copy ${zeroCopy ? 'active' : 'unavailable'};${detail}`);
			return zeroCopy;
		}

		test('a decoded video frame reaches a texture', async () => {
			const { device } = await getDevice();
			const video = await makeVideo();

			const started = Date.now();
			const result = await uploadUntilFrame(device, video);
			reportPath(device, video);
			ok(result, 'no video frame reached the texture within ~5s');
			console.log(`SPEC|info|webgpu.video first frame after ${result.attempt + 1} upload(s), ${Date.now() - started}ms`);
		});

		test('repeated uploads keep producing frames', async () => {
			const { device } = await getDevice();
			const video = await makeVideo();

			const first = await uploadUntilFrame(device, video);
			ok(first, 'no first frame');

			// A frame the decoder never released — an ImageReader starved of buffers on
			// Android, say — shows up as the second upload never completing.
			const second = await uploadUntilFrame(device, video);
			ok(second, 'a second frame never arrived: the decoder may be starved of buffers');
		});
	});
}
