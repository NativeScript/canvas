import { fromObject, Observable } from '@nativescript/core';
import { GPUBuffer } from './GPUBuffer';
import { GPUTexture } from './GPUTexture';
import { adapter_, native_, GPUBufferUsage } from './Constants';
import { GPUShaderModule } from './GPUShaderModule';
import { GPUQueue } from './GPUQueue';
import { GPUPipelineLayout } from './GPUPipelineLayout';
import { parseBindGroupDescriptor, parseComputePipelineDescriptor, parseRenderPipelineDescriptor, parseVertexFormat } from './Utils';
import { GPURenderPipeline } from './GPURenderPipeline';
import { GPUCommandEncoder } from './GPUCommandEncoder';
import { GPUDeviceLostInfo, GPUInternalError, GPUOutOfMemoryError, GPUValidationError } from './Errors';
import { GPUBindGroup } from './GPUBindGroup';
import { GPUBindGroupLayout } from './GPUBindGroupLayout';
import { GPUTextureView } from './GPUTextureView';
import { GPUSampler } from './GPUSampler';
import { GPUExternalTexture } from './GPUExternalTexture';
import type { GPUAddressMode, GPUCompareFunction, GPUErrorFilter, GPUFilterMode, GPUMipmapFilterMode, GPUQueryType, GPUTextureFormat, GPUTextureSampleType, GPUTextureViewDimension } from './Types';
import type { GPUBindGroupDescriptor, GPUBindGroupLayoutDescriptor, GPUBindGroupLayoutEntry, GPUComputePipelineDescriptor, GPUDepthStencilState, GPUExternalTextureBindingLayout, GPUFragmentState, GPUMultisampleState, GPUPrimitiveState, GPUProgrammableStage, GPURenderPipelineDescriptor, GPUVertexState } from './Interfaces';
import { GPUComputePipeline } from './GPUComputePipeline';
import { GPUQuerySet } from './GPUQuerySet';
import { GPURenderBundleEncoder } from './GPURenderBundleEncoder';
import { GPUAdapter, GPUSupportedFeatures } from './GPUAdapter';
import { GPUBlas, GPUTlas } from './GPUAccelerationStructure';
import type { GPUBlasDescriptor, GPUTlasDescriptor } from './GPUAccelerationStructure';

const WGSL_CAPTURE: Array<{ time: number; code: string; fixed?: string; stack?: string }> = [];
export function getCapturedWGSL() {
	return WGSL_CAPTURE.slice();
}

function fixup_shader_code(code: string) {
	let ret = `${code}`;
	// if (!ret.includes('#storage')) {
	// 	if (ret.includes('atomic_storage')) ret = '#storage atomic_storage array<atomic<i32>>\n\n' + ret;
	// 	if (ret.includes('float_storage')) ret = '#storage float_storage array<vec4<f32>>\n\n' + ret;
	// }

	// // ret = ret.replace(/@stage\(\s*(vertex|fragment|compute)\s*\)/g, '@$1');
	// // ret = ret.replace(/\bmat([2-4])x([2-4])<\s*f32\s*>\b/g, 'mat$1x$2f');
	// // ret = ret.replace(/\bvec([2-4])<\s*f32\s*>\b/g, 'vec$1f');
	// // ret = ret.replace(/(\d+)u\b/g, '$1');
	// // ret = ret.replace(/^type /gm, 'alias ');
	// // ret = ret.replace(/^let /gm, 'const ');
	// // ret = ret.replace(/alias\s+bool([2-4])\s*=\s*vec\1<\s*bool\s*>\s*;/gm, '');
	// // ret = ret.replace(/alias\s+float([2-4])x([2-4])\s*=\s*mat\1x\2<\s*f32\s*>\s*;/gm, '');

	// // // diagnostic directive is unsupported in older wgpu versions, remove it.
	// // // Also strip the trailing semicolon so no stray `;` is left at module scope.
	// // // ret = ret.replace(/diagnostic\s*\([^)]*\)\s*;?/g, '');

	// // ret = ret.replace(/textureLoad\(\s*[^,]+,\s*[^,]+,\s*[^,]+,\s*0u\s*\)/g, (match) => {
	// // 	return match.replace(/0u/, '0');
	// // });

	return ret;
}

// Doing so because :D
export class EventTarget {
	protected _emitter?: WeakRef<Observable>;

	addEventListener(event: string, handler: any, options: AddEventListenerOptions = {}) {
		const { capture, once } = options;
		if (capture) {
			//   debug("Bubble propagation is not supported");
		}
		if (once) {
			const oldHandler = handler;
			const self = this;
			handler = (...args: any) => {
				oldHandler.call(null, ...args);
				self.removeEventListener(event, handler);
			};
		}
		let emitter: Observable;

		// WeakRef: deref() (V8/JSC), get() (the Android runtime's).
		emitter = this._emitter?.deref?.() ?? this._emitter?.get?.();
		if (emitter !== null && emitter !== undefined) {
			emitter.addEventListener(event, handler, this);
		}
	}

