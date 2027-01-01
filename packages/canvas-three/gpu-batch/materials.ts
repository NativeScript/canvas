import { Box2, CompressedArrayTexture, RED_GREEN_RGTC2_Format, RG11_EAC_Format, RGFormat, RenderTarget, StorageBufferAttribute, Vector2, Vector3 } from 'three/webgpu';
import type { Texture } from 'three/webgpu';
import * as TSL from 'three/tsl';

// The typings of TSL can't follow nodes through storage structs and dynamic indices.
const { float, normalMap, storage, texture, uint, varying, vec2, vec4 } = TSL as any;

const MAPS = ['map', 'normalMap', 'roughnessMap', 'metalnessMap', 'emissiveMap', 'aoMap', 'alphaMap'];
/** vec4s per material: colour and roughness, emissive and metalness, normal scale and ao, layers of the maps. */
const STRIDE = 5;
/** The most layers of a texture array in WebGPU, without asking for more. */
export const MAX_LAYERS = 256;

/** What materials in a batch may differ in. */
const VALUES = new Set(['color', 'roughness', 'metalness', 'emissive', 'emissiveIntensity', 'normalScale', 'aoMapIntensity']);
const UNIQUE = new Set(['uuid', 'id', 'name', 'version', 'userData', '_listeners']);

/** Everything of a material that has to be the same for a batch to draw it with others. */
export function sharedProperties(material: any): [string, unknown][] {
	const properties: [string, unknown][] = [['type', material.type]];
	if (!material.color) {
		properties.push(['uuid', material.uuid]);
	}
	for (const name of Object.keys(material)) {
		const value = material[name];
		if (UNIQUE.has(name) || VALUES.has(name) || value === undefined) {
			continue;
		}
		if (value?.isTexture) {
			properties.push([name, MAPS.includes(name) ? layerKey(value) : value.uuid]);
		} else {
			properties.push([name, value?.isNode ? value.uuid : value]);
		}
	}
	return properties;
}

/** Whether two materials look the same. */
export function isSameMaterial(a: any, b: any): boolean {
	const all = (material: any) =>
		JSON.stringify(
			Object.keys(material)
				.filter((name) => !UNIQUE.has(name))
				.map((name) => [name, material[name]?.isTexture || material[name]?.isNode ? material[name].uuid : material[name]])
		);
	return a === b || all(a) === all(b);
}

/** Textures with the same key fit in one texture array. */
function layerKey(source: any): unknown {
	const { image } = source;
	const compressed = source.isCompressedTexture === true;
	if (!image?.width || source.isVideoTexture || source.isCanvasTexture || source.isFramebufferTexture || source.isRenderTargetTexture || source.isArrayTexture || source.isCubeTexture || (!compressed && source.mipmaps?.length > 0)) {
		return source.uuid;
	}
	if (source.matrixAutoUpdate) {
		source.updateMatrix();
	}
	const { format, type, colorSpace, wrapS, wrapT, magFilter, minFilter, anisotropy, channel, generateMipmaps, matrix } = source;
	return [image.width, image.height, compressed ? source.mipmaps.length : -1, format, type, colorSpace, wrapS, wrapT, magFilter, minFilter, anisotropy, channel, generateMipmaps, ...matrix.elements];
}

/** The textures of a material that would become layers. */
export function layeredTextures(material: any): [string, string][] {
	return MAPS.filter((name) => material[name]?.isTexture).map((name) => [name, material[name].uuid]);
}

/** The materials of a batch: a table of their values, and a texture array for each map they differ in. */
export class BatchMaterials {
	private _table: StorageBufferAttribute;
	private _arrays: { dispose(): void }[] = [];
	private _layers: { name: string; texture: Texture }[] = [];

	constructor(readonly materials: readonly any[]) {
		const [first, ...others] = materials.map((material) => new Map(sharedProperties(material)));
		for (const other of others) {
			for (const name of new Set([...first.keys(), ...other.keys()])) {
				if (JSON.stringify(first.get(name)) !== JSON.stringify(other.get(name))) {
					throw new Error(`GPUBatch: materials of a batch can't differ in '${name}'`);
				}
			}
		}
		this._table = new StorageBufferAttribute(new Float32Array(materials.length * STRIDE * 4), 4);
		this.update();
	}

	/** Uploads the values that changed. */
	update() {
		const table = this._table.array as Float32Array;
		let changed = false;
		const put = (at: number, value: number) => {
			value = Math.fround(value);
			if (table[at] !== value) {
				table[at] = value;
				changed = true;
			}
		};
		for (let i = 0, at = 0; i < this.materials.length; i++, at += STRIDE * 4) {
			const { color, emissive, emissiveIntensity = 1, roughness = 1, metalness = 0, normalScale, aoMapIntensity = 1 } = this.materials[i];
			put(at, color ? color.r : 1);
			put(at + 1, color ? color.g : 1);
			put(at + 2, color ? color.b : 1);
			put(at + 3, roughness);
			if (emissive) {
				put(at + 4, emissive.r * emissiveIntensity);
				put(at + 5, emissive.g * emissiveIntensity);
				put(at + 6, emissive.b * emissiveIntensity);
			}
			put(at + 7, metalness);
			if (normalScale) {
				put(at + 8, normalScale.x);
				put(at + 9, normalScale.y);
			}
			put(at + 10, aoMapIntensity);
		}
		if (changed) {
			this._table.needsUpdate = true;
		}
	}

