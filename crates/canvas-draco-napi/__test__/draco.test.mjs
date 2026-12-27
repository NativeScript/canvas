import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import test from 'node:test';
import { setTimeout as wait } from 'node:timers/promises';
import { Worker } from 'node:worker_threads';
import { load, native, optional, optionalPath, read, testdata } from './setup.mjs';
import * as scenarios from './scenarios.mjs';

const draco3d = await load('index.ts');
const { createDecoderModule, createEncoderModule, decodeGeometry } = draco3d;
const decoderModule = await createDecoderModule({});
const encoderModule = await createEncoderModule({});

const files = fs.readdirSync(testdata).filter((f) => f.endsWith('.drc') && fs.statSync(`${testdata}/${f}`).size < 40000);
const cube = read('cube_att.drc');

test('installs global.CanvasDracoModule', () => {
	assert.equal(globalThis.CanvasDracoModule, native.exports);
});

test('factories resolve to the object passed in, after onModuleLoaded', async () => {
	let loaded;
	const options = { onModuleLoaded: (m) => (loaded = m) };
	const promise = draco3d.DracoDecoderModule(options);
	assert.ok(promise instanceof Promise);
	assert.equal(await promise, options);
	assert.equal(loaded, options);
	assert.notEqual(options.Mesh, decoderModule.Mesh);
	assert.deepEqual([options.TRIANGULAR_MESH, options.POINT_CLOUD, options.DT_FLOAT32, options.INVALID], [1, 0, 9, -1]);
	assert.deepEqual([encoderModule.MESH_SEQUENTIAL_ENCODING, encoderModule.MESH_EDGEBREAKER_ENCODING], [0, 1]);
	assert.deepEqual(['1.5.9', '0.10.0', '1.6.0', '0.11', '1', 3].map(options.isVersionSupported), [true, true, false, false, false, false]);
});

// Older versions check corrupt files less.
const wasm = optional('draco3d/package.json')?.version === '1.5.9' && optional('draco3d');
test('matches the wasm build', { skip: !wasm && 'needs draco3d 1.5.9' }, async (t) => {
	let decoder = await wasm.createDecoderModule({});
	const encoder = await wasm.createEncoderModule({});
	for (const f of files) {
		await t.test(`decode ${f}`, () => {
			const data = read(f);
			assert.deepEqual(scenarios.decode(decoderModule, data), scenarios.decode(decoder, data));
			const skip = { skip: ['POSITION', 'NORMAL'] };
			assert.deepEqual(scenarios.decode(decoderModule, data, skip), scenarios.decode(decoder, data, skip));
		});
	}
	const meshes = [{}, { method: 'MESH_SEQUENTIAL_ENCODING' }, { speed: 0 }, { speed: 10, bits: 14 }, { explicit: true }, { faceArray: Uint32Array }, { plain: true }, { expert: true }, { expert: true, explicit: true, speed: 1 }];
	for (const options of meshes) {
		await t.test(`encode mesh ${JSON.stringify(options)}`, () => {
			const ours = scenarios.encodeMesh(encoderModule, options);
			assert.deepEqual(ours, scenarios.encodeMesh(encoder, options));
			const data = new Int8Array(ours.bytes);
			assert.deepEqual(scenarios.decode(decoderModule, data), scenarios.decode(decoder, data));
		});
	}
	for (const options of [{ deduplicate: true }, { deduplicate: false }, { deduplicate: false, fromHeap: true }]) {
		await t.test(`encode points ${JSON.stringify(options)}`, () => {
			assert.deepEqual(scenarios.encodePoints(encoderModule, options), scenarios.encodePoints(encoder, options));
		});
	}
	await t.test('corrupt files', async () => {
		let seed = 7;
		const random = (n) => (seed = (seed * 16807) % 2147483647) % n;
		for (let i = 0; i < 600; i++) {
			const data = read(files[i % files.length]).slice();
			for (let k = 0; k <= i % 4; k++) data[8 + random(data.length - 8)] = random(256);
			const cut = i % 5 === 0 ? data.slice(0, random(data.length)) : data;
			let theirs;
			try {
				theirs = status(decoder, cut);
			} catch {
				// Out of wasm memory.
				decoder = await wasm.createDecoderModule({});
			}
			let ours;
			try {
				ours = status(decoderModule, cut);
			} catch (e) {
				ours = e;
			}
			if (theirs) assert.deepEqual(ours, theirs);
			else assert.ok(ours instanceof Error || !ours.ok);
		}
	});
});

