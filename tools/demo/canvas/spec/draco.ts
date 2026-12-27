import draco3d, { createDecoderModule, createEncoderModule, decodeGeometry } from '@nativescript/canvas-draco';
import { DRACOLoader } from '@nativescript/canvas-draco/three';
import { GLTFLoader } from 'three/examples/jsm/loaders/GLTFLoader';
import { suite, test, ok, equal, arrayEqual, throws, rejects } from './harness';

declare const Worker: any;

// draco/testdata/cube_att.drc
const CUBE = 'RFJBQ08BAQEBAAAAAAAAAAgAAAAMAAAAAgsAAAAAAAAAKgAAAAMAAAAAAAAAX0sVAQAAAAAAAAABVQYAAADz1FMAblBVBgAAAPPUUwBuUAAAAAAAAAAAA/8AAAEBAQEAAAAACQMAAAACAQAAAAMJAgAAAAIBAAAAAQkDAAAAAwEBAAAAAAAAAAAAAAAAAACAPw4BAQIDAAAAVSUBCK0SBgAAAAAAAADM7rJWBkUAAAAA/z8AAAEBAAAAAAAAAAAAAIA/DAEBAgMAAABZHVURVREMAAAAAAAAAFgGNV0gRd8hHT6kgAAAAAD/DwAAAAIKAQALAAAAAAEwAAAAAAAAAFUFrQoGAAAAAAAAACUQOkpNgP8BAAD+BwAIIOD/fwAAAAIA/gP/AwAA/wEAAA==';
const CUBE_INDEX = [2, 5, 6, 3, 11, 8, 8, 11, 12, 14, 9, 16, 10, 4, 15, 4, 0, 15, 17, 1, 19, 2, 6, 18, 20, 7, 21, 7, 13, 21, 14, 16, 23, 19, 22, 17];
const CUBE_POSITION = [0, 1, 0, 0, 1, 0, 0, 1, 0, 0, 1, 1, 0, 1, 1, 0, 1, 1, 1, 1, 1, 1, 1, 1];

let decoderModule: any;
let encoderModule: any;

function cube(): Int8Array {
	return new Int8Array(
		new Uint8Array(
			atob(CUBE)
				.split('')
				.map((c) => c.charCodeAt(0)),
		).buffer,
	);
}

function decode(bytes: Int8Array) {
	const d = decoderModule;
	const buffer = new d.DecoderBuffer();
	buffer.Init(bytes, bytes.length);
	const decoder = new d.Decoder();
	equal(decoder.GetEncodedGeometryType(buffer), d.TRIANGULAR_MESH, 'geometry type');
	const mesh = new d.Mesh();
	const status = decoder.DecodeBufferToMesh(buffer, mesh);
	ok(status.ok(), status.error_msg());
	d.destroy(buffer);
	return { decoder, mesh };
}

function encodeGrid(size: number) {
	const position = new Float32Array(size * size * 3);
	const index = new Uint32Array((size - 1) * (size - 1) * 6);
	for (let y = 0, p = 0, i = 0; y < size; y++) {
		for (let x = 0; x < size; x++) {
			position[p++] = x / size;
			position[p++] = Math.sin(x * 0.3) * Math.cos(y * 0.2);
			position[p++] = y / size;
			if (x < size - 1 && y < size - 1) {
				const at = y * size + x;
				index.set([at, at + size, at + 1, at + 1, at + size, at + size + 1], i);
				i += 6;
			}
		}
	}
	const e = encoderModule;
	const encoder = new e.Encoder();
	const builder = new e.MeshBuilder();
	const mesh = new e.Mesh();
	builder.AddFacesToMesh(mesh, index.length / 3, index);
	const id = builder.AddFloatAttributeToMesh(mesh, e.POSITION, size * size, 3, position);
	encoder.SetSpeedOptions(5, 5);
	encoder.SetAttributeQuantization(e.POSITION, 14);
	encoder.SetEncodingMethod(e.MESH_EDGEBREAKER_ENCODING);
	const out = new e.DracoInt8Array();
	const length = encoder.EncodeMeshToDracoBuffer(mesh, out);
	const bytes = new Int8Array(length);
	for (let i = 0; i < length; i++) {
		bytes[i] = out.GetValue(i);
	}
	[out, mesh, builder, encoder].forEach((o) => e.destroy(o));
	return { bytes, id, faces: index.length / 3, vertices: size * size };
}

