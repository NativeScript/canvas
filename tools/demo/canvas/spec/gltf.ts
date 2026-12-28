import { decompressZstd, MeshoptDecoder, readTextureInfo, TextureEncoding, TextureFormat, transcodeTexture } from '@nativescript/canvas-gltf';
import { KTX2Loader, MeshoptDecoder as ThreeMeshoptDecoder } from '@nativescript/canvas-gltf/three';
import { LinearSRGBColorSpace, Mesh, MeshBasicMaterial, NearestFilter, OrthographicCamera, PlaneGeometry, Scene, SRGBColorSpace, WebGLRenderer, type ColorSpace, type Texture } from 'three';
import { GLTFLoader } from 'three/examples/jsm/loaders/GLTFLoader';
import { suite, test, ok, equal, arrayEqual, throws, rejects, makeCanvas } from './harness';

declare const Worker: any;

// crates/canvas-gltf-napi/__test__/fixtures
const ETC1S =
	'q0tUWCAyMLsNChoKAAAAAAEAAAAgAAAAIAAAAAAAAAAAAAAAAQAAAAYAAAABAAAA4AAAADwAAAAcAQAAJAAAAEABAAAAAAAATgIAAAAAAADQAwAAAAAAAFoAAAAAAAAAAAAAAAAAAACnAwAAAAAAACkAAAAAAAAAAAAAAAAAAACaAwAAAAAAAA0AAAAAAAAAAAAAAAAAAACWAwAAAAAAAAQAAAAAAAAAAAAAAAAAAACSAwAAAAAAAAQAAAAAAAAAAAAAAAAAAACOAwAAAAAAAAQAAAAAAAAAAAAAAAAAAAA8AAAAAAAAAAIAOACjAQIAAwMAAAgIAAAAAAAAAAA/AAAAAAAAAAAA/////0AAPw8AAAAAAAAAAP////8fAAAAS1RYd3JpdGVyAEJhc2lzIFVuaXZlcnNhbCAyLjUwAABnAD4A1QAAAJcAAABWAAAAAAAAAAAAAAAAAAAAKQAAACkAAAAxAAAAAAAAAAAAAAASAAAAEgAAABcAAAAAAAAAAAAAAAYAAAAGAAAABwAAAAAAAAAAAAAAAgAAAAIAAAACAAAAAAAAAAAAAAACAAAAAgAAAAIAAAAAAAAAAAAAAAIAAAACAAAAAgAAACBAJABCEISi4PpVsA40E5ctXgkCRAAQBEIgCI7rgRZEXyHxMCIIEAdgAAKCIDiWYp4oRCd7gQBMABAAQBiGYdlBy+sxFRWJRKLg/rHvh6IikUgU9ONj+SsqEolEQUERx1sXOFBtKlRo/zWPikQiUVDQEkVFG4lEQUErKBokEomCglZQNJu8vX+/tNb++T2JgsJSVTfnbKZ0W2vZ972qWlVJUhJJJJFEkiWRZGu9zrPb1r7+OFX1d12fPd9j9znGF3V076sZILeuRr01EwzAxDmOTjPBAIgH5ghIA1EQANA3+2e1WXAQtQrYeIANaP+jbYoNbCGIncfwOiksvIMGcp8A+Pv7/8BdajVGF+7H8HEV4fPaM0nRK0VLfYPGC5mTGfO2V+CPSsNBs8aQ6NghSXIkLUglmaEIOgT+MUrjWyIkTJCKjm62PM3NpasMlbuF/V7csH3cnKPq++jhdnldQ0TifZkOp7UNX+vxFysBwUQAAAAAQBiGFnpo+xkwZ0ANCgMADN/n61xZTCa/xaJkUBZipa/D+we8tRWEgSCKHxCVIIqN2GrlJ4CPM4cpJt1OriDZxPvYCSBCgAAAAACEPAAEAG4/rgPOAJ4dXnueYx7v7dNWBI650d90cwfur1HZhMWsrEXuXWd+YacMCQAuublRr58xG9nadvTfrKVOLceta4/dEE6bqlAh+2qHmJSuqqqqqmpX/HiWxqRkVV2qqsL7llCyVEwO7O0FCAABThNVa+laCCKXvX2pOedM4zwD5UiYVjlBAVBBcRKAIAGYJIgEwGUKIgGYv3JSEgraBw==';
