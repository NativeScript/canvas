import { Box, DrawModeBit, Geometry3D, RenderPassBit, getAttributeData } from '@pixi/3d';
import type { BaseMaterial3D, CompilePassShaderOptions, DrawPipe, MaterialUser, PipeDrawOptions, RenderPass, RenderSession, ShaderBit, View3D } from '@pixi/3d';
import { BindGroup, Buffer, BufferUsage, RendererType } from 'pixi.js';
import type { RenderBundle, Renderer, Shader, State, WebGPURenderer } from 'pixi.js';
import { DepthPyramid } from './occlusion';
import { Rows } from './rows';
import { DEPTH_SHADER, GEOMETRY_STRIDE, HIDDEN, VIEW_FLOATS, cullShader } from './shaders';

const MAX_LEVELS = 5;
const NEVER = 1e30;
/** u32s per indirect draw. */
const DRAW = 5;
const PIPE_GROUP = 2;
const MATERIAL_GROUP = 3;

export interface GPUBatchPipeOptions {
	/** The most objects the batch can hold. */
	maxInstances: number;
	/** Whether the objects cast shadows. True by default. */
	castShadow?: boolean;
	/** Whether shadows fall on the objects. True by default. */
	receiveShadow?: boolean;
	/**
	 * Leaves out what is behind other objects of the batch. What was visible last frame is drawn to a
	 * small depth image where it is now, and every object is tested against that, so nothing shows up
	 * a frame late. What is only seen through a gap narrower than a texel of that image can go
	 * missing. It is 1024 by 512 by default.
	 */
	occlusion?: boolean | { width?: number; height?: number };
}

export interface GPUBatchLevel {
	geometry: Geometry3D;
	/** Used from this distance to the camera on. The first level starts at 0. */
	distance?: number;
}

/** The types of this part of the renderer only load with '@pixi/3d/webgpu'. */
type Renderer3D = WebGPURenderer & {
	readonly material3d: {
		readonly materialStoreBuffer: { register(material: BaseMaterial3D): void };
		compilePassShader(material: BaseMaterial3D, pass: RenderPass, view3d: View3D, bits: readonly ShaderBit[], options: CompilePassShaderOptions): { shader: Shader; bindsMaterial: boolean };
		bindMaterial(shader: Shader, material: BaseMaterial3D): void;
	};
};

interface BatchGeometry {
	levels: Level[];
	distances: number[];
	maxDistance: number;
	box: Box;
}

interface Level {
	source: Geometry3D;
	firstIndex: number;
	indexCount: number;
	baseVertex: number;
}

/** The objects with the same geometry and material. */
interface Pair {
	geometry: BatchGeometry;
	material: BaseMaterial3D;
	count: number;
}

interface Draw {
	shader: Shader;
	/** Null when the shader reads nothing of the material, as in most shadow maps. */
	material: BaseMaterial3D | null;
	state: State;
	hides: boolean;
	culling: boolean;
}

/** The draws of a kind of pass. */
interface Layout {
	draws: Draw[];
	/** The materials that are bound, each with a shader that reads it. */
	materials: Map<BaseMaterial3D, Shader>;
	/** The draws with no objects in them, copied over those of a view before it is culled. */
	empty: GPUBuffer;
	/** The draw of the nearest level, for each object. */
	firstDraws: GPUBuffer;
	/** The size of a list with room for all objects at any level. */
	visible: number;
}

/** What one camera or shadow map sees. */
interface BatchView {
	layout: Layout;
	draws: GPUBuffer;
	visible: Buffer;
	uniforms: GPUBuffer;
	group: BindGroup;
	cull: GPUBindGroup;
	pyramid: DepthPyramid | null;
	depthBundle: GPURenderBundle | null;
	flipped: boolean;
	bundle: RenderBundle | null;
	recorded: number;
	camera: BindGroup | null;
	resources: number[];
}