function glb(drc: Int8Array, positionId: number, vertices: number, indices: number): ArrayBuffer {
	const json = {
		asset: { version: '2.0' },
		extensionsUsed: ['KHR_draco_mesh_compression'],
		extensionsRequired: ['KHR_draco_mesh_compression'],
		scene: 0,
		scenes: [{ nodes: [0] }],
		nodes: [{ mesh: 0 }],
		meshes: [{ primitives: [{ attributes: { POSITION: 0 }, indices: 1, extensions: { KHR_draco_mesh_compression: { bufferView: 0, attributes: { POSITION: positionId } } } }] }],
		accessors: [
			{ componentType: 5126, count: vertices, type: 'VEC3', min: [0, -1, 0], max: [1, 1, 1] },
			{ componentType: 5125, count: indices, type: 'SCALAR' },
		],
		bufferViews: [{ buffer: 0, byteLength: drc.length }],
		buffers: [{ byteLength: drc.length }],
	};
	let text = JSON.stringify(json);
	while (text.length % 4) text += ' ';
	const padded = Math.ceil(drc.length / 4) * 4;
	const out = new ArrayBuffer(12 + 8 + text.length + 8 + padded);
	const view = new DataView(out);
	[0x46546c67, 2, out.byteLength, text.length, 0x4e4f534a].forEach((v, i) => view.setUint32(i * 4, v, true));
	const bytes = new Uint8Array(out);
	for (let i = 0; i < text.length; i++) bytes[20 + i] = text.charCodeAt(i);
	view.setUint32(20 + text.length, padded, true);
	view.setUint32(24 + text.length, 0x004e4942, true);
	bytes.set(new Uint8Array(drc.buffer, drc.byteOffset, drc.length), 28 + text.length);
	return out;
}

