import { ImageAsset, fromSvgSource } from '../ImageAsset';
import { GPUTextureUsage, native_ } from './Constants';
import { GPUBuffer } from './GPUBuffer';
import { GPUCommandBuffer } from './GPUCommandBuffer';
import { GPUImageCopyExternalImage, GPUImageCopyTexture, GPUImageCopyTextureTagged, GPUImageDataLayout } from './Interfaces';
import { GPUExtent3D } from './Types';
import { isCanvasView, isOffscreenCanvas } from '../Canvas/utils';
import { elementAsset, resolveElementSource } from '../Canvas/drawable/common';

const _singleCommandBuffer: any[] = [null];

export class GPUQueue {
	[native_]: any;

	get label() {
		return this[native_]?.label ?? '';
	}

	static fromNative(value: any) {
		if (value) {
			const ret = new GPUQueue();
			ret[native_] = value;
			return ret;
		}
		return null;
	}

	/** Set by GPUDevice when it hands out the queue. */
	private _device: any;

	/**
	 * Point `into` at the video's current frame, preferring one already on the GPU.
	 *
	 * Returns whatever must stay referenced until the native call has been made --
	 * releasing it early frees the texture out from under the blit.
	 */
	private _takeVideoFrame(video: any, into: GPUImageCopyExternalImage, destination: GPUImageCopyTextureTagged): unknown {
		if (typeof video.getGPUFrameTexture === 'function') {
			// Apple needs the MTLDevice its texture cache was built on, Windows the adapter the
			// frames are shared on; Android ignores it.
			const device = this._device?.__frameDevice ?? 0;
			// The blit renders into the destination, so without RENDER_ATTACHMENT it has
			// to fall through to the upload path rather than fail validation.
			const renderable = ((destination?.texture as any)?.usage ?? 0) & GPUTextureUsage.RENDER_ATTACHMENT;
			if (renderable !== 0 && video.supportsGPUFrames?.(device)) {
				const frame = video.getGPUFrameTexture(device);
				if (frame) {
					(into as any).nativeTexture = frame.texturePointer;
					(into as any).width = frame.width;
					(into as any).height = frame.height;
					return frame;
				}
				// Importable, but no new frame decoded -- skip rather than re-send the last.
				return undefined;
			}
		}

		const frame = video.getVideoFrameData();
		if (frame) {
			into.source = frame;
		}
		return undefined;
	}

	drawElementImageToTexture(source: { source: any; sourceX?: number; sourceY?: number; sourceWidth?: number; sourceHeight?: number }, destination: GPUImageCopyTextureTagged & { size?: GPUExtent3D }) {
		const element = source?.source;
		const resolved = resolveElementSource(null, element, 'drawElementImageToTexture');
		const cropped = source.sourceX !== undefined || source.sourceY !== undefined || source.sourceWidth !== undefined || source.sourceHeight !== undefined;
		const crop = cropped
			? {
					x: source.sourceX ?? 0,
					y: source.sourceY ?? 0,
					width: source.sourceWidth ?? resolved.width - (source.sourceX ?? 0),
					height: source.sourceHeight ?? resolved.height - (source.sourceY ?? 0),
				}
			: null;
		const { size, ...target } = destination as any;
		let width: number | undefined;
		let height: number | undefined;
		if (Array.isArray(size)) {
			width = size[0];
			height = size[1] ?? 1;
		} else if (size) {
			width = size.width;
			height = size.height ?? 1;
		}
		const whole = !crop && (width === undefined || width === resolved.width) && (height === undefined || height === resolved.height);
		const renderable = ((destination?.texture as any)?.usage ?? 0) & GPUTextureUsage.RENDER_ATTACHMENT;
		const snapshot = whole && renderable ? resolved.nativeSnapshot?.() : null;
		if (snapshot) {
			try {
				const pointer = __ANDROID__ ? snapshot.getTexturePointer() : snapshot.texturePointer;
				if (pointer && String(pointer) !== '0') {
					this.copyExternalImageToTexture({ nativeTexture: pointer, width: resolved.width, height: resolved.height } as never, target, { width: resolved.width, height: resolved.height, depthOrArrayLayers: 1 });
					return;
				}
			} finally {
				snapshot.close?.();
			}
		}
		const image = elementAsset(resolved, 'drawElementImageToTexture', crop, width, height);
		this.copyExternalImageToTexture({ source: image.asset as never }, target, { width: image.width, height: image.height, depthOrArrayLayers: 1 });
	}