const batchBit: ShaderBit = {
	name: 'gpuBatch',
	attributes: { aPosition: 'float32x3' },
	interStage: { vBatchColor: 'vec3<f32>' },
	bindings: {
		pipe: {
			uBatchVisible: { type: 'storage<u32>', visibility: 'vertex' },
			uBatchMatrices: { type: 'storage<mat4x4<f32>>', visibility: 'vertex' },
			uBatchColors: { type: 'storage<vec4<f32>>', visibility: 'vertex' },
		},
	},
	gpu: {
		vertex: {
			fetch: /* wgsl */ `{
				let object = uBatchVisible[instanceIndex];
				position = vec4<f32>(input.aPosition, 1.0);
				modelMatrix = uBatchMatrices[object];
				output.vBatchColor = uBatchColors[object].rgb;
			}`,
		},
		fragment: { material: 'albedo *= input.vBatchColor;' },
	},
};

/**
 * Draws many objects of a `View3D` with a few draw calls, on WebGPU. A compute shader culls them for
 * the camera and for each shadow map, picks their levels of detail and writes the draws, so the CPU
 * does almost nothing per object.
 *
 * Give it to the view: `new View3D({ pipes: [batch] })`.
 */
export class GPUBatchPipe implements DrawPipe, MaterialUser {
	readonly modes: number;
	readonly maxInstances: number;
	readonly castShadow: boolean;
	readonly receiveShadow: boolean;
	/** Turns the occlusion culling of a batch made with it off and on again. */
	occlusion: boolean;

	private _occlusionSize: { width?: number; height?: number } | null;
	private _geometries: BatchGeometry[] = [];
	private _pairs: Pair[] = [];
	private _pairIds = new Map<BatchGeometry, Map<BaseMaterial3D, number>>();
	private _pairOf: Uint32Array;
	private _count = 0;
	private _matrices: Rows<Float32Array>;
	private _colors: Rows<Float32Array>;
	private _objects: Rows<Uint32Array>;
	private _bounds = new Box();
	private _boundsDirty = true;

	private _renderer: Renderer3D | null = null;
	private _view3d: View3D | null = null;
	private _geometry: Geometry3D | null = null;
	private _inputs: { normal: boolean; uv?: 'float32x2'; tangent: boolean } | null = null;
	private _geometryData: GPUBuffer | null = null;
	private _pipelines = new Map<string, GPUComputePipeline | GPURenderPipeline>();
	private _layouts = new Map<number, Layout>();
	private _views = new Map<number, BatchView>();
	private _uniforms = new Float32Array(VIEW_FLOATS);
	private _counts = new Uint32Array(this._uniforms.buffer, 44 * 4);
	private _drawCalls = 0;

	constructor(options: GPUBatchPipeOptions) {
		this.maxInstances = options.maxInstances;
		this.castShadow = options.castShadow ?? true;
		this.receiveShadow = options.receiveShadow ?? true;
		this.modes = this.castShadow ? DrawModeBit.SHADED | DrawModeBit.DEPTH : DrawModeBit.SHADED;
		this._occlusionSize = options.occlusion ? (options.occlusion === true ? {} : options.occlusion) : null;
		this.occlusion = !!this._occlusionSize;
		this._pairOf = new Uint32Array(this.maxInstances);
		this._matrices = new Rows(new Float32Array(this.maxInstances * 16), 16, 'gpu batch matrices');
		this._colors = new Rows(new Float32Array(this.maxInstances * 4).fill(1), 4, 'gpu batch colors');
		this._objects = new Rows(new Uint32Array(this.maxInstances), 1, 'gpu batch objects');
	}

	/** How many objects the batch has. */
	get instanceCount() {
		return this._count;
	}

	/**
	 * Adds a geometry, or its levels of detail from near to far, and returns its id. Objects past
	 * `maxDistance` are not drawn. All geometries must be added before the first render.
	 */
	addGeometry(geometry: Geometry3D | GPUBatchLevel[], maxDistance = Infinity): number {
		if (this._geometry) {
			throw new Error('GPUBatchPipe: add every geometry before the first render');
		}
		const levels = Array.isArray(geometry) ? geometry : [{ geometry }];
		if (levels.length === 0 || levels.length > MAX_LEVELS) {
			throw new RangeError(`GPUBatchPipe: a geometry has 1 to ${MAX_LEVELS} levels`);
		}
		const box = new Box().makeEmpty();
		for (const { geometry: level } of levels) {
			if (!level.attributes.aNormal) {
				throw new Error('GPUBatchPipe: a geometry needs normals');
			}
			if (level.extraBits.length > 0 || level.morphTargetCount > 0 || level.dynamic) {
				throw new Error('GPUBatchPipe: a geometry can not be skinned, morphed or dynamic');
			}
			box.union(level.bounds3D);
		}
		this._geometries.push({
			levels: levels.map((level) => ({ source: level.geometry, firstIndex: 0, indexCount: 0, baseVertex: 0 })),
			distances: levels.slice(1).map((level) => level.distance ?? 0),
			maxDistance,
			box,
		});
		return this._geometries.length - 1;
	}

