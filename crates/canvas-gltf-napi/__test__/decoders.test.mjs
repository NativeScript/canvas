import assert from 'node:assert/strict';
import { test } from 'node:test';
import zlib from 'node:zlib';
import { importFile, load, optionalPath, read, wasmBasis } from './setup.mjs';

const { decompressZstd, MeshoptDecoder, readTextureInfo, TextureEncoding, TextureFormat, transcodeTexture } = await load('index.ts');
const basis = await wasmBasis();

const LDR = ['etc1s-alpha-mips.ktx2', 'etc1s-cube.ktx2', 'etc1s-array.ktx2', 'uastc-alpha-zstd.ktx2', 'uastc-npot.ktx2', '2d_etc1s.ktx2', '2d_uastc.ktx2'];
const HDR = ['2d_uastc_hdr4x4.ktx2'];
const { ETC1_RGB, ETC2_RGBA, BC1_RGB, BC3_RGBA, BC4_R, BC5_RG, BC7_RGBA, PVRTC1_4_RGB, PVRTC1_4_RGBA, ASTC_4x4_RGBA, RGBA32, RGB565, BGR565, RGBA4444, BC6H, ASTC_HDR_4x4_RGBA, RGB_HALF, RGBA_HALF, RGB_9E5 } = TextureFormat;
const LDR_FORMATS = { ETC1_RGB, ETC2_RGBA, BC1_RGB, BC3_RGBA, BC4_R, BC5_RG, BC7_RGBA, PVRTC1_4_RGB, PVRTC1_4_RGBA, ASTC_4x4_RGBA, RGBA32, RGB565, BGR565, RGBA4444 };
const HDR_FORMATS = { BC6H, ASTC_HDR_4x4_RGBA, RGB_HALF, RGBA_HALF, RGB_9E5 };

const isPowerOfTwo = (n) => (n & (n - 1)) === 0;

function wasmTranscode(name, format) {
	const file = new basis.KTX2File(read(name));
	assert.ok(file.startTranscoding());
	const images = [];
	for (let face = 0; face < file.getFaces(); face++) {
		images.push([]);
		for (let level = 0; level < file.getLevels(); level++) {
			const layers = [];
			for (let layer = 0; layer < (file.getLayers() || 1); layer++) {
				const out = new Uint8Array(file.getImageTranscodedSizeInBytes(level, layer, face, format));
				assert.ok(file.transcodeImage(out, level, layer, face, format, 0, -1, -1), `${name} ${format}`);
				layers.push(out);
			}
			images[face].push(Buffer.concat(layers));
		}
	}
	file.close();
	file.delete();
	return images;
}

test('reads what a texture is', () => {
	const pick = ({ encoding, width, height, levels, layers, faces, hasAlpha, srgb, hdr }) => [encoding, width, height, levels, layers, faces, hasAlpha, srgb, hdr];
	assert.deepEqual(pick(readTextureInfo(read('etc1s-alpha-mips.ktx2'))), [0, 32, 32, 6, 0, 1, true, true, false]);
	assert.deepEqual(pick(readTextureInfo(read('etc1s-cube.ktx2'))), [0, 16, 16, 5, 0, 6, false, true, false]);
	assert.deepEqual(pick(readTextureInfo(read('etc1s-array.ktx2'))), [0, 16, 8, 5, 3, 1, false, true, false]);
	assert.deepEqual(pick(readTextureInfo(read('uastc-alpha-zstd.ktx2'))), [1, 32, 16, 6, 0, 1, true, false, false]);
	assert.deepEqual(pick(readTextureInfo(read('2d_uastc_hdr4x4.ktx2'))), [2, 40, 40, 6, 0, 1, false, false, true]);
	assert.deepEqual(pick(readTextureInfo(read('etc1s.basis'))), [0, 32, 32, 6, 0, 1, false, true, false]);
	assert.equal(readTextureInfo(read('2d_rgba8.ktx2')), null);
	assert.equal(readTextureInfo(new Uint8Array(0)), null);
	assert.equal(readTextureInfo(read('etc1s-cube.ktx2').buffer).faces, 6);
});

