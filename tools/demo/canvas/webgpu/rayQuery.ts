import { Canvas, GPUCanvasContext, GPUDevice } from '@nativescript/canvas';

declare const GPUAccelerationStructureFlags: any, GPUAccelerationStructureGeometryFlags: any;

const traceWGSL = /* wgsl */ `
enable wgpu_ray_query;

struct Camera {
  eye: vec4f,
  forward: vec4f,
  right: vec4f,
  up: vec4f,
  light: vec4f,
};

@group(0) @binding(0) var scene: acceleration_structure;
@group(0) @binding(1) var<uniform> camera: Camera;
@group(0) @binding(2) var frame: texture_storage_2d<rgba8unorm, write>;

struct Hit {
  hit: bool,
  ground: bool,
  t: f32,
  normal: vec3f,
  color: vec3f,
};

fn closest(origin: vec3f, dir: vec3f) -> Hit {
  var faces = array<vec3f, 6>(vec3f(1, 0, 0), vec3f(-1, 0, 0), vec3f(0, 1, 0), vec3f(0, -1, 0), vec3f(0, 0, 1), vec3f(0, 0, -1));
  var colors = array<vec3f, 5>(vec3f(0.95, 0.35, 0.3), vec3f(0.98, 0.75, 0.25), vec3f(0.35, 0.8, 0.45), vec3f(0.3, 0.55, 0.95), vec3f(0.75, 0.4, 0.9));

  var rq: ray_query;
  rayQueryInitialize(&rq, scene, RayDesc(RAY_FLAG_FORCE_OPAQUE, 0xFFu, 0.001, 1000.0, origin, dir));
  while (rayQueryProceed(&rq)) {}
  let i = rayQueryGetCommittedIntersection(&rq);

  var h: Hit;
  h.hit = i.kind != RAY_QUERY_INTERSECTION_NONE;
  if (!h.hit) {
    return h;
  }
  h.t = i.t;
  h.ground = i.instance_custom_data == 0u;
  let p = origin + dir * i.t;
  if (h.ground) {
    h.normal = vec3f(0, 1, 0);
    let checker = (i32(floor(p.x)) + i32(floor(p.z))) & 1;
    h.color = select(vec3f(0.82), vec3f(0.62), checker == 1);
  } else {
    var n = normalize(i.object_to_world * vec4f(faces[i.primitive_index / 2u], 0.0));
    if (dot(n, dir) > 0.0) {
      n = -n;
    }
    h.normal = n;
    h.color = colors[(i.instance_custom_data - 1u) % 5u];
  }
  return h;
}

fn occluded(origin: vec3f, dir: vec3f) -> bool {
  var rq: ray_query;
  rayQueryInitialize(&rq, scene, RayDesc(RAY_FLAG_TERMINATE_ON_FIRST_HIT | RAY_FLAG_FORCE_OPAQUE, 0xFFu, 0.001, 1000.0, origin, dir));
  while (rayQueryProceed(&rq)) {}
  return rayQueryGetCommittedIntersection(&rq).kind != RAY_QUERY_INTERSECTION_NONE;
}

fn sky(dir: vec3f) -> vec3f {
  return mix(vec3f(0.85, 0.9, 1.0), vec3f(0.35, 0.55, 0.9), clamp(dir.y * 1.5, 0.0, 1.0));
}

fn shade(h: Hit, origin: vec3f, dir: vec3f) -> vec3f {
  let p = origin + dir * h.t + h.normal * 0.002;
  let l = normalize(camera.light.xyz);
  var diffuse = max(dot(h.normal, l), 0.0);
  if (diffuse > 0.0 && occluded(p, l)) {
    diffuse = 0.0;
  }
  return h.color * (0.2 + 0.8 * diffuse);
}

@compute @workgroup_size(8, 8)
fn main(@builtin(global_invocation_id) id: vec3u) {
  let size = textureDimensions(frame);
  if (id.x >= size.x || id.y >= size.y) {
    return;
  }
  var uv = (vec2f(id.xy) + 0.5) / vec2f(size) * 2.0 - 1.0;
  uv.y = -uv.y;
  let aspect = camera.eye.w;
  let tanHalfFov = camera.forward.w;
  let origin = camera.eye.xyz;
  let dir = normalize(camera.forward.xyz + uv.x * aspect * tanHalfFov * camera.right.xyz + uv.y * tanHalfFov * camera.up.xyz);

  var color = sky(dir);
  let h = closest(origin, dir);
  if (h.hit) {
    color = shade(h, origin, dir);
    if (h.ground) {
      let p = origin + dir * h.t + h.normal * 0.002;
      let r = reflect(dir, h.normal);
      let bounce = closest(p, r);
      color = mix(color, select(sky(r), shade(bounce, p, r), bounce.hit), 0.3);
    }
  }
  textureStore(frame, id.xy, vec4f(pow(color, vec3f(1.0 / 2.2)), 1.0));
}
`;