const UASTC =
	'q0tUWCAyMLsNChoKAAAAAAEAAAAgAAAAEAAAAAAAAAAAAAAAAQAAAAYAAAACAAAA4AAAACwAAAAMAQAAJAAAAAAAAAAAAAAAAAAAAAAAAAAtAgAAAAAAAHABAAAAAAAAAAIAAAAAAACkAQAAAAAAAIkAAAAAAAAAgAAAAAAAAAB7AQAAAAAAACkAAAAAAAAAIAAAAAAAAABiAQAAAAAAABkAAAAAAAAAEAAAAAAAAABJAQAAAAAAABkAAAAAAAAAEAAAAAAAAAAwAQAAAAAAABkAAAAAAAAAEAAAAAAAAAAsAAAAAAAAAAIAKACmAQEAAwMAABAAAAAAAAAAAAB/AwAAAAAAAAAA/////x8AAABLVFh3cml0ZXIAQmFzaXMgVW5pdmVyc2FsIDIuNTAAACi1L/0gEIEAAHcSUlJPU0oBAAAAAAAAAAAotS/9IBCBAAB/g28UGywkpKTkF2VFRUUFKLUv/SAQgQAATya/5orNMimLVTNt4XBwcCi1L/0gIAEBAAgSwcewSP2T3xXVFeYm9zfvoL4EMoMRTbuDEZG3KtV/KLUv/SCAAQQAiOkomBGxWBBJZszuZkQiAFhS0dgoC1sYF6oAmKoiuzOPgoLScKsWLnFn5g2hoFBQSLFQeVQJW/QmqgCIqiK7MyiRsFwS/VigAogRmaoiuzOPkivS6LoXLscyYev29VBQj5IL0nC7F3RPM2FR9/VQUI8AK9L4uxfY1zNhlff1UFAotS/9YAABNQsAVBI4OGlAgoABgBAiVHaZuu3/ODjJioiB3YkRIlV2qZCo4JmCARASIlQYkMhqqoPdoZm67f44kKhgeIMBqBM4iQp2gt3xEyFUZpi67f4YkGjAZIEBfN3+GLiIilSA3fUSIVR2OJCIioCg34kRqOCJoQMQ/xiwyEqZot+hEjJgqKMDGDjJCnqj3wiQaMB0ogMIkIjKZqHfdRIIuGhAVqAD7BEIsAgjgfgCGAKAwKyR+d6hQshR2WLqc/sIsOiimvoCKBMIsAgtq/ve8RMy/wiQ6MJ4+wJ8yMx2+t6wqEJm+QJ2yAxW+N5dgICqgeTcgWAAk+UAKEMYgIBqoubc+WCAsecAfAiQyMp659x1ErBoQHbmAIgKZuXcdrBoYFTkANQAIVRmmLrd/h8oEEPTHRBINFbmARQEPSdlgCfLygfx+ZTBvkZ3lvn0PRQxWMaw/OQk5Sx3XFgz/5PRvsv4I6va8GNuUROOEw==';
