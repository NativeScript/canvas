import '@nativescript/core/globals';
import { MeshoptDecoder, TextureFormat, transcodeTexture } from '@nativescript/canvas-gltf';

declare const self: any;

function bytes(text: string): Uint8Array {
	return new Uint8Array(
		atob(text)
			.split('')
			.map((c) => c.charCodeAt(0)),
	);
}

self.onmessage = async ({ data }: any) => {
	const { images } = await transcodeTexture(bytes(data.texture), TextureFormat.RGBA32);
	const texels = images[0][0].data;
	const index = new Uint16Array(6);
	MeshoptDecoder.decodeIndexBuffer(new Uint8Array(index.buffer), 6, 2, bytes(data.index));
	self.postMessage({ size: texels.length, texels: Array.from(texels.slice(0, 64)), index: Array.from(index) });
};
