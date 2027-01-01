import { Box3, BufferAttribute, BufferGeometry, Color, Frustum, Group, IndirectStorageBufferAttribute, Matrix4, Mesh, NodeMaterial, Object3D, Sphere, StorageBufferAttribute, Vector3, Vector4 } from 'three/webgpu';
import type { Camera, Light, LOD, Material } from 'three/webgpu';
import * as TSL from 'three/tsl';
import { BatchMaterials, MAX_LAYERS, isSameMaterial, layeredTextures, sharedProperties } from './materials';
import { GPUOcclusion } from './occlusion';

export { GPUOcclusion } from './occlusion';
export type { GPUOcclusionOptions } from './occlusion';

// The typings of TSL can't follow nodes through storage structs and dynamic indices.
const { Fn, If, Loop, atomicAdd, atomicLoad, atomicStore, distance, dot, float, instanceIndex, materialColor, mat3, max, normalLocal, positionLocal, step, storage, tangentLocal, uint, uniform, uniformArray, varying, vec3, vec4 } = TSL as any;

const INDIRECT_STRIDE = 5;
const MAX_LEVELS = 5;
const NEVER = 1e30;
/** vec4s per geometry: sphere, distances, range and first level, center and half size of the box. */
const GEOMETRY_STRIDE = 5;

export interface GPUBatchOptions {
	/** The most objects the batch can hold. */
	maxInstances: number;
	/** The most cameras, shadow cameras included, objects are culled for. Others draw every object. */
	maxViews?: number;
	/** Leaves out what is behind other objects. Share it between the batches of a scene. */
	occlusion?: GPUOcclusion;
}

export interface GPUBatchLevel {
	geometry: BufferGeometry;
	/** Used from this distance to the camera on. The first level starts at 0. */
	distance?: number;
}

interface BatchGeometry {
	firstLevel: number;
	distances: number[];
	maxDistance: number;
	sphere: Sphere;
	box: Box3;
	instances: number;
}

interface Level {
	geometry: number;
	indexStart: number;
	indexCount: number;
}

const _frustum = new Frustum();
const _matrix = new Matrix4();
const _position = new Vector3();

/**
 * Draws many objects of different geometries and materials, and lets the GPU do the work per object: a compute shader culls them for each camera, picks their level of detail and
 * writes the draws. The CPU only uploads the matrices that changed.
 *
 * It is standard WebGPU, and needs the 'indirect-first-instance' feature.
 */
export class GPUBatch extends Mesh {
	readonly isGPUBatch = true;
	readonly maxInstances: number;
	readonly maxViews: number;
	readonly occlusion: GPUOcclusion | null;

	private _geometries: BatchGeometry[] = [];
	private _levels: Level[] = [];
	private _outerOffsets: (number | number[])[] = [];
	private _sources: BufferGeometry[] = [];
	private _count = 0;
	private _built = false;
	private _drawsDirty = true;
	private _views: (Camera | null)[] = [];
	private _offsets: number[][] = [];

	private _matrices: StorageBufferAttribute;
	private _objects: StorageBufferAttribute;
	private _colors: StorageBufferAttribute;
	private _args: IndirectStorageBufferAttribute | null = null;
	private _visible: StorageBufferAttribute | null = null;
	private _planes: Vector4[];
	private _origins: Vector4[];
	private _toClip = uniform(new Matrix4());
	private _objectCount = uniform(0, 'uint');
	private _viewCount = uniform(0, 'uint');
	private _reset: any = null;
	private _cull: any = null;
	private _dirty = { from: Infinity, to: -1 };
	private _table: BatchMaterials | null;

	/**
	 * Given a list of materials, each object picks one. They can differ in colour, roughness,
	 * metalness, emissive, normal scale and AO intensity, and in maps of the same size and format.
	 */
	constructor(material: Material | readonly Material[], options: GPUBatchOptions) {
		const materials = Array.isArray(material) ? material : null;
		super(new BufferGeometry(), materials ? materials[0] : material);
		this._table = materials && new BatchMaterials(materials);
		this.maxInstances = options.maxInstances;
		this.maxViews = options.maxViews ?? 4;
		this.occlusion = options.occlusion ?? null;
		this.frustumCulled = false;
		this.matrixAutoUpdate = false;
		this._matrices = new StorageBufferAttribute(new Float32Array(this.maxInstances * 16), 16);
		this._objects = new StorageBufferAttribute(new Uint32Array(this.maxInstances * 2), 2);
		this._colors = new StorageBufferAttribute(new Float32Array(this.maxInstances * 4).fill(1), 4);
		this._planes = Array.from({ length: this.maxViews * 6 }, () => new Vector4());
		this._origins = Array.from({ length: this.maxViews }, () => new Vector4());
	}

