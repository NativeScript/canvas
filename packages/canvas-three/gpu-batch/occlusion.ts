import { DepthTexture, FloatType, Mesh, MeshBasicNodeMaterial, RedFormat, RenderTarget, Scene, StorageBufferAttribute, UnsignedByteType, Vector4 } from 'three/webgpu';
import type { BufferGeometry, Camera, Material } from 'three/webgpu';
import * as TSL from 'three/tsl';

const { Fn, If, Loop, bool, float, instanceIndex, int, ivec2, log2, max, min, storage, textureLoad, uint, uniform, uniformArray, vec2, vec3, vec4 } = TSL as any;

/** What an occluding batch gives the depth pass. */
export interface OccludingBatch extends Mesh {
	/** Uploads what moved, so that the depth pass draws it where it is now. */
	_upload(): void;
	/** The draws of what the main camera saw last frame. */
	_seenDraws(): number[];
}

export interface GPUOcclusionOptions {
	/** Size of the depth image that objects are tested against, powers of two. */
	width?: number;
	height?: number;
}

const powerOfTwo = (value: number) => 2 ** Math.max(0, Math.round(Math.log2(value)));

/**
 * Leaves out objects of `GPUBatch`es that are behind others. What was visible last frame is drawn
 * to a small depth image where it is now, and every object is tested against that, so nothing
 * shows up a frame late. Give the same one to every batch of a scene.
 */
export class GPUOcclusion {
	enabled = true;
	private _width: number;
	private _height: number;
	private _levels: Vector4[] = [];
	private _target: RenderTarget;
	private _scene = new Scene();
	private _batches = new Map<OccludingBatch, Mesh>();
	private _occluders = new Map<Mesh, Mesh>();
	private _tested = new Set<OccludingBatch>();
	private _pyramid: any;
	private _levelNodes: any;
	private _kernels: any[] = [];
	private _reversed = uniform(0, 'uint');
	/** 0 while nothing can be tested. */
	private _ready = uniform(0, 'uint');

	constructor(options: GPUOcclusionOptions = {}) {
		this._width = powerOfTwo(options.width ?? 512);
		this._height = powerOfTwo(options.height ?? 256);
		this._target = new RenderTarget(this._width, this._height, { format: RedFormat, type: UnsignedByteType, generateMipmaps: false });
		this._target.depthTexture = new DepthTexture(this._width, this._height, FloatType);

		let size = 0;
		for (let w = this._width, h = this._height; ; w = Math.max(1, w >> 1), h = Math.max(1, h >> 1)) {
			this._levels.push(new Vector4(size, w, h, 0));
			size += w * h;
			if (w === 1 && h === 1) break;
		}
		this._pyramid = new StorageBufferAttribute(new Float32Array(size), 1);
		this._levelNodes = uniformArray(this._levels, 'vec4');
		this._createKernels(size);
	}

	/** Has a mesh that isn't in a batch, such as a wall or the ground, hide what is behind it. */
	addOccluder(mesh: Mesh) {
		if (!this._occluders.has(mesh)) {
			const proxy = this._addProxy(mesh, depthMaterial(mesh.material as Material));
			this._occluders.set(mesh, proxy);
		}
	}

	removeOccluder(mesh: Mesh) {
		const proxy = this._occluders.get(mesh);
		if (proxy) {
			this._scene.remove(proxy);
			(proxy.material as Material).dispose();
			this._occluders.delete(mesh);
		}
	}

	/** @internal */
	_addBatch(batch: OccludingBatch) {
		const material = batch.material as any;
		// What is seen through doesn't hide anything.
		if (material.transparent || material.alphaTest > 0 || material.alphaTestNode || material.maskNode || material.alphaHash || !material.depthWrite || material.wireframe) {
			return;
		}
		const depth = depthMaterial(material);
		depth.positionNode = material.positionNode;
		const proxy = this._addProxy(batch, depth);
		proxy.onBeforeRender = () => {
			(batch.geometry as any).indirectOffset = batch._seenDraws();
		};
		this._batches.set(batch, proxy);
	}

	/** @internal */
	_removeBatch(batch: OccludingBatch) {
		const proxy = this._batches.get(batch);
		if (proxy) {
			this._scene.remove(proxy);
			(proxy.material as Material).dispose();
			this._batches.delete(batch);
		}
		this._tested.delete(batch);
	}

	/** @internal Draws the depth image, for the first of the batches that is updated in a frame. */
	_update(renderer: any, camera: Camera, batch: OccludingBatch) {
		if (this._tested.size > 0 && !this._tested.has(batch)) {
			this._tested.add(batch);
			return;
		}
		this._tested.clear();
		this._tested.add(batch);
		this._ready.value = this.enabled && !renderer.logarithmicDepthBuffer ? 1 : 0;
		if (!this._ready.value) {
			return;
		}
		for (const [source, proxy] of this._batches) {
			source._upload();
			proxy.visible = isShown(source);
		}
		for (const [source, proxy] of this._occluders) {
			source.updateWorldMatrix(true, false);
			proxy.matrixWorld.copy(source.matrixWorld);
			proxy.visible = isShown(source);
		}
		this._reversed.value = renderer.reversedDepthBuffer ? 1 : 0;

		const { autoClear } = renderer;
		const target = renderer.getRenderTarget();
		const face = renderer.getActiveCubeFace();
		const level = renderer.getActiveMipmapLevel();
		const mrt = renderer.getMRT();
		renderer.autoClear = true;
		renderer.setMRT(null);
		renderer.setRenderTarget(this._target);
		renderer.render(this._scene, camera);
		renderer.setRenderTarget(target, face, level);
		renderer.setMRT(mrt);
		renderer.autoClear = autoClear;
		renderer.compute(this._kernels);
	}