const HDR =
	'q0tUWCAyMLsNChoK0MubOwEAAAAoAAAAKAAAAAAAAAAAAAAAAQAAAAYAAAACAAAA4AAAACwAAAAMAQAAcAAAAAAAAAAAAAAAAAAAAAAAAACwAwAAAAAAAIUBAAAAAAAAQAYAAAAAAACDAgAAAAAAAC0BAAAAAAAAkAEAAAAAAAD3AQAAAAAAAIwAAAAAAAAAkAAAAAAAAACuAQAAAAAAAEkAAAAAAAAAQAAAAAAAAACVAQAAAAAAABkAAAAAAAAAEAAAAAAAAAB8AQAAAAAAABkAAAAAAAAAEAAAAAAAAAAsAAAAAAAAAAIAKACnAQEAAwMAAAAAAAAAAAAAAAB/gAAAAAAAAAAAAACAPx8AAABLVFh3cml0ZXIAQmFzaXMgVW5pdmVyc2FsIDEuNjAAACMAAABMRFJVcGNvbnZlcnNpb25NdWx0aXBsaWVyADEuMDAwMDAwAAAeAAAATERSVXBjb252ZXJzaW9uU1JHQlRvTGluZWFyADEAAAAotS/9IBCBAAD8/////////3U4ZTYvMAA8KLUv/SAQgQAAQmI7xPJaQkoAkACQAJAz8yi1L/0gQAECAEJitzp3FAIGB/ciEyNgQlZCYvFx6Pb9E0REu7t3d3d3UWLDBRRmAmhAuVysV5/Lxfz/////////2zf0NAAAADwotS/9IJAdBABkB1Fi4ebW4EBvge/PXKYiKV9CYjNNespETzLicu5SXlAg1OAWa4FEKBKMCCWiUWKdmRAvFH6AHp8g2jm0/kJiGwQFREIpdV7uACDiVe5RYuHk1N4GaYFEIhKJCCUiUWLf4tTYAFkBiUQkEpFQiPz/2zf0NAAAADwDALgBmZl4MAJFBii1L/1gkAAdCQC0DlFi4ejW5gJvARKBQCgqAABCYvF16Pq/TjOL3YPYiIiI1OYMeYFUIxlNaiQiAIFAgCIBaDq9MIi7iIOIswIBACgqEAgOOI2IiI2Ng4M6/U4404iI2IM42EJicfRsOr0v3TsAANAzDQNzgQQpEokkJSjU5gpzgUSC2KFgMCjoOr8RiIiHh3ePh4e7D4iIONM4iNjToEAgIBAIEHGBRCJCjEgkInq/D4ODO4ODg42NAHuBVqNSaWayMmj6vQ3YVViNWFiIiDgzODg43diN/P/bN/Q0AAAAPFFi4eTU4ABpgUQiEolIMCgiBISChCIXINCCCeq6ARMIHkrs2DHBXB/s6BMpPaBxvC8aepQRNxqTRGo4z88xaXLaLREexC0zlTCC8QQotS/9YEAF3QsAwgolLJApaQzQ18L2z8NbmJkJ8kR7WWTXY0X8ciKa6rBkbUL2grDttgnxWyC5tkwBL8Au7qwAM3CERMNzdYrjO/mM4isHOP+IJAh+wuJeFsEKWoZvrRUikqaGwz+aUJMsV3s0SFPjwULh4AlHBSTZL8PXznF8ilt3Xa2NWvWBVmz3ZtJ0fInwF1wYTBkYCVvhO+KIUDAsBHCgsBRtU1jWgAIJqqpsAx1QRhsPaYcVanCOcJklcycw5E+3cyHfP8qFqXYjN4bhIBED8kAZdI/LzcJ09vB9ePbGoZiiVccGOOvQCWCOk8toM3QRWvORnyo6GK03GtudOcbJIYKZJ/s04CO046RxPqJtnoKJD+NlZxiMZxk5iWkc6dAfRmI2czDSBdV8qGSE1uEjp/OTPYcYqOyIhM7IBu8mq8HALPWg65lRREeOtYMQ7OHB0TifvtWU0AzD2L0hi0h2SmyknBxgSg4UaFoe62iW840KjdEP4GBS2kHx0qyXscKlZA==';
const POSITION = 'oerqqgD///8AAP8AAAAAAAAAAAAAAACAvwAAgL8AAAAAAAAA';
const UV = 'ofrqAAD/AAB/fn8AAH8AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAEB';
const INDEX = '4fAQAHaHVmd4qYZliWiYAWkAAA==';

const QUAD = [-1, -1, 0, 1, -1, 0, -1, 1, 0, 1, 1, 0];
const QUAD_INDEX = [0, 1, 2, 2, 1, 3];

function bytes(text: string): Uint8Array {
	const binary = atob(text);
	const out = new Uint8Array(binary.length);
	for (let i = 0; i < out.length; i++) {
		out[i] = binary.charCodeAt(i);
	}
	return out;
}