	removeEventListener(event: string, handler?: any) {
		let emitter: Observable;

		// WeakRef: deref() (V8/JSC), get() (the Android runtime's).
		emitter = this._emitter?.deref?.() ?? this._emitter?.get?.();

		if (emitter !== null && emitter !== undefined) {
			emitter.removeEventListener(event, handler);
		}
	}

	dispatchEvent(event) {
		let emitter: Observable;

		// WeakRef: deref() (V8/JSC), get() (the Android runtime's).
		emitter = this._emitter?.deref?.() ?? this._emitter?.get?.();

		if (emitter !== null && emitter !== undefined) {
			emitter.notify({ ...event, eventName: event.type, object: emitter });
		}
	}
}

interface GPUExtent3DDict {
	width: number;
	height?: number /* default=1 */;
	depthOrArrayLayers?: number /* default=1 */;
}
type GPUExtent3D = [number, number, number] | [number, number] | GPUExtent3DDict;

export class GPUDevice extends EventTarget {
	[native_];
	private _lost: Promise<GPUDeviceLostInfo>;
	private _observerable: Observable;
	__destroyed = false;
	__canvasContext: any = null;
	constructor() {
		super();
		this._observerable = fromObject({});
		this._emitter = new WeakRef(this._observerable);
	}

	private _uncapturederror(type: number, message: string) {
		let emitter: Observable;
		emitter = this._emitter?.deref?.() ?? this._emitter?.get?.();

		let error;

		switch (type) {
			case 1:
				// lost
				// noop
				break;
			case 2:
				// oom
				error = new GPUOutOfMemoryError();
				break;
			case 3:
				// validation
				error = new GPUValidationError(message);
				break;
			case 4:
				// internal
				error = new GPUInternalError();
				break;
		}

		if (emitter) {
			const has = emitter.hasListeners('uncapturederror');
			if (has) {
				emitter.notify({
					eventName: 'uncapturederror',
					object: fromObject({}),
					error,
				});
			} else {
				console.error(error);
			}
		} else {
			console.error(error);
		}
	}

	static fromNative(device, adapter: GPUAdapter) {
		if (device) {
			const ret = new GPUDevice();
			device.setuncapturederror(ret._uncapturederror.bind(ret));
			ret[native_] = device;
			ret[adapter_] = adapter;
			ret._lost = new Promise((resolve, reject) => {
				ret[native_].lost
					.then((info) => {
						const ret = new GPUDeviceLostInfo();
						ret[native_] = info;
						resolve(ret);
					})
					.catch((error) => {
						reject(error);
					});
			});
			return ret;
		}
		return null;
	}

	get label() {
		return this[native_]?.label ?? '';
	}

	get lost() {
		return this._lost;
	}

	get native() {
		return this[native_];
	}
	get limits() {
		return this.native.limits;
	}

	get features(): GPUSupportedFeatures {
		return new GPUSupportedFeatures(this.native.features);
	}

	get __xrCompatible(): boolean {
		return this[adapter_]?.__xrCompatible === true;
	}

	__wrapTexture(texture: any): GPUTexture | null {
		return GPUTexture.fromNative(texture);
	}

	destroy() {
		this.__destroyed = true;
		this.native.destroy();
	}

	createBindGroup(descriptor: GPUBindGroupDescriptor) {
		const desc = parseBindGroupDescriptor(descriptor);

		const group = this.native.createBindGroup(desc);

		if (group) {
			return GPUBindGroup.fromNative(group);
		}
		return undefined;
	}

	createBindGroupLayout(descriptor: GPUBindGroupLayoutDescriptor) {
		const groupLayout = this.native.createBindGroupLayout(descriptor);
		if (groupLayout) {
			return GPUBindGroupLayout.fromNative(groupLayout);
		}
		return undefined;
	}

	createBuffer(descriptor: { label?: string; mappedAtCreation?: boolean; size: number; usage: number }) {
		const alignedSize = (descriptor.size + 3) & ~3;

		const buffer = this.native.createBuffer({ ...descriptor, size: alignedSize });
		if (buffer) {
			return GPUBuffer.fromNative(buffer, descriptor.mappedAtCreation);
		}
		return undefined;
	}

	createCommandEncoder(descriptor?: { label?: string }) {
		const encoder = this.native.createCommandEncoder(descriptor);
		return GPUCommandEncoder.fromNative(encoder);
	}

