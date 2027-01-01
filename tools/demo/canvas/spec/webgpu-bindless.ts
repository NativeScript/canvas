import { suite, test, ok, equal, arrayEqual, throws, skipTest } from './harness';

declare const navigator: any;

const TEXTURES = ['texture-binding-array', 'sampled-texture-and-storage-buffer-array-non-uniform-indexing'];

let adapterPromise: Promise<any> | null = null;

async function getDevice(features: string[]) {
	adapterPromise ??= navigator.gpu.requestAdapter();
	const adapter = await adapterPromise;
	const missing = features.filter((name) => !adapter.features.has(name));
	if (missing.length) skipTest(`the adapter has no ${missing.join(', ')}`);
	return adapter.requestDevice({ requiredFeatures: [...features] });
}

/** A device that reports any validation error as a failure. */
async function checked(features: string[], body: (device: any) => Promise<void>) {
	const device = await getDevice(features);
	device.pushErrorScope('validation');
	await body(device);
	const error = await device.popErrorScope();
	equal(error?.message ?? null, null);
	device.destroy();
}

/** The red channel of the 8 pixels `draw` leaves in an 8x1 target. */
async function drawn(device: any, draw: (pass: any) => void) {
	const texture = device.createTexture({ size: [8, 1], format: 'rgba8unorm', usage: GPUTextureUsage.RENDER_ATTACHMENT | GPUTextureUsage.COPY_SRC });
	const readback = device.createBuffer({ size: 256, usage: GPUBufferUsage.COPY_DST | GPUBufferUsage.MAP_READ });
	const encoder = device.createCommandEncoder();
	const pass = encoder.beginRenderPass({ colorAttachments: [{ view: texture.createView(), loadOp: 'clear', storeOp: 'store', clearValue: { r: 0, g: 0, b: 0, a: 0 } }] });
	draw(pass);
	pass.end();
	encoder.copyTextureToBuffer({ texture }, { buffer: readback, bytesPerRow: 256 }, [8, 1]);
	device.queue.submit([encoder.finish()]);
	await readback.mapAsync(GPUMapMode.READ);
	const bytes = new Uint8Array(readback.getMappedRange().slice(0));
	readback.unmap();
	return Array.from({ length: 8 }, (_, i) => bytes[i * 4]);
}

function points(device: any, code: string, layout: any = 'auto') {
	const module = device.createShaderModule({ code });
	return device.createRenderPipeline({
		layout,
		vertex: { module, entryPoint: 'vs' },
		fragment: { module, entryPoint: 'fs', targets: [{ format: 'rgba8unorm' }] },
		primitive: { topology: 'point-list' },
	});
}

const pointVS = /* wgsl */ `
struct V { @builtin(position) p: vec4<f32>, @location(0) @interpolate(flat) i: u32 }
@vertex fn vs(@builtin(vertex_index) i: u32) -> V {
  return V(vec4<f32>((f32(i) + 0.5) / 4.0 - 1.0, 0.0, 0.0, 1.0), i);
}`;