	/** How many objects the batch has. */
	get instanceCount() {
		return this._count;
	}

	/**
	 * Adds a geometry, or its levels of detail from near to far, and returns its id. Objects past
	 * `maxDistance` are not drawn. All geometries must be added before the first `update`.
	 */
	addGeometry(geometry: BufferGeometry | GPUBatchLevel[], maxDistance = Infinity): number {
		if (this._built) {
			throw new Error('GPUBatch: add every geometry before the first update()');
		}
		const levels = Array.isArray(geometry) ? geometry : [{ geometry }];
		if (levels.length === 0 || levels.length > MAX_LEVELS) {
			throw new RangeError(`GPUBatch: a geometry has 1 to ${MAX_LEVELS} levels`);
		}
		const sphere = new Sphere();
		sphere.makeEmpty();
		const box = new Box3();
		for (const level of levels) {
			if (!level.geometry.boundingSphere) {
				level.geometry.computeBoundingSphere();
			}
			if (!level.geometry.boundingBox) {
				level.geometry.computeBoundingBox();
			}
			sphere.union(level.geometry.boundingSphere!);
			box.union(level.geometry.boundingBox!);
		}
		const id = this._geometries.length;
		this._geometries.push({ firstLevel: this._levels.length, distances: levels.slice(1).map((level) => level.distance ?? 0), maxDistance, sphere, box, instances: 0 });
		for (const level of levels) {
			this._levels.push({ geometry: id, indexStart: 0, indexCount: 0 });
			this._sources.push(level.geometry);
		}
		return id;
	}

	/** Adds an object and returns its id. `material` is its place in the list of materials. */
	addInstance(geometryId: number, matrix?: Matrix4, color?: Color, material = 0): number {
		const geometry = this._geometries[geometryId];
		if (!geometry) {
			throw new RangeError(`GPUBatch: no geometry ${geometryId}`);
		}
		if (this._count === this.maxInstances) {
			throw new RangeError(`GPUBatch: more than maxInstances (${this.maxInstances}) objects`);
		}
		const id = this._count++;
		geometry.instances++;
		(this._objects.array as Uint32Array)[id * 2] = geometryId + 1;
		this.setMaterialAt(id, material);
		this._drawsDirty = true;
		this.setMatrixAt(id, matrix ?? _matrix.identity());
		if (color) {
			this.setColorAt(id, color);
		}
		return id;
	}

	/** An object that isn't visible keeps its id and matrix. */
	setVisibleAt(id: number, visible: boolean) {
		const objects = this._objects.array as Uint32Array;
		const packed = (objects[id * 2] & 0x7fffffff) | (visible ? 0 : 0x80000000);
		if (packed >>> 0 !== objects[id * 2]) {
			objects[id * 2] = packed;
			this._objects.needsUpdate = true;
			this._drawsDirty = true;
		}
	}

	setMaterialAt(id: number, material: number) {
		if (!(material >= 0 && material < (this._table?.materials.length ?? 1))) {
			throw new RangeError(`GPUBatch: no material ${material}`);
		}
		(this._objects.array as Uint32Array)[id * 2 + 1] = material;
		this._objects.needsUpdate = true;
	}

	/** Call it after changing the values of the materials the batch was made with. */
	updateMaterials() {
		this._table?.update();
	}

	/**
	 * The matrices of all objects, 16 numbers each in the order of their ids, for code that writes
	 * many at once. Call `matricesChanged` after changing them.
	 */
	get matrices(): Float32Array {
		return this._matrices.array as Float32Array;
	}

	matricesChanged(from = 0, count = this._count - from) {
		if (count > 0) {
			this._dirty.from = Math.min(this._dirty.from, from);
			this._dirty.to = Math.max(this._dirty.to, from + count - 1);
		}
	}

	setMatrixAt(id: number, matrix: Matrix4) {
		this.setMatrixElementsAt(id, matrix.elements);
	}