function status(draco, data) {
	const decoder = new draco.Decoder();
	const { geometry, status } = scenarios.open(draco, decoder, data);
	const out = [status.ok(), status.error_msg()];
	draco.destroy(geometry);
	draco.destroy(decoder);
	return out;
}

test('encodes and decodes a mesh', () => {
	const { size, bytes } = scenarios.encodeMesh(encoderModule);
	assert.ok(size > 0 && size === bytes.length);
	const out = scenarios.decode(decoderModule, new Int8Array(bytes));
	assert.equal(out.faces, 19 * 19 * 2);
	assert.equal(out.points, 400);
	assert.deepEqual(out.face, out.triangles32);
	assert.deepEqual(out.triangles16, out.triangles32);
	const { metadata } = out.attributes.find((a) => a.fields[1] === decoderModule.GENERIC);
	assert.equal(metadata.name[1], 'grid é');
	assert.equal(metadata.answer[2], 42);
	assert.deepEqual(metadata.list[4], [1, -2, 3]);
});

test('the deprecated DecoderBuffer outlives the array it was given', () => {
	const draco = decoderModule;
	const buffer = new draco.DecoderBuffer();
	const copy = cube.slice();
	buffer.Init(copy, copy.byteLength);
	copy.fill(0);
	const decoder = new draco.Decoder();
	assert.equal(decoder.GetEncodedGeometryType(buffer), draco.TRIANGULAR_MESH);
	const mesh = new draco.Mesh();
	assert.ok(decoder.DecodeBufferToMesh(buffer, mesh).ok());
	assert.equal(mesh.num_faces(), 12);
	[mesh, decoder, buffer].forEach(draco.destroy);
});

test('the heap grows, keeps its contents and reuses freed blocks', async () => {
	const draco = await createDecoderModule();
	const a = draco._malloc(16);
	draco.HEAPU8.fill(7, a, a + 16);
	const before = draco.HEAPU8.buffer;
	const b = draco._malloc(1 << 20);
	assert.notEqual(draco.HEAPU8.buffer, before);
	assert.equal(draco.HEAPF32.buffer, draco.HEAPU8.buffer);
	assert.ok(b + (1 << 20) <= draco.HEAPU8.length);
	assert.deepEqual([...draco.HEAPU8.subarray(a, a + 16)], new Array(16).fill(7));
	const grown = draco.HEAPU8.buffer;
	draco._free(a);
	assert.equal(draco._malloc(8), a);
	draco._free(b);
	assert.ok(draco._malloc(1 << 20) >= a + 8);
	assert.equal(draco.HEAPU8.buffer, grown);
	assert.equal(draco._malloc(3) % 8, 0);
	const live = new Map();
	for (let i = 0; i < 2000; i++) {
		const size = 1 + ((i * 7919) % 500);
		const at = draco._malloc(size);
		for (const [p, n] of live) assert.ok(at + size <= p || p + n <= at);
		live.set(at, size);
		if (i % 3) {
			const [p] = live.keys();
			draco._free(p);
			live.delete(p);
		}
		if (live.size > 40) {
			for (const p of live.keys()) draco._free(p);
			live.clear();
		}
	}
});