for (const [files, formats] of [
	[LDR, LDR_FORMATS],
	[HDR, HDR_FORMATS],
]) {
	for (const name of files) {
		test(`transcodes ${name} as the wasm build does`, { skip: !basis }, async () => {
			const info = readTextureInfo(read(name));
			for (const [label, format] of Object.entries(formats)) {
				if (label.startsWith('PVRTC') && !(isPowerOfTwo(info.width) && isPowerOfTwo(info.height))) {
					continue;
				}
				// three's transcoder is older, and picks other BC7 endpoints for some ETC1S blocks.
				if (label === 'BC7_RGBA' && info.encoding === TextureEncoding.ETC1S) {
					continue;
				}
				const expected = wasmTranscode(name, format);
				const { images } = await transcodeTexture(read(name), format);
				assert.equal(images.length, expected.length);
				expected.forEach((levels, face) => {
					assert.equal(images[face].length, levels.length);
					levels.forEach((data, level) => assert.ok(data.equals(images[face][level].data), `${label} face ${face} level ${level}`));
				});
				assert.deepEqual([images[0][1]?.width ?? 0, images[0].at(-1).width], [info.levels > 1 ? info.width >> 1 : 0, info.levels > 1 ? 1 : info.width]);
			}
		});
	}
}

test('transcodes .basis files', { skip: !basis }, async () => {
	for (const name of ['etc1s.basis', 'uastc-alpha.basis']) {
		const file = new basis.BasisFile(read(name));
		file.startTranscoding();
		const { images } = await transcodeTexture(read(name), RGBA32);
		assert.equal(images[0].length, file.getNumLevels(0));
		images[0].forEach(({ data }, level) => {
			const out = new Uint8Array(file.getImageTranscodedSizeInBytes(0, level, RGBA32));
			assert.ok(file.transcodeImage(out, 0, level, RGBA32, 0, 0));
			assert.ok(Buffer.from(data).equals(out), `${name} level ${level}`);
		});
		file.close();
		file.delete();
	}
});

test('R8, RG8 and the packed normal map come from RGBA', async () => {
	const name = 'uastc-alpha-zstd.ktx2';
	const [rgba, r8, rg8, normal] = await Promise.all([RGBA32, TextureFormat.R8, TextureFormat.RG8, TextureFormat.NORMAL_RGB565].map((format) => transcodeTexture(read(name), format)));
	rgba.images[0].forEach(({ data, width, height }, level) => {
		const pixels = Array.from({ length: width * height }, (_, i) => data.subarray(i * 4, i * 4 + 4));
		assert.deepEqual(
			[...r8.images[0][level].data],
			pixels.map(([r]) => r),
		);
		assert.deepEqual(
			[...rg8.images[0][level].data],
			pixels.flatMap(([r, g]) => [r, g]),
		);
		const packed = new Uint16Array(normal.images[0][level].data.buffer);
		const z = (x, y) => Math.floor((Math.sqrt(1 - Math.min(1, x * x + y * y)) + 1) * 0.5 * 255);
		const unit = (v) => v * (2 / 255) - 1;
		assert.deepEqual(
			[...packed],
			pixels.map(([, g, , a]) => ((a & 0xf8) << 8) | ((g & 0xfc) << 3) | (z(unit(a), unit(g)) >> 3)),
		);
	});
});

test('rejects what it cannot transcode', async () => {
	await assert.rejects(transcodeTexture(new Uint8Array(64), RGBA32), /Not a Basis Universal texture/);
	await assert.rejects(transcodeTexture(read('2d_uastc.ktx2'), 99), /Unknown target format 99/);
	await assert.rejects(transcodeTexture(read('2d_uastc.ktx2'), BC6H), /cannot be transcoded/);
	await assert.rejects(transcodeTexture(read('2d_etc1s.ktx2').subarray(0, 900), RGBA32));
});

test('damaged files fail without crashing', async () => {
	let state = 7;
	const random = (n) => (state = (state * 48271) % 2147483647) % n;
	const attempts = [];
	for (let i = 0; i < 4000; i++) {
		const source = read([...LDR, ...HDR, 'etc1s.basis', 'uastc-alpha.basis'][i % 10]);
		const data = random(4) === 0 ? source.slice(0, random(source.length)) : source;
		for (let n = 1 + random(4); n > 0; n--) {
			data[random(data.length)] = random(256);
		}
		attempts.push(transcodeTexture(data, [RGBA32, BC7_RGBA, ETC2_RGBA, RGBA_HALF][i % 4]).catch(() => 0));
	}
	await Promise.all(attempts);
});

const meshopt = optionalPath('meshoptimizer') && (await importFile(optionalPath('meshoptimizer/encoder') ?? optionalPath('meshoptimizer')));

// ARM estimates the reciprocal square root in these filters.
function isClose(actual, expected, size, filter) {
	if (filter !== 'OCTAHEDRAL' && filter !== 'QUATERNION') {
		return Buffer.from(actual).equals(expected);
	}
	const View = size === 4 ? Int8Array : Int16Array;
	const [a, b] = [new View(actual.buffer), new View(expected.buffer)];
	return a.every((value, i) => Math.abs(value - b[i]) <= 1);
}