	createComputePipeline(descriptor: GPUComputePipelineDescriptor) {
		const desc = parseComputePipelineDescriptor(descriptor);
		return GPUComputePipeline.fromNative(this.native.createComputePipeline(desc));
	}

	createComputePipelineAsync(descriptor: GPUComputePipelineDescriptor) {
		return new Promise((resolve, reject) => {
			const desc = parseComputePipelineDescriptor(descriptor);

			this.native.createComputePipelineAsync(desc, (error, pipeline) => {
				if (error) {
					reject(error.error);
				} else {
					resolve(GPUComputePipeline.fromNative(pipeline));
				}
			});
		});
	}

	createPipelineLayout(descriptor: { bindGroupLayouts: GPUBindGroupLayout[]; label?: string; immediateSize?: number }) {
		const desc: { bindGroupLayouts: GPUBindGroupLayout[]; label?: string; immediateSize?: number } = {
			immediateSize: descriptor.immediateSize ?? 0,
			bindGroupLayouts: descriptor.bindGroupLayouts.map((layout) => {
				return layout[native_];
			}),
		};

		if (typeof descriptor?.label === 'string') {
			desc.label = descriptor.label;
		}
		return GPUPipelineLayout.fromNative(this.native.createPipelineLayout(desc));
	}

	createBlas(descriptor: GPUBlasDescriptor) {
		return GPUBlas.fromNative(this[native_].createBlas(descriptor), descriptor);
	}

	createTlas(descriptor: GPUTlasDescriptor) {
		return GPUTlas.fromNative(this[native_].createTlas(descriptor));
	}

	createQuerySet(descriptor: { count: number; label?: string; type: GPUQueryType }) {
		const query = this.native.createQuerySet(descriptor);
		return GPUQuerySet.fromNative(query);
	}

	createRenderBundleEncoder(descriptor: { colorFormats: (null | GPUTextureFormat)[]; depthReadOnly?: boolean; depthStencilFormat?: GPUTextureFormat; label?: string; sampleCount?: number; stencilReadOnly?: boolean }) {
		if (__ANDROID__ && Array.isArray(descriptor?.colorFormats)) {
			// Same bgra -> rgba fallback as createTexture and the pipelines, or a bundle can't match the pass it runs in.
			const colorFormats = descriptor.colorFormats.map((format) => (format === 'bgra8unorm' ? 'rgba8unorm' : format === 'bgra8unorm-srgb' ? 'rgba8unorm-srgb' : format));
			descriptor = { ...descriptor, colorFormats };
		}
		return GPURenderBundleEncoder.fromNative(this.native.createRenderBundleEncoder(descriptor));
	}

	createRenderPipeline(descriptor: GPURenderPipelineDescriptor) {
		const desc = parseRenderPipelineDescriptor(descriptor, 'createRenderPipeline');
		const pipeline = this[native_].createRenderPipeline(desc);
		return GPURenderPipeline.fromNative(pipeline);
	}

	createRenderPipelineAsync(descriptor: GPURenderPipelineDescriptor) {
		return new Promise((resolve, reject) => {
			const desc = parseRenderPipelineDescriptor(descriptor, 'createRenderPipelineAsync');
			this[native_].createRenderPipelineAsync(desc, (error, pipeline) => {
				if (error) {
					reject(error.error);
				} else {
					resolve(GPURenderPipeline.fromNative(pipeline));
				}
			});
		});
	}

	createSampler(descriptor?: { addressModeU?: GPUAddressMode; addressModeV?: GPUAddressMode; addressModeW?: GPUAddressMode; compare?: GPUCompareFunction; label?: string; lodMaxClamp?: number; lodMinClamp?: number; magFilter?: GPUFilterMode; maxAnisotropy?: number; minFilter?: GPUFilterMode; mipmapFilter?: GPUMipmapFilterMode }) {
		return GPUSampler.fromNative(this.native.createSampler(descriptor));
	}

	createShaderModule(descriptor: { label?: string; code: string; sourceMap?: object; compilationHints?: any[] }) {
		const module = this.native.createShaderModule({
			label: descriptor?.label,
			code: fixup_shader_code(descriptor.code),
			sourceMap: descriptor?.sourceMap,
			compilationHints: descriptor?.compilationHints,
		});
		return GPUShaderModule.fromNative(module);
	}