const blitWGSL = /* wgsl */ `
@group(0) @binding(0) var source: texture_2d<f32>;

@vertex fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
  let p = vec2f(f32((i << 1u) & 2u), f32(i & 2u));
  return vec4f(p * 2.0 - 1.0, 0.0, 1.0);
}

@fragment fn fs(@builtin(position) position: vec4f) -> @location(0) vec4f {
  return textureLoad(source, vec2i(position.xy), 0);
}
`;

function cubeGeometry() {
	const faces = [
		[
			[1, 0, 0],
			[0, 1, 0],
			[0, 0, 1],
		],
		[
			[-1, 0, 0],
			[0, 1, 0],
			[0, 0, -1],
		],
		[
			[0, 1, 0],
			[0, 0, 1],
			[1, 0, 0],
		],
		[
			[0, -1, 0],
			[0, 0, -1],
			[1, 0, 0],
		],
		[
			[0, 0, 1],
			[1, 0, 0],
			[0, 1, 0],
		],
		[
			[0, 0, -1],
			[-1, 0, 0],
			[0, 1, 0],
		],
	];
	const positions: number[] = [];
	const indices: number[] = [];
	faces.forEach(([n, u, v], face) => {
		for (const [a, b] of [
			[-1, -1],
			[1, -1],
			[1, 1],
			[-1, 1],
		]) {
			positions.push(n[0] + a * u[0] + b * v[0], n[1] + a * u[1] + b * v[1], n[2] + a * u[2] + b * v[2]);
		}
		const base = face * 4;
		indices.push(base, base + 1, base + 2, base, base + 2, base + 3);
	});
	return { positions: new Float32Array(positions), indices: new Uint16Array(indices) };
}

const CUBES = 5;

function cubeTransforms(time: number, out: Float32Array) {
	for (let i = 0; i < CUBES; i++) {
		const orbit = time * 0.25 + (i / CUBES) * Math.PI * 2;
		const spin = time * (0.6 + i * 0.15);
		const scale = 0.45 + 0.08 * i;
		const x = Math.cos(orbit) * 2.4;
		const z = Math.sin(orbit) * 2.4;
		const y = scale + 0.35 + Math.abs(Math.sin(time * 1.5 + i)) * 0.6;
		const cy = Math.cos(spin);
		const sy = Math.sin(spin);
		const cx = Math.cos(spin * 0.7);
		const sx = Math.sin(spin * 0.7);
		// Row-major 3x4 of translate * rotateY * rotateX * scale.
		out.set([cy * scale, sy * sx * scale, sy * cx * scale, x, 0, cx * scale, -sx * scale, y, -sy * scale, cy * sx * scale, cy * cx * scale, z], i * 12);
	}
}

function cameraUniform(time: number, aspect: number) {
	const angle = time * 0.1;
	const eye = [Math.cos(angle) * 7.5, 3.6, Math.sin(angle) * 7.5];
	const target = [0, 0.8, 0];
	const forward = normalize([target[0] - eye[0], target[1] - eye[1], target[2] - eye[2]]);
	const right = normalize(cross(forward, [0, 1, 0]));
	const up = cross(right, forward);
	const tanHalfFov = Math.tan((50 * Math.PI) / 360);
	return new Float32Array([...eye, aspect, ...forward, tanHalfFov, ...right, 0, ...up, 0, 0.5, 1.0, 0.35, 0]);
}

function normalize(v: number[]) {
	const l = Math.hypot(v[0], v[1], v[2]);
	return [v[0] / l, v[1] / l, v[2] / l];
}