	/** Adds an object and returns its id. `matrix` is 16 numbers, column by column. */
	addInstance(geometryId: number, material: BaseMaterial3D, matrix?: ArrayLike<number>): number {
		if (!this._geometries[geometryId]) {
			throw new RangeError(`GPUBatchPipe: no geometry ${geometryId}`);
		}
		if (this._count === this.maxInstances) {
			throw new RangeError(`GPUBatchPipe: more than maxInstances (${this.maxInstances}) objects`);
		}
		const id = this._count;
		this._pairOf[id] = this._pair(geometryId, material);
		this._count++;
		this._objects.data[id] = geometryId;
		this._objects.changed(id);
		this.setMatrixAt(id, matrix ?? [1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1]);
		this._releaseLayouts();
		return id;
	}

	setMaterialAt(id: number, material: BaseMaterial3D) {
		const pair = this._pairs[this._pairOf[id]];
		if (pair.material !== material) {
			this._pairOf[id] = this._pair(this._geometries.indexOf(pair.geometry), material);
			pair.count--;
			this._releaseLayouts();
		}
	}

	/** An object that isn't visible keeps its id and matrix. */
	setVisibleAt(id: number, visible: boolean) {
		const { data } = this._objects;
		const packed = ((data[id] & ~HIDDEN) | (visible ? 0 : HIDDEN)) >>> 0;
		if (packed !== data[id]) {
			data[id] = packed;
			this._objects.changed(id);
			this._boundsDirty = true;
		}
	}

	/**
	 * The matrices of all objects, 16 numbers each in the order of their ids, for code that writes
	 * many at once. Call `matricesChanged` after changing them.
	 */
	get matrices(): Float32Array {
		return this._matrices.data;
	}

	matricesChanged(from = 0, count = this._count - from) {
		this._matrices.changed(from, count);
		this._boundsDirty = true;
	}

	/** `elements` has the 16 numbers of the matrix, column by column. */
	setMatrixAt(id: number, elements: ArrayLike<number>) {
		const { data } = this._matrices;
		for (let i = 0, at = id * 16; i < 16; i++) {
			data[at + i] = elements[i];
		}
		this.matricesChanged(id, 1);
	}

	/** Multiplies the material's colour for this object. The colour is linear. */
	setColorAt(id: number, r: number, g: number, b: number) {
		const { data } = this._colors;
		data[id * 4] = r;
		data[id * 4 + 1] = g;
		data[id * 4 + 2] = b;
		this._colors.changed(id);
	}

	/** @internal */
	init(renderer: Renderer, view3d: View3D) {
		if (renderer.type !== RendererType.WEBGPU) {
			throw new Error('GPUBatchPipe: needs WebGPU');
		}
		this._renderer = renderer as Renderer3D;
		if (!this._renderer.gpu.device.features.has('indirect-first-instance')) {
			throw new Error("GPUBatchPipe: needs the WebGPU feature 'indirect-first-instance'");
		}
		this._view3d = view3d;
		this._geometry ??= this._mergeGeometries();
		for (const { material } of this._pairs) {
			this._use(material);
		}
	}

	/** @internal */
	update() {
		const renderer = this._renderer!;
		this._drawCalls = 0;
		this._matrices.upload(renderer);
		this._colors.upload(renderer);
		this._objects.upload(renderer);
	}

	/** @internal */
	hasDraws(passBit: number): boolean {
		return this._count > 0 && (passBit === RenderPassBit.OPAQUE || (this.castShadow && passBit === RenderPassBit.SHADOW));
	}

