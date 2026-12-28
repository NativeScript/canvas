import assert from 'node:assert/strict';
import { test } from 'node:test';
import zlib from 'node:zlib';
import { importFile, load, optionalPath, read, wasmBasis } from './setup.mjs';

const basis = await wasmBasis();
const FILES = ['etc1s-alpha-mips.ktx2', 'etc1s-cube.ktx2', 'etc1s-array.ktx2', 'uastc-alpha-zstd.ktx2', 'uastc-npot.ktx2', '2d_etc1s.ktx2', '2d_uastc.ktx2', '2d_uastc_hdr4x4.ktx2'];
// three's transcoder is older, and picks other BC7 endpoints for some ETC1S blocks.
const isBC7ofETC1S = (name, isBC7) => isBC7 && name.includes('etc1s');
const bytes = (view) => Buffer.from(view.buffer, view.byteOffset, view.byteLength);

/** Runs an engine's own worker function against the wasm transcoder. */
function runWorker(source, scope) {
	const sent = [];
	const self = { postMessage: (message) => sent.push(message), addEventListener: (_type, listener) => (self.onmessage = listener), ...scope };
	new Function('self', ...Object.keys(scope), `(${source})()`)(self, ...Object.values(scope));
	return async (message) => {
		sent.length = 0;
		self.onmessage({ data: message });
		for (let i = 0; i < 100 && !sent.length; i++) {
			await new Promise((resolve) => setImmediate(resolve));
		}
		return sent[0];
	};
}

const three = optionalPath('three/examples/jsm/loaders/KTX2Loader.js');

test('three: textures match its own worker', { skip: !three || !basis }, async () => {
	const { KTX2Loader } = await load('three.ts');
	const { EngineFormat, EngineType, TranscoderFormat, BasisFormat } = KTX2Loader;
	const configs = [{}, { astcSupported: true, etc2Supported: true, etc1Supported: true }, { etc2Supported: true }, { etc1Supported: true }, { bptcSupported: true, dxtSupported: true }, { dxtSupported: true }, { pvrtcSupported: true }];
	const warn = console.warn;
	console.warn = () => {};
	for (const config of configs) {
		const worker = runWorker(KTX2Loader.BasisWorker.toString(), {
			_EngineFormat: EngineFormat,
			_EngineType: EngineType,
			_TranscoderFormat: TranscoderFormat,
			_BasisFormat: BasisFormat,
			BASIS: (module) => {
				Object.assign(module, basis, { initializeBasis() {}, KTX2File: basis.KTX2File });
				module.onRuntimeInitialized();
			},
		});
		worker({ type: 'init', config });
		const loader = new KTX2Loader();
		loader.workerConfig = config;
		for (const name of FILES) {
			const label = `${name} ${Object.keys(config)}`;
			const { data, error } = await worker({ type: 'transcode', id: 1, buffer: read(name).buffer });
			assert.ok(data, `${label} ${error}`);
			const texture = await new Promise((resolve, reject) => loader.parse(read(name).buffer, resolve, reject));
			assert.deepEqual([texture.format, texture.type, texture.colorSpace !== undefined], [data.format, data.type, true], label);
			const faces = texture.isCubeTexture ? texture.image : [texture];
			assert.equal(faces.length, data.faces.length, label);
			faces.forEach(({ mipmaps }, face) => {
				assert.deepEqual(
					mipmaps.map(({ width, height }) => [width, height]),
					data.faces[face].mipmaps.map(({ width, height }) => [width, height]),
					label,
				);
				mipmaps.forEach((mipmap, level) => {
					const expected = data.faces[face].mipmaps[level].data;
					assert.equal(mipmap.data.constructor, expected.constructor);
					assert.ok(isBC7ofETC1S(name, texture.format === EngineFormat.RGBA_BPTC_Format) || bytes(mipmap.data).equals(bytes(expected)), `${label} level ${level}`);
				});
			});
		}
		loader.dispose();
	}
	console.warn = warn;
});

/** Zstandard compresses each level of a KTX2 file. */
function supercompress(file) {
	const view = new DataView(file.buffer);
	const levels = view.getUint32(40, true);
	const parts = [];
	let offset = file.length;
	const head = file.slice();
	const out = new DataView(head.buffer);
	out.setUint32(44, 2, true);
	for (let i = 0; i < levels; i++) {
		const entry = 80 + i * 24;
		const [from, length] = [view.getUint32(entry, true), view.getUint32(entry + 8, true)];
		const packed = zlib.zstdCompressSync(file.subarray(from, from + length));
		out.setUint32(entry, offset, true);
		out.setUint32(entry + 8, packed.length, true);
		parts.push(packed);
		offset += packed.length;
	}
	return new Uint8Array(Buffer.concat([head, ...parts]));
}

