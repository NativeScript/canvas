import { dracoNative } from '../native';

export const NAMED = 0;
export const UNIQUE_ID = 1;
export const VERTICES = 2;
export const LAYOUT = 3;
export const STORED_TYPE = 0;

export const VIEWS: Record<number, any> = { 1: Int8Array, 2: Uint8Array, 3: Int16Array, 4: Uint16Array, 5: Int32Array, 6: Uint32Array, 9: Float32Array };

export interface Decoded {
	// The triangle list, then one per triple.
	buffers: (ArrayBuffer | null)[];
	// Count, item size, stride.
	info: number[];
}

export interface LayoutRow {
	id: number;
	semantic: number;
	type: number;
	components: number;
	normalized: boolean;
	offset: number;
}

export function decode(data: ArrayBuffer | ArrayBufferView, request: number[]): Promise<Decoded> {
	return new Promise((resolve, reject) => {
		const bytes = ArrayBuffer.isView(data) ? data : new Uint8Array(data);
		dracoNative().__runtime.decodeGeometry(bytes, new Int32Array(request), (error: string | null, buffers: (ArrayBuffer | null)[], info: number[]) => {
			if (error) {
				reject(new Error(error));
			} else {
				resolve({ buffers, info });
			}
		});
	});
}

export function readLayout(buffer: ArrayBuffer): LayoutRow[] {
	const table = new Int32Array(buffer);
	const rows: LayoutRow[] = [];
	for (let i = 0; i < table.length; i += 6) {
		rows.push({ id: table[i], semantic: table[i + 1], type: table[i + 2], components: table[i + 3], normalized: table[i + 4] !== 0, offset: table[i + 5] });
	}
	return rows;
}
