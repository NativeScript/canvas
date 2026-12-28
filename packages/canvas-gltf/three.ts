import { HalfFloatType, RGBAFormat, RGBA_ASTC_4x4_Format, RGBA_BPTC_Format, RGBA_ETC2_EAC_Format, RGBA_PVRTC_4BPPV1_Format, RGBA_S3TC_DXT1_Format, RGBA_S3TC_DXT5_Format, RGB_BPTC_UNSIGNED_Format, RGB_ETC1_Format, RGB_ETC2_Format, RGB_PVRTC_4BPPV1_Format, UnsignedByteType } from 'three';
import { KTX2Loader } from 'three/examples/jsm/loaders/KTX2Loader.js';
import { ZSTDDecoder } from 'three/examples/jsm/libs/zstddec.module.js';
import { requireTextureInfo, TextureEncoding, TextureFormat, transcodeTexture, type TextureInfo } from './src/texture';
import { NativeWorker } from './src/worker';
import { decompressZstd } from './src/zstd';

interface Target {
	if?: string;
	formats: number[];
	engineFormats: number[];
	powerOfTwo?: boolean;
}

const ASTC: Target = { if: 'astcSupported', formats: [TextureFormat.ASTC_4x4_RGBA, TextureFormat.ASTC_4x4_RGBA], engineFormats: [RGBA_ASTC_4x4_Format, RGBA_ASTC_4x4_Format] };
const BC7: Target = { if: 'bptcSupported', formats: [TextureFormat.BC7_RGBA, TextureFormat.BC7_RGBA], engineFormats: [RGBA_BPTC_Format, RGBA_BPTC_Format] };
const DXT: Target = { if: 'dxtSupported', formats: [TextureFormat.BC1_RGB, TextureFormat.BC3_RGBA], engineFormats: [RGBA_S3TC_DXT1_Format, RGBA_S3TC_DXT5_Format] };
const ETC2: Target = { if: 'etc2Supported', formats: [TextureFormat.ETC1_RGB, TextureFormat.ETC2_RGBA], engineFormats: [RGB_ETC2_Format, RGBA_ETC2_EAC_Format] };
const ETC1: Target = { if: 'etc1Supported', formats: [TextureFormat.ETC1_RGB], engineFormats: [RGB_ETC1_Format] };
const PVRTC: Target = { if: 'pvrtcSupported', formats: [TextureFormat.PVRTC1_4_RGB, TextureFormat.PVRTC1_4_RGBA], engineFormats: [RGB_PVRTC_4BPPV1_Format, RGBA_PVRTC_4BPPV1_Format], powerOfTwo: true };
const BC6H: Target = { if: 'bptcSupported', formats: [TextureFormat.BC6H, TextureFormat.BC6H], engineFormats: [RGB_BPTC_UNSIGNED_Format, RGB_BPTC_UNSIGNED_Format] };
const RGBA: Target = { formats: [TextureFormat.RGBA32, TextureFormat.RGBA32], engineFormats: [RGBAFormat, RGBAFormat] };
const HALF: Target = { formats: [TextureFormat.RGBA_HALF, TextureFormat.RGBA_HALF], engineFormats: [RGBAFormat, RGBAFormat] };

// The order three's own transcoding worker picks in.
const ETC1S_TARGETS = [ETC2, ETC1, BC7, DXT, PVRTC, RGBA];
const UASTC_TARGETS = [ASTC, BC7, ETC2, ETC1, DXT, PVRTC, RGBA];
const HDR_TARGETS = [BC6H, HALF];

const isPowerOfTwo = (value: number) => value <= 2 || (value & (value - 1)) === 0;

function pickTarget(info: TextureInfo, config: Record<string, boolean>) {
	const targets = info.hdr ? HDR_TARGETS : info.encoding === TextureEncoding.ETC1S ? ETC1S_TARGETS : UASTC_TARGETS;
	const index = info.hasAlpha ? 1 : 0;
	const target = targets.find((target) => (!target.if || config[target.if]) && index < target.formats.length && (!target.powerOfTwo || (isPowerOfTwo(info.width) && isPowerOfTwo(info.height))));
	return { transcoderFormat: target.formats[index], format: target.engineFormats[index] };
}

async function transcode(buffer: ArrayBuffer, config: Record<string, boolean>) {
	const info = requireTextureInfo(buffer);
	if (info.width % 4 !== 0 || info.height % 4 !== 0) {
		console.warn('THREE.KTX2Loader: ETC1S and UASTC textures should use multiple-of-four dimensions.');
	}
	const { transcoderFormat, format } = pickTarget(info, config);
	const { images, width, height, hasAlpha, dfdFlags } = await transcodeTexture(buffer, transcoderFormat, info);
	const type = info.hdr ? HalfFloatType : UnsignedByteType;
	// Without mipmaps the size is the encoded one, in whole blocks.
	const round = (size: number, block: number) => (info.levels > 1 ? size : Math.ceil(size / block) * block);
	const faces = images.map((levels) => ({
		mipmaps: levels.map((level) => ({
			data: info.hdr ? new Uint16Array(level.data.buffer) : level.data,
			width: round(level.width, info.blockWidth),
			height: round(level.height, info.blockHeight),
		})),
		width,
		height,
		format,
		type,
	}));
	return { faces, width, height, hasAlpha, format, type, dfdFlags };
}

class TranscoderWorker extends NativeWorker {
	private loader: any;

	constructor(loader: any) {
		super();
		this.loader = loader;
	}

	postMessage({ id, buffer }: any) {
		transcode(buffer, this.loader.workerConfig).then(
			// three before r173 reads the result from the message itself.
			(data) => this.send({ type: 'transcode', id, ...data, data }),
			(error) => {
				console.error(error);
				this.send({ type: 'error', id, error, data: {} });
			},
		);
	}
}

(KTX2Loader.prototype as any).init = function () {
	if (!this.transcoderPending) {
		this.workerPool.setWorkerCreator(() => new TranscoderWorker(this));
		this.transcoderPending = Promise.resolve();
	}
	return this.transcoderPending;
};

ZSTDDecoder.prototype.init = () => Promise.resolve();
ZSTDDecoder.prototype.decode = (data: Uint8Array, size = 0) => decompressZstd(data, size);

export * from 'three/examples/jsm/loaders/KTX2Loader.js';
export { MeshoptDecoder } from './src/meshopt';