	createTexture(descriptor: { label?: string; size: GPUExtent3D; mipLevelCount?: number /* default=1 */; sampleCount?: number /* default=1 */; dimension?: '1d' | '2d' | '3d' /* default="2d" */; format: GPUTextureFormat; usage: number; viewFormats?: any[] /* default=[] */ }) {
		const sizeIsArray = Array.isArray(descriptor.size);

		const opts = {
			label: descriptor?.label,
			mipLevelCount: descriptor?.mipLevelCount ?? 1,
			sampleCount: descriptor?.sampleCount ?? 1,
			dimension: descriptor?.dimension ?? '2d',
			format: descriptor?.format,
			usage: descriptor?.usage,
			viewFormats: descriptor?.viewFormats ?? [],
			width: sizeIsArray ? descriptor.size[0] : (<GPUExtent3DDict>descriptor.size)?.width,
			height: sizeIsArray ? (descriptor.size[1] ?? 1) : ((<GPUExtent3DDict>descriptor.size)?.height ?? 1),
			depthOrArrayLayers: sizeIsArray ? (descriptor.size[2] ?? 1) : ((<GPUExtent3DDict>descriptor.size)?.depthOrArrayLayers ?? 1),
		};

		return GPUTexture.fromNative(this.native.createTexture(opts));
	}

	popErrorScope() {
		return new Promise((resolve, reject) => {
			this.native.popErrorScope((type, message) => {
				switch (type) {
					case 0:
						resolve(null);
						break;
					case 1:
						// should not reach
						// throw internal error
						resolve(new GPUInternalError());
						break;
					case 2:
						resolve(new GPUOutOfMemoryError());
						break;
					case 3:
						resolve(new GPUValidationError(message));
						break;
					case 4:
						resolve(new GPUInternalError());
						break;
				}
			});
		});
	}

	pushErrorScope(filter: GPUErrorFilter) {
		this.native.pushErrorScope(filter);
	}

	private _queue: GPUQueue;
	get queue() {
		if (!this._queue) {
			this._queue = GPUQueue.fromNative(this[native_].queue);
			// The queue needs to reach back here for the zero-copy video upload path,
			// which has to build its texture cache on this device specifically.
			(this._queue as any)._device = this;
		}
		return this._queue;
	}

	// Last import per video, reused until a new frame is decoded.
	private _externalTextures = new WeakMap<object, GPUExternalTexture>();

	importExternalTexture(descriptor: { source: any; label?: string; colorSpace?: 'srgb' | 'display-p3' }): GPUExternalTexture {
		const source = descriptor?.source;
		// The polyfill's <video> element wraps a canvas-media Video; accept either.
		const video = source?._video ?? source;
		if (!video || typeof video.getGPUFrameTexture !== 'function') {
			throw new TypeError(`Failed to execute 'importExternalTexture' on 'GPUDevice': source must be a video element.`);
		}

		const device = this.__frameDevice;
		if (!device || !video.supportsGPUFrames?.(device)) {
			const error: any = new Error(`Failed to execute 'importExternalTexture' on 'GPUDevice': external textures are not supported on this platform yet.`);
			error.name = 'NotSupportedError';
			throw error;
		}

		const frame = video.getGPUFrameTexture(device);
		if (!frame) {
			// No new frame: the previous import is still current.
			const current = this._externalTextures.get(video);
			if (current) {
				return current;
			}
			const error: any = new Error(`Failed to execute 'importExternalTexture' on 'GPUDevice': the video has no frame available yet.`);
			error.name = 'InvalidStateError';
			throw error;
		}

		const imported = this.native.importExternalTexture({
			label: descriptor.label,
			nativeTexture: frame.texturePointer,
			width: frame.width,
			height: frame.height,
		});
		// Frames the import copies are released at once rather than when collected.
		const copied = frame.copiedOnImport === true;
		if (copied) {
			frame.close();
		}
		const texture = GPUExternalTexture.fromNative(imported, copied ? undefined : frame);

		if (!texture) {
			const error: any = new Error(`Failed to execute 'importExternalTexture' on 'GPUDevice': the frame could not be imported.`);
			error.name = 'OperationError';
			throw error;
		}

		this._externalTextures.set(video, texture);
		return texture;
	}

	private _metalDevice: number | undefined;
	/** For videos' GPU frames: the `MTLDevice` on Apple, the adapter LUID on Windows, the device UUID key on Linux (frames are shared per GPU); else 0. */
	get __frameDevice(): number {
		return this.__metalDevice || this.__adapterLuid;
	}

	private _adapterLuid: number | undefined;
	get __adapterLuid(): number {
		if (this._adapterLuid === undefined) {
			try {
				this._adapterLuid = this[native_].__getAdapterLuid?.() ?? 0;
			} catch (e) {
				this._adapterLuid = 0;
			}
		}
		return this._adapterLuid;
	}

	/**
	 * The `MTLDevice` wgpu renders with, as a number, or 0 where there is none (non-Apple
	 * platforms, or an older native build without the binding).
	 */
	get __metalDevice(): number {
		if (this._metalDevice === undefined) {
			try {
				this._metalDevice = this[native_].__getMetalDevicePointer?.() ?? 0;
			} catch (e) {
				this._metalDevice = 0;
			}
		}
		return this._metalDevice;
	}
}
