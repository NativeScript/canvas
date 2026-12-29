declare const __non_webpack_require__: any, CanvasGltfModule: any, NSCCanvasGltf: any;
declare const __ANDROID__: boolean, __APPLE__: boolean, __WINDOWS__: boolean, __LINUX__: boolean, __HARMONYOS__: boolean;

type Bytes = ArrayBuffer | ArrayBufferView;
type Done = (error: string | null, buffers: ArrayBuffer[]) => void;

export interface GltfNative {
	textureInfo(data: Bytes): number[] | null;
	transcode(data: Bytes, format: number, done: Done): void;
	meshopt(target: Bytes, source: Bytes, count: number, size: number, mode: number, filter: number): number;
	meshoptAsync(source: Bytes, count: number, size: number, mode: number, filter: number, done: Done): void;
	zstd(target: Bytes, source: Bytes): number;
}

let loaded: GltfNative;

export function gltfNative(): GltfNative {
	if (loaded) {
		return loaded;
	}
	if (typeof CanvasGltfModule === 'undefined') {
		if (typeof __ANDROID__ !== 'undefined' && __ANDROID__) {
			__non_webpack_require__('system_lib://libcanvasgltfnativev8.so');
		} else if (typeof __APPLE__ !== 'undefined' && __APPLE__) {
			NSCCanvasGltf.install();
		} else if ((typeof __WINDOWS__ !== 'undefined' && __WINDOWS__) || (typeof __LINUX__ !== 'undefined' && __LINUX__) || (typeof __HARMONYOS__ !== 'undefined' && __HARMONYOS__)) {
			__non_webpack_require__('system_lib://canvasgltf.node');
		}
	}
	if (typeof CanvasGltfModule === 'undefined') {
		throw new Error('@nativescript/canvas-gltf is not supported on this platform');
	}
	loaded = CanvasGltfModule;
	return loaded;
}

export function buffers(start: (native: GltfNative, done: Done) => void): Promise<ArrayBuffer[]> {
	return new Promise((resolve, reject) => {
		start(gltfNative(), (error, result) => (error ? reject(new Error(error)) : resolve(result)));
	});
}