	copyExternalImageToTexture(source: GPUImageCopyExternalImage, destination: GPUImageCopyTextureTagged, copySize: GPUExtent3D) {
		const src: GPUImageCopyExternalImage = {
			source: undefined,
		};

		// Hold explicit GC roots for all JS wrapper objects until after the native call.
		let _keepAlive: unknown;
		// A video frame this call took ownership of, released once the upload is issued.
		let _frame: any;

		if (source.source) {
			const svgAsset = fromSvgSource(source.source);
			if (svgAsset instanceof ImageAsset && svgAsset !== source.source) {
				source = { ...source, source: svgAsset as never };
			}
			if (source.source instanceof ImageBitmap) {
				_keepAlive = source.source;
				src.source = (source.source as any).native;
			} else if (source.source instanceof ImageData) {
				_keepAlive = source.source;
				src.source = (source.source as any).native;
			} else if (source.source instanceof ImageAsset) {
				_keepAlive = source.source;
				src.source = source.source.native;
			} else if (typeof source.source.tagName === 'string' && (source.source.tagName === 'IMG' || source.source.tagName === 'IMAGE')) {
				if (source.source._asset instanceof ImageAsset) {
					_keepAlive = source.source._asset;
					src.source = source.source._asset.native;
				}
			} else if (typeof source.source.tagName === 'string' && (source.source.tagName === 'VID' || source.source.tagName === 'VIDEO') && source.source._video && typeof source.source._video.getVideoFrameData === 'function') {
				_frame = this._takeVideoFrame(source.source._video, src, destination);
				_keepAlive = _frame;
			} else if (source.source && typeof source.source.getVideoFrameData === 'function') {
				_frame = this._takeVideoFrame(source.source, src, destination);
				_keepAlive = _frame;
			} else if (source.source?._type === '2d' || source.source?._type?.indexOf('webgl') > -1 || source.source?._type === 'webgpu') {
				_keepAlive = source.source;
				src.source = (source.source as any).native;
			} else if (isCanvasView(source.source) || isOffscreenCanvas(source.source)) {
				_keepAlive = source.source;
				src.source = source.source.native;
			} else if (typeof source.source.tagName === 'string' && source.source.tagName === 'CANVAS') {
				if (isCanvasView(source.source._canvas)) {
					_keepAlive = source.source._canvas;
					src.source = source.source._canvas.native;
				}
			}
		}

		if ((source as any).nativeTexture) {
			(src as any).nativeTexture = (source as any).nativeTexture;
			(src as any).width = (source as any).width;
			(src as any).height = (source as any).height;
		}

		if (typeof source.flipY === 'boolean') {
			src.flipY = source.flipY;
		}

		if (source.origin) {
			src.origin = { ...source.origin };
		}

		const dst: GPUImageCopyTextureTagged = {
			texture: destination.texture[native_],
		};

		if (destination.aspect) {
			dst.aspect = destination.aspect;
		}

		if (destination.colorSpace) {
			dst.colorSpace = destination.colorSpace;
		}

		if (typeof destination.mipLevel === 'number') {
			dst.mipLevel = destination.mipLevel;
		}

		if (destination.origin) {
			dst.origin = { ...destination.origin };
		}

		if (typeof destination.premultipliedAlpha === 'boolean') {
			dst.premultipliedAlpha = destination.premultipliedAlpha;
		}

		let size: GPUExtent3D;

		if (Array.isArray(copySize)) {
			size = {
				width: copySize[0],
				height: copySize[1] ?? 1,
				depthOrArrayLayers: copySize[2] ?? 1,
			};
		} else {
			size = {
				//@ts-ignore
				width: 0,
				height: 1,
				depthOrArrayLayers: 1,
				...copySize,
			};
		}

		this[native_].copyExternalImageToTexture(src, dst, size);

		// Release only after the upload is issued: on Android the frame pins one of the
		// decoder's images and the reader starves without it.
		if (typeof _frame?.close === 'function') {
			_frame.close();
		}
		void _keepAlive;
	}

	submit(commands: GPUCommandBuffer[]) {
		if (!Array.isArray(commands) || commands.length === 0) {
			return;
		}
		if (commands.length === 1) {
			const command = commands[0] as any;
			const nativeCommand = command?.[native_];
			if (nativeCommand) {
				_singleCommandBuffer[0] = nativeCommand;
				try {
					this[native_].submit(_singleCommandBuffer);
				} finally {
					_singleCommandBuffer[0] = null;
				}
				nativeCommand.destroy?.();
				command[native_] = null;
			}
			return;
		}
		const nativeCommands = new Array(commands.length);
		for (let i = 0; i < commands.length; i++) {
			nativeCommands[i] = commands[i]?.[native_];
		}
		this[native_].submit(nativeCommands);
		for (let i = 0; i < commands.length; i++) {
			const command = commands[i] as any;
			command?.[native_]?.destroy?.();
			if (command) {
				command[native_] = null;
			}
		}
	}