export function registerDracoSpec() {
	suite('draco', () => {
		test('modules load as they do from draco3d', async () => {
			let loaded: any;
			const options = { onModuleLoaded: (module: any) => (loaded = module) };
			decoderModule = await draco3d.createDecoderModule(options);
			equal(loaded, decoderModule, 'onModuleLoaded');
			encoderModule = await createEncoderModule({});
			equal(typeof (global as any).CanvasDracoModule.dec_Mesh.num_faces, 'function', 'native Mesh');
			equal(decoderModule.TRIANGULAR_MESH, 1, 'enum constant');
			ok((await createDecoderModule({})) !== decoderModule, 'a module per call');
		});

		test('decodes to the values of the wasm build', () => {
			const d = decoderModule;
			const { decoder, mesh } = decode(cube());
			equal(mesh.num_faces(), 12, 'faces');
			equal(mesh.num_points(), 24, 'points');

			const bytes = mesh.num_faces() * 12;
			const ptr = d._malloc(bytes);
			ok(decoder.GetTrianglesUInt32Array(mesh, bytes, ptr), 'triangles');
			arrayEqual(new Uint32Array(d.HEAPF32.buffer, ptr, bytes / 4), CUBE_INDEX, 'heap index');
			d._free(ptr);

			const face = new d.DracoInt32Array();
			const looped: number[] = [];
			for (let i = 0; i < mesh.num_faces(); i++) {
				decoder.GetFaceFromMesh(mesh, i, face);
				looped.push(face.GetValue(0), face.GetValue(1), face.GetValue(2));
			}
			arrayEqual(looped, CUBE_INDEX, 'looped index');

			const attribute = decoder.GetAttribute(mesh, decoder.GetAttributeId(mesh, d.POSITION));
			const values = new d.DracoFloat32Array();
			decoder.GetAttributeFloatForAllPoints(mesh, attribute, values);
			equal(values.size(), 72, 'values');
			arrayEqual(
				CUBE_POSITION.map((_, i) => values.GetValue(i)),
				CUBE_POSITION,
				'positions',
			);
			[values, face, mesh, decoder].forEach((o) => d.destroy(o));
		});

		test('encodes a mesh that decodes back', () => {
			const { bytes, faces, vertices } = encodeGrid(40);
			const { decoder, mesh } = decode(bytes);
			equal(mesh.num_faces(), faces, 'faces');
			equal(mesh.num_points(), vertices, 'points');
			decoderModule.destroy(mesh);
			decoderModule.destroy(decoder);
		});

		test('errors: corrupt data, destroyed and null objects', () => {
			const d = decoderModule;
			const decoder = new d.Decoder();
			const mesh = new d.Mesh();
			const status = decoder.DecodeArrayToMesh(new Int8Array(16), 16, mesh);
			ok(!status.ok(), 'corrupt data');
			ok(status.error_msg().length > 0, 'message');
			d.destroy(mesh);
			d.destroy(mesh);
			throws(() => mesh.num_faces());
			throws(() => d.wrapPointer(0, d.Mesh).num_faces());
			d.destroy(decoder);
		});

		// Enough calls for the fast path.
		test('hot calls keep their results and their errors', () => {
			const d = decoderModule;
			const { decoder, mesh } = decode(cube());
			const out = new Uint32Array(36);
			let points = 0;
			for (let i = 0; i < 50000; i++) {
				points += mesh.num_points();
				if (i % 5 === 0) {
					out[0] = 0;
					decoder.GetTrianglesUInt32Array(mesh, 144, out);
					points += out[0];
				}
			}
			equal(points, 50000 * 24 + 10000 * 2, 'results');
			arrayEqual(out, CUBE_INDEX, 'typed array written in place');
			const small = new d.DracoInt32Array();
			let sum = 0;
			for (let i = 0; i < 20000; i++) {
				decoder.GetFaceFromMesh(mesh, i % 12, small);
				sum += small.GetValue(0);
			}
			ok(sum > 0, 'faces');
			let thrown = 0;
			for (let i = 0; i < 20000; i++) {
				if (i === 19000) {
					d.destroy(mesh);
				}
				try {
					mesh.num_points();
				} catch {
					thrown++;
				}
			}
			equal(thrown, 1000, 'errors');
			d.destroy(small);
			d.destroy(decoder);
		});

		test('decodeGeometry decodes off the JavaScript thread', async () => {
			const bytes = cube();
			const pending = decodeGeometry(bytes, { attributeIDs: { position: 'POSITION', uv: 'TEX_COORD' } });
			bytes.fill(0);
			const { index, attributes } = await pending;
			arrayEqual(index!.array, CUBE_INDEX, 'index');
			equal(attributes.map((a) => `${a.name}:${a.count}x${a.itemSize}`).join(), 'position:24x3,uv:24x2', 'attributes');
			arrayEqual(attributes[0].array.subarray(0, 24), CUBE_POSITION, 'positions');
			await rejects(decodeGeometry(new Uint8Array(8)));
			const many = await Promise.all(Array.from({ length: 100 }, () => decodeGeometry(cube())));
			ok(
				many.every((g) => g.index!.array.length === 36),
				'100 at once',
			);
		});

		test('three: DRACOLoader', async () => {
			const loader = new DRACOLoader().setDecoderPath('/nowhere/').preload();
			const geometry: any = await new Promise((resolve, reject) => loader.parse(cube().buffer as ArrayBuffer, resolve, reject));
			arrayEqual(geometry.index.array, CUBE_INDEX, 'index');
			equal(geometry.attributes.position.count, 24, 'positions');
			equal(geometry.attributes.uv.itemSize, 2, 'uv');
			await rejects(new Promise((resolve, reject) => loader.parse(new ArrayBuffer(4), resolve, reject)));
			loader.dispose();
		});

		test('three: GLTFLoader with KHR_draco_mesh_compression', async () => {
			const { bytes, id, faces, vertices } = encodeGrid(30);
			const draco = new DRACOLoader();
			const loader = new GLTFLoader().setDRACOLoader(draco);
			const gltf: any = await loader.parseAsync(glb(bytes, id, vertices, faces * 3), '');
			const mesh = gltf.scene.getObjectByProperty('isMesh', true);
			equal(mesh.geometry.index.count, faces * 3, 'indices');
			equal(mesh.geometry.attributes.position.count, vertices, 'positions');
			draco.dispose();
		});

		test('in a Worker', async () => {
			const worker = new Worker('./draco.worker.ts');
			const messages: any[] = await new Promise((resolve, reject) => {
				const received: any[] = [];
				worker.onmessage = (event: any) => {
					received.push(event.data);
					if (received.length === 2) {
						resolve(received);
					} else {
						worker.postMessage(CUBE);
					}
				};
				worker.onerror = (error: any) => reject(new Error(error?.message ?? 'worker error'));
				worker.postMessage(CUBE);
			});
			worker.terminate();
			for (const { index, faces } of messages) {
				arrayEqual(index, CUBE_INDEX, 'index');
				equal(faces, 12, 'faces');
			}
		});
	});
}
