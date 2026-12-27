// The parts of packages/canvas/WebGPU that XRGPUBinding uses, over the addon.
import { CanvasModule } from './addon.mjs';

export const TextureUsage = { COPY_SRC: 0x1, COPY_DST: 0x2, TEXTURE_BINDING: 0x4, RENDER_ATTACHMENT: 0x10 };
const BufferUsage = { MAP_READ: 0x1, COPY_DST: 0x8 };

/** Null without a GPU. */
export async function requestXRDevice() {
	const gpu = new CanvasModule.GPU();
	const adapter = await new Promise((resolve) => gpu.requestAdapter({ xrCompatible: true }, (_error, found) => resolve(found)));
	if (!adapter) {
		return null;
	}
	const native = await new Promise((resolve, reject) => adapter.requestDevice({}, (error, device) => (error ? reject(error) : resolve(device))));
	const errors = [];
	native.setuncapturederror((_type, message) => errors.push(message));
	return {
		native,
		errors,
		limits: native.limits,
		__xrCompatible: true,
		__wrapTexture: (texture) => texture,
		createTexture: ({ size: [width, height, depthOrArrayLayers], ...rest }) => native.createTexture({ mipLevelCount: 1, sampleCount: 1, dimension: '2d', viewFormats: [], width, height, depthOrArrayLayers, ...rest }),
	};
}

/** Clears what `subImage` covers to `color`, with its depth texture attached if it has one. */
export function clear(encoder, subImage, [r, g, b, a]) {
	const view = subImage.getViewDescriptor();
	const pass = encoder.beginRenderPass({
		colorAttachments: [{ view: subImage.colorTexture.createView(view), loadOp: 'clear', storeOp: 'store', clearValue: { r, g, b, a } }],
		depthStencilAttachment: subImage.depthStencilTexture ? { view: subImage.depthStencilTexture.createView(view), depthLoadOp: 'clear', depthClearValue: 1, depthStoreOp: 'store' } : undefined,
	});
	pass.end();
}

/** Copies the middle pixel of each array layer; the result reads them once submitted. */
export function copyPixels(device, encoder, texture) {
	const buffer = device.native.createBuffer({ size: 512, usage: BufferUsage.MAP_READ | BufferUsage.COPY_DST });
	for (let layer = 0; layer < texture.depthOrArrayLayers; layer++) {
		encoder.copyTextureToBuffer({ texture, mipLevel: 0, origin: { x: texture.width >> 1, y: texture.height >> 1, z: layer } }, { buffer, offset: layer * 256, bytesPerRow: 256, rowsPerImage: 1 }, { width: 1, height: 1, depthOrArrayLayers: 1 });
	}
	return async () => {
		await buffer.mapAsync(1, 0, 512);
		const bytes = new Uint8Array(buffer.getMappedRange(0, 512));
		const pixels = [0, 256].slice(0, texture.depthOrArrayLayers).map((at) => [...bytes.slice(at, at + 4)]);
		buffer.unmap();
		return pixels;
	};
}