	/** As `setMatrixAt`, with the 16 numbers of a column-major matrix. */
	setMatrixElementsAt(id: number, elements: ArrayLike<number>, offset = 0) {
		const array = this._matrices.array as Float32Array;
		const at = id * 16;
		for (let i = 0; i < 16; i++) {
			array[at + i] = elements[offset + i];
		}
		this.matricesChanged(id, 1);
	}

	/** As `setMatrixAt`, without an upload for an object that hasn't moved. */
	setMatrixIfChangedAt(id: number, matrix: Matrix4) {
		const array = this._matrices.array as Float32Array;
		const { elements } = matrix;
		const at = id * 16;
		for (let i = 0; i < 16; i++) {
			if (array[at + i] !== Math.fround(elements[i])) {
				return this.setMatrixElementsAt(id, elements);
			}
		}
	}

	getMatrixAt(id: number, matrix: Matrix4): Matrix4 {
		return matrix.fromArray(this._matrices.array as Float32Array, id * 16);
	}

	/** Multiplies the material's colour for this object. */
	setColorAt(id: number, color: Color) {
		color.toArray(this._colors.array as Float32Array, id * 4);
		this._colors.needsUpdate = true;
	}

	/**
	 * Culls for the camera and for the shadows of `lights`. Call it once per frame, before
	 * rendering. Cameras it isn't given, such as those of reflections and point lights, draw every
	 * object at its nearest level.
	 */
	update(renderer: any, camera: Camera, lights: Light[] = []) {
		if (!this._built) {
			this._build(renderer);
		}
		if (this._drawsDirty) {
			this._writeDraws();
		}
		this._upload();

		camera.updateWorldMatrix(true, false);
		camera.matrixWorldInverse.copy(camera.matrixWorld).invert();
		_position.setFromMatrixPosition(camera.matrixWorld);

		const system = renderer.coordinateSystem;
		if (camera.coordinateSystem !== system) {
			camera.coordinateSystem = system;
			(camera as any).updateProjectionMatrix?.();
		}
		this._views.length = 0;
		this._addView(camera);
		for (const light of lights) {
			const shadow = (light as any).shadow;
			if (!light.castShadow || !shadow || (light as any).isPointLight || this._views.length === this.maxViews) {
				continue;
			}
			light.updateWorldMatrix(true, false);
			(light as any).target?.updateWorldMatrix(true, false);
			if (shadow.camera.coordinateSystem !== system) {
				shadow.camera.coordinateSystem = system;
				shadow.camera.updateProjectionMatrix();
			}
			shadow.updateMatrices(light);
			this._addView(shadow.camera);
		}
		this._viewCount.value = this._views.length;
		this._objectCount.value = this._count;

		// Draws what was visible before the draws are reset.
		this.occlusion?._update(renderer, camera, this);
		renderer.compute(this._reset);
		renderer.compute(this._cull, [Math.max(1, Math.ceil(this._count / 64)), 1, 1]);
	}

	/** @internal */
	_upload() {
		if (this._dirty.to >= 0) {
			this._matrices.clearUpdateRanges();
			this._matrices.addUpdateRange(this._dirty.from * 16, (this._dirty.to - this._dirty.from + 1) * 16);
			this._matrices.needsUpdate = true;
			this._dirty = { from: Infinity, to: -1 };
		}
	}

	/** @internal */
	_seenDraws(): number[] {
		return this._offsets[0];
	}

	private _addView(camera: Camera) {
		const view = this._views.length;
		_matrix.multiplyMatrices(camera.projectionMatrix, camera.matrixWorldInverse);
		if (view === 0) {
			(this._toClip.value as Matrix4).copy(_matrix);
		}
		_frustum.setFromProjectionMatrix(_matrix, camera.coordinateSystem, (camera as any).reversedDepth);
		for (let i = 0; i < 6; i++) {
			const { normal, constant } = _frustum.planes[i];
			this._planes[view * 6 + i].set(normal.x, normal.y, normal.z, constant);
		}
		// Shadows use the levels the camera sees.
		this._origins[view].set(_position.x, _position.y, _position.z, 0);
		this._views.push(camera);
	}

	onBeforeRender = (_renderer: any, _scene: any, camera: Camera) => {
		const view = this._views.indexOf(camera);
		this._outerOffsets.push(this.geometry.indirectOffset);
		// The last set of draws is every object, for cameras nothing was culled for.
		this.geometry.indirectOffset = this._offsets[view === -1 ? this.maxViews : view];
	};