function cross(a: number[], b: number[]) {
	return [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
}

export async function run(canvas: Canvas) {
	const adapter = await navigator.gpu?.requestAdapter();
	const supported = !!adapter?.features.has('wgpu-ray-query' as never);
	const device = (await adapter?.requestDevice(supported ? { requiredFeatures: ['wgpu-ray-query' as never] } : undefined)) as never as GPUDevice;
	if (!device) return;

	const dpr = window.devicePixelRatio;
	canvas.width = Math.floor(canvas.clientWidth * dpr);
	canvas.height = Math.floor(canvas.clientHeight * dpr);
	const context = canvas.getContext('webgpu') as never as GPUCanvasContext;
	const format = navigator.gpu.getPreferredCanvasFormat();
	context.configure({ device, format, alphaMode: 'opaque' });

	if (!supported) {
		console.log('WEBGPU|rayQuery|unsupported: the adapter has no wgpu-ray-query');
		requestAnimationFrame(() => {
			const encoder = device.createCommandEncoder();
			encoder.beginRenderPass({ colorAttachments: [{ view: context.getCurrentTexture().createView(), clearValue: [0.35, 0.1, 0.1, 1], loadOp: 'clear', storeOp: 'store' }] }).end();
			device.queue.submit([encoder.finish()]);
		});
		return;
	}

	const blasInput = (GPUBufferUsage as any).BLAS_INPUT | GPUBufferUsage.COPY_DST;
	const upload = (data: Float32Array | Uint16Array) => {
		const buffer = device.createBuffer({ size: (data.byteLength + 3) & ~3, usage: blasInput });
		device.queue.writeBuffer(buffer, 0, data);
		return buffer;
	};

	const cube = cubeGeometry();
	const cubeVertices = upload(cube.positions);
	const cubeIndices = upload(cube.indices);
	const cubeBlas = device.createBlas({
		label: 'cube',
		flags: GPUAccelerationStructureFlags.PREFER_FAST_TRACE,
		geometries: [{ vertexFormat: 'float32x3', vertexCount: cube.positions.length / 3, indexFormat: 'uint16', indexCount: cube.indices.length, flags: GPUAccelerationStructureGeometryFlags.OPAQUE }],
	});

	const groundVertices = upload(new Float32Array([-12, 0, -12, 12, 0, -12, 12, 0, 12, -12, 0, 12]));
	const groundIndices = upload(new Uint16Array([0, 2, 1, 0, 3, 2]));
	const groundBlas = device.createBlas({
		label: 'ground',
		geometries: [{ vertexFormat: 'float32x3', vertexCount: 4, indexFormat: 'uint16', indexCount: 6, flags: GPUAccelerationStructureGeometryFlags.OPAQUE }],
	});

	const tlas = device.createTlas({ label: 'scene', maxInstances: CUBES + 1, flags: GPUAccelerationStructureFlags.PREFER_FAST_BUILD });
	tlas.setInstance(0, { blas: groundBlas, customData: 0 });
	const transforms = new Float32Array(CUBES * 12);
	const customData = Uint32Array.from({ length: CUBES }, (_, i) => i + 1);

	const output = device.createTexture({ size: [canvas.width, canvas.height], format: 'rgba8unorm', usage: GPUTextureUsage.STORAGE_BINDING | GPUTextureUsage.TEXTURE_BINDING });
	const cameraBuffer = device.createBuffer({ size: 80, usage: GPUBufferUsage.UNIFORM | GPUBufferUsage.COPY_DST });

	const traceLayout = device.createBindGroupLayout({
		entries: [
			{ binding: 0, visibility: GPUShaderStage.COMPUTE, accelerationStructure: {} },
			{ binding: 1, visibility: GPUShaderStage.COMPUTE, buffer: { type: 'uniform' } },
			{ binding: 2, visibility: GPUShaderStage.COMPUTE, storageTexture: { access: 'write-only', format: 'rgba8unorm' } },
		],
	} as never);
	const tracePipeline = device.createComputePipeline({
		layout: device.createPipelineLayout({ bindGroupLayouts: [traceLayout] }),
		compute: { module: device.createShaderModule({ code: traceWGSL }), entryPoint: 'main' },
	});
	const traceGroup = device.createBindGroup({
		layout: traceLayout,
		entries: [
			{ binding: 0, resource: tlas as never },
			{ binding: 1, resource: { buffer: cameraBuffer } },
			{ binding: 2, resource: output.createView() },
		],
	});

	const blitModule = device.createShaderModule({ code: blitWGSL });
	const blitPipeline = device.createRenderPipeline({
		layout: 'auto',
		vertex: { module: blitModule, entryPoint: 'vs' },
		fragment: { module: blitModule, entryPoint: 'fs', targets: [{ format }] },
		primitive: { topology: 'triangle-list' },
	});
	const blitGroup = device.createBindGroup({ layout: blitPipeline.getBindGroupLayout(0), entries: [{ binding: 0, resource: output.createView() }] });

	let first = true;
	const start = performance.now();
	const frame = () => {
		const time = (performance.now() - start) / 1000;
		device.queue.writeBuffer(cameraBuffer, 0, cameraUniform(time, canvas.width / canvas.height));
		cubeTransforms(time, transforms);
		tlas.setInstances(1, { blas: cubeBlas, transforms, customData });

		const encoder = device.createCommandEncoder();
		encoder.buildAccelerationStructures(
			first
				? [
						{ blas: cubeBlas, geometries: [{ vertexBuffer: cubeVertices, indexBuffer: cubeIndices }] },
						{ blas: groundBlas, geometries: [{ vertexBuffer: groundVertices, indexBuffer: groundIndices }] },
					]
				: [],
			[tlas],
		);
		first = false;

		const trace = encoder.beginComputePass();
		trace.setPipeline(tracePipeline);
		trace.setBindGroup(0, traceGroup);
		trace.dispatchWorkgroups(Math.ceil(canvas.width / 8), Math.ceil(canvas.height / 8));
		trace.end();

		const blit = encoder.beginRenderPass({ colorAttachments: [{ view: context.getCurrentTexture().createView(), loadOp: 'clear', storeOp: 'store', clearValue: [0, 0, 0, 1] }] });
		blit.setPipeline(blitPipeline);
		blit.setBindGroup(0, blitGroup);
		blit.draw(3);
		blit.end();

		device.queue.submit([encoder.finish()]);
		requestAnimationFrame(frame);
	};
	requestAnimationFrame(frame);
}