async function hash(data: string, format: TextureFormat): Promise<number> {
	const { images } = await transcodeTexture(bytes(data), format);
	let h = 2166136261;
	for (const levels of images) {
		for (const level of levels) {
			for (let i = 0; i < level.data.length; i++) {
				h = Math.imul(h ^ level.data[i], 16777619) >>> 0;
			}
		}
	}
	return h;
}

function makeRenderer(width: number, height: number): WebGLRenderer {
	const canvas = makeCanvas(width, height);
	const renderer = new WebGLRenderer({ canvas: canvas as any, preserveDrawingBuffer: true });
	renderer.setSize(width, height, false);
	return renderer;
}

function draw(renderer: WebGLRenderer, scene: Scene): Uint8Array {
	const camera = new OrthographicCamera(-1, 1, 1, -1, 0, 2);
	camera.position.z = 1;
	renderer.render(scene, camera);
	const gl = renderer.getContext();
	const { drawingBufferWidth: width, drawingBufferHeight: height } = gl;
	const out = new Uint8Array(width * height * 4);
	gl.readPixels(0, 0, width, height, gl.RGBA, gl.UNSIGNED_BYTE, out);
	equal(gl.getError(), 0, 'gl error');
	return out;
}

/** The mean difference per color channel. */
function difference(drawn: Uint8Array, texels: Uint8Array): number {
	equal(drawn.length, texels.length, 'drawn size');
	let sum = 0;
	for (let i = 0; i < texels.length; i++) {
		if (i % 4 < 3) {
			sum += Math.abs(drawn[i] - texels[i]);
		}
	}
	return sum / (texels.length * 0.75);
}

function nearest(texture: Texture, colorSpace: ColorSpace) {
	texture.colorSpace = colorSpace;
	texture.magFilter = NearestFilter;
	texture.minFilter = NearestFilter;
	texture.needsUpdate = true;
}

function parseTexture(loader: KTX2Loader, data: string): Promise<any> {
	return new Promise((resolve, reject) => (loader as any).parse(bytes(data).buffer, resolve, reject));
}

function glb(): ArrayBuffer {
	const parts = [POSITION, UV, INDEX, UASTC].map(bytes);
	const offsets: number[] = [];
	let size = 0;
	for (const part of parts) {
		offsets.push(size);
		size += Math.ceil(part.length / 4) * 4;
	}
	const compressed = (at: number, byteStride: number, count: number, mode: string) => ({ EXT_meshopt_compression: { buffer: 0, byteOffset: offsets[at], byteLength: parts[at].length, byteStride, count, mode } });
	const json = {
		asset: { version: '2.0' },
		extensionsUsed: ['EXT_meshopt_compression', 'KHR_texture_basisu', 'KHR_materials_unlit'],
		extensionsRequired: ['EXT_meshopt_compression', 'KHR_texture_basisu'],
		scene: 0,
		scenes: [{ nodes: [0] }],
		nodes: [{ mesh: 0 }],
		meshes: [{ primitives: [{ attributes: { POSITION: 0, TEXCOORD_0: 1 }, indices: 2, material: 0 }] }],
		materials: [{ pbrMetallicRoughness: { baseColorTexture: { index: 0 } }, extensions: { KHR_materials_unlit: {} } }],
		samplers: [{ magFilter: 9728, minFilter: 9728 }],
		textures: [{ sampler: 0, extensions: { KHR_texture_basisu: { source: 0 } } }],
		images: [{ bufferView: 3, mimeType: 'image/ktx2' }],
		accessors: [
			{ bufferView: 0, componentType: 5126, count: 4, type: 'VEC3', min: [-1, -1, 0], max: [1, 1, 0] },
			{ bufferView: 1, componentType: 5126, count: 4, type: 'VEC2' },
			{ bufferView: 2, componentType: 5123, count: 6, type: 'SCALAR' },
		],
		bufferViews: [
			{ buffer: 1, byteLength: 48, byteStride: 12, extensions: compressed(0, 12, 4, 'ATTRIBUTES') },
			{ buffer: 1, byteOffset: 48, byteLength: 32, byteStride: 8, extensions: compressed(1, 8, 4, 'ATTRIBUTES') },
			{ buffer: 1, byteOffset: 80, byteLength: 12, extensions: compressed(2, 2, 6, 'TRIANGLES') },
			{ buffer: 0, byteOffset: offsets[3], byteLength: parts[3].length },
		],
		buffers: [{ byteLength: size }, { byteLength: 92, extensions: { EXT_meshopt_compression: { fallback: true } } }],
	};
	let text = JSON.stringify(json);
	while (text.length % 4) text += ' ';
	const out = new ArrayBuffer(12 + 8 + text.length + 8 + size);
	const view = new DataView(out);
	[0x46546c67, 2, out.byteLength, text.length, 0x4e4f534a].forEach((v, i) => view.setUint32(i * 4, v, true));
	const all = new Uint8Array(out);
	for (let i = 0; i < text.length; i++) all[20 + i] = text.charCodeAt(i);
	view.setUint32(20 + text.length, size, true);
	view.setUint32(24 + text.length, 0x004e4942, true);
	parts.forEach((part, i) => all.set(part, 28 + text.length + offsets[i]));
	return out;
}