export function registerWebGPUBindlessSpec() {
	suite('webgpu.bindless', () => {
		test('a shader indexes an array of 8 textures', () =>
			checked(TEXTURES, async (device) => {
				const views = Array.from({ length: 8 }, (_, i) => {
					const texture = device.createTexture({ size: [1, 1], format: 'rgba8unorm', usage: GPUTextureUsage.TEXTURE_BINDING | GPUTextureUsage.COPY_DST });
					device.queue.writeTexture({ texture }, new Uint8Array([10 + i, 0, 0, 255]), { bytesPerRow: 4 }, [1, 1]);
					return texture.createView();
				});
				const groupLayout = device.createBindGroupLayout({ entries: [{ binding: 0, visibility: GPUShaderStage.FRAGMENT, texture: {}, count: 8 }] });
				const pipeline = points(
					device,
					`enable wgpu_binding_array;
@group(0) @binding(0) var textures: binding_array<texture_2d<f32>, 8>;
${pointVS}
@fragment fn fs(v: V) -> @location(0) vec4<f32> { return textureLoad(textures[7u - v.i], vec2<i32>(0), 0); }`,
					device.createPipelineLayout({ bindGroupLayouts: [groupLayout] }),
				);
				const group = device.createBindGroup({ layout: groupLayout, entries: [{ binding: 0, resource: views }] });
				const reds = await drawn(device, (pass) => {
					pass.setPipeline(pipeline);
					pass.setBindGroup(0, group);
					pass.draw(8);
				});
				arrayEqual(reds, [17, 16, 15, 14, 13, 12, 11, 10] as any);
			}));

		test('setImmediates per draw, in a pass and in a bundle', () =>
			checked([], async (device) => {
				if (!device.features.has('immediates')) skipTest('the adapter has no immediates');
				const pipeline = points(
					device,
					`var<immediate> d: vec2<f32>;
@vertex fn vs() -> @builtin(position) vec4<f32> { return vec4<f32>((d.x + 0.5) / 4.0 - 1.0, 0.0, 0.0, 1.0); }
@fragment fn fs() -> @location(0) vec4<f32> { return vec4<f32>(d.y / 255.0, 0.0, 0.0, 1.0); }`,
					device.createPipelineLayout({ bindGroupLayouts: [], immediateSize: 8 }),
				);
				const data = new Float32Array(3);
				const draws = (pass: any, first: number) => {
					pass.setPipeline(pipeline);
					// Enough calls for the JIT to take the fast path.
					for (let n = 0; n < 4000; n++) {
						const i = first + (n % 4);
						data[1] = i;
						data[2] = 100 + i;
						pass.setImmediates(0, data, 1, 2);
						if (n >= 3996) pass.draw(1);
					}
				};
				const bundle = device.createRenderBundleEncoder({ colorFormats: ['rgba8unorm'] });
				draws(bundle, 4);
				const finished = bundle.finish();
				const reds = await drawn(device, (pass) => {
					throws(() => pass.setImmediates(0, data, 2, 2));
					throws(() => pass.setImmediates(0, new Uint8Array(3)));
					draws(pass, 0);
					pass.executeBundles([finished]);
				});
				arrayEqual(reds, [100, 101, 102, 103, 104, 105, 106, 107] as any);
			}));

		test('multiDrawIndirect draws each set of arguments', () =>
			checked([], async (device) => {
				ok(device.features.has('multi-draw-indirect'), 'multi-draw-indirect is not listed');
				const args = device.createBuffer({ size: 64, usage: GPUBufferUsage.INDIRECT | GPUBufferUsage.COPY_DST });
				device.queue.writeBuffer(args, 0, new Uint32Array([1, 1, 0, 0, 1, 1, 3, 0, 1, 1, 5, 0, 1, 1, 7, 0]));
				const pipeline = points(device, `${pointVS}\n@fragment fn fs(v: V) -> @location(0) vec4<f32> { return vec4<f32>(1.0); }`);
				const reds = await drawn(device, (pass) => {
					pass.setPipeline(pipeline);
					pass.multiDrawIndirect(args, 0, 3);
				});
				arrayEqual(reds, [255, 0, 0, 255, 0, 255, 0, 0] as any);
			}));

		test('multiDrawIndexedIndirect takes the count from a buffer', () =>
			checked(['multi-draw-indirect-count'], async (device) => {
				const args = device.createBuffer({ size: 80, usage: GPUBufferUsage.INDIRECT | GPUBufferUsage.COPY_DST });
				device.queue.writeBuffer(args, 0, new Uint32Array([0, 3, 5, 7].flatMap((first) => [1, 1, first, 0, 0])));
				const indices = device.createBuffer({ size: 32, usage: GPUBufferUsage.INDEX | GPUBufferUsage.COPY_DST });
				device.queue.writeBuffer(indices, 0, new Uint32Array([0, 1, 2, 3, 4, 5, 6, 7]));
				const count = device.createBuffer({ size: 8, usage: GPUBufferUsage.INDIRECT | GPUBufferUsage.COPY_DST });
				device.queue.writeBuffer(count, 0, new Uint32Array([0, 2]));
				const pipeline = points(device, `${pointVS}\n@fragment fn fs(v: V) -> @location(0) vec4<f32> { return vec4<f32>(1.0); }`);
				const reds = await drawn(device, (pass) => {
					pass.setPipeline(pipeline);
					pass.setIndexBuffer(indices, 'uint32');
					pass.multiDrawIndexedIndirect(args, 0, 4, count, 4);
				});
				arrayEqual(reds, [255, 0, 0, 255, 0, 0, 0, 0] as any);
			}));
	});
}