	/** @internal */
	prepare(options: PipeDrawOptions, session: RenderSession) {
		if (!this.hasDraws(options.passBit)) {
			return;
		}
		const { device } = this._renderer!.gpu;
		const shaded = options.mode === DrawModeBit.SHADED;
		const view = this._viewOf(options);
		const { cameraData } = options;
		const occlusion = !!view.pyramid && this.occlusion;

		const uniforms = this._uniforms;
		uniforms.set(options.cullFrustum.planesData);
		if (shaded) {
			cameraData.position.toArray(uniforms, 24);
		} else {
			// Shadows use the levels the camera sees.
			const { elements } = session.view3d.camera.worldTransform;
			uniforms.set([elements[12], elements[13], elements[14]], 24);
		}
		uniforms.set(cameraData.viewProjection.elements, 28);
		this._counts[0] = this._count;
		this._counts[1] = occlusion ? 1 : 0;
		this._counts[2] = view.pyramid?.levels.length ?? 0;
		view.pyramid?.levels.forEach((level, i) => this._counts.set(level, 4 + i * 4));
		device.queue.writeBuffer(view.uniforms, 0, uniforms);

		const encoder = device.createCommandEncoder({ label: 'gpu batch' });
		if (occlusion) {
			this._drawDepth(encoder, view, cameraData.projection.elements[5] < 0);
		}
		encoder.copyBufferToBuffer(view.layout.empty, 0, view.draws, 0, view.layout.empty.size);
		const pass = encoder.beginComputePass();
		if (occlusion) {
			view.pyramid!.build(pass);
		}
		pass.setPipeline(this._cullPipeline(!!view.pyramid));
		pass.setBindGroup(0, view.cull);
		pass.dispatchWorkgroups(Math.ceil(this._count / 64));
		pass.end();
		device.queue.submit([encoder.finish()]);
	}

	/** @internal */
	draw(options: PipeDrawOptions, session: RenderSession) {
		const view = this._views.get(options.passUid);
		if (!view || !this.hasDraws(options.passBit)) {
			return;
		}
		const { encoder, gc } = this._renderer!;
		if (!options.cacheable) {
			this._encode(view, options, session);
			return;
		}
		const resources = this._boundResources(view.layout);
		// Recording again now and then tells pixi that what the bundle draws with is still used.
		const expired = performance.now() - view.recorded > gc.maxUnusedTime / 4;
		if (!view.bundle || expired || view.camera !== options.cameraData.bindGroup || !encoder.isBundleValid(view.bundle) || resources.some((id, i) => id !== view.resources[i])) {
			encoder.beginBundle('gpu batch');
			this._encode(view, options, session);
			view.bundle = encoder.endBundle();
			view.recorded = performance.now();
			view.camera = options.cameraData.bindGroup;
			view.resources = resources;
		}
		encoder.executeBundle(view.bundle);
		this._drawCalls += view.layout.draws.length;
	}

	/** @internal */
	renderableCount(passBit: number): number {
		return passBit === RenderPassBit.SHADOW && this.castShadow ? this._count : 0;
	}

	/** @internal */
	renderableBounds(passBit: number, out: Box) {
		if (passBit !== RenderPassBit.SHADOW || !this.castShadow) {
			return;
		}
		if (this._boundsDirty) {
			this._boundsDirty = false;
			this._measure();
		}
		if (!this._bounds.isEmpty()) {
			out.union(this._bounds);
		}
	}

	/** @internal */
	drawCallCount(): number {
		return this._drawCalls;
	}

	/** @internal */
	releasePass(passUid: number) {
		const view = this._views.get(passUid);
		if (view) {
			view.group.destroy();
			view.draws.destroy();
			view.visible.destroy();
			view.uniforms.destroy();
			view.pyramid?.destroy();
			this._views.delete(passUid);
		}
	}

	/** @internal */
	invalidateDrawCaches() {
		this.invalidateBundleCaches();
	}

	/** @internal */
	invalidateBundleCaches() {
		for (const view of this._views.values()) {
			view.bundle = null;
		}
	}

	/** @internal */
	onShaderSettingsChanged() {
		this._releaseLayouts();
	}

