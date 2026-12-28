import { MeshoptDecoder } from './src/meshopt';
import { requireTextureInfo, TextureEncoding, TextureFormat, transcodeTexture, type TextureInfo } from './src/texture';
import { NativeWorker } from './src/worker';
import { decompressZstd } from './src/zstd';

export { MeshoptDecoder } from './src/meshopt';

// Babylon's TranscodeTarget, in order.
const TARGETS = [TextureFormat.ASTC_4x4_RGBA, TextureFormat.BC7_RGBA, TextureFormat.BC3_RGBA, TextureFormat.BC1_RGB, TextureFormat.PVRTC1_4_RGBA, TextureFormat.PVRTC1_4_RGB, TextureFormat.ETC2_RGBA, TextureFormat.ETC1_RGB, TextureFormat.RGBA32, TextureFormat.R8, TextureFormat.RG8];
const [ASTC, BC7, BC3, BC1, PVRTC1_RGBA, PVRTC1_RGB, ETC2, ETC1, RGBA32, R8, RG8] = TARGETS.keys();

interface Leaf {
	transcodeFormat: number;
	engineFormat: number;
	roundToMultiple4?: boolean;
}

interface Branch {
	cap?: string;
	option?: string;
	alpha?: boolean;
	needsPowerOfTwo?: boolean;
	transcodeFormat?: number | number[];
	yes?: Node;
	no?: Node;
}

type Node = Leaf | Branch;

const RGBA8_LEAF: Leaf = { transcodeFormat: RGBA32, engineFormat: 0x8058, roundToMultiple4: false };
const alpha = (yes: Leaf, no: Leaf): Branch => ({ alpha: true, yes, no });
const ETC2_NODE = alpha({ transcodeFormat: ETC2, engineFormat: 0x9278 }, { transcodeFormat: ETC1, engineFormat: 0x9274 });
const ETC1_LEAF: Leaf = { transcodeFormat: ETC1, engineFormat: 0x8d64 };
const BC7_LEAF: Leaf = { transcodeFormat: BC7, engineFormat: 0x8e8c };
const S3TC_NODE = alpha({ transcodeFormat: BC3, engineFormat: 0x83f3 }, { transcodeFormat: BC1, engineFormat: 0x83f0 });
const PVRTC_NODE: Branch = {
	cap: 'pvrtc',
	needsPowerOfTwo: true,
	yes: alpha({ transcodeFormat: PVRTC1_RGBA, engineFormat: 0x8c02 }, { transcodeFormat: PVRTC1_RGB, engineFormat: 0x8c00 }),
	no: RGBA8_LEAF,
};

// Babylon's default decision trees.
const ETC1S_TREE: Branch = {
	option: 'forceRGBA',
	yes: RGBA8_LEAF,
	no: {
		cap: 'etc2',
		yes: ETC2_NODE,
		no: { cap: 'etc1', alpha: false, yes: ETC1_LEAF, no: { cap: 'bptc', yes: BC7_LEAF, no: { cap: 's3tc', yes: S3TC_NODE, no: PVRTC_NODE } } },
	},
};
const UASTC_TREE: Branch = {
	option: 'forceRGBA',
	yes: RGBA8_LEAF,
	no: {
		option: 'forceR8',
		yes: { transcodeFormat: R8, engineFormat: 0x8229, roundToMultiple4: false },
		no: {
			option: 'forceRG8',
			yes: { transcodeFormat: RG8, engineFormat: 0x822b, roundToMultiple4: false },
			no: {
				cap: 'astc',
				yes: { transcodeFormat: ASTC, engineFormat: 0x93b0 },
				no: {
					cap: 'bptc',
					yes: BC7_LEAF,
					no: {
						option: 'useRGBAIfASTCBC7NotAvailableWhenUASTC',
						yes: RGBA8_LEAF,
						no: { cap: 'etc2', yes: ETC2_NODE, no: { cap: 'etc1', yes: ETC1_LEAF, no: { cap: 's3tc', yes: S3TC_NODE, no: PVRTC_NODE } } },
					},
				},
			},
		},
	},
};

const isPowerOfTwo = (value: number) => value !== 0 && (value & (value - 1)) === 0;

function decide(node: Node | undefined, info: TextureInfo, caps: any, options: any, picked?: Leaf): Leaf | undefined {
	while (node) {
		if ('engineFormat' in node) {
			return node;
		}
		const branch = node as Branch;
		const matches = (branch.cap === undefined || !!caps[branch.cap]) && (branch.option === undefined || !!options[branch.option]) && (branch.alpha === undefined || info.hasAlpha === branch.alpha) && (branch.needsPowerOfTwo === undefined || (isPowerOfTwo(info.width) && isPowerOfTwo(info.height)) === branch.needsPowerOfTwo) && (branch.transcodeFormat === undefined || [branch.transcodeFormat].flat().includes(picked?.transcodeFormat));
		node = matches ? branch.yes : branch.no;
	}
	return picked;
}

const VK_FORMAT_UNDEFINED = 0;
const VK_FORMAT_R8G8B8A8_UNORM = 37;
const VK_FORMAT_R8G8B8A8_SRGB = 43;
const SUPERCOMPRESSION_ZSTD = 2;
const HEADER_SIZE = 80;
const LEVEL_SIZE = 24;
const DFD_CHANNEL_ALPHA = 15;