test('misuse throws or is ignored', () => {
	const draco = decoderModule;
	const decoder = new draco.Decoder();
	const { geometry } = scenarios.open(draco, decoder, cube);
	const attribute = decoder.GetAttribute(geometry, 0);
	assert.equal(decoder.GetAttribute(geometry, 0), attribute);
	assert.equal(decoder.GetAttribute(geometry, -1).ptr, 0);
	assert.equal(decoder.GetAttribute(geometry, 99).ptr, 0);
	assert.throws(() => decoder.GetAttribute(geometry, 99).num_components(), /null or destroyed/);
	assert.throws(() => decoder.GetTrianglesUInt32Array(geometry, 144, 1e9), /out_values is too small/);
	assert.throws(() => decoder.DecodeArrayToMesh(cube, cube.length + 1, geometry), /data is too small/);
	assert.throws(() => decoder.DecodeArrayToMesh(cube, cube.length, attribute), /another class/);
	assert.throws(() => decoder.GetAttributeId(null, draco.POSITION), /null/);
	assert.throws(
		() => new draco.Status(),
		(e) => /cannot construct a Status/.test(e),
	);
	assert.throws(
		() => draco.destroy({}),
		(e) => /Cannot destroy object/.test(e),
	);
	draco.destroy(attribute);
	assert.equal(decoder.GetAttribute(geometry, 0).num_components(), 3);

	const ints = new draco.DracoInt32Array();
	assert.equal(decoder.GetFaceFromMesh(geometry, 12, ints), false);
	assert.equal(ints.GetValue(5), 0);
	decoder.GetFaceFromMesh(geometry, 0, ints);
	assert.equal(ints.size(), 3);
	const stale = decoder.GetAttribute(geometry, 0);
	decoder.DecodeArrayToMesh(cube, cube.length, geometry);
	assert.throws(() => stale.num_components(), /destroyed/);
	const last = decoder.GetAttribute(geometry, 0);
	draco.destroy(geometry);
	draco.destroy(geometry);
	assert.throws(() => geometry.num_points(), /destroyed/);
	assert.throws(() => last.num_components(), /destroyed/);
	assert.equal(draco.getCache(draco.PointAttribute).has(last.ptr), false);
	draco.destroy(decoder);
	draco.destroy(ints);
});

test('the encoder rejects geometry it would read out of bounds', () => {
	const draco = encoderModule;
	const encode = (faces, points) => {
		const builder = new draco.MeshBuilder();
		const mesh = new draco.Mesh();
		builder.AddFacesToMesh(mesh, faces.length / 3, faces);
		builder.AddFloatAttribute(
			mesh,
			draco.POSITION,
			points,
			3,
			new Float32Array(points * 3).map((_, i) => i),
		);
		const encoder = new draco.Encoder();
		const out = new draco.DracoInt8Array();
		const size = encoder.EncodeMeshToDracoBuffer(mesh, out);
		[out, encoder, mesh, builder].forEach(draco.destroy);
		return size;
	};
	assert.ok(encode([0, 1, 2], 3) > 0);
	assert.equal(encode([0, 1, 900000], 3), 0);
	const builder = new draco.MeshBuilder();
	const mesh = new draco.Mesh();
	assert.throws(() => builder.AddFloatAttribute(mesh, draco.POSITION, 4, 3, new Float32Array(3)), /att_values is too small/);
	assert.throws(() => builder.AddFacesToMesh(mesh, 2, [0, 1, 2]), /faces is too small/);
	assert.equal(builder.AddFloatAttribute(mesh, 77, 1, 3, new Float32Array(3)), -1);
	const expert = new draco.ExpertEncoder(mesh);
	draco.destroy(mesh);
	assert.throws(() => expert.EncodeToDracoBuffer(false, new draco.DracoInt8Array()), /geometry was destroyed/);
	draco.destroy(expert);
	draco.destroy(builder);
});

test('objects do not pile up', () => {
	const draco = decoderModule;
	const caches = () => ['Mesh', 'Decoder', 'PointAttribute', 'Status', 'Metadata', 'DracoFloat32Array'].map((c) => draco.getCache(draco[c]).size);
	scenarios.decode(draco, cube);
	const before = caches();
	for (let i = 0; i < 50; i++) scenarios.decode(draco, cube);
	assert.deepEqual(caches(), before);
});

