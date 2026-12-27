
const FLOAT = { array: 'DracoFloat32Array', type: 'DT_FLOAT32', view: Float32Array, heap: 'HEAPF32' };
const TYPES = [
	FLOAT,
	{ array: 'DracoInt8Array', type: 'DT_INT8', view: Int8Array },
	{ array: 'DracoUInt8Array', type: 'DT_UINT8', view: Uint8Array },
	{ array: 'DracoInt16Array', type: 'DT_INT16', view: Int16Array },
	{ array: 'DracoUInt16Array', type: 'DT_UINT16', view: Uint16Array },
	{ array: 'DracoInt32Array', type: 'DT_INT32', view: Int32Array },
	{ array: 'DracoUInt32Array', type: 'DT_UINT32', view: Uint32Array },
];

function read(array) {
	const out = [];
	for (let i = 0; i < array.size(); i++) out.push(array.GetValue(i));
	return out;
}

function onHeap(draco, bytes, view, run) {
	const ptr = draco._malloc(bytes);
	const ok = run(ptr);
	const out = ok ? Array.from(new view(draco.HEAPF32.buffer, ptr, bytes / view.BYTES_PER_ELEMENT)) : false;
	draco._free(ptr);
	return out;
}

export function open(draco, decoder, data) {
	const type = decoder.GetEncodedGeometryType(data);
	const mesh = type === draco.TRIANGULAR_MESH;
	const geometry = mesh ? new draco.Mesh() : new draco.PointCloud();
	const status = mesh ? decoder.DecodeArrayToMesh(data, data.byteLength, geometry) : decoder.DecodeArrayToPointCloud(data, data.byteLength, geometry);
	return { mesh, geometry, status, type };
}

export function decode(draco, data, { skip } = {}) {
	const decoder = new draco.Decoder();
	if (skip) for (const name of skip) decoder.SkipAttributeTransform(draco[name]);
	const { mesh, geometry, status, type } = open(draco, decoder, data);
	const out = { type, ok: status.ok(), code: status.code(), message: status.error_msg() };
	if (!out.ok) {
		draco.destroy(geometry);
		draco.destroy(decoder);
		return out;
	}
	const points = (out.points = geometry.num_points());
	out.attributes = [];
	const querier = new draco.MetadataQuerier();
	const metadata = (m) => {
		const entries = {};
		for (let i = 0; i < querier.NumEntries(m); i++) {
			const name = querier.GetEntryName(m, i);
			const ints = new draco.DracoInt32Array();
			querier.GetIntEntryArray(m, name, ints);
			entries[name] = [querier.HasEntry(m, name), name === 'pi' || querier.GetStringEntry(m, name), querier.GetIntEntry(m, name), querier.GetDoubleEntry(m, name), read(ints)];
			draco.destroy(ints);
		}
		return entries;
	};
	out.metadata = metadata(decoder.GetMetadata(geometry));
	for (let id = 0; id < geometry.num_attributes(); id++) {
		const a = decoder.GetAttribute(geometry, id);
		const components = a.num_components();
		const info = {
			byUnique: decoder.GetAttributeByUniqueId(geometry, a.unique_id()) === a,
			named: decoder.GetAttributeId(geometry, a.attribute_type()),
			fields: [a.size(), a.attribute_type(), a.data_type(), components, a.normalized(), a.byte_stride(), a.byte_offset(), a.unique_id()],
			metadata: metadata(decoder.GetAttributeMetadata(geometry, id)),
			one: null,
			all: {},
			heap: {},
		};
		const one = new draco.DracoFloat32Array();
		info.one = [decoder.GetAttributeFloat(geometry && a, 0, one), read(one)];
		draco.destroy(one);
		for (const t of TYPES) {
			const array = new draco[t.array]();
			const method = `GetAttribute${t.array.slice(5, -5).replace('32', t === FLOAT ? '' : '32')}ForAllPoints`;
			info.all[t.type] = decoder[method](geometry, a, array) ? read(array) : false;
			draco.destroy(array);
			const bytes = points * components * t.view.BYTES_PER_ELEMENT;
			info.heap[t.type] = onHeap(draco, bytes, t.view, (ptr) => decoder.GetAttributeDataArrayForAllPoints(geometry, a, draco[t.type], bytes, ptr));
		}
		const q = new draco.AttributeQuantizationTransform();
		if (q.InitFromAttribute(a)) info.quantization = [q.quantization_bits(), q.range(), q.min_value(0)];
		draco.destroy(q);
		const o = new draco.AttributeOctahedronTransform();
		if (o.InitFromAttribute(a)) info.octahedron = o.quantization_bits();
		draco.destroy(o);
		out.attributes.push(info);
	}
	if (mesh) {
		const faces = (out.faces = geometry.num_faces());
		out.triangles32 = onHeap(draco, faces * 12, Uint32Array, (ptr) => decoder.GetTrianglesUInt32Array(geometry, faces * 12, ptr));
		out.triangles16 = onHeap(draco, faces * 6, Uint16Array, (ptr) => decoder.GetTrianglesUInt16Array(geometry, faces * 6, ptr));
		const face = new draco.DracoInt32Array();
		out.face = [];
		for (let i = 0; i < faces; i++) {
			decoder.GetFaceFromMesh(geometry, i, face);
			out.face.push(face.GetValue(0), face.GetValue(1), face.GetValue(2));
		}
		out.strips = [decoder.GetTriangleStripsFromMesh(geometry, face), read(face)];
		draco.destroy(face);
	}
	draco.destroy(querier);
	draco.destroy(geometry);
	draco.destroy(decoder);
	return out;
}