export function registerGltfSpec() {
	suite('gltf.decoders', () => {
		test('reads what a texture file holds', () => {
			const etc1s = readTextureInfo(bytes(ETC1S))!;
			equal(etc1s.encoding, TextureEncoding.ETC1S, 'encoding');
			equal(etc1s.hasAlpha, true, 'alpha');
			ok(etc1s.levels > 1, 'mipmaps');
			equal(readTextureInfo(bytes(HDR))!.hdr, true, 'hdr');
			equal(readTextureInfo(new Uint8Array(64)), null, 'not a texture');
		});

		// Expected hashes come from the wasm build of the same version.
		for (const [name, data, format, expected] of [
			['ETC1S to RGBA', ETC1S, TextureFormat.RGBA32, 4207423021],
			['ETC1S to ETC2', ETC1S, TextureFormat.ETC2_RGBA, 2702236749],
			['UASTC to RGBA', UASTC, TextureFormat.RGBA32, 3224070269],
			['UASTC to ASTC', UASTC, TextureFormat.ASTC_4x4_RGBA, 3732060494],
			['UASTC to BC7', UASTC, TextureFormat.BC7_RGBA, 2170104873],
			['HDR to half floats', HDR, TextureFormat.RGBA_HALF, 2684178970],
			['HDR to BC6H', HDR, TextureFormat.BC6H, 840972288],
		] as const) {
			test(`transcodes ${name}`, async () => equal(await hash(data, format), expected, 'hash'));
		}

		test('transcodes many at once', async () => {
			const results = await Promise.all(Array.from({ length: 16 }, () => hash(UASTC, TextureFormat.RGBA32)));
			ok(
				results.every((result) => result === 3224070269),
				'hashes',
			);
		});

		test('decodes meshopt buffers', async () => {
			await MeshoptDecoder.ready;
			equal(MeshoptDecoder.supported, true, 'supported');
			const position = new Float32Array(12);
			MeshoptDecoder.decodeVertexBuffer(new Uint8Array(position.buffer), 4, 12, bytes(POSITION));
			arrayEqual(position, QUAD, 'position');
			const index = new Uint16Array(6);
			MeshoptDecoder.decodeIndexBuffer(new Uint8Array(index.buffer), 6, 2, bytes(INDEX));
			arrayEqual(index, QUAD_INDEX, 'index');
			const later = await MeshoptDecoder.decodeGltfBufferAsync(4, 12, bytes(POSITION), 'ATTRIBUTES');
			arrayEqual(new Float32Array(later.buffer, later.byteOffset, 12), QUAD, 'async position');
		});

		test('decompresses zstd', () => {
			const frame = new Uint8Array([0x28, 0xb5, 0x2f, 0xfd, 0x20, 0x03, 0x19, 0x00, 0x00, 1, 2, 3]);
			arrayEqual(decompressZstd(frame, 3), [1, 2, 3], 'content');
		});

		test('damaged data is an error', async () => {
			const cut = bytes(UASTC).slice(0, 200);
			await rejects(transcodeTexture(cut, TextureFormat.RGBA32), 'texture');
			throws(() => MeshoptDecoder.decodeVertexBuffer(new Uint8Array(48), 4, 12, bytes(POSITION).slice(0, 10)), 'Malformed');
			throws(() => decompressZstd(new Uint8Array(8), 3), 'Invalid');
		});

		test('works in a worker', async () => {
			const worker = new Worker('./gltf.worker.ts');
			try {
				const result = await new Promise<any>((resolve, reject) => {
					worker.onmessage = (event: any) => resolve(event.data);
					worker.onerror = (error: any) => reject(new Error(error?.message ?? String(error)));
					worker.postMessage({ texture: UASTC, index: INDEX });
				});
				const { images } = await transcodeTexture(bytes(UASTC), TextureFormat.RGBA32);
				equal(result.size, images[0][0].data.length, 'size');
				arrayEqual(result.texels, images[0][0].data.slice(0, 64), 'texels');
				arrayEqual(result.index, QUAD_INDEX, 'index');
			} finally {
				worker.terminate();
			}
		});
	});

	suite('gltf.three', () => {
		test('KTX2Loader textures draw', async () => {
			for (const [name, data] of Object.entries({ ETC1S, UASTC })) {
				const { images, width, height } = await transcodeTexture(bytes(data), TextureFormat.RGBA32);
				const renderer = makeRenderer(width, height);
				const loader = new KTX2Loader().detectSupport(renderer);
				const texture = await parseTexture(loader, data);
				equal(texture.isCompressedTexture, true, `${name} compressed`);
				nearest(texture, SRGBColorSpace);
				const scene = new Scene();
				scene.add(new Mesh(new PlaneGeometry(2, 2), new MeshBasicMaterial({ map: texture })));
				const drawn = draw(renderer, scene);
				const texels = images[0][0].data;
				// A plane's first texture row is at the bottom, where readPixels starts.
				const diff = difference(drawn, texels);
				ok(diff < 6, `${name} drawn as format ${texture.format} is ${diff} off`);
				texture.dispose();
				loader.dispose();
				renderer.dispose();
			}
		});

		test('HDR textures draw', async () => {
			const { width, height } = readTextureInfo(bytes(HDR))!;
			const renderer = makeRenderer(width, height);
			const loader = new KTX2Loader().detectSupport(renderer);
			const texture = await parseTexture(loader, HDR);
			equal(texture.image.width, width, 'width');
			equal(texture.image.height, height, 'height');
			nearest(texture, LinearSRGBColorSpace);
			const scene = new Scene();
			scene.add(new Mesh(new PlaneGeometry(2, 2), new MeshBasicMaterial({ map: texture })));
			const drawn = draw(renderer, scene);
			ok(new Set(drawn).size > 8, 'has an image');
			loader.dispose();
			renderer.dispose();
		});

		test('GLTFLoader reads meshopt geometry and a KTX2 texture', async () => {
			const { images, width, height } = await transcodeTexture(bytes(UASTC), TextureFormat.RGBA32);
			const renderer = makeRenderer(width, height);
			const ktx2 = new KTX2Loader().detectSupport(renderer);
			const loader = new GLTFLoader();
			loader.setKTX2Loader(ktx2 as any);
			loader.setMeshoptDecoder(ThreeMeshoptDecoder as any);
			const gltf: any = await new Promise((resolve, reject) => loader.parse(glb(), '', resolve, reject));
			const mesh = gltf.scene.children[0];
			arrayEqual(mesh.geometry.index.array, QUAD_INDEX, 'index');
			arrayEqual(mesh.geometry.attributes.position.array, QUAD, 'position');
			equal(mesh.material.map?.isCompressedTexture, true, 'compressed texture');
			const scene = new Scene();
			scene.add(gltf.scene);
			const diff = difference(draw(renderer, scene), images[0][0].data);
			ok(diff < 6, `drawn image is ${diff} off`);
			ktx2.dispose();
			renderer.dispose();
		});
	});
}