test('remembered counts follow every write', () => {
	const d = decoderModule;
	const decoder = new d.Decoder();
	const mesh = new d.Mesh();
	const cloud = d.castObject(mesh, d.PointCloud);
	const counts = () => [mesh.num_points(), cloud.num_points(), mesh.num_faces(), mesh.num_attributes(), cloud.num_attributes()];
	const fresh = (bytes, type, method) => {
		const other = new d[type]();
		assert.ok(decoder[method](bytes, bytes.length, other).ok());
		const out = [other.num_points(), other.num_attributes()];
		d.destroy(other);
		return out;
	};
	assert.deepEqual(counts(), [0, 0, 0, 0, 0]);

	decoder.DecodeArrayToMesh(cube, cube.length, mesh);
	const [points, attributes] = fresh(cube, 'Mesh', 'DecodeArrayToMesh');
	const decoded = [points, points, 12, attributes, attributes];
	assert.deepEqual(counts(), decoded);
	assert.deepEqual(counts(), decoded);
	const attribute = decoder.GetAttribute(mesh, 0);
	assert.equal(attribute.num_components(), 3);

	const pc = read('pc_color.drc');
	const [cloudPoints, cloudAttributes] = fresh(pc, 'PointCloud', 'DecodeArrayToPointCloud');
	assert.notEqual(cloudPoints, points);
	assert.ok(decoder.DecodeArrayToPointCloud(pc, pc.length, cloud).ok());
	assert.deepEqual([mesh.num_points(), cloud.num_points()], [cloudPoints, cloudPoints]);
	assert.deepEqual([mesh.num_attributes(), cloud.num_attributes()], [attributes + cloudAttributes, attributes + cloudAttributes]);
	assert.throws(() => attribute.num_components());

	const again = new d.Mesh();
	assert.equal(again.num_points(), 0);
	decoder.DecodeArrayToMesh(cube, cube.length, d.getPointer(again));
	assert.equal(again.num_points(), points);
	d.destroy(again);

	d.destroy(mesh);
	assert.throws(() => mesh.num_points());
	assert.throws(() => cloud.num_points());
	d.destroy(decoder);
});

test('decodeGeometry decodes off thread', async () => {
	const sync = scenarios.decode(decoderModule, cube);
	const geometry = await decodeGeometry(cube.buffer);
	assert.deepEqual([...geometry.index.array], sync.triangles32);
	const position = geometry.attributes.find((a) => a.name === 'position');
	assert.deepEqual([...position.array], sync.attributes[0].heap.DT_FLOAT32);
	assert.deepEqual([position.count, position.itemSize, position.stride], [sync.points, 3, 3]);
	assert.equal(
		geometry.attributes.some((a) => a.name === 'color'),
		false,
	);

	const byId = await decodeGeometry(cube, { attributeIDs: { p: 0 }, attributeTypes: { p: 'Int8Array' }, useUniqueIDs: true });
	assert.deepEqual([byId.attributes[0].itemSize, byId.attributes[0].stride, byId.attributes[0].array.length], [3, 4, sync.points * 4]);
	const packed = sync.attributes[0].heap.DT_INT8;
	assert.deepEqual(
		[...byId.attributes[0].array],
		Array.from({ length: sync.points * 4 }, (_, i) => (i % 4 === 3 ? 0 : packed[(i >> 2) * 3 + (i % 4)])),
	);

	const cloud = await decodeGeometry(read('pc_color.drc'));
	assert.equal(cloud.index, null);
	assert.ok(cloud.attributes.length >= 2);

	await assert.rejects(decodeGeometry(new Uint8Array(3)), /Unexpected geometry type/);
	await assert.rejects(decodeGeometry(cube.slice(0, 60)), /Decoding failed/);
	await assert.rejects(decodeGeometry(cube, { attributeIDs: { p: 40 }, useUniqueIDs: true }), /No attribute with unique id 40/);
	await assert.rejects(decodeGeometry(cube, { attributeIDs: { p: 'NOPE' } }), /Unknown Draco attribute id/);
	await assert.rejects(decodeGeometry(cube, { attributeTypes: { position: 'Float64Array' } }), /Unknown Draco attribute type/);
});

test('decodeGeometry copies its input and runs many at once', async () => {
	const expected = await decodeGeometry(cube);
	const input = cube.slice();
	const pending = Array.from({ length: 200 }, () => decodeGeometry(input));
	input.fill(0);
	for (const geometry of await Promise.all(pending)) assert.deepEqual(geometry, expected);
});

