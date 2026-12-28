import { buffers, gltfNative } from '../native';

const MODES: Record<string, number> = { ATTRIBUTES: 0, TRIANGLES: 1, INDICES: 2 };
const FILTERS: Record<string, number> = { NONE: 0, OCTAHEDRAL: 1, QUATERNION: 2, EXPONENTIAL: 3, COLOR: 4 };

const modeOf = (mode: string) => MODES[mode] ?? -1;
const filterOf = (filter?: string) => (filter ? (FILTERS[filter] ?? -1) : 0);

function decode(target: Uint8Array, count: number, size: number, source: Uint8Array, mode: number, filter?: string) {
	const error = gltfNative().meshopt(target, source, count, size, mode, filterOf(filter));
	if (error !== 0) {
		throw new Error('Malformed buffer data: ' + error);
	}
}

/** The `MeshoptDecoder` of the meshoptimizer package. */
export const MeshoptDecoder = {
	supported: true,
	ready: Promise.resolve(),
	/** Has no effect: `decodeGltfBufferAsync` always decodes on native threads. */
	useWorkers(count: number): void {},
	decodeVertexBuffer(target: Uint8Array, count: number, size: number, source: Uint8Array, filter?: string): void {
		decode(target, count, size, source, MODES.ATTRIBUTES, filter);
	},
	decodeIndexBuffer(target: Uint8Array, count: number, size: number, source: Uint8Array): void {
		decode(target, count, size, source, MODES.TRIANGLES);
	},
	decodeIndexSequence(target: Uint8Array, count: number, size: number, source: Uint8Array): void {
		decode(target, count, size, source, MODES.INDICES);
	},
	decodeGltfBuffer(target: Uint8Array, count: number, size: number, source: Uint8Array, mode: string, filter?: string): void {
		decode(target, count, size, source, modeOf(mode), filter);
	},
	async decodeGltfBufferAsync(count: number, size: number, source: Uint8Array, mode: string, filter?: string): Promise<Uint8Array> {
		const [buffer] = await buffers((native, done) => native.meshoptAsync(source, count, size, modeOf(mode), filterOf(filter), done));
		return new Uint8Array(buffer);
	},
};