/** Babylon also takes KTX2 files with plain RGBA8 texels. */
function readRGBA(data: Uint8Array) {
	const view = new DataView(data.buffer, data.byteOffset, data.byteLength);
	const u32 = (offset: number) => view.getUint32(offset, true);
	const [vkFormat, , width, height, depth, layers, faces, levels, supercompression, dfd, dfdSize] = Array.from({ length: 11 }, (_, i) => u32(12 + i * 4));
	if ((vkFormat !== VK_FORMAT_R8G8B8A8_UNORM && vkFormat !== VK_FORMAT_R8G8B8A8_SRGB) || depth > 0 || faces > 1) {
		throw new Error(`Unsupported KTX2 file (vkFormat ${vkFormat})`);
	}
	const layerCount = Math.max(1, layers);
	const mipmaps = [];
	for (let level = 0; level < Math.max(1, levels); level++) {
		const entry = HEADER_SIZE + level * LEVEL_SIZE;
		const bytes = data.subarray(u32(entry), u32(entry) + u32(entry + 8));
		const texels = supercompression === SUPERCOMPRESSION_ZSTD ? decompressZstd(bytes, u32(entry + 16)) : bytes.slice();
		const [w, h] = [Math.max(1, width >> level), Math.max(1, height >> level)];
		for (let layerIndex = 0; layerIndex < layerCount; layerIndex++) {
			mipmaps.push({ data: texels.subarray(layerIndex * w * h * 4, (layerIndex + 1) * w * h * 4), width: w, height: h, layerIndex });
		}
	}
	// After the DFD's 4-byte size and 24-byte block header, 16 bytes a sample with the channel in the fourth.
	let hasAlpha = false;
	for (let sample = dfd + 28; sample < dfd + dfdSize; sample += 16) {
		hasAlpha ||= (view.getUint8(sample + 3) & 15) === DFD_CHANNEL_ALPHA;
	}
	return { width, height, transcodedFormat: RGBA8_LEAF.engineFormat, mipmaps, layerCount, isInGammaSpace: vkFormat === VK_FORMAT_R8G8B8A8_SRGB, hasAlpha, transcoderName: 'native' };
}

async function decode(data: Uint8Array, caps: any, options: any) {
	const isKTX2 = data.length >= HEADER_SIZE && data[1] === 0x4b && data[5] === 0x32;
	if (isKTX2 && new DataView(data.buffer, data.byteOffset).getUint32(12, true) !== VK_FORMAT_UNDEFINED) {
		return readRGBA(data);
	}
	const info = requireTextureInfo(data);
	if (info.faces > 1) {
		throw new Error('Cube textures are not currently supported');
	}
	const kind = info.encoding === TextureEncoding.ETC1S ? 'ETC1S' : 'UASTC';
	let leaf = decide(kind === 'ETC1S' ? ETC1S_TREE : UASTC_TREE, info, caps, options);
	leaf = decide(options.transcodeFormatDecisionTree?.[kind], info, caps, options, leaf) ?? leaf;
	const { images, width, height } = await transcodeTexture(data, TARGETS[leaf.transcodeFormat], info);
	const layerCount = Math.max(1, info.layers);
	const mipmaps = images[0].flatMap((level) => {
		const size = level.data.length / layerCount;
		return Array.from({ length: layerCount }, (_, layerIndex) => ({ data: level.data.subarray(layerIndex * size, (layerIndex + 1) * size), width: level.width, height: level.height, layerIndex }));
	});
	const round = (size: number) => ((leaf.roundToMultiple4 ?? true) ? (size + 3) & ~3 : size);
	return { width: round(width), height: round(height), transcodedFormat: leaf.engineFormat, mipmaps, layerCount, isInGammaSpace: info.srgb, hasAlpha: info.hasAlpha, transcoderName: 'native' };
}

class DecoderWorker extends NativeWorker {
	private defaults: any;

	postMessage({ action, data, caps, options }: any) {
		if (action === 'setDefaultDecoderOptions') {
			this.defaults = options;
		} else if (action === 'decode') {
			decode(data, caps, { ...options, ...this.defaults }).then(
				(decodedData) => this.send({ action: 'decoded', success: true, decodedData }),
				(error) => this.send({ action: 'decoded', success: false, msg: error.message }),
			);
		}
	}
}

/** For `KhronosTextureContainer2.WorkerPool`. */
export const ktx2WorkerPool: any = {
	push(action: (worker: any, onComplete: () => void) => void) {
		action(new DecoderWorker(), () => {});
	},
	dispose() {},
};

/** Makes these Babylon classes decode natively. Call it before loading a model. */
export function useNativeDecoders({ KhronosTextureContainer2, MeshoptCompression }: { KhronosTextureContainer2?: any; MeshoptCompression?: any }) {
	if (KhronosTextureContainer2) {
		KhronosTextureContainer2.WorkerPool = ktx2WorkerPool;
	}
	if (MeshoptCompression) {
		MeshoptCompression._Default = {
			decodeGltfBufferAsync: (source: Uint8Array, count: number, stride: number, mode: string, filter?: string) => MeshoptDecoder.decodeGltfBufferAsync(count, stride, source, mode, filter),
			dispose() {},
		};
	}
}