export function grid(n) {
	const positions = new Float32Array(n * n * 3);
	const normals = new Float32Array(n * n * 3);
	const colors = new Uint8Array(n * n * 4);
	const faces = [];
	for (let y = 0; y < n; y++) {
		for (let x = 0; x < n; x++) {
			const i = y * n + x;
			positions.set([x / 7, Math.sin(x * 0.7) * Math.cos(y * 0.3), y / 7], i * 3);
			const l = Math.hypot(x, 1, y);
			normals.set([x / l, 1 / l, y / l], i * 3);
			colors.set([x * 9, y * 9, (x * y) & 255, 255], i * 4);
			if (x < n - 1 && y < n - 1) faces.push(i, i + 1, i + n, i + 1, i + n + 1, i + n);
		}
	}
	return { positions, normals, colors, faces };
}

export function encodeMesh(draco, { method = 'MESH_EDGEBREAKER_ENCODING', speed = 5, bits = 11, explicit = false, faceArray = Uint16Array, expert = false, plain = false } = {}) {
	const { positions, normals, colors, faces } = grid(20);
	const builder = new draco.MeshBuilder();
	const mesh = new draco.Mesh();
	const points = positions.length / 3;
	const ids = [builder.AddFacesToMesh(mesh, faces.length / 3, plain ? faces : new faceArray(faces))];
	ids.push(builder.AddFloatAttribute(mesh, draco.POSITION, points, 3, plain ? Array.from(positions) : positions));
	ids.push(builder.AddFloatAttributeToMesh(mesh, draco.NORMAL, points, 3, normals));
	ids.push(builder.AddUInt8Attribute(mesh, draco.COLOR, points, 4, colors));
	ids.push(builder.AddInt16Attribute(mesh, draco.GENERIC, points, 1, Int16Array.from({ length: points }, (_, i) => i - 100)));
	ids.push(builder.SetNormalizedFlagForAttribute(mesh, ids[3], true));
	const metadata = new draco.MetadataBuilder();
	const m = new draco.Metadata();
	ids.push(metadata.AddStringEntry(m, 'name', 'grid é'), metadata.AddIntEntry(m, 'answer', 42), metadata.AddDoubleEntry(m, 'pi', Math.PI));
	ids.push(metadata.AddIntEntryArray(m, 'list', new Int32Array([1, -2, 3]), 3));
	ids.push(builder.SetMetadataForAttribute(mesh, ids[4], m), builder.AddMetadata(mesh, m), builder.AddMetadata(mesh, m));
	const encoder = expert ? new draco.ExpertEncoder(mesh) : new draco.Encoder();
	encoder.SetSpeedOptions(speed, speed);
	encoder.SetTrackEncodedProperties(true);
	encoder.SetEncodingMethod(draco[method]);
	const key = expert ? ids[1] : draco.POSITION;
	if (explicit) encoder.SetAttributeExplicitQuantization(key, bits, 3, [-1, -1, -1], 4);
	else encoder.SetAttributeQuantization(key, bits);
	encoder.SetAttributeQuantization(expert ? ids[2] : draco.NORMAL, 8);
	const out = new draco.DracoInt8Array();
	const size = expert ? encoder.EncodeToDracoBuffer(false, out) : encoder.EncodeMeshToDracoBuffer(mesh, out);
	const bytes = read(out);
	const result = { ids, size, bytes, points: encoder.GetNumberOfEncodedPoints(), faces: encoder.GetNumberOfEncodedFaces() };
	[out, encoder, m, metadata, mesh, builder].forEach((o) => draco.destroy(o));
	return result;
}

export function encodePoints(draco, { deduplicate, fromHeap }) {
	const { positions } = grid(16);
	const points = positions.length / 3;
	const builder = new draco.PointCloudBuilder();
	const cloud = new draco.PointCloud();
	let values = positions;
	if (fromHeap) {
		values = draco._malloc(positions.byteLength);
		draco.HEAPF32.set(positions, values >> 2);
	}
	const id = builder.AddFloatAttribute(cloud, draco.POSITION, points, 3, values);
	if (fromHeap) draco._free(values);
	const encoder = new draco.Encoder();
	encoder.SetAttributeQuantization(draco.POSITION, 12);
	const out = new draco.DracoInt8Array();
	const size = encoder.EncodePointCloudToDracoBuffer(cloud, deduplicate, out);
	const bytes = read(out);
	[out, encoder, cloud, builder].forEach((o) => draco.destroy(o));
	return { id, size, bytes };
}
