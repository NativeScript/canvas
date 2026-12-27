import { dracoInitialize as initialize, http } from 'playcanvas';
import { decode, LAYOUT, readLayout, VERTICES } from './src/request';

// Draco's DataType to PlayCanvas's TYPE_ constants.
const TYPES: Record<number, number> = { 1: 0, 2: 1, 3: 2, 4: 3, 5: 4, 6: 5, 9: 6 };

// PlayCanvas's decoder worker protocol.
class NativeWorker {
	private listeners: ((event: any) => void)[] = [];

	addEventListener(_type: string, listener: (event: any) => void) {
		this.listeners.push(listener);
	}

	terminate() {}

	postMessage({ type, jobId, buffer }: any) {
		if (type !== 'decodeMesh') {
			return;
		}
		const send = (data: any) => this.listeners.forEach((listener) => listener({ data }));
		this.decode(buffer).then(
			(result) => send({ jobId, ...result }),
			(error) => send({ jobId, error: `Failed to decode draco asset: ${error.message}` }),
		);
	}

	private async decode(buffer: ArrayBuffer) {
		const { buffers, info } = await decode(buffer, [VERTICES, 0, 0, LAYOUT, 0, 0]);
		if (!buffers[0]) {
			throw new Error('not a mesh');
		}
		const [count, stride] = info.slice(3, 5);
		return {
			indices: count <= 65535 ? new Uint16Array(new Uint32Array(buffers[0])).buffer : buffers[0],
			vertices: buffers[1],
			attributes: readLayout(buffers[2]!).map(({ id, type, components, offset }) => ({ id, dataType: TYPES[type], numComponents: components, offset })),
			stride,
		};
	}
}

let initialized = false;

// PlayCanvas has no way to supply a decoder, so its download, compile and worker steps are replaced.
export function dracoInitialize(_config?: any) {
	if (initialized) {
		return;
	}
	initialized = true;
	const scope = globalThis as any;
	const replace = (target: any, values: Record<string, any>) => {
		const saved = Object.keys(values).map((key) => [key, Object.getOwnPropertyDescriptor(target, key)] as const);
		for (const key of Object.keys(values)) {
			Object.defineProperty(target, key, { value: values[key], configurable: true, writable: true });
		}
		return () => saved.forEach(([key, descriptor]) => (descriptor ? Object.defineProperty(target, key, descriptor) : delete target[key]));
	};
	// Read right before the workers start.
	const source = {
		toString() {
			Promise.resolve().then(replace(scope, { Worker: NativeWorker }));
			return '';
		},
	};
	const restoreHttp = replace(http, { get: (_url: string, _options: any, callback: any) => callback(null, source) });
	const restore = replace(scope, { fetch: () => undefined, WebAssembly: { compileStreaming: () => Promise.resolve() } });
	try {
		initialize({ jsUrl: 'native', wasmUrl: 'native', numWorkers: 4 });
	} finally {
		restore();
		restoreHttp();
	}
}