	// three.js renders shadow maps between this and the draw for the camera, which still needs its own offsets.
	onAfterRender = () => {
		this.geometry.indirectOffset = this._outerOffsets.pop()!;
	};

	private _build(renderer: any) {
		if (!renderer.hasFeature('indirect-first-instance')) {
			throw new Error("GPUBatch: needs the WebGPU feature 'indirect-first-instance'");
		}
		if (this._levels.length === 0) {
			throw new Error('GPUBatch: has no geometry');
		}
		this._built = true;
		this._mergeGeometries();

		const drawCount = this._levels.length * (this.maxViews + 1);
		this._args = new IndirectStorageBufferAttribute(new Uint32Array(drawCount * INDIRECT_STRIDE), 1);
		let levelsPerObject = 1;
		this._offsets = Array.from({ length: this.maxViews + 1 }, (_, view) => this._levels.map((_, level) => (view * this._levels.length + level) * INDIRECT_STRIDE * 4));
		for (const geometry of this._geometries) {
			levelsPerObject = Math.max(levelsPerObject, geometry.distances.length + 1);
		}
		this._visible = new StorageBufferAttribute(new Uint32Array(this.maxInstances * (this.maxViews * levelsPerObject + 1)), 1);
		this.geometry.setIndirect(this._args, this._offsets[this.maxViews]);

		this._createCompute();
		this.material = this._createMaterial(renderer, this.material as Material);
		this.occlusion?._addBatch(this);
	}

	private _mergeGeometries() {
		const names = Object.keys(this._sources[0].attributes);
		let vertexCount = 0;
		let indexCount = 0;
		for (const source of this._sources) {
			for (const name of names) {
				if (source.attributes[name]?.itemSize !== this._sources[0].attributes[name].itemSize) {
					throw new Error(`GPUBatch: the geometries must have the same attributes ('${name}' differs)`);
				}
			}
			vertexCount += source.attributes.position.count;
			indexCount += source.index ? source.index.count : source.attributes.position.count;
		}
		const index = vertexCount > 65535 ? new Uint32Array(indexCount) : new Uint16Array(indexCount);
		const arrays = names.map((name) => new Float32Array(vertexCount * this._sources[0].attributes[name].itemSize));
		let vertex = 0;
		let at = 0;
		this._sources.forEach((source, level) => {
			names.forEach((name, n) => {
				const attribute = source.attributes[name];
				const size = attribute.itemSize;
				for (let i = 0; i < attribute.count; i++) {
					for (let c = 0; c < size; c++) {
						arrays[n][(vertex + i) * size + c] = attribute.getComponent(i, c);
					}
				}
			});
			const count = source.index ? source.index.count : source.attributes.position.count;
			this._levels[level].indexStart = at;
			this._levels[level].indexCount = count;
			for (let i = 0; i < count; i++) {
				index[at + i] = vertex + (source.index ? source.index.getX(i) : i);
			}
			vertex += source.attributes.position.count;
			at += count;
		});
		names.forEach((name, n) => this.geometry.setAttribute(name, new BufferAttribute(arrays[n], this._sources[0].attributes[name].itemSize)));
		this.geometry.setIndex(new BufferAttribute(index, 1));
		this._sources = [];
	}

	/** Every level has room in the list of visible objects for all the objects that could use it. */
	private _writeDraws() {
		this._drawsDirty = false;
		const args = this._args!.array as Uint32Array;
		const visible = this._visible!.array as Uint32Array;
		const objects = this._objects.array as Uint32Array;
		const levels = this._levels;
		let first = 0;
		for (let view = 0; view <= this.maxViews; view++) {
			const everything = view === this.maxViews;
			levels.forEach((level, l) => {
				const at = (view * levels.length + l) * INDIRECT_STRIDE;
				const geometry = this._geometries[level.geometry];
				args[at] = level.indexCount;
				args[at + 1] = 0;
				args[at + 2] = level.indexStart;
				args[at + 3] = 0;
				args[at + 4] = first;
				if (everything && geometry.firstLevel !== l) {
					return;
				}
				first += geometry.instances;
			});
		}
		const everythingAt = this.maxViews * levels.length * INDIRECT_STRIDE;
		for (let id = 0; id < this._count; id++) {
			const object = objects[id * 2];
			if (object & 0x80000000) {
				continue;
			}
			const at = everythingAt + this._geometries[object - 1].firstLevel * INDIRECT_STRIDE;
			visible[args[at + 4] + args[at + 1]++] = id;
		}
		this._args!.needsUpdate = true;
		this._visible!.needsUpdate = true;
	}

