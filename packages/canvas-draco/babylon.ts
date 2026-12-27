import { createEncoderModule } from './index';
import { decode, LAYOUT, NAMED, readLayout, STORED_TYPE, UNIQUE_ID, VIEWS } from './src/request';

const SEMANTICS: Record<string, number> = { position: 0, normal: 1, color: 2, uv: 3 };

// Babylon's decoder worker protocol.
class NativeWorker {
	private listeners: Record<string, ((event: any) => void)[]> = { message: [], error: [] };

	addEventListener(type: string, listener: (event: any) => void) {
		this.listeners[type]?.push(listener);
	}

	removeEventListener(type: string, listener: (event: any) => void) {
		this.listeners[type] = (this.listeners[type] || []).filter((other) => other !== listener);
	}

	terminate() {}

	postMessage({ dataView, attributes }: any) {
		this.decode(dataView, attributes).catch((error) => this.emit('error', error));
	}

	private emit(type: string, event: any) {
		this.listeners[type].slice().forEach((listener) => listener(event));
	}

	private async decode(data: ArrayBufferView, ids?: Record<string, number>) {
		const kinds = Object.keys(ids || SEMANTICS);
		const request = [LAYOUT, 0, 0];
		kinds.forEach((kind) => request.push(ids ? UNIQUE_ID : NAMED, (ids || SEMANTICS)[kind], STORED_TYPE));
		const { buffers, info } = await decode(data, request);
		const layout = readLayout(buffers[1]!);
		const send = (message: any) => this.emit('message', { data: message });
		if (buffers[0]) {
			send({ id: 'indices', data: new Uint32Array(buffers[0]) });
		}
		let totalVertices = 0;
		kinds.forEach((kind, i) => {
			const buffer = buffers[i + 2];
			const row = layout.find((row) => (ids ? row.id === ids[kind] : row.semantic === SEMANTICS[kind]));
			if (buffer && row) {
				const [count, size, stride] = info.slice(i * 3 + 6, i * 3 + 9);
				const array = new VIEWS[row.type](buffer);
				totalVertices = count;
				send({ id: 'attribute', kind, data: array, size, byteOffset: 0, byteStride: stride * array.BYTES_PER_ELEMENT, normalized: row.normalized });
			}
		});
		send({ id: 'decodeMeshDone', totalVertices });
	}
}

// Babylon needs a URL; it is never fetched.
const fallbackUrl = 'native';

export const decoderConfiguration = {
	fallbackUrl,
	workerPool: {
		push(action: (worker: any, onComplete: () => void) => void) {
			action(new NativeWorker(), () => {});
		},
		dispose() {},
	} as any,
};

export const encoderConfiguration = { fallbackUrl, jsModule: createEncoderModule as any, numWorkers: 0 };
