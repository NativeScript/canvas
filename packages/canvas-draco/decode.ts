import { decode, NAMED, UNIQUE_ID, VIEWS } from './src/request';

const TYPES = { Int8Array: 1, Uint8Array: 2, Int16Array: 3, Uint16Array: 4, Int32Array: 5, Uint32Array: 6, Float32Array: 9 };
const SEMANTICS = { POSITION: 0, NORMAL: 1, COLOR: 2, TEX_COORD: 3, GENERIC: 4 };

export type DracoAttributeArray = Int8Array | Uint8Array | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array;

export interface DracoDecodeOptions {
	attributeIDs?: Record<string, string | number>;
	attributeTypes?: Record<string, string>;
	useUniqueIDs?: boolean;
}

export interface DracoDecodedAttribute {
	name: string;
	array: DracoAttributeArray;
	count: number;
	itemSize: number;
	stride: number;
}

export interface DracoDecodedGeometry {
	index: { array: Uint32Array; itemSize: 1 } | null;
	attributes: DracoDecodedAttribute[];
}

const DEFAULT_IDS = { position: 'POSITION', normal: 'NORMAL', color: 'COLOR', uv: 'TEX_COORD' };

function lookup(table: Record<string, number>, key: any, what: string): number {
	if (!Object.prototype.hasOwnProperty.call(table, key)) {
		throw new Error(`Unknown Draco attribute ${what}: ${key}`);
	}
	return table[key];
}

export async function decodeGeometry(data: ArrayBuffer | ArrayBufferView, options: DracoDecodeOptions = {}): Promise<DracoDecodedGeometry> {
	const ids = options.attributeIDs || DEFAULT_IDS;
	const names = Object.keys(ids);
	const types = names.map((name) => lookup(TYPES, options.attributeTypes?.[name] || 'Float32Array', 'type'));
	const request: number[] = [];
	names.forEach((name, i) => {
		request.push(options.useUniqueIDs ? UNIQUE_ID : NAMED, options.useUniqueIDs ? Number(ids[name]) : lookup(SEMANTICS, ids[name], 'id'), types[i]);
	});
	const { buffers, info } = await decode(data, request);
	const geometry: DracoDecodedGeometry = { index: buffers[0] ? { array: new Uint32Array(buffers[0]), itemSize: 1 } : null, attributes: [] };
	names.forEach((name, i) => {
		const buffer = buffers[i + 1];
		if (buffer) {
			const [count, itemSize, stride] = info.slice(i * 3 + 3, i * 3 + 6);
			geometry.attributes.push({ name, array: new VIEWS[types[i]](buffer), count, itemSize, stride });
		}
	});
	return geometry;
}
