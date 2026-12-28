import { buffers, gltfNative } from '../native';

export const TextureEncoding = {
	ETC1S: 0,
	UASTC: 1,
	UASTC_HDR_4x4: 2,
	ASTC_HDR_6x6: 3,
	UASTC_HDR_6x6: 4,
} as const;

/** What a texture can be transcoded to, with the values of Basis Universal's `transcoder_texture_format`. */
export const TextureFormat = {
	ETC1_RGB: 0,
	ETC2_RGBA: 1,
	BC1_RGB: 2,
	BC3_RGBA: 3,
	BC4_R: 4,
	BC5_RG: 5,
	BC7_RGBA: 6,
	PVRTC1_4_RGB: 8,
	PVRTC1_4_RGBA: 9,
	ASTC_4x4_RGBA: 10,
	RGBA32: 13,
	RGB565: 14,
	BGR565: 15,
	RGBA4444: 16,
	BC6H: 22,
	ASTC_HDR_4x4_RGBA: 23,
	RGB_HALF: 24,
	RGBA_HALF: 25,
	RGB_9E5: 26,
	ASTC_HDR_6x6_RGBA: 27,
	R8: 1000,
	RG8: 1001,
	/** For normal maps with x in alpha and y in green. */
	NORMAL_RGB565: 1002,
} as const;

export interface TextureInfo {
	/** False for a .basis file. */
	ktx2: boolean;
	/** One of `TextureEncoding`, or a newer `basis_tex_format`. */
	encoding: number;
	hdr: boolean;
	width: number;
	height: number;
	levels: number;
	/** 0 when it is not an array. */
	layers: number;
	/** 6 for a cubemap. */
	faces: number;
	hasAlpha: boolean;
	dfdFlags: number;
	srgb: boolean;
	colorPrimaries: number;
	blockWidth: number;
	blockHeight: number;
}

export interface TextureLevel {
	width: number;
	height: number;
	/** Every layer, one after the other. */
	data: Uint8Array;
}

export interface TranscodedTexture extends TextureInfo {
	/** The levels of each face, largest first. */
	images: TextureLevel[][];
}

const KHR_DF_TRANSFER_SRGB = 2;

/** Null for anything but a Basis Universal .ktx2 or .basis file. */
export function readTextureInfo(data: ArrayBuffer | ArrayBufferView): TextureInfo | null {
	const info = gltfNative().textureInfo(data);
	if (!info) {
		return null;
	}
	const [ktx2, encoding, width, height, levels, layers, faces, hasAlpha, dfdFlags, transfer, colorPrimaries, blockWidth, blockHeight] = info;
	const hdr = encoding >= TextureEncoding.UASTC_HDR_4x4 && encoding <= TextureEncoding.UASTC_HDR_6x6;
	return { ktx2: !!ktx2, encoding, hdr, width, height, levels, layers, faces, hasAlpha: !!hasAlpha, dfdFlags, srgb: transfer === KHR_DF_TRANSFER_SRGB, colorPrimaries, blockWidth, blockHeight };
}

export function requireTextureInfo(data: ArrayBuffer | ArrayBufferView): TextureInfo {
	const info = readTextureInfo(data);
	if (!info) {
		throw new Error('Not a Basis Universal texture, or an invalid one');
	}
	return info;
}

/** Transcodes on a native thread. */
export async function transcodeTexture(data: ArrayBuffer | ArrayBufferView, format: number, info = requireTextureInfo(data)): Promise<TranscodedTexture> {
	const result = await buffers((native, done) => native.transcode(data, format, done));
	const images: TextureLevel[][] = [];
	for (let face = 0; face < info.faces; face++) {
		images.push(
			result.slice(face * info.levels, (face + 1) * info.levels).map((buffer, level) => ({
				width: Math.max(1, info.width >> level),
				height: Math.max(1, info.height >> level),
				data: new Uint8Array(buffer),
			})),
		);
	}
	return { ...info, images };
}