	private _createCompute() {
		const levelCount = this._levels.length;
		const args = storage(this._args, 'uint', this._args!.count).toAtomic();
		const visible = storage(this._visible, 'uint', this._visible!.count);
		const matrices = storage(this._matrices, 'mat4', this.maxInstances).toReadOnly();
		const objects = storage(this._objects, 'uvec2', this.maxInstances).toReadOnly();
		const planes = uniformArray(this._planes, 'vec4');
		const origins = uniformArray(this._origins, 'vec4');

		const bounds = new Float32Array(this._geometries.length * GEOMETRY_STRIDE * 4);
		this._geometries.forEach((geometry, i) => {
			const { center, radius } = geometry.sphere;
			const at = i * GEOMETRY_STRIDE * 4;
			bounds.set([center.x, center.y, center.z, radius], at);
			for (let d = 0; d < MAX_LEVELS - 1; d++) {
				bounds[at + 4 + d] = geometry.distances[d] ?? NEVER;
			}
			bounds[at + 8] = Math.min(geometry.maxDistance, NEVER);
			bounds[at + 9] = geometry.firstLevel;
			geometry.box.getCenter(_position).toArray(bounds, at + 12);
			geometry.box.getSize(_position).multiplyScalar(0.5).toArray(bounds, at + 16);
		});
		const geometries = storage(new StorageBufferAttribute(bounds, 4), 'vec4', this._geometries.length * GEOMETRY_STRIDE).toReadOnly();

		this._reset = Fn(() => {
			atomicStore(args.element(instanceIndex.mul(INDIRECT_STRIDE).add(1)), uint(0));
		})().compute(levelCount * this.maxViews);

		this._cull = Fn(() => {
			const object = objects.element(instanceIndex).x.toVar();
			If(instanceIndex.lessThan(this._objectCount).and(object.lessThan(uint(0x80000000))), () => {
				const geometry = object.sub(1).mul(GEOMETRY_STRIDE).toVar();
				const sphere = geometries.element(geometry).toVar();
				const range = geometries.element(geometry.add(2)).toVar();
				const matrix = matrices.element(instanceIndex).toVar();
				const center = matrix.mul(vec4(sphere.xyz, 1)).xyz.toVar();
				const scale = max(dot(matrix.element(0).xyz, matrix.element(0).xyz), dot(matrix.element(1).xyz, matrix.element(1).xyz), dot(matrix.element(2).xyz, matrix.element(2).xyz)).sqrt();
				const radius = sphere.w.mul(scale).toVar();

				Loop({ start: uint(0), end: this._viewCount, type: 'uint', condition: '<', name: 'view' }, ({ view }: any) => {
					const inside = float(1).toVar();
					for (let i = 0; i < 6; i++) {
						const plane = planes.element(view.mul(6).add(i));
						inside.mulAssign(step(radius.negate(), dot(plane.xyz, center).add(plane.w)));
					}
					const away = distance(center, origins.element(view).xyz).toVar();
					const shown = inside.greaterThan(0).and(away.lessThanEqual(range.x)).toVar();
					if (this.occlusion) {
						If(shown.and(view.equal(uint(0))), () => {
							const box = geometry.add(3);
							shown.assign(this.occlusion!._isHidden(this._toClip.mul(matrix), geometries.element(box).xyz, geometries.element(box.add(1)).xyz).not());
						});
					}
					If(shown, () => {
						const level = uint(dot(step(geometries.element(geometry.add(1)), vec4(away)), vec4(1)));
						const draw = view.mul(levelCount).add(uint(range.y)).add(level).mul(INDIRECT_STRIDE).toVar();
						const slot = atomicAdd(args.element(draw.add(1)), uint(1)).toVar();
						visible.element(atomicLoad(args.element(draw.add(4))).add(slot)).assign(instanceIndex);
					});
				});
			});
		})().computeKernel([64]);
	}