	onSubmittedWorkDone() {
		return new Promise<void>((resolve, reject) => {
			this[native_].onSubmittedWorkDone(() => {
				resolve();
			});
		});
	}

	private alignTo4(n: number) {
		return (n + 3) & ~3;
	}

	writeBuffer(buffer: GPUBuffer, bufferOffset: number, data: BufferSource | Array<number>, dataOffset: number = 0, size?: number) {
		if (!data) return;

		// WebGPU spec: when `data` is a TypedArray, `dataOffset` and `size` are in
		// elements. When `data` is an ArrayBuffer or DataView, they are in bytes.
		// Native expects bytes — so we normalize here.
		if (dataOffset < 0) dataOffset = 0;

		if (Array.isArray(data)) {
			const u8 = new Uint8Array(data);
			const availableBytes = Math.max(0, u8.byteLength - dataOffset);
			let writeBytes = size === undefined ? availableBytes : size;
			if (writeBytes < 0) writeBytes = 0;
			if (writeBytes > availableBytes) writeBytes = availableBytes;
			if (writeBytes === 0) return;

			const needsPad = (bufferOffset & 3) !== 0 || (writeBytes & 3) !== 0;
			if (needsPad) {
				const padded = new Uint8Array(this.alignTo4(writeBytes));
				padded.set(u8.subarray(dataOffset, dataOffset + writeBytes));
				this[native_].writeBuffer(buffer?.[native_], bufferOffset ?? 0, padded, 0, padded.byteLength);
			} else {
				this[native_].writeBuffer(buffer?.[native_], bufferOffset ?? 0, u8, dataOffset, writeBytes);
			}
			return;
		}

		if (data instanceof ArrayBuffer) {
			const availableBytes = Math.max(0, data.byteLength - dataOffset);
			let writeBytes = size === undefined ? availableBytes : size;
			if (writeBytes < 0) writeBytes = 0;
			if (writeBytes > availableBytes) writeBytes = availableBytes;
			if (writeBytes === 0) return;

			const needsPad = (bufferOffset & 3) !== 0 || (writeBytes & 3) !== 0;
			if (needsPad) {
				const padded = new Uint8Array(this.alignTo4(writeBytes));
				padded.set(new Uint8Array(data, dataOffset, writeBytes));
				this[native_].writeBuffer(buffer?.[native_], bufferOffset ?? 0, padded, 0, padded.byteLength);
			} else {
				this[native_].writeBuffer(buffer?.[native_], bufferOffset ?? 0, data, dataOffset, writeBytes);
			}
			return;
		}

		const view = data as ArrayBufferView;
		if (!ArrayBuffer.isView(view)) return;

		const isTyped = !(view instanceof DataView);
		const elemSize = isTyped ? ((view as any).BYTES_PER_ELEMENT ?? 1) : 1;

		const dataByteOffset = dataOffset * elemSize;
		const availableBytes = Math.max(0, view.byteLength - dataByteOffset);
		let writeBytes = size === undefined ? availableBytes : size * elemSize;
		if (writeBytes < 0) writeBytes = 0;
		if (writeBytes > availableBytes) writeBytes = availableBytes;

		if (writeBytes === 0) return;

		// wgpu requires 4-byte alignment of bufferOffset and total size.
		const needsPad = (bufferOffset & 3) !== 0 || (writeBytes & 3) !== 0;
		if (needsPad) {
			const u8 = new Uint8Array(view.buffer, view.byteOffset + dataByteOffset, writeBytes);
			const padded = new Uint8Array(this.alignTo4(writeBytes));
			padded.set(u8);
			this[native_].writeBuffer(buffer?.[native_], bufferOffset ?? 0, padded, 0, padded.byteLength);
		} else {
			this[native_].writeBuffer(buffer?.[native_], bufferOffset ?? 0, view, dataByteOffset, writeBytes);
		}
	}

	writeTexture(destination: GPUImageCopyTexture, data: BufferSource, dataLayout: GPUImageDataLayout, size: GPUExtent3D) {
		const dst: GPUImageCopyTexture = {
			...destination,
			texture: destination.texture[native_],
		};
		let ext: GPUExtent3D;
		if (Array.isArray(size)) {
			ext = {
				width: size[0],
				height: size[1] ?? 1,
				depthOrArrayLayers: size[2] ?? 1,
			};
		} else {
			ext = { ...size };
		}
		this[native_].writeTexture(dst, data, dataLayout, ext);
	}
}