test('three: Zstandard without WebAssembly, and errors', { skip: !three || !zlib.zstdCompressSync }, async () => {
	const { KTX2Loader } = await load('three.ts');
	const loader = new KTX2Loader();
	loader.workerConfig = {};
	const parse = (data) => new Promise((resolve, reject) => loader.parse(data.buffer, resolve, reject));
	const plain = await parse(read('2d_rgba8.ktx2'));
	const packed = await parse(supercompress(read('2d_rgba8.ktx2')));
	assert.equal(packed.mipmaps.length, plain.mipmaps.length);
	packed.mipmaps.forEach(({ data }, i) => assert.ok(bytes(data).equals(bytes(plain.mipmaps[i].data))));
	const error = console.error;
	console.error = () => {};
	const broken = read('2d_etc1s.ktx2');
	broken.fill(0, 400);
	await assert.rejects(parse(broken));
	console.error = error;
	assert.ok(await parse(read('2d_uastc.ktx2')));
});

test('three: GLTFLoader reads a meshopt compressed model', { skip: !three || !optionalPath('meshoptimizer') }, async () => {
	const { MeshoptDecoder } = await load('three.ts');
	const { GLTFLoader } = await importFile(optionalPath('three/examples/jsm/loaders/GLTFLoader.js'));
	const { MeshoptEncoder } = await importFile(optionalPath('meshoptimizer/encoder') ?? optionalPath('meshoptimizer'));
	await MeshoptEncoder.ready;
	const positions = Float32Array.from({ length: 300 }, (_, i) => Math.fround(i / 7));
	const index = Uint16Array.from({ length: 294 }, (_, i) => Math.floor(i / 3) + (i % 3));
	const a = MeshoptEncoder.encodeVertexBuffer(new Uint8Array(positions.buffer), 100, 12);
	const b = MeshoptEncoder.encodeIndexBuffer(new Uint8Array(index.buffer), 294, 2);
	const padded = Buffer.concat([a, Buffer.alloc((4 - (a.length % 4)) % 4), b]);
	const extension = (byteOffset, byteLength, byteStride, count, mode) => ({ EXT_meshopt_compression: { buffer: 0, byteOffset, byteLength, byteStride, count, mode } });
	const json = {
		asset: { version: '2.0' },
		extensionsUsed: ['EXT_meshopt_compression'],
		extensionsRequired: ['EXT_meshopt_compression'],
		buffers: [{ byteLength: padded.length, uri: `data:application/octet-stream;base64,${padded.toString('base64')}` }],
		bufferViews: [
			{ buffer: 0, byteLength: 1200, extensions: extension(0, a.length, 12, 100, 'ATTRIBUTES') },
			{ buffer: 0, byteLength: 588, extensions: extension(padded.length - b.length, b.length, 2, 294, 'TRIANGLES') },
		],
		accessors: [
			{ bufferView: 0, componentType: 5126, count: 100, type: 'VEC3', min: [0, 0, 0], max: [43, 43, 43] },
			{ bufferView: 1, componentType: 5123, count: 294, type: 'SCALAR' },
		],
		meshes: [{ primitives: [{ attributes: { POSITION: 0 }, indices: 1 }] }],
		nodes: [{ mesh: 0 }],
		scenes: [{ nodes: [0] }],
	};
	globalThis.self ??= globalThis;
	globalThis.ProgressEvent ??= class {};
	const { scene } = await new GLTFLoader().setMeshoptDecoder(MeshoptDecoder).parseAsync(JSON.stringify(json), '');
	const { geometry } = scene.children[0];
	assert.deepEqual(geometry.attributes.position.array, positions);
	assert.equal(geometry.index.count, 294);
});