	/** @internal */
	onMaterialShaderChanged() {
		this._releaseLayouts();
	}

	/** @internal */
	onMaterialPassesChanged() {}

	/** @internal */
	unload() {
		this._releaseLayouts();
		for (const { material } of this._pairs) {
			material.users.delete(this);
		}
		for (const { buffer } of [this._matrices, this._colors, this._objects]) {
			buffer.unload();
		}
		this._geometry?.unload();
		this._geometry?.buffers.forEach((buffer) => buffer.unload());
		this._geometryData?.destroy();
		this._geometryData = null;
		this._pipelines.clear();
		this._renderer = this._view3d = null;
	}

	/** Frees everything but the materials and geometries it was given. Destroy the view first. */
	destroy() {
		this.unload();
		this._geometry?.destroy(true);
		this._geometry = null;
		for (const { buffer } of [this._matrices, this._colors, this._objects]) {
			buffer.destroy();
		}
	}

	private _pair(geometryId: number, material: BaseMaterial3D): number {
		if (material.alphaMode === 'blend') {
			throw new Error('GPUBatchPipe: a material can not be blended, as the objects are not sorted');
		}
		const geometry = this._geometries[geometryId];
		let ids = this._pairIds.get(geometry);
		if (!ids) {
			this._pairIds.set(geometry, (ids = new Map()));
		}
		let pair = ids.get(material);
		if (pair === undefined) {
			ids.set(material, (pair = this._pairs.length));
			this._pairs.push({ geometry, material, count: 0 });
			if (this._renderer) {
				this._use(material);
			}
		}
		this._pairs[pair].count++;
		return pair;
	}

	private _use(material: BaseMaterial3D) {
		material.users.add(this);
		this._renderer!.material3d.materialStoreBuffer.register(material);
	}

	private _releaseLayouts() {
		for (const passUid of [...this._views.keys()]) {
			this.releasePass(passUid);
		}
		for (const layout of this._layouts.values()) {
			layout.empty.destroy();
			layout.firstDraws.destroy();
		}
		this._layouts.clear();
	}

	private _mergeGeometries(): Geometry3D {
		const levels = this._geometries.flatMap((geometry) => geometry.levels);
		if (levels.length === 0) {
			throw new Error('GPUBatchPipe: has no geometry');
		}
		const vertices = levels.reduce((sum, { source }) => sum + source.vertexCount, 0);
		const indices = levels.reduce((sum, { source }) => sum + source.indices.length, 0);
		const index = levels.some(({ source }) => source.vertexCount > 65536) ? new Uint32Array(indices) : new Uint16Array(indices);
		let vertex = 0;
		let at = 0;
		for (const level of levels) {
			level.baseVertex = vertex;
			level.firstIndex = at;
			level.indexCount = level.source.indices.length;
			index.set(level.source.indices, at);
			vertex += level.source.vertexCount;
			at += level.indexCount;
		}
		const merge = (name: string, size: number) => {
			const merged = new Float32Array(vertices * size);
			for (const { source, baseVertex } of levels) {
				if (source.attributes[name]) {
					merged.set(getAttributeData(source, name, size), baseVertex * size);
				}
			}
			return merged;
		};
		const uv = levels.some(({ source }) => source.attributes.aUV);
		const tangent = levels.every(({ source }) => source.attributes.aTangent);
		this._inputs = { normal: true, uv: uv ? 'float32x2' : undefined, tangent };
		const geometry = new Geometry3D({
			positions: merge('aPosition', 3),
			normals: merge('aNormal', 3),
			uvs: uv ? merge('aUV', 2) : undefined,
			tangents: tangent ? merge('aTangent', 4) : undefined,
			indices: index,
		});
		geometry.autoGarbageCollect = false;
		geometry.buffers.forEach((buffer) => (buffer.autoGarbageCollect = false));
		return geometry;
	}

