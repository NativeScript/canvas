
import { createDecoderModule, createEncoderModule, decodeGeometry } from '@nativescript/canvas-draco';

const now = () => performance.now();

function torus(e: any): Int8Array {
	const [U, V] = [264, 132];
	const position = new Float32Array(U * V * 3);
	const index = new Uint32Array(U * V * 6);
	for (let u = 0, p = 0, q = 0; u < U; u++) {
		for (let v = 0; v < V; v++) {
			const [a, b] = [(u / U) * Math.PI * 2, (v / V) * Math.PI * 2];
			const r = 0.4 + 0.05 * Math.sin(a * 9) * Math.cos(b * 7);
			position[p++] = (1 + r * Math.cos(b)) * Math.cos(a);
			position[p++] = r * Math.sin(b);
			position[p++] = (1 + r * Math.cos(b)) * Math.sin(a);
			const at = (x: number, y: number) => (x % U) * V + (y % V);
			for (const i of [at(u, v), at(u + 1, v), at(u, v + 1), at(u + 1, v), at(u + 1, v + 1), at(u, v + 1)]) {
				index[q++] = i;
			}
		}
	}
	const encoder = new e.Encoder();
	const builder = new e.MeshBuilder();
	const mesh = new e.Mesh();
	builder.AddFacesToMesh(mesh, index.length / 3, index);
	builder.AddFloatAttributeToMesh(mesh, e.POSITION, U * V, 3, position);
	encoder.SetAttributeQuantization(e.POSITION, 11);
	const out = new e.DracoInt8Array();
	const bytes = new Int8Array(encoder.EncodeMeshToDracoBuffer(mesh, out));
	for (let i = 0; i < bytes.length; i++) {
		bytes[i] = out.GetValue(i);
	}
	[out, mesh, builder, encoder].forEach((o) => e.destroy(o));
	return bytes;
}

function open(d: any, bytes: Int8Array) {
	const decoder = new d.Decoder();
	const mesh = new d.Mesh();
	decoder.DecodeArrayToMesh(bytes, bytes.length, mesh);
	return {
		decoder,
		mesh,
		close() {
			d.destroy(mesh);
			d.destroy(decoder);
		},
	};
}

function heap(d: any, bytes: Int8Array) {
	const { decoder, mesh, close } = open(d, bytes);
	const faces = mesh.num_faces() * 12;
	let ptr = d._malloc(faces);
	decoder.GetTrianglesUInt32Array(mesh, faces, ptr);
	const index = new Uint32Array(d.HEAPF32.buffer, ptr, faces / 4).slice();
	d._free(ptr);
	const size = mesh.num_points() * 12;
	ptr = d._malloc(size);
	decoder.GetAttributeDataArrayForAllPoints(mesh, decoder.GetAttribute(mesh, 0), d.DT_FLOAT32, size, ptr);
	const position = new Float32Array(d.HEAPF32.buffer, ptr, size / 4).slice();
	d._free(ptr);
	close();
	return [index, position];
}

function loops(d: any, bytes: Int8Array) {
	const { decoder, mesh, close } = open(d, bytes);
	const index = new Uint32Array(mesh.num_faces() * 3);
	const face = new d.DracoInt32Array();
	for (let i = 0; i < index.length / 3; i++) {
		decoder.GetFaceFromMesh(mesh, i, face);
		index[i * 3] = face.GetValue(0);
		index[i * 3 + 1] = face.GetValue(1);
		index[i * 3 + 2] = face.GetValue(2);
	}
	d.destroy(face);
	const values = new d.DracoFloat32Array();
	decoder.GetAttributeFloatForAllPoints(mesh, decoder.GetAttribute(mesh, 0), values);
	const position = new Float32Array(values.size());
	for (let i = 0; i < position.length; i++) {
		position[i] = values.GetValue(i);
	}
	d.destroy(values);
	close();
	return [index, position];
}

const CALLS = 2000000;

function getter(d: any, bytes: Int8Array) {
	const { mesh, close } = open(d, bytes);
	let sum = 0;
	const start = now();
	for (let i = 0; i < CALLS; i++) {
		sum += mesh.num_points();
	}
	const ns = ((now() - start) * 1e6) / CALLS;
	close();
	return sum && ns;
}

const median = (values: number[]) => values.sort((a, b) => a - b)[values.length >> 1];

async function time(budget: number, run: () => unknown) {
	const times: number[] = [];
	await run();
	for (const end = now() + budget; now() < end || times.length < 3;) {
		const start = now();
		await run();
		times.push(now() - start);
	}
	return median(times).toFixed(3);
}

export async function runDracoBench(extra: Record<string, any> = {}) {
	const bytes = torus(await createEncoderModule({}));
	const engines = Object.entries({ native: await createDecoderModule({}), ...extra });
	const expected = JSON.stringify(heap(engines[0][1], bytes).map((a) => Array.from(a.subarray(0, 300))));
	console.log(`DRACO|bytes|${bytes.length}`);
	for (const [name, d] of engines) {
		if (JSON.stringify(heap(d, bytes).map((a) => Array.from(a.subarray(0, 300)))) !== expected) {
			console.log(`DRACO|${name}|differs from native`);
		}
	}
	for (let round = 0; round < 2; round++) {
		for (const [name, d] of engines) {
			await new Promise((resolve) => setTimeout(resolve, 50));
			console.log(`DRACO|${name}|decode|${await time(1500, () => open(d, bytes).close())}`);
			console.log(`DRACO|${name}|decode + heap copy|${await time(1500, () => heap(d, bytes))}`);
			console.log(`DRACO|${name}|decode + GetValue loops|${await time(1500, () => loops(d, bytes))}`);
			getter(d, bytes);
			console.log(`DRACO|${name}|num_points ns|${median(Array.from({ length: 7 }, () => getter(d, bytes))).toFixed(1)}`);
		}
	}
	const options = { attributeIDs: { position: 'POSITION' } };
	const calls: number[] = [];
	const total = await time(1500, () => {
		const start = now();
		const pending = decodeGeometry(bytes, options);
		calls.push(now() - start);
		return pending;
	});
	console.log(`DRACO|native|decodeGeometry call|${median(calls).toFixed(3)}`);
	console.log(`DRACO|native|decodeGeometry result|${total}`);
	console.log('DRACO|done');
}