	private _createMaterial(renderer: any, source: Material): NodeMaterial {
		const material = (source as any).isNodeMaterial ? (source.clone() as NodeMaterial) : (renderer.library.fromMaterial(source) as NodeMaterial);
		const object = storage(this._visible, 'uint', this._visible!.count).toReadOnly().element(instanceIndex);
		const matrix = storage(this._matrices, 'mat4', this.maxInstances).toReadOnly().element(object);
		const color = storage(this._colors, 'vec4', this.maxInstances).toReadOnly().element(object);
		const position = material.positionNode;
		const hasTangent = this.geometry.hasAttribute('tangent');

		material.positionNode = Fn(() => {
			if (position) {
				positionLocal.assign(position);
			}
			const instance = matrix.toVar();
			// The inverse transpose, as the columns are at right angles.
			const axes = mat3(instance.element(0).xyz, instance.element(1).xyz, instance.element(2).xyz).toVar();
			normalLocal.assign(axes.mul(normalLocal.div(vec3(dot(axes.element(0), axes.element(0)), dot(axes.element(1), axes.element(1)), dot(axes.element(2), axes.element(2))))).normalize());
			if (hasTangent) {
				tangentLocal.assign(instance.mul(vec4(tangentLocal, 0)).xyz.normalize());
			}
			return instance.mul(vec4(positionLocal, 1)).xyz;
		})() as any;
		this._table?.apply(renderer, material, storage(this._objects, 'uvec2', this.maxInstances).toReadOnly().element(object).y);
		const tint = varying(color);
		const base = material.colorNode ? vec4(material.colorNode as any) : materialColor;
		material.colorNode = vec4(vec4(base).rgb.mul(tint.rgb), vec4(base).a) as any;
		return material;
	}

	dispose() {
		this.occlusion?._removeBatch(this);
		this._table?.dispose();
		this.geometry.dispose();
		if (this._built) {
			(this.material as Material).dispose();
			this._reset.dispose();
			this._cull.dispose();
		}
	}
}

export interface GPUSceneOptions {
	/** The most cameras, shadow cameras included, objects are culled for. */
	maxViews?: number;
	/** Leave groups of fewer objects as they are. */
	minInstances?: number;
	/** Leaves out what is behind other objects. */
	occlusion?: GPUOcclusion;
}

/** The layer that batched objects are moved to. Enable it on a Raycaster to still hit them. */
export const BATCHED_LAYER = 31;

interface BatchedObject {
	object: Object3D;
	batch: GPUBatch;
	id: number;
	visible: boolean;
}

/**
 * Draws the meshes and LODs under `root` with as few `GPUBatch`es as their materials allow.
 * Move and hide the originals and change the values of their materials as usual: `update` passes it
 * on.
 *
 * Skinned, morphed, instanced, transparent and multi-material meshes are left alone, as are
 * those with their own `onBeforeRender`. If that leaves none, `root` doesn't have to be in the
 * scene, which saves three.js from walking it.
 */
export class GPUScene extends Group {
	readonly batches: GPUBatch[] = [];
	private _objects: BatchedObject[] = [];

	constructor(
		readonly root: Object3D,
		options: GPUSceneOptions = {}
	) {
		super();
		root.updateWorldMatrix(true, true);
		const groups = new Map<string, BatchGroup>();
		const full: BatchGroup[] = [];
		const keys = new Map<Material, string>();
		const visit = (object: Object3D) => {
			const levels = batchableLevels(object, keys);
			if (levels) {
				const key = batchKey(levels[0].mesh, keys);
				let group = groups.get(key);
				if (!group || !hasRoom(group, levels[0].mesh.material)) {
					if (group) full.push(group);
					groups.set(key, (group = { mesh: levels[0].mesh, materials: new Map(), textures: new Map(), objects: [] }));
				}
				addMaterial(group, levels[0].mesh.material);
				group.objects.push({ object, levels });
			}
			if (!levels || !(object as LOD).isLOD) {
				object.children.forEach(visit);
			}
		};
		visit(root);

		for (const { mesh, materials, objects } of [...full, ...groups.values()]) {
			if (objects.length < (options.minInstances ?? 2)) {
				continue;
			}
			const batch = new GPUBatch([...materials.keys()], { maxInstances: objects.length, maxViews: options.maxViews, occlusion: options.occlusion });
			batch.castShadow = mesh.castShadow;
			batch.receiveShadow = mesh.receiveShadow;
			batch.renderOrder = mesh.renderOrder;
			batch.layers.mask = mesh.layers.mask;
			const ids = new Map<string, number>();
			for (const { object, levels } of objects) {
				const key = levels.map((level) => `${level.mesh.geometry.uuid}@${level.distance}`).join();
				let geometry = ids.get(key);
				if (geometry === undefined) {
					ids.set(key, (geometry = batch.addGeometry(levels.map((level) => ({ geometry: level.mesh.geometry, distance: level.distance })))));
				}
				this._objects.push({ object, batch, id: batch.addInstance(geometry, object.matrixWorld, undefined, materials.get(levels[0].mesh.material as Material)), visible: true });
				levels.forEach((level) => level.mesh.layers.set(BATCHED_LAYER));
			}
			this.batches.push(batch);
			this.add(batch);
		}
	}