	/** The corners of the boxes of all visible objects. */
	private _measure() {
		const { _bounds: bounds, _count: count } = this;
		const matrices = this._matrices.data;
		const objects = this._objects.data;
		const [low, high] = [
			[Infinity, Infinity, Infinity],
			[-Infinity, -Infinity, -Infinity],
		];
		for (let id = 0; id < count; id++) {
			if (objects[id] >= HIDDEN) {
				continue;
			}
			const { min, max } = this._geometries[objects[id]].box;
			const at = id * 16;
			for (let axis = 0; axis < 3; axis++) {
				const [x, y, z] = [matrices[at + axis], matrices[at + 4 + axis], matrices[at + 8 + axis]];
				const middle = matrices[at + 12 + axis] + (x * (min.x + max.x) + y * (min.y + max.y) + z * (min.z + max.z)) / 2;
				const half = (Math.abs(x) * (max.x - min.x) + Math.abs(y) * (max.y - min.y) + Math.abs(z) * (max.z - min.z)) / 2;
				low[axis] = Math.min(low[axis], middle - half);
				high[axis] = Math.max(high[axis], middle + half);
			}
		}
		bounds.makeEmpty();
		if (low[0] <= high[0]) {
			bounds.set({ x: low[0], y: low[1], z: low[2] }, { x: high[0], y: high[1], z: high[2] });
		}
	}

	private _layoutOf(passBit: number): Layout {
		let layout = this._layouts.get(passBit);
		if (!layout) {
			this._layouts.set(passBit, (layout = this._createLayout(passBit)));
		}
		return layout;
	}

	private _createLayout(passBit: number): Layout {
		const { material3d, gpu } = this._renderer!;
		const pass = this._view3d!.passByBit[passBit];
		const passState = pass.descriptor?.state;
		const compiled = new Map<BaseMaterial3D, { shader: Shader; bindsMaterial: boolean }>();
		const groups = new Map<unknown, { geometry: BatchGeometry; draw: Draw; count: number; first: number }>();
		const groupOf = this._pairs.map(({ geometry, material, count }) => {
			if (count === 0) {
				return null;
			}
			if (!compiled.has(material)) {
				compiled.set(material, material3d.compilePassShader(material, pass, this._view3d!, [batchBit], { inputs: { ...this._inputs!, receiveShadow: this.receiveShadow } }));
			}
			const { shader, bindsMaterial } = compiled.get(material)!;
			const state = passState ?? material.state;
			const key = `${this._geometries.indexOf(geometry)} ${shader.uid} ${bindsMaterial ? material.uid : `${state.data} ${state.polygonOffset}`}`;
			let group = groups.get(key);
			if (!group) {
				// What is seen through or moved by its shader can't be relied on to hide anything.
				const hides = material.alphaMode === 'opaque' && material.extraBits.every((bit) => !bit.gpu?.vertex);
				groups.set(key, (group = { geometry, draw: { shader, material: bindsMaterial ? material : null, state, hides, culling: material.state.culling }, count: 0, first: 0 }));
			}
			group.count += count;
			return group;
		});

		// Fewest changes of pipeline, then of material.
		const sorted = [...groups.values()].sort((a, b) => a.draw.shader.uid - b.draw.shader.uid || (a.draw.material?.uid ?? 0) - (b.draw.material?.uid ?? 0));
		const draws: Draw[] = [];
		const args: number[] = [];
		let visible = 0;
		for (const group of sorted) {
			group.first = draws.length;
			for (const level of group.geometry.levels) {
				draws.push(group.draw);
				args.push(level.indexCount, 0, level.firstIndex, level.baseVertex, visible);
				visible += group.count;
			}
		}
		const firstDraws = new Uint32Array(this._count);
		for (let id = 0; id < this._count; id++) {
			firstDraws[id] = groupOf[this._pairOf[id]]!.first;
		}
		const upload = (label: string, data: Uint32Array, usage: number) => {
			const buffer = gpu.device.createBuffer({ label, size: data.byteLength, usage: usage | GPUBufferUsage.COPY_DST });
			gpu.device.queue.writeBuffer(buffer, 0, data);
			return buffer;
		};
		return {
			draws,
			materials: new Map(draws.flatMap(({ material, shader }) => (material ? [[material, shader]] : []))),
			empty: upload('gpu batch empty draws', new Uint32Array(args), GPUBufferUsage.COPY_SRC),
			firstDraws: upload('gpu batch first draws', firstDraws, GPUBufferUsage.STORAGE),
			visible,
		};
	}

