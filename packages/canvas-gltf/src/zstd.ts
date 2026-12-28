import { gltfNative } from '../native';

/** `size`: what the data decompresses to. */
export function decompressZstd(data: ArrayBuffer | ArrayBufferView, size: number): Uint8Array {
	const out = new Uint8Array(size);
	const decoded = gltfNative().zstd(out, data);
	if (decoded < 0) {
		throw new Error('Invalid Zstandard data');
	}
	return decoded === size ? out : out.subarray(0, decoded);
}