	/** See `GPUBatch.update`. Call it once per frame, before rendering. */
	update(renderer: any, camera: Camera, lights: Light[] = []) {
		this.root.updateWorldMatrix(true, true);
		for (const entry of this._objects) {
			const { object, batch, id } = entry;
			const visible = isShown(object);
			if (visible !== entry.visible) {
				entry.visible = visible;
				batch.setVisibleAt(id, visible);
			}
			if (visible) {
				batch.setMatrixIfChangedAt(id, object.matrixWorld);
			}
		}
		for (const batch of this.batches) {
			batch.updateMaterials();
			batch.update(renderer, camera, lights);
		}
	}

	dispose() {
		for (const batch of this.batches) {
			batch.dispose();
		}
	}
}

interface BatchGroup {
	mesh: Mesh;
	materials: Map<Material, number>;
	/** The different textures of each map. */
	textures: Map<string, Set<string>>;
	objects: { object: Object3D; levels: { mesh: Mesh; distance: number }[] }[];
}

function hasRoom(group: BatchGroup, material: any): boolean {
	return group.materials.has(material) || layeredTextures(material).every(([name, id]) => group.textures.get(name)!.has(id) || group.textures.get(name)!.size < MAX_LAYERS);
}

function addMaterial(group: BatchGroup, material: any) {
	if (group.materials.has(material)) {
		return;
	}
	group.materials.set(material, group.materials.size);
	for (const [name, id] of layeredTextures(material)) {
		if (!group.textures.has(name)) {
			group.textures.set(name, new Set());
		}
		group.textures.get(name)!.add(id);
	}
}

function isShown(object: Object3D | null): boolean {
	for (; object; object = object.parent) {
		if (!object.visible) {
			return false;
		}
	}
	return true;
}

function isBatchable(mesh: any): boolean {
	return mesh.isMesh && !mesh.isSkinnedMesh && !mesh.isInstancedMesh && !mesh.isBatchedMesh && !mesh.isGPUBatch && !Array.isArray(mesh.material) && !mesh.material.transparent && !(mesh.material.transmission > 0) && Object.keys(mesh.geometry.morphAttributes).length === 0 && mesh.onBeforeRender === Object3D.prototype.onBeforeRender && mesh.matrixWorld.determinant() > 0;
}

function batchableLevels(object: any, keys: Map<Material, string>): { mesh: Mesh; distance: number }[] | null {
	if (!object.isLOD) {
		return isBatchable(object) ? [{ mesh: object, distance: 0 }] : null;
	}
	const levels = object.levels.map((level: any) => ({ mesh: level.object, distance: level.distance }));
	const still = (mesh: any) => mesh.children.length === 0 && mesh.matrixWorld.equals(object.matrixWorld);
	return levels.length > 0 && levels.length <= MAX_LEVELS && levels.every(({ mesh }: any) => isBatchable(mesh) && still(mesh) && isSameMaterial(mesh.material, levels[0].mesh.material) && batchKey(mesh, keys) === batchKey(levels[0].mesh, keys)) ? levels : null;
}

/** The same for meshes that one batch can draw. */
function batchKey(mesh: any, keys: Map<Material, string>): string {
	const { material, geometry } = mesh;
	if (!keys.has(material)) {
		keys.set(material, JSON.stringify(sharedProperties(material)));
	}
	const key: unknown[] = [mesh.castShadow, mesh.receiveShadow, mesh.renderOrder, mesh.layers.mask, keys.get(material)];
	for (const name of Object.keys(geometry.attributes).sort()) {
		key.push(name, geometry.attributes[name].itemSize);
	}
	return JSON.stringify(key);
}
