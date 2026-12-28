import { basisInitialize as initialize, http } from 'playcanvas';
import { requireTextureInfo, TextureEncoding, TextureFormat, transcodeTexture, type TextureInfo, type TextureLevel } from './src/texture';
import { NativeWorker } from './src/worker';

export { MeshoptDecoder } from './src/meshopt';

const OPAQUE: Record<string, number> = {
	astc: TextureFormat.ASTC_4x4_RGBA,
	dxt: TextureFormat.BC1_RGB,
	etc1: TextureFormat.ETC1_RGB,
	etc2: TextureFormat.ETC1_RGB,
	pvr: TextureFormat.PVRTC1_4_RGB,
	none: TextureFormat.RGB565,
};
const ALPHA: Record<string, number> = {
	astc: TextureFormat.ASTC_4x4_RGBA,
	dxt: TextureFormat.BC3_RGBA,
	etc1: TextureFormat.RGBA4444,
	etc2: TextureFormat.ETC2_RGBA,
	pvr: TextureFormat.PVRTC1_4_RGBA,
	none: TextureFormat.RGBA4444,
};
// PlayCanvas's PIXELFORMAT_ constants.
const PIXEL_FORMATS: Record<number, number> = {
	[TextureFormat.ETC1_RGB]: 21,
	[TextureFormat.ETC2_RGBA]: 23,
	[TextureFormat.BC1_RGB]: 8,
	[TextureFormat.BC3_RGBA]: 10,
	[TextureFormat.PVRTC1_4_RGB]: 26,
	[TextureFormat.PVRTC1_4_RGBA]: 27,
	[TextureFormat.ASTC_4x4_RGBA]: 28,
	[TextureFormat.RGBA32]: 7,
	[TextureFormat.RGB565]: 3,
	[TextureFormat.NORMAL_RGB565]: 3,
	[TextureFormat.RGBA4444]: 5,
};
const PIXELFORMAT_ETC2_RGB = 22;

const isPowerOfTwo = (value: number) => (value & (value - 1)) === 0;

interface DeviceDetails {
	formats: Record<string, boolean>;
	webgl2?: boolean;
	webgpu?: boolean;
	unalignedCompression?: boolean;
}

function pickCompression({ encoding, hasAlpha }: TextureInfo, formats: Record<string, boolean>, priority: string[]): string {
	if (encoding === TextureEncoding.ETC1S) {
		if (formats.etc2) {
			return 'etc2';
		}
		if (!hasAlpha && formats.etc1) {
			return 'etc1';
		}
	} else if (formats.astc) {
		return 'astc';
	}
	return priority.find((name) => formats[name] && name in OPAQUE) ?? 'none';
}

function isSizeValid({ width, height }: TextureInfo, compression: string, device: DeviceDetails): boolean {
	const aligned = (width & 3) === 0 && (height & 3) === 0;
	switch (compression) {
		case 'etc1':
		case 'etc2':
		case 'astc':
			return aligned || !device.webgpu || !!device.unalignedCompression;
		case 'dxt':
			return aligned || !!device.unalignedCompression;
		case 'pvr':
			return isPowerOfTwo(width) && isPowerOfTwo(height) && (width === height || device.webgl2 !== false);
		default:
			return false;
	}
}

function pickFormat(info: TextureInfo, compression: string, device: DeviceDetails): number {
	let format = (info.hasAlpha ? ALPHA : OPAQUE)[compression];
	if (!isSizeValid(info, compression, device)) {
		format = info.hasAlpha ? TextureFormat.RGBA32 : TextureFormat.RGB565;
	}
	if (device.webgpu && (format === TextureFormat.RGB565 || format === TextureFormat.RGBA4444)) {
		return TextureFormat.RGBA32;
	}
	return format;
}

class TranscoderWorker extends NativeWorker {
	private config: any;

	postMessage({ type, config, key, url, data, options }: any) {
		if (type === 'init') {
			this.config = config;
		} else if (type === 'transcode') {
			this.transcode(url, data, options).then(
				(data) => this.send({ key, url, data }),
				(err) => this.send({ key, url, err }),
			);
		}
	}

	private async transcode(url: string, data: ArrayBuffer, { deviceDetails, isGGGR, isCubemap }: any) {
		const start = performance.now();
		const info = requireTextureInfo(data);
		const compression = pickCompression(info, deviceDetails.formats, info.hasAlpha ? this.config.rgbaPriority : this.config.rgbPriority);
		const unswizzle = !isCubemap && !!isGGGR && compression === 'pvr';
		const format = unswizzle ? TextureFormat.NORMAL_RGB565 : pickFormat(info, compression, deviceDetails);
		const { images, width, height } = await transcodeTexture(data, format, info);
		// The first layer of an array.
		const texels = ({ data }: TextureLevel) => (info.layers > 1 ? data.slice(0, data.length / info.layers) : data).buffer;
		return {
			format: format === TextureFormat.ETC1_RGB && (compression === 'etc2' || !deviceDetails.formats.etc1) ? PIXELFORMAT_ETC2_RGB : PIXEL_FORMATS[format],
			width,
			height,
			levels: images[0].map((level, i) => (isCubemap ? images.map((face) => texels(face[i])) : texels(level))),
			cubemap: !!isCubemap,
			transcodeTime: performance.now() - start,
			url,
			unswizzledGGGR: unswizzle,
		};
	}
}

// PlayCanvas has no way to supply a transcoder, so its download, compile and worker steps are replaced.
export function basisInitialize(config: any = {}) {
	const scope = globalThis as any;
	const replace = (target: any, values: Record<string, any>) => {
		const saved = Object.keys(values).map((key) => [key, Object.getOwnPropertyDescriptor(target, key)] as const);
		for (const key of Object.keys(values)) {
			Object.defineProperty(target, key, { value: values[key], configurable: true, writable: true });
		}
		return () => saved.forEach(([key, descriptor]) => (descriptor ? Object.defineProperty(target, key, descriptor) : delete target[key]));
	};
	const restoreHttp = replace(http, { get: (_url: string, _options: any, callback: any) => callback(null, '') });
	const restore = replace(scope, {
		WebAssembly: undefined,
		Blob: class {},
		URL: { createObjectURL: () => '' },
		Worker: TranscoderWorker,
	});
	try {
		const { lazyInit, ...options } = config;
		initialize({ ...options, glueUrl: 'native', wasmUrl: 'native', fallbackUrl: 'native', numWorkers: config.numWorkers ?? 4 });
	} finally {
		restore();
		restoreHttp();
	}
}