test('PlayCanvas: textures match its own worker', { skip: !optionalPath('playcanvas') || !basis }, async () => {
	const pc = await importFile(optionalPath('playcanvas'));
	const { basisInitialize } = await load('playcanvas.ts');
	const { basisTranscode } = await importFile(optionalPath('playcanvas').replace(/index\.js$/, 'framework/handlers/basis.js'));
	const { BasisWorker } = await importFile(optionalPath('playcanvas').replace(/index\.js$/, 'framework/handlers/basis-worker.js'));
	const saved = [globalThis.Worker, globalThis.Blob, globalThis.URL, globalThis.WebAssembly, pc.http.get];
	basisInitialize();
	assert.deepEqual([globalThis.Worker, globalThis.Blob, globalThis.URL, globalThis.WebAssembly, pc.http.get], saved);

	const worker = runWorker(BasisWorker.toString(), { BASIS: () => Promise.resolve(basis) });
	worker({ type: 'init', config: { rgbPriority: ['etc2', 'etc1', 'astc', 'dxt', 'pvr', 'atc'], rgbaPriority: ['astc', 'dxt', 'etc2', 'pvr', 'atc'] } });
	const extensions = { astc: 'ASTC', dxt: 'S3TC', etc1: 'ETC1', etc2: 'ETC', pvr: 'PVRTC' };
	const transcode = (device, url, data, options) => new Promise((resolve, reject) => basisTranscode(device, url, data, (error, result) => (error ? reject(error) : resolve(result)), options));
	// PlayCanvas 1 keeps the first device's formats.
	const isV1 = pc.version.startsWith('1.');
	let count = 0;
	for (const formats of isV1 ? [['astc', 'etc2']] : [[], ['astc', 'etc1', 'etc2'], ['etc2'], ['etc1'], ['dxt'], ['pvr']]) {
		for (const webgpu of isV1 ? [false] : [false, true]) {
			for (const name of [...FILES.filter((name) => !name.includes('hdr')), 'etc1s.basis', 'uastc-alpha.basis']) {
				for (const isGGGR of formats[0] === 'pvr' ? [false, true] : [false]) {
					const device = { isWebGPU: webgpu, isWebGL2: !webgpu };
					formats.forEach((format) => (device[`extCompressedTexture${extensions[format]}`] = {}));
					const options = { isGGGR, isKTX2: name.endsWith('ktx2'), isCubemap: name.includes('cube') };
					const label = `${name} ${formats} ${JSON.stringify(options)}`;
					const details = { formats: Object.fromEntries(['astc', 'atc', 'dxt', 'etc1', 'etc2', 'pvr'].map((format) => [format, formats.includes(format)])), webgpu, webgl2: !webgpu, unalignedCompression: false };
					const expected = (await worker({ type: 'transcode', url: label, data: read(name).buffer, options: { ...options, deviceDetails: details } })).data;
					const actual = await transcode(device, label, read(name).buffer, options);
					assert.deepEqual([actual.format, actual.width, actual.height, actual.cubemap, actual.unswizzledGGGR], [expected.format, expected.width, expected.height, expected.cubemap, expected.unswizzledGGGR], label);
					assert.equal(actual.levels.length, expected.levels.length);
					actual.levels.flat().forEach((level, i) => assert.ok(Buffer.from(level.buffer ?? level).equals(Buffer.from(expected.levels.flat()[i])), `${label} level ${i}`));
					count++;
				}
			}
		}
	}
	assert.ok(count >= 9);
	await assert.rejects(transcode({}, 'broken', new ArrayBuffer(100), { isKTX2: true }));
});

test('Babylon: decodes through its worker pool', { skip: !basis }, async () => {
	const { ktx2WorkerPool, useNativeDecoders } = await load('babylon.ts');
	class KhronosTextureContainer2 {}
	class MeshoptCompression {}
	useNativeDecoders({ KhronosTextureContainer2, MeshoptCompression });
	assert.equal(KhronosTextureContainer2.WorkerPool, ktx2WorkerPool);
	assert.equal(typeof MeshoptCompression._Default.decodeGltfBufferAsync, 'function');

	const decode = (name, caps, options = {}) =>
		new Promise((resolve, reject) =>
			ktx2WorkerPool.push((worker, done) => {
				worker.addEventListener('message', ({ data }) => (done(), data.success ? resolve(data.decodedData) : reject(new Error(data.msg))));
				worker.postMessage({ action: 'setDefaultDecoderOptions', options });
				worker.postMessage({ action: 'decode', data: read(name), caps });
			}),
		);
	const formats = async (name, ...args) => (await decode(name, ...args)).transcodedFormat;
	assert.equal(await formats('etc1s-alpha-mips.ktx2', { etc2: true }), 0x9278);
	assert.equal(await formats('2d_etc1s.ktx2', { etc2: true }), 0x9274);
	assert.equal(await formats('etc1s-alpha-mips.ktx2', { etc1: true, s3tc: true }), 0x83f3);
	assert.equal(await formats('2d_uastc.ktx2', { astc: true, bptc: true }), 0x93b0);
	assert.equal(await formats('2d_uastc.ktx2', { bptc: true }), 0x8e8c);
	assert.equal(await formats('2d_uastc.ktx2', { pvrtc: true }), 0x8058);
	assert.equal(await formats('uastc-alpha-zstd.ktx2', { pvrtc: true }), 0x8c02);
	assert.equal(await formats('2d_uastc.ktx2', { astc: true }, { forceRG8: true }), 0x822b);
	assert.equal(await formats('2d_uastc.ktx2', { s3tc: true }, { transcodeFormatDecisionTree: { UASTC: { transcodeFormat: [3, 2], yes: { transcodeFormat: 8, engineFormat: 0x8058, roundToMultiple4: false } } } }), 0x8058);

	const npot = await decode('uastc-npot.ktx2', { astc: true });
	assert.deepEqual([npot.width, npot.height, npot.mipmaps[0].width, npot.mipmaps[0].height, npot.isInGammaSpace], [20, 12, 18, 10, true]);
	const array = await decode('etc1s-array.ktx2', { etc2: true });
	assert.equal(array.layerCount, 3);
	assert.deepEqual(
		array.mipmaps.slice(0, 4).map(({ width, layerIndex, data }) => [width, layerIndex, data.length]),
		[
			[16, 0, 64],
			[16, 1, 64],
			[16, 2, 64],
			[8, 0, 16],
		],
	);
	const rgba = await decode('2d_rgba8.ktx2', {});
	assert.deepEqual([rgba.mipmaps.length, rgba.mipmaps[0].data.length, rgba.hasAlpha, rgba.isInGammaSpace], [6, 6400, true, true]);
	await assert.rejects(decode('etc1s-cube.ktx2', {}), /Cube textures/);
});