test('three DRACOLoader decodes natively', { skip: !optional('three') }, async () => {
	const { DRACOLoader } = await load('three.ts');
	const loader = new DRACOLoader().setDecoderPath('/nowhere/').preload();
	const sync = scenarios.decode(decoderModule, cube);
	const geometries = await Promise.all(Array.from({ length: 6 }, () => new Promise((resolve, reject) => loader.parse(cube.slice().buffer, resolve, reject))));
	for (const geometry of geometries) {
		assert.deepEqual([...geometry.index.array], sync.triangles32);
		assert.equal(geometry.attributes.position.count, sync.points);
	}
	await assert.rejects(new Promise((resolve, reject) => loader.parse(new ArrayBuffer(4), resolve, reject)), /./);
	loader.dispose();
});

const meshes = ['cube_att.drc', 'car.drc', 'bunny_gltf.drc', 'test_nm.obj.edgebreaker.cl4.2.2.drc', 'cube_att.obj.sequential.cl3.2.2.drc'];
function plain() {
	const e = encoderModule;
	const [mesh, builder, encoder, out] = [new e.Mesh(), new e.MeshBuilder(), new e.Encoder(), new e.DracoInt8Array()];
	const [n, positions, colors, faces] = [12, [], [], []];
	for (let i = 0; i < n * n; i++) {
		positions.push(i % n, Math.sin(i), Math.floor(i / n));
		colors.push(i, 255 - i, i * 7);
		if (i % n < n - 1 && i < n * (n - 1)) faces.push(i, i + 1, i + n, i + 1, i + n + 1, i + n);
	}
	builder.AddFacesToMesh(mesh, faces.length / 3, new Uint32Array(faces));
	builder.AddFloatAttribute(mesh, e.POSITION, n * n, 3, new Float32Array(positions));
	const color = builder.AddUInt8Attribute(mesh, e.COLOR, n * n, 3, new Uint8Array(colors));
	builder.SetNormalizedFlagForAttribute(mesh, color, true);
	const size = encoder.EncodeMeshToDracoBuffer(mesh, out);
	const data = Int8Array.from({ length: size }, (_, i) => out.GetValue(i));
	[mesh, builder, encoder, out].forEach(e.destroy);
	return data;
}
const samples = [...meshes.map((name) => [name, read(name)]), ['plain', plain()]];
const babylon = optionalPath('@babylonjs/core/Meshes/Compression/dracoDecoder.js');

const uniqueId = (data, index) => {
	const d = decoderModule;
	const [decoder, mesh] = [new d.Decoder(), new d.Mesh()];
	decoder.DecodeArrayToMesh(data, data.length, mesh);
	const id = decoder.GetAttribute(mesh, index).unique_id();
	[mesh, decoder].forEach(d.destroy);
	return id;
};

test('Babylon decodes and encodes natively', { skip: !babylon || !optional('draco3d') }, async () => {
	const { DracoDecoder } = await import(babylon);
	const { DracoEncoder } = await import(babylon.replace('dracoDecoder', 'dracoEncoder'));
	const { decoderConfiguration, encoderConfiguration } = await load('babylon.ts');
	const reference = new DracoDecoder({ jsModule: optional('draco3d').createDecoderModule, numWorkers: 0, fallbackUrl: 'none' });
	DracoDecoder.DefaultConfiguration = decoderConfiguration;
	assert.equal(DracoDecoder.DefaultAvailable, true);
	const decoder = DracoDecoder.Default;
	const values = ({ indices, attributes, totalVertices }) => ({
		indices,
		totalVertices,
		attributes: attributes.map(({ kind, data, size, byteStride, normalized }) => {
			const stride = byteStride / data.BYTES_PER_ELEMENT;
			return { kind, type: data.constructor.name, size, normalized, values: data.filter((_, i) => i % stride < size) };
		}),
	});
	const results = await Promise.all(samples.map(async ([, data]) => [await decoder.decodeMeshToMeshDataAsync(data), await reference.decodeMeshToMeshDataAsync(data)]));
	for (const [actual, expected] of results) assert.deepEqual(values(actual), values(expected));
	const ids = { position: 0, custom: uniqueId(cube, 1) };
	assert.deepEqual(values(await decoder.decodeMeshToMeshDataAsync(cube, ids)), values(await reference.decodeMeshToMeshDataAsync(cube, ids)));
	await assert.rejects(decoder.decodeMeshToMeshDataAsync(cube.slice(0, 60)), /Decoding failed/);
	await assert.rejects(decoder.decodeMeshToMeshDataAsync(cube, { position: 40 }), /No attribute with unique id 40/);
	decoder.dispose();

	DracoEncoder.DefaultConfiguration = encoderConfiguration;
	assert.equal(DracoEncoder.DefaultAvailable, true);
	const attributes = () => [{ kind: 'position', dracoName: 'POSITION', size: 3, data: new Float32Array([0, 0, 0, 1, 0, 0, 0, 1, 0, 1, 1, 0]) }];
	const encode = (encoder) => encoder._encodeAsync(attributes(), new Uint16Array([0, 1, 2, 2, 1, 3]), { method: 'MESH_EDGEBREAKER_ENCODING', quantizationBits: { POSITION: 14 } });
	const expected = await encode(new DracoEncoder({ jsModule: optional('draco3d').createEncoderModule, numWorkers: 0, fallbackUrl: 'none' }));
	assert.deepEqual(await encode(DracoEncoder.Default), expected);
});