	private _viewOf({ passUid, passBit, mode }: PipeDrawOptions): BatchView {
		let view = this._views.get(passUid);
		if (view) {
			return view;
		}
		const renderer = this._renderer!;
		const { device } = renderer.gpu;
		const layout = this._layoutOf(passBit);
		const draws = device.createBuffer({ label: 'gpu batch draws', size: layout.draws.length * DRAW * 4, usage: GPUBufferUsage.INDIRECT | GPUBufferUsage.STORAGE | GPUBufferUsage.COPY_DST | GPUBufferUsage.COPY_SRC });
		const visible = new Buffer({ size: layout.visible * 4, usage: BufferUsage.STORAGE | BufferUsage.COPY_DST, label: 'gpu batch visible' });
		const uniforms = device.createBuffer({ label: 'gpu batch view', size: VIEW_FLOATS * 4, usage: GPUBufferUsage.UNIFORM | GPUBufferUsage.COPY_DST });
		const pyramid = this._occlusionSize && mode === DrawModeBit.SHADED ? new DepthPyramid(device, this._occlusionSize) : null;
		const buffers = [uniforms, this._objects.upload(renderer), layout.firstDraws, this._matrices.upload(renderer), this._geometryBuffer(), draws, renderer.buffer.getGPUBuffer(visible)];
		if (pyramid) {
			buffers.push(pyramid.depths);
		}
		view = {
			layout,
			draws,
			visible,
			uniforms,
			group: new BindGroup({ uBatchVisible: visible, uBatchMatrices: this._matrices.buffer, uBatchColors: this._colors.buffer }),
			cull: this._bind(this._cullPipeline(!!pyramid), buffers),
			pyramid,
			depthBundle: null,
			flipped: false,
			bundle: null,
			recorded: 0,
			camera: null,
			resources: [],
		};
		this._views.set(passUid, view);
		return view;
	}

	private _bind(pipeline: GPUComputePipeline | GPURenderPipeline, buffers: GPUBuffer[]): GPUBindGroup {
		return this._renderer!.gpu.device.createBindGroup({ layout: pipeline.getBindGroupLayout(0), entries: buffers.map((buffer, binding) => ({ binding, resource: { buffer } })) });
	}

	private _geometryBuffer(): GPUBuffer {
		if (!this._geometryData) {
			const data = new Float32Array(this._geometries.length * GEOMETRY_STRIDE * 4);
			this._geometries.forEach(({ levels, distances, maxDistance, box }, i) => {
				const at = i * GEOMETRY_STRIDE * 4;
				const center = box.getCenter();
				const size = box.getSize();
				let radius = 0;
				for (const { source } of levels) {
					const positions = getAttributeData(source, 'aPosition', 3);
					for (let v = 0; v < positions.length; v += 3) {
						radius = Math.max(radius, Math.hypot(positions[v] - center.x, positions[v + 1] - center.y, positions[v + 2] - center.z));
					}
				}
				data.set([center.x, center.y, center.z, radius], at);
				for (let d = 0; d < MAX_LEVELS - 1; d++) {
					data[at + 4 + d] = distances[d] ?? NEVER;
				}
				data.set([center.x, center.y, center.z, Math.min(maxDistance, NEVER), size.x / 2, size.y / 2, size.z / 2], at + 8);
			});
			const { device } = this._renderer!.gpu;
			this._geometryData = device.createBuffer({ label: 'gpu batch geometries', size: data.byteLength, usage: GPUBufferUsage.STORAGE | GPUBufferUsage.COPY_DST });
			device.queue.writeBuffer(this._geometryData, 0, data);
		}
		return this._geometryData;
	}

	private _cullPipeline(occlusion: boolean): GPUComputePipeline {
		return this._pipeline(`cull ${occlusion}`, (device) => device.createComputePipeline({ layout: 'auto', compute: { module: device.createShaderModule({ code: cullShader(occlusion) }), entryPoint: 'main' } })) as GPUComputePipeline;
	}

	private _pipeline(key: string, create: (device: GPUDevice) => GPUComputePipeline | GPURenderPipeline) {
		let pipeline = this._pipelines.get(key);
		if (!pipeline) {
			this._pipelines.set(key, (pipeline = create(this._renderer!.gpu.device)));
		}
		return pipeline;
	}

