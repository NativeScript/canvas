// ns per WebGPU call from JS. CANVAS_NAPI_FAST=0 measures the napi-rs members instead.
import { CanvasModule } from '../__test__/addon.mjs';

const gpu = new CanvasModule.GPU();
const call = (f) => new Promise((resolve, reject) => f((error, value) => (error ? reject(error) : resolve(value))));
const adapter = await call((done) => gpu.requestAdapter({}, done));
const device = await call((done) => adapter.requestDevice({ requiredFeatures: [], requiredLimits: undefined }, done));
const texture = device.createTexture({ mipLevelCount: 1, sampleCount: 1, dimension: '2d', format: 'rgba8unorm', usage: 0x10, viewFormats: [], width: 64, height: 64, depthOrArrayLayers: 1 });
const view = texture.createView(undefined);
const vertices = device.createBuffer({ size: 256, usage: 0x20 | 0x8 });
const indices = device.createBuffer({ size: 256, usage: 0x10 | 0x8 });
const uniforms = device.createBuffer({ size: 1024, usage: 0x40 | 0x8 });
const module = device.createShaderModule({
	code: `@group(0) @binding(0) var<uniform> u: vec4f;
@vertex fn vs(@location(0) p: vec2f) -> @builtin(position) vec4f { return vec4f(p, 0, 1) + u; }
@fragment fn fs() -> @location(0) vec4f { return u; }
@compute @workgroup_size(1) fn cs() { _ = u; }`,
});
const layout = device.createBindGroupLayout({ entries: [{ binding: 0, visibility: 7, buffer: { type: 'uniform', hasDynamicOffset: true } }] });
const pipelineLayout = device.createPipelineLayout({ bindGroupLayouts: [layout] });
const pipeline = device.createRenderPipeline({
	vertex: { module, entryPoint: 'vs', buffers: [{ arrayStride: 8, stepMode: 'vertex', attributes: [{ format: 28, offset: 0, shaderLocation: 0 }] }] },
	fragment: { module, entryPoint: 'fs', targets: [{ format: 'rgba8unorm' }] },
	primitive: { topology: 'triangle-list', cullMode: 'none' },
	multisample: { count: 1 },
	layout: pipelineLayout,
});
const compute = device.createComputePipeline({ layout: pipelineLayout, compute: { module, entryPoint: 'cs' } });
const group = device.createBindGroup({ layout, entries: [{ binding: 0, resource: { buffer: uniforms, offset: 0, size: 16 } }] });
const offsets = new Uint32Array([256]);
const data = new Float32Array(16);

const best = {};
function time(name, n, f) {
	const start = process.hrtime.bigint();
	for (let i = 0; i < n; i++) f();
	const ns = Number(process.hrtime.bigint() - start) / n;
	best[name] = Math.min(best[name] ?? Infinity, ns);
}

const N = 20000;
for (let round = 0; round < 12; round++) {
	const encoder = device.createCommandEncoder(undefined);
	const attachments = { colorAttachments: [{ loadOp: 'clear', storeOp: 'store', view, clearValue: { r: 0, g: 0, b: 0, a: 1 } }] };
	const pass = encoder.beginRenderPass(attachments);
	time('setPipeline', N, () => pass.setPipeline(pipeline));
	time('setBindGroup', N, () => pass.setBindGroup(0, group, offsets, 0, 1));
	time('setVertexBuffer', N, () => pass.setVertexBuffer(0, vertices, 0, -1));
	time('setIndexBuffer', N, () => pass.setIndexBuffer(indices, 0, 0, -1));
	time('draw', N, () => pass.draw(3, 1, 0, 0));
	time('drawIndexed', N, () => pass.drawIndexed(3, 1, 0, 0, 0));
	pass.end();
	pass.destroy();
	time('beginRenderPass + end', 1000, () => {
		const p = encoder.beginRenderPass(attachments);
		p.end();
		p.destroy();
	});
	const computePass = encoder.beginComputePass(undefined);
	computePass.setPipeline(compute);
	computePass.setBindGroup(0, group, offsets, 0, 1);
	time('dispatchWorkgroups', N, () => computePass.dispatchWorkgroups(1, 1, 1));
	computePass.end();
	computePass.destroy();
	device.queue.submit([encoder.finish(undefined)]);
	time('writeBuffer 64 B', 5000, () => device.queue.writeBuffer(uniforms, 0, data, 0, 64));
	device.queue.submit([]);
	await new Promise((resolve) => device.queue.onSubmittedWorkDone(resolve));
}
for (const [name, ns] of Object.entries(best)) console.log(`${name.padEnd(24)}${ns.toFixed(0).padStart(7)} ns`);
process.exit(0);