	/** Makes `material`, a copy of the first one, read the values of the material number `index`. */
	apply(renderer: any, material: any, index: any) {
		this._createLayers(renderer);
		const row = varying(index.toUint().mul(STRIDE)).setInterpolation('flat');
		const table = storage(this._table, 'vec4', this._table.count).toReadOnly();
		const [surface, glow, scales] = [0, 1, 2].map((column) => table.element(row.add(uint(column))));
		const sample = (name: string) => {
			if (!material[name]) {
				return null;
			}
			const at = this._layers.findIndex((map) => map.name === name);
			if (at === -1) {
				return texture(material[name]);
			}
			const layer = table.element(row.add(uint(3 + (at >> 2)))).element(at & 3);
			return texture(this._layers[at].texture).depth(layer.add(0.5).toInt());
		};
		const times = (value: any, name: string, channel: string) => (material[name] ? value.mul(sample(name)[channel]) : value);

		if (!material.colorNode) {
			const map = sample('map');
			material.colorNode = map ? vec4(surface.rgb.mul(map.rgb), map.a) : vec4(surface.rgb, 1);
		} else {
			material.colorNode = vec4(vec4(material.colorNode).rgb.mul(surface.rgb), vec4(material.colorNode).a);
		}
		if (material.roughness !== undefined) {
			material.roughnessNode ??= times(surface.w, 'roughnessMap', 'g');
			material.metalnessNode ??= times(glow.w, 'metalnessMap', 'b');
		}
		if (material.emissive) {
			material.emissiveNode ??= times(glow.rgb, 'emissiveMap', 'rgb');
		}
		if (material.normalMap && !material.normalNode) {
			const { format } = material.normalMap;
			const node = normalMap(sample('normalMap'), vec2(scales.xy));
			node.normalMapType = material.normalMapType;
			if (format === RGFormat || format === RED_GREEN_RGTC2_Format || format === RG11_EAC_Format) {
				node.unpackNormalMode = 'rg';
			}
			material.normalNode = node;
		}
		if (material.aoMap) {
			material.aoNode ??= sample('aoMap').r.sub(1).mul(scales.z).add(1);
		}
		if (material.alphaMap) {
			material.opacityNode ??= float(material.opacity).mul(sample('alphaMap').r);
		}
		for (const { name } of this._layers) {
			material[name] = null;
		}
	}

	private _createLayers(renderer: any) {
		const table = this._table.array as Float32Array;
		const made = new Map<string, Texture>();
		for (const name of MAPS) {
			const textures: any[] = this.materials.map((material) => material[name]);
			const unique = [...new Set(textures)];
			if (unique.length < 2) {
				continue;
			}
			if (unique.length > MAX_LAYERS) {
				throw new RangeError(`GPUBatch: more than ${MAX_LAYERS} different textures for '${name}'`);
			}
			const key = unique.map((source) => source.uuid).join();
			let array = made.get(key);
			if (!array) {
				made.set(key, (array = this._createArray(renderer, unique)));
			}
			const at = this._layers.length;
			this._layers.push({ name, texture: array });
			const layers = new Map(unique.map((source, layer) => [source, layer]));
			textures.forEach((source, i) => (table[i * STRIDE * 4 + 12 + at] = layers.get(source)!));
		}
		this._table.needsUpdate = true;
	}

	private _createArray(renderer: any, sources: any[]): Texture {
		const [first] = sources;
		const { width, height } = first.image;
		let array: any;
		if (first.isCompressedTexture) {
			const mipmaps = first.mipmaps.map((mipmap: any, level: number) => {
				const size = mipmap.data.byteLength;
				const data = new Uint8Array(size * sources.length);
				sources.forEach((source, layer) => {
					const from = source.mipmaps[level].data;
					data.set(new Uint8Array(from.buffer, from.byteOffset, size), size * layer);
				});
				return { data, width: mipmap.width, height: mipmap.height };
			});
			array = new CompressedArrayTexture(mipmaps, width, height, sources.length, first.format, first.type);
			this._copySettings(array, first);
			array.needsUpdate = true;
			this._arrays.push(array);
			return array;
		}
		const target = new RenderTarget(width, height, { depth: sources.length, depthBuffer: false, format: first.format, type: first.type, colorSpace: first.colorSpace, generateMipmaps: first.generateMipmaps });
		array = target.texture;
		this._copySettings(array, first);
		renderer.initRenderTarget(target);
		const region = new Box2(new Vector2(), new Vector2(width, height));
		sources.forEach((source, layer) => {
			const loaded = renderer.backend.has(source);
			// Once, after the last layer: it makes those of every layer.
			array.generateMipmaps = first.generateMipmaps && layer === sources.length - 1;
			renderer.copyTextureToTexture(source, array, region, new Vector3(0, 0, layer));
			if (!loaded) {
				source.dispose();
			}
		});
		array.generateMipmaps = first.generateMipmaps;
		this._arrays.push(target);
		return array;
	}

	private _copySettings(array: any, source: any) {
		for (const name of ['colorSpace', 'wrapS', 'wrapT', 'magFilter', 'minFilter', 'anisotropy', 'channel', 'rotation', 'matrixAutoUpdate', 'generateMipmaps']) {
			array[name] = source[name];
		}
		for (const name of ['offset', 'repeat', 'center', 'matrix']) {
			array[name].copy(source[name]);
		}
	}

	dispose() {
		this._arrays.forEach((array) => array.dispose());
	}
}