test('decodes meshopt buffers as the wasm build does', { skip: !meshopt }, async () => {
	const { MeshoptEncoder: encoder, MeshoptDecoder: wasm = (await importFile(optionalPath('meshoptimizer'))).MeshoptDecoder } = meshopt;
	await Promise.all([encoder.ready, wasm.ready]);
	const noise = (bytes) => Uint8Array.from({ length: bytes }, (_, i) => (i * 37 + (i >> 3) * 11) & 255);
	const floats = (count, size) => Float32Array.from({ length: count * size }, (_, i) => Math.sin(i * 0.37));
	const cases = [];
	for (const count of [1, 3, 16, 255, 4096, 100003]) {
		for (const size of [4, 8, 12, 16, 32, 256]) {
			if (count * size < 4e6) {
				cases.push([count, size, encoder.encodeVertexBuffer(noise(count * size), count, size), 'ATTRIBUTES', 'NONE']);
			}
		}
		for (const [filter, size, encoded] of [['OCTAHEDRAL', 4, encoder.encodeFilterOct(floats(count, 4), count, 4, 8)], ['OCTAHEDRAL', 8, encoder.encodeFilterOct(floats(count, 4), count, 8, 12)], ['QUATERNION', 8, encoder.encodeFilterQuat(floats(count, 4), count, 8, 12)], ['EXPONENTIAL', 12, encoder.encodeFilterExp(floats(count, 3), count, 12, 15)], ['EXPONENTIAL', 16, encoder.encodeFilterExp(floats(count, 4), count, 16, 15)], ...(encoder.encodeFilterColor ? [['COLOR', 4, encoder.encodeFilterColor(floats(count, 4).map(Math.abs), count, 4, 8)]] : [])]) {
			cases.push([count, size, encoder.encodeVertexBuffer(encoded, count, size), 'ATTRIBUTES', filter]);
		}
	}
	for (const count of [3, 300, 30000, 300000]) {
		const index = Uint32Array.from({ length: count }, (_, i) => Math.floor(i / 3) + ((i % 3) * 2 + (i % 7)));
		for (const size of count < 60000 ? [2, 4] : [4]) {
			const bytes = new Uint8Array((size === 2 ? Uint16Array.from(index) : index).buffer);
			cases.push([count, size, encoder.encodeIndexBuffer(bytes, count, size), 'TRIANGLES', undefined]);
			cases.push([count, size, encoder.encodeIndexSequence(bytes, count, size), 'INDICES', undefined]);
		}
	}
	for (const [count, size, source, mode, filter] of cases) {
		const label = `${mode} ${filter} ${count}x${size}`;
		const expected = new Uint8Array(count * size);
		wasm.decodeGltfBuffer(expected, count, size, source, mode, filter);
		const sync = new Uint8Array(count * size);
		MeshoptDecoder.decodeGltfBuffer(sync, count, size, source, mode, filter);
		assert.ok(isClose(sync, expected, size, filter), label);
		assert.deepEqual(await MeshoptDecoder.decodeGltfBufferAsync(count, size, source, mode, filter), sync, `${label} async`);
	}
	const [count, size, source] = cases[10];
	const target = new Uint8Array(count * size);
	assert.throws(() => MeshoptDecoder.decodeVertexBuffer(target, count, size, source.subarray(0, 4)), /Malformed buffer data/);
	assert.throws(() => MeshoptDecoder.decodeVertexBuffer(target.subarray(1), count, size, source), /Malformed buffer data/);
	assert.throws(() => MeshoptDecoder.decodeVertexBuffer(target, count, 7, source), /Malformed buffer data/);
	assert.throws(() => MeshoptDecoder.decodeGltfBuffer(target, count, size, source, 'OTHER'), /Malformed buffer data/);
	await assert.rejects(MeshoptDecoder.decodeGltfBufferAsync(1e12, size, source, 'ATTRIBUTES'), /Malformed buffer data/);
	for (let i = 0; i < 3000; i++) {
		const [count, size, source, mode, filter] = cases[(i * 7) % cases.length];
		if (count < 5000) {
			const damaged = source.slice(0, source.length - (i % 3));
			damaged[(i * 31) % damaged.length] ^= 1 << (i % 8);
			await MeshoptDecoder.decodeGltfBufferAsync(count, size, damaged, mode, filter).catch(() => 0);
		}
	}
});

test('decompresses Zstandard', { skip: !zlib.zstdCompressSync }, () => {
	const data = read('2d_rgba8.ktx2');
	const packed = zlib.zstdCompressSync(data);
	assert.deepEqual(decompressZstd(packed, data.length), data);
	assert.throws(() => decompressZstd(packed, 10), /Invalid Zstandard data/);
	assert.throws(() => decompressZstd(data, 10), /Invalid Zstandard data/);
});