	/** Draws what the camera saw last frame to the depth image. */
	private _drawDepth(encoder: GPUCommandEncoder, view: BatchView, flipped: boolean) {
		if (!view.depthBundle || view.flipped !== flipped) {
			view.flipped = flipped;
			view.depthBundle = this._recordDepth(view);
		}
		const pass = encoder.beginRenderPass({ colorAttachments: [], depthStencilAttachment: { view: view.pyramid!.target, depthClearValue: 1, depthLoadOp: 'clear', depthStoreOp: 'store' } });
		pass.executeBundles([view.depthBundle]);
		pass.end();
	}

	private _recordDepth(view: BatchView): GPURenderBundle {
		const renderer = this._renderer!;
		const { device } = renderer.gpu;
		const geometry = this._geometry!;
		const pipelines = [false, true].map((culling) => {
			const key = `depth ${culling} ${view.flipped}`;
			return this._pipeline(key, () => {
				const visibility = GPUShaderStage.VERTEX;
				const layout = device.createBindGroupLayout({ entries: [{ binding: 0, visibility, buffer: {} }, ...[1, 2, 3].map((binding) => ({ binding, visibility, buffer: { type: 'read-only-storage' as const } }))] });
				return device.createRenderPipeline({
					layout: device.createPipelineLayout({ bindGroupLayouts: [layout] }),
					vertex: { module: device.createShaderModule({ code: DEPTH_SHADER }), entryPoint: 'main', buffers: [{ arrayStride: 12, attributes: [{ shaderLocation: 0, offset: 0, format: 'float32x3' }] }] },
					primitive: { topology: 'triangle-list', cullMode: culling ? 'back' : 'none', frontFace: view.flipped ? 'cw' : 'ccw' },
					depthStencil: { format: 'depth32float', depthCompare: 'less', depthWriteEnabled: true },
				});
			}) as GPURenderPipeline;
		});
		const bundle = device.createRenderBundleEncoder({ colorFormats: [], depthStencilFormat: 'depth32float' });
		const buffers = [view.uniforms, this._objects.upload(renderer), this._matrices.upload(renderer), renderer.buffer.getGPUBuffer(view.visible)];
		const groups = pipelines.map((pipeline) => this._bind(pipeline, buffers));
		bundle.setVertexBuffer(0, renderer.buffer.getGPUBuffer(geometry.attributes.aPosition.buffer));
		bundle.setIndexBuffer(renderer.buffer.getGPUBuffer(geometry.indexBuffer), geometry.indices instanceof Uint16Array ? 'uint16' : 'uint32');
		view.layout.draws.forEach(({ hides, culling }, i) => {
			if (hides) {
				bundle.setPipeline(pipelines[+culling]);
				bundle.setBindGroup(0, groups[+culling]);
				bundle.drawIndexedIndirect(view.draws, i * DRAW * 4);
			}
		});
		return bundle.finish();
	}

	private _encode(view: BatchView, options: PipeDrawOptions, session: RenderSession) {
		const { encoder, material3d } = this._renderer!;
		view.layout.draws.forEach(({ shader, material, state }, i) => {
			if (material) {
				material3d.bindMaterial(shader, material);
			}
			shader.groups[0] = session.globalBindGroup;
			shader.groups[1] = options.cameraData.bindGroup;
			shader.groups[PIPE_GROUP] = view.group;
			encoder.drawIndirect({ geometry: this._geometry!, shader, state, indirectBuffer: view.draws, indirectOffset: i * DRAW * 4, skipSync: true });
		});
	}

	/** The ids of everything the materials bind, which change with their textures. */
	private _boundResources({ materials }: Layout): number[] {
		const ids: number[] = [];
		const { material3d } = this._renderer!;
		for (const [material, shader] of materials) {
			material3d.bindMaterial(shader, material);
			const { resources } = shader.groups[MATERIAL_GROUP];
			for (const binding in resources) {
				ids.push((resources[binding] as any)._resourceId);
			}
			ids.push(material.state.data);
		}
		return ids;
	}
}
