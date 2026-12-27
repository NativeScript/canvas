import '@nativescript/core/globals';
import { createDecoderModule, decodeGeometry } from '@nativescript/canvas-draco';

declare const self: any;

self.onmessage = async (event: any) => {
	const bytes = new Int8Array(
		new Uint8Array(
			atob(event.data)
				.split('')
				.map((c) => c.charCodeAt(0)),
		).buffer,
	);
	const d = await createDecoderModule({});
	const decoder = new d.Decoder();
	const mesh = new d.Mesh();
	decoder.DecodeArrayToMesh(bytes, bytes.length, mesh);
	const faces = mesh.num_faces();
	d.destroy(mesh);
	d.destroy(decoder);
	const { index } = await decodeGeometry(bytes);
	self.postMessage({ faces, index: Array.from(index!.array) });
};