const playcanvas = optionalPath('playcanvas');

test('PlayCanvas decodes natively', { skip: !playcanvas || !optional('draco3d') }, async () => {
	globalThis.window = globalThis;
	const pc = await import(playcanvas);
	delete globalThis.window;
	const before = [globalThis.fetch, globalThis.WebAssembly, globalThis.Worker, pc.http.get];
	const { dracoInitialize } = await load('playcanvas.ts');
	dracoInitialize({ jsUrl: '/nowhere.js', wasmUrl: '/nowhere.wasm' });
	dracoInitialize();
	const files = path.join(path.dirname(playcanvas), 'framework/parsers');
	const { dracoDecode } = await import(path.join(files, 'draco-decoder.js'));
	const decode = (data) => new Promise((resolve, reject) => dracoDecode(data.slice().buffer, (error, result) => (error ? reject(error) : resolve(result))));

	const { DracoWorker } = await import(path.join(files, 'draco-worker.js'));
	const module = await optional('draco3d').createDecoderModule();
	const reference = await new Promise((resolve) => {
		const worker = { DracoDecoderModule: () => Promise.resolve(module), addEventListener: (_, listener) => (worker.listener = listener) };
		DracoWorker(worker);
		worker.listener({ data: { type: 'init' } });
		setImmediate(() =>
			resolve((data) => {
				let result;
				worker.postMessage = ({ indices, vertices, attributes, stride }) => (result = { indices, vertices, attributes, stride });
				worker.listener({ data: { type: 'decodeMesh', jobId: 0, buffer: data.slice().buffer } });
				return result;
			}),
		);
	});
	const results = await Promise.all([...samples, ...samples, ...samples].map(async ([name, data]) => [name, await decode(data), reference(data)]));
	for (const [name, actual, expected] of results) assert.deepEqual(actual, expected, name);
	assert.ok(results.some(([, { attributes }]) => attributes.some(({ id }) => id === -1)));
	assert.deepEqual([globalThis.fetch, globalThis.WebAssembly, globalThis.Worker, pc.http.get], before);
	await assert.rejects(decode(cube.slice(0, 60)), /Failed to decode/);
	await assert.rejects(decode(read('pc_color.drc')), /not a mesh/);
});

test('worker threads', { timeout: 60000 }, async () => {
	const url = new URL('./draco.worker.mjs', import.meta.url);
	const run = () =>
		new Promise((resolve, reject) => {
			const worker = new Worker(url);
			worker.once('message', resolve);
			worker.once('error', reject);
		});
	const [first, ...rest] = await Promise.all([run(), run(), run(), run()]);
	assert.ok(first.faces > 0);
	for (const other of rest) assert.deepEqual(other, first);
	const doomed = new Worker(url);
	await wait(50);
	await doomed.terminate();
});