	/**
	 * @internal Whether the box of an object is behind the depth image, for use in a compute
	 * shader. `toClip` takes the box to clip space.
	 */
	_isHidden(toClip: any, center: any, extent: any) {
		const pyramid = storage(this._pyramid, 'float', this._pyramid.count).toReadOnly();
		const hidden = bool(false).toVar();
		If(this._ready.equal(uint(1)), () => {
			const middle = toClip.mul(vec4(center, 1)).toVar();
			const axes = [0, 1, 2].map((i) => toClip.element(i).mul(extent.element(i)).toVar());
			const lowest = vec3(1e30).toVar();
			const highest = vec3(-1e30).toVar();
			const nearest = float(1e30).toVar();
			for (let corner = 0; corner < 8; corner++) {
				const at = axes.reduce((sum, axis, i) => (corner & (1 << i) ? sum.add(axis) : sum.sub(axis)), middle).toVar();
				nearest.assign(min(nearest, at.w));
				lowest.assign(min(lowest, at.xyz.div(at.w)));
				highest.assign(max(highest, at.xyz.div(at.w)));
			}
			// A box that reaches behind the camera has no place in the image.
			If(nearest.greaterThan(1e-4), () => {
				const size = vec2(this._width, this._height);
				const from = vec2(lowest.x.add(1), highest.y.oneMinus()).mul(0.5).mul(size).floor().clamp(vec2(0), size.sub(1)).toVar();
				const to = vec2(highest.x.add(1), lowest.y.oneMinus()).mul(0.5).mul(size).floor().clamp(vec2(0), size.sub(1)).toVar();
				const span = max(to.x.sub(from.x), to.y.sub(from.y), 1);
				// The level where the box covers at most 2 by 2.
				const index = uint(log2(span).ceil()).min(uint(this._levels.length - 1)).toVar();
				const level = this._levelNodes.element(index).toVar();
				const offset = uint(level.x);
				const width = uint(level.y);
				const x = [uint(from.x).shiftRight(index), uint(to.x).shiftRight(index)].map((v) => v.min(width.sub(1)).toVar());
				const y = [uint(from.y).shiftRight(index), uint(to.y).shiftRight(index)].map((v) => v.min(uint(level.z).sub(1)).mul(width).toVar());
				const farthest = max(max(pyramid.element(offset.add(y[0]).add(x[0])), pyramid.element(offset.add(y[0]).add(x[1]))), max(pyramid.element(offset.add(y[1]).add(x[0])), pyramid.element(offset.add(y[1]).add(x[1]))));
				const depth = this._reversed.equal(uint(1)).select(highest.z.oneMinus(), lowest.z);
				hidden.assign(depth.greaterThan(farthest.add(1e-6)));
			});
		});
		return hidden;
	}

	private _addProxy(source: Mesh, material: MeshBasicNodeMaterial): Mesh {
		const proxy = new Mesh(source.geometry as BufferGeometry, material);
		proxy.frustumCulled = false;
		proxy.matrixAutoUpdate = proxy.matrixWorldAutoUpdate = false;
		proxy.layers.enableAll();
		this._scene.add(proxy);
		return proxy;
	}

	private _createKernels(size: number) {
		const pyramid = storage(this._pyramid, 'float', size);
		const depth = this._target.depthTexture;
		const [width, height] = [this._width, this._height];
		// The farthest of a texel and those around it, as an object can cover part of a texel.
		this._kernels.push(
			Fn(() => {
				const at = ivec2(int(instanceIndex.mod(width)), int(instanceIndex.div(width))).toVar();
				const farthest = float(0).toVar();
				Loop({ start: int(-1), end: int(1), condition: '<=', name: 'y' }, { start: int(-1), end: int(1), condition: '<=', name: 'x' }, ({ x, y }: any) => {
					const value = float(textureLoad(depth, at.add(ivec2(x, y)).clamp(ivec2(0), ivec2(width - 1, height - 1)))).toVar();
					farthest.assign(max(farthest, this._reversed.equal(uint(1)).select(value.oneMinus(), value)));
				});
				pyramid.element(instanceIndex).assign(farthest);
			})().compute(width * height)
		);
		for (let i = 1; i < this._levels.length; i++) {
			const [source, target] = [this._levels[i - 1], this._levels[i]];
			this._kernels.push(
				Fn(() => {
					const x = instanceIndex.mod(uint(target.y)).mul(2).toVar();
					const y = instanceIndex.div(uint(target.y)).mul(2).toVar();
					const read = (dx: number, dy: number) => pyramid.element(y.add(dy).min(uint(source.z - 1)).mul(uint(source.y)).add(x.add(dx).min(uint(source.y - 1))).add(uint(source.x)));
					pyramid.element(instanceIndex.add(uint(target.x))).assign(max(max(read(0, 0), read(1, 0)), max(read(0, 1), read(1, 1))));
				})().compute(target.y * target.z)
			);
		}
	}

	dispose() {
		for (const batch of [...this._batches.keys()]) this._removeBatch(batch);
		for (const mesh of [...this._occluders.keys()]) this.removeOccluder(mesh);
		for (const kernel of this._kernels) kernel.dispose();
		this._target.depthTexture?.dispose();
		this._target.dispose();
	}
}

function depthMaterial(source: Material): MeshBasicNodeMaterial {
	const material = new MeshBasicNodeMaterial();
	material.colorWrite = false;
	material.side = source.side;
	material.fog = false;
	return material;
}

function isShown(object: any): boolean {
	for (; object; object = object.parent) {
		if (!object.visible) {
			return false;
		}
	}
	return true;
}
