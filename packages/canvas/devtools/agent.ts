import { Device, Screen, Utils } from '@nativescript/core';
import { CanvasBase } from '../Canvas/common';
import { OffscreenCanvas, OffscreenCanvasRenderingContext2D } from '../OffscreenCanvas';
import { CanvasRenderingContext2D } from '../Canvas2D/CanvasRenderingContext2D';
import { WebGLRenderingContext, WebGLRenderingContextBase } from '../WebGL/WebGLRenderingContext';
import { WebGL2RenderingContextBase } from '../WebGL2/WebGL2RenderingContext/common';
import { WebGL2RenderingContext } from '../WebGL2/WebGL2RenderingContext';
import { ImageBitmap } from '../ImageBitmap';
import { GPUDevice } from '../WebGPU/GPUDevice';
import { GPUBuffer } from '../WebGPU/GPUBuffer';
import { GPUTexture } from '../WebGPU/GPUTexture';
import { GPUCanvasContext } from '../WebGPU/GPUCanvasContext';
import { GPUCommandEncoder } from '../WebGPU/GPUCommandEncoder';
import { GPURenderPassEncoder } from '../WebGPU/GPURenderPassEncoder';
import { GPUComputePassEncoder } from '../WebGPU/GPUComputePassEncoder';
import { GPURenderBundleEncoder } from '../WebGPU/GPURenderBundleEncoder';
import { GPUQueue } from '../WebGPU/GPUQueue';
import { formatArgs, glName, gpuFormatBytes, texelBytes } from './format';
import { DEFAULT_PORT, PROTOCOL_VERSION } from './protocol';
import type { CapturedCall, ContextInfo, ContextKind, FrameCapture, FrameSample, LogEntry, LogLevel, LogSource, MemoryInfo, Methods, Request, ResourceInfo, ResourceKind, TargetInfo } from './protocol';

declare const __APPLE__: boolean, __ANDROID__: boolean, NSBundle: any;

export interface CanvasDevtoolsOptions {
	port?: number;
	bindAll?: boolean;
}

const now: () => number = typeof performance !== 'undefined' && typeof performance.now === 'function' ? () => performance.now() : () => Date.now();

interface TrackedContext {
	ctx: WeakRef<any>;
	canvas: WeakRef<any>;
	info: ContextInfo;
}

interface Capture {
	contextId: number;
	kind: ContextKind;
	max: number;
	checkErrors: boolean;
	started: boolean;
	start: number;
	calls: RawCall[];
	truncated: boolean;
	resolve: (c: FrameCapture) => void;
	reject: (e: Error) => void;
	timer?: any;
}

interface RawCall {
	name: string;
	self: any;
	args: any[];
	t: number;
	durUs: number;
	error?: number;
}

type Restore = () => void;

class Agent {
	private t0 = now();
	private port = -1;
	private connected = false;
	private pump: any;
	private tick: any;
	private restores: Restore[] = [];

	private nextContextId = 1;
	private contexts = new Map<number, TrackedContext>();
	private contextIds = new WeakMap<object, number>();
	private internal = false;

	private nextResourceId = 1;
	private resources = new Map<number, ResourceInfo>();
	private resourceIds = new WeakMap<object, number>();
	private textureLevels = new Map<number, Map<string, number>>();
	private finalizer = new FinalizationRegistry<number>((id) => this.dropResource(id));
	private created: ResourceInfo[] = [];
	private updated = new Set<number>();
	private destroyed: number[] = [];
	private deviceContexts = new WeakMap<object, number>();
	private lastGpuContext = -1;
	private boundBuffers = new WeakMap<object, Map<number, any>>();

	private logs: LogEntry[] = [];

	private framesActive = false;
	private counting = false;
	private samples: FrameSample[] = [];
	private frameCalls: Record<number, number> = {};
	private lastFrame = 0;

	private capture: Capture | null = null;
	private callDepth = 0;
	private unwrapCalls: Restore | null = null;

	get enabled() {
		return this.port !== -1;
	}

	enable(options: CanvasDevtoolsOptions = {}): number {
		if (this.enabled) return this.port;
		const mod = (global as any).CanvasModule;
		if (typeof mod?.__devtoolsStart !== 'function') {
			console.warn('Canvas devtools: this build of the native library has no devtools server.');
			return -1;
		}
		const port = mod.__devtoolsStart(options.port ?? DEFAULT_PORT, !!options.bindAll);
		if (port < 0) {
			console.warn(`Canvas devtools: could not listen on port ${options.port ?? DEFAULT_PORT}.`);
			return -1;
		}
		this.port = port;
		this.installContextHooks();
		this.installResourceHooks();
		this.installErrorHooks();
		this.installAnimationFrame();
		this.pump = setInterval(() => this.poll(), 50);
		this.tick = setInterval(() => this.flush(), 250);
		this.log('info', 'agent', `Listening on port ${port}`);
		return port;
	}

	disable() {
		if (!this.enabled) return;
		clearInterval(this.pump);
		clearInterval(this.tick);
		this.stopCalls();
		this.capture?.reject(new Error('devtools disabled'));
		this.capture = null;
		while (this.restores.length) this.restores.pop()!();
		(global as any).CanvasModule.__devtoolsStop();
		this.port = -1;
		this.connected = false;
	}

	private send(message: object) {
		if (this.connected) (global as any).CanvasModule.__devtoolsSend(JSON.stringify(message));
	}

	private emit(event: string, data: unknown) {
		this.send({ event, data });
	}

	private poll() {
		const raw: string | null = (global as any).CanvasModule.__devtoolsPoll();
		if (!raw) return;
		for (const frame of JSON.parse(raw) as string[]) {
			let msg: any;
			try {
				msg = JSON.parse(frame);
			} catch {
				continue;
			}
			if (msg.__dt === 'open') {
				this.connected = true;
				this.created = [];
				this.updated.clear();
				this.destroyed = [];
				this.emit('target.hello', this.targetInfo());
			} else if (msg.__dt === 'close') {
				this.connected = false;
				this.framesActive = false;
				this.counting = false;
				this.stopCalls();
			} else if (typeof msg.id === 'number' && typeof msg.method === 'string') {
				this.handle(msg);
			}
		}
	}

	private async handle(req: Request) {
		try {
			const result = await this.call(req.method, req.params);
			this.send({ id: req.id, result });
		} catch (e) {
			this.send({ id: req.id, error: String((e as Error)?.message ?? e) });
		}
	}

	private call(method: keyof Methods, params: any): unknown {
		switch (method) {
			case 'target.info':
				return this.targetInfo();
			case 'contexts.list':
				this.refreshContexts(false);
				return [...this.contexts.values()].map((c) => c.info);
			case 'contexts.snapshot':
				return this.snapshotContext(params.id, params.maxSize ?? 320);
			case 'frames.start':
				this.framesActive = true;
				this.counting = !!params?.calls;
				this.samples = [];
				this.lastFrame = 0;
				this.updateCallWrapping();
				return undefined;
			case 'frames.stop':
				this.framesActive = false;
				this.counting = false;
				this.updateCallWrapping();
				return undefined;
			case 'resources.list':
				return [...this.resources.values()].filter((r) => params?.contextId === undefined || r.contextId === params.contextId);
			case 'memory.get':
				return this.memory();
			case 'capture.frame':
				return this.captureFrame(params);
			case 'logs.list':
				return this.logs;
			default:
				throw new Error(`Unknown method ${method}`);
		}
	}

	private targetInfo(): TargetInfo {
		let appId = '';
		try {
			if (__APPLE__) appId = NSBundle.mainBundle.bundleIdentifier;
			else if (__ANDROID__) appId = Utils.android.getApplicationContext().getPackageName();
		} catch {}
		let canvasVersion = '';
		try {
			canvasVersion = require('../package.json').version;
		} catch {}
		const screen = Screen.mainScreen;
		return {
			protocol: PROTOCOL_VERSION,
			canvasVersion,
			appId,
			platform: String(Device.os ?? '').toLowerCase(),
			osVersion: String(Device.osVersion ?? ''),
			model: String(Device.model ?? ''),
			screen: { width: screen.widthPixels, height: screen.heightPixels, scale: screen.scale },
			now: this.time(),
		};
	}

	private time() {
		return now() - this.t0;
	}

	log(level: LogLevel, source: LogSource, message: string, contextId?: number) {
		const entry: LogEntry = { t: this.time(), level, source, message, contextId };
		this.logs.push(entry);
		if (this.logs.length > 500) this.logs.shift();
		this.emit('log', entry);
	}

	private patch(target: any, key: string, make: (original: any) => any) {
		const desc = target && Object.getOwnPropertyDescriptor(target, key);
		if (!desc || typeof desc.value !== 'function') return;
		Object.defineProperty(target, key, { ...desc, value: make(desc.value) });
		this.restores.push(() => Object.defineProperty(target, key, desc));
	}

	// WebGL2's leaf wrappers (source-offsets.ts) call the base methods they saw at load: patch every level.
	private patchGL(protos: any[], key: string, make: (original: any) => any) {
		for (const proto of protos) this.patch(proto, key, make);
	}

	private installContextHooks() {
		const agent = this;
		for (const [proto, offscreen] of [
			[CanvasBase.prototype, false],
			[OffscreenCanvas.prototype, true],
		] as const) {
			this.patch(
				proto,
				'getContext',
				(original) =>
					function (this: any, type: string, attributes?: any) {
						const ctx = original.call(this, type, attributes);
						if (ctx && !agent.internal && !agent.contextIds.has(ctx)) agent.register(ctx, this, type, offscreen);
						return ctx;
					},
			);
		}
		this.patch(
			GPUCanvasContext.prototype,
			'configure',
			(original) =>
				function (this: any, options: any) {
					const id = agent.contextIds.get(this);
					if (id !== undefined && options?.device) {
						agent.deviceContexts.set(options.device, id);
						agent.lastGpuContext = id;
					}
					return original.call(this, options);
				},
		);
	}

	private register(ctx: any, canvas: any, type: string, offscreen: boolean) {
		const kind: ContextKind = type.endsWith('webgl2') ? 'webgl2' : type.endsWith('webgl') ? 'webgl' : (type as ContextKind);
		const id = this.nextContextId++;
		this.contextIds.set(ctx, id);
		let renderer: string | undefined;
		if (kind === 'webgl' || kind === 'webgl2') {
			try {
				renderer = String(ctx.getParameter(ctx.RENDERER));
			} catch {}
		}
		let attributes: Record<string, unknown> = {};
		try {
			attributes = { ...(ctx.getContextAttributes?.() ?? {}) };
		} catch {}
		const info: ContextInfo = {
			id,
			kind,
			width: canvas.width ?? 0,
			height: canvas.height ?? 0,
			clientWidth: offscreen ? 0 : (canvas.clientWidth ?? 0),
			clientHeight: offscreen ? 0 : (canvas.clientHeight ?? 0),
			attributes,
			offscreen,
			lost: false,
			createdAt: this.time(),
			renderer,
		};
		this.contexts.set(id, { ctx: new WeakRef(ctx), canvas: new WeakRef(canvas), info });
		if (kind === 'webgpu') this.lastGpuContext = id;
		this.emit('context.created', info);
	}

	private refreshContexts(emit: boolean) {
		for (const [id, tracked] of this.contexts) {
			const ctx = tracked.ctx.deref();
			const canvas = tracked.canvas.deref();
			if (!ctx || !canvas) {
				this.contexts.delete(id);
				if (emit) this.emit('context.destroyed', { id });
				continue;
			}
			const info = tracked.info;
			let lost = false;
			try {
				lost = !!ctx.isContextLost?.();
			} catch {}
			const width = canvas.width ?? 0;
			const height = canvas.height ?? 0;
			const clientWidth = info.offscreen ? 0 : (canvas.clientWidth ?? 0);
			const clientHeight = info.offscreen ? 0 : (canvas.clientHeight ?? 0);
			if (width !== info.width || height !== info.height || clientWidth !== info.clientWidth || clientHeight !== info.clientHeight || lost !== info.lost) {
				if (lost !== info.lost) this.log(lost ? 'warn' : 'info', info.kind === 'webgpu' ? 'webgpu' : 'webgl', lost ? 'Context lost' : 'Context restored', id);
				Object.assign(info, { width, height, clientWidth, clientHeight, lost });
				if (emit) this.emit('context.updated', info);
			}
		}
	}

	private flush() {
		this.refreshContexts(true);
		if (!this.connected) return;
		if (this.created.length || this.updated.size || this.destroyed.length) {
			const updated: ResourceInfo[] = [];
			for (const id of this.updated) {
				const r = this.resources.get(id);
				if (r) updated.push(r);
			}
			this.emit('resources', { created: this.created, updated, destroyed: this.destroyed });
			this.created = [];
			this.updated.clear();
			this.destroyed = [];
		}
		if (this.samples.length) {
			this.emit('frames', { samples: this.samples });
			this.samples = [];
		}
	}

	private snapshot(canvas: any, maxSize: number) {
		const width = canvas.width ?? 0;
		const height = canvas.height ?? 0;
		const scale = Math.min(1, maxSize / Math.max(width, height, 1));
		if (scale < 1) {
			const w = Math.max(1, Math.round(width * scale));
			const h = Math.max(1, Math.round(height * scale));
			try {
				this.internal = true;
				const thumb = new OffscreenCanvas(w, h);
				const ctx = thumb.getContext('2d') as any;
				ctx.drawImage(canvas, 0, 0, w, h);
				return { image: (thumb as any)._toDataURL('image/png', 1) as string, width: w, height: h };
			} catch {
				// Not every source can be drawn yet (WebGPU on some hosts); send it full size.
			} finally {
				this.internal = false;
			}
		}
		return { image: canvas.toDataURL('image/png') as string, width, height };
	}

	private snapshotContext(id: number, maxSize: number) {
		const canvas = this.contexts.get(id)?.canvas.deref();
		if (!canvas) throw new Error(`No context ${id}`);
		return this.snapshot(canvas, maxSize);
	}

	private addResource(obj: object, kind: ResourceKind, contextId: number, extra: Partial<ResourceInfo> = {}) {
		if (!obj || typeof obj !== 'object' || this.resourceIds.has(obj)) return;
		const id = this.nextResourceId++;
		const info: ResourceInfo = { id, contextId, kind, bytes: 0, createdAt: this.time(), ...extra };
		this.resourceIds.set(obj, id);
		this.resources.set(id, info);
		this.finalizer.register(obj, id, obj);
		if (this.connected) this.created.push(info);
	}

	private destroyResource(obj: object) {
		const id = obj && this.resourceIds.get(obj);
		if (id === undefined) return;
		this.finalizer.unregister(obj);
		this.resourceIds.delete(obj);
		this.dropResource(id);
	}

	private dropResource(id: number) {
		if (!this.resources.delete(id)) return;
		this.textureLevels.delete(id);
		this.updated.delete(id);
		if (this.connected) this.destroyed.push(id);
	}

	private resize(obj: object, bytes: number, extra: Partial<ResourceInfo> = {}) {
		const id = obj && this.resourceIds.get(obj);
		const info = id !== undefined ? this.resources.get(id) : undefined;
		if (!info) return;
		Object.assign(info, extra, { bytes });
		if (this.connected) this.updated.add(info.id);
	}

	private setTextureLevel(texture: any, key: string, bytes: number, width?: number, height?: number) {
		const id = texture && this.resourceIds.get(texture);
		if (id === undefined) return;
		let levels = this.textureLevels.get(id);
		if (!levels) this.textureLevels.set(id, (levels = new Map()));
		levels.set(key, bytes);
		let total = 0;
		for (const b of levels.values()) total += b;
		const extra: Partial<ResourceInfo> = {};
		if (key.endsWith(':0') && width !== undefined) Object.assign(extra, { width, height });
		this.resize(texture, total, extra);
	}

	private installResourceHooks() {
		const agent = this;
		const gl = [WebGLRenderingContextBase.prototype, WebGL2RenderingContextBase.prototype, WebGLRenderingContext.prototype, WebGL2RenderingContext.prototype];
		const gl2 = [WebGL2RenderingContextBase.prototype, WebGL2RenderingContext.prototype];
		const kinds: [string, ResourceKind, any][] = [
			['Texture', 'texture', gl],
			['Buffer', 'buffer', gl],
			['Framebuffer', 'framebuffer', gl],
			['Renderbuffer', 'renderbuffer', gl],
			['Program', 'program', gl],
			['Shader', 'shader', gl],
			['VertexArray', 'vertexarray', gl2],
		];
		for (const [name, kind, proto] of kinds) {
			this.patchGL(
				proto,
				`create${name}`,
				(original) =>
					function (this: any, ...args: any[]) {
						const obj = original.apply(this, args);
						agent.addResource(obj, kind, agent.contextIds.get(this) ?? -1);
						return obj;
					},
			);
			this.patchGL(
				proto,
				`delete${name}`,
				(original) =>
					function (this: any, obj: any) {
						agent.destroyResource(obj);
						return original.call(this, obj);
					},
			);
		}

		const CUBE_FACES_FIRST = 0x8515;
		const CUBE_FACES_LAST = 0x851a;
		const boundTexture = (ctx: any, target: number) => {
			const binding = target >= CUBE_FACES_FIRST && target <= CUBE_FACES_LAST ? 0x8513 : target;
			return ctx._textures?.[ctx._activeTexture]?.[binding] ?? null;
		};
		const boundBuffer = (ctx: any, target: number) => {
			if (target === 0x8892) return ctx._arrayBuffer ?? null;
			if (target === 0x8893) return (ctx._vertexArray ?? ctx._defaultVertexArray)?._elementArrayBuffer ?? null;
			return agent.boundBuffers.get(ctx)?.get(target) ?? null;
		};

		this.patchGL(
			gl,
			'bindBuffer',
			(original) =>
				function (this: any, target: number, buffer: any) {
					let map = agent.boundBuffers.get(this);
					if (!map) agent.boundBuffers.set(this, (map = new Map()));
					map.set(target, buffer ?? null);
					return original.call(this, target, buffer);
				},
		);
		this.patchGL(
			gl,
			'bufferData',
			(original) =>
				function (this: any, target: number, data: any, ...rest: any[]) {
					const r = original.call(this, target, data, ...rest);
					const bytes = typeof data === 'number' ? data : (data?.byteLength ?? 0);
					agent.resize(boundBuffer(this, target), bytes);
					return r;
				},
		);
		this.patchGL(
			gl,
			'texImage2D',
			(original) =>
				function (this: any, ...args: any[]) {
					const r = original.apply(this, args);
					const [target, level, internalformat] = args;
					let width: number, height: number, format: number, type: number;
					if (args.length >= 8) {
						[, , , width, height, , format, type] = args;
					} else {
						[, , , format, type] = args;
						const source = args[5];
						width = source?.videoWidth || source?.width || 0;
						height = source?.videoHeight || source?.height || 0;
					}
					agent.setTextureLevel(boundTexture(this, target), `${target}:${level}`, width * height * texelBytes(internalformat, format, type), width, height);
					return r;
				},
		);
		this.patchGL(
			gl,
			'compressedTexImage2D',
			(original) =>
				function (this: any, ...args: any[]) {
					const r = original.apply(this, args);
					const [target, level, , width, height, , data] = args;
					agent.setTextureLevel(boundTexture(this, target), `${target}:${level}`, data?.byteLength ?? 0, width, height);
					return r;
				},
		);
		this.patchGL(
			gl,
			'generateMipmap',
			(original) =>
				function (this: any, target: number) {
					const r = original.call(this, target);
					const texture = boundTexture(this, target);
					const id = texture && agent.resourceIds.get(texture);
					const levels = id !== undefined ? agent.textureLevels.get(id) : undefined;
					if (levels) {
						let base = 0;
						for (const [key, bytes] of levels) if (key.endsWith(':0')) base += bytes;
						// A full chain adds a third of the base level.
						agent.setTextureLevel(texture, 'mips', Math.round(base / 3));
					}
					return r;
				},
		);
		this.patchGL(
			gl,
			'renderbufferStorage',
			(original) =>
				function (this: any, target: number, internalformat: number, width: number, height: number) {
					const r = original.call(this, target, internalformat, width, height);
					agent.resize(this._renderbuffer, width * height * texelBytes(internalformat, 0, 0), { width, height });
					return r;
				},
		);
		this.patchGL(
			gl2,
			'renderbufferStorageMultisample',
			(original) =>
				function (this: any, target: number, samples: number, internalformat: number, width: number, height: number) {
					const r = original.call(this, target, samples, internalformat, width, height);
					agent.resize(this._renderbuffer, width * height * Math.max(1, samples) * texelBytes(internalformat, 0, 0), { width, height });
					return r;
				},
		);
		this.patchGL(
			gl2,
			'texStorage2D',
			(original) =>
				function (this: any, target: number, levels: number, internalformat: number, width: number, height: number) {
					const r = original.call(this, target, levels, internalformat, width, height);
					const faces = target === 0x8513 ? 6 : 1;
					let bytes = 0;
					for (let l = 0, w = width, h = height; l < levels; l++, w = Math.max(1, w >> 1), h = Math.max(1, h >> 1)) bytes += w * h;
					agent.setTextureLevel(boundTexture(this, target), 'storage:0', bytes * faces * texelBytes(internalformat, 0, 0), width, height);
					return r;
				},
		);
		this.patchGL(
			gl2,
			'texStorage3D',
			(original) =>
				function (this: any, target: number, levels: number, internalformat: number, width: number, height: number, depth: number) {
					const r = original.call(this, target, levels, internalformat, width, height, depth);
					let bytes = 0;
					for (let l = 0, w = width, h = height; l < levels; l++, w = Math.max(1, w >> 1), h = Math.max(1, h >> 1)) bytes += w * h;
					agent.setTextureLevel(boundTexture(this, target), 'storage:0', bytes * depth * texelBytes(internalformat, 0, 0), width, height);
					return r;
				},
		);

		const device = GPUDevice.prototype as any;
		const gpuOwner = (dev: any) => agent.deviceContexts.get(dev) ?? -1;
		this.patch(
			device,
			'createBuffer',
			(original) =>
				function (this: any, desc: any) {
					const buffer = original.call(this, desc);
					agent.addResource(buffer, 'gpu-buffer', gpuOwner(this), { label: desc?.label, bytes: desc?.size ?? 0 });
					return buffer;
				},
		);
		this.patch(
			device,
			'createTexture',
			(original) =>
				function (this: any, desc: any) {
					const texture = original.call(this, desc);
					const size = desc?.size ?? {};
					const width = Array.isArray(size) ? size[0] : (size.width ?? 1);
					const height = Array.isArray(size) ? (size[1] ?? 1) : (size.height ?? 1);
					const layers = Array.isArray(size) ? (size[2] ?? 1) : (size.depthOrArrayLayers ?? 1);
					let texels = 0;
					for (let l = 0, w = width, h = height; l < (desc?.mipLevelCount ?? 1); l++, w = Math.max(1, w >> 1), h = Math.max(1, h >> 1)) texels += w * h;
					const bytes = Math.round(texels * layers * (desc?.sampleCount ?? 1) * gpuFormatBytes(String(desc?.format ?? '')));
					agent.addResource(texture, 'gpu-texture', gpuOwner(this), { label: desc?.label, bytes, width, height, format: desc?.format });
					return texture;
				},
		);
		for (const [name, kind] of [
			['createShaderModule', 'gpu-shader'],
			['createRenderPipeline', 'gpu-pipeline'],
			['createComputePipeline', 'gpu-pipeline'],
			['createBindGroup', 'gpu-bindgroup'],
		] as const) {
			this.patch(
				device,
				name,
				(original) =>
					function (this: any, desc: any) {
						const obj = original.call(this, desc);
						agent.addResource(obj, kind, gpuOwner(this), { label: desc?.label });
						return obj;
					},
			);
		}
		for (const name of ['createRenderPipelineAsync', 'createComputePipelineAsync']) {
			this.patch(
				device,
				name,
				(original) =>
					function (this: any, desc: any) {
						const dev = this;
						return original.call(this, desc).then((obj: any) => {
							agent.addResource(obj, 'gpu-pipeline', gpuOwner(dev), { label: desc?.label });
							return obj;
						});
					},
			);
		}
		for (const proto of [GPUBuffer.prototype, GPUTexture.prototype]) {
			this.patch(
				proto,
				'destroy',
				(original) =>
					function (this: any) {
						agent.destroyResource(this);
						return original.call(this);
					},
			);
		}

		const g = global as any;
		if (typeof g.createImageBitmap === 'function') {
			const original = g.createImageBitmap;
			g.createImageBitmap = function (...args: any[]) {
				return original.apply(this, args).then((bitmap: any) => {
					agent.addResource(bitmap, 'imagebitmap', -1, { width: bitmap.width, height: bitmap.height, bytes: bitmap.width * bitmap.height * 4 });
					return bitmap;
				});
			};
			this.restores.push(() => (g.createImageBitmap = original));
		}
		this.patch(
			ImageBitmap.prototype,
			'close',
			(original) =>
				function (this: any) {
					agent.destroyResource(this);
					return original.call(this);
				},
		);
	}

	private installErrorHooks() {
		const agent = this;
		const KINDS = ['', 'Device lost', 'Out of memory', 'Validation error', 'Internal error'];
		// fromNative binds this per device: patching the prototype covers devices made after enable().
		this.patch(
			GPUDevice.prototype,
			'_uncapturederror',
			(original) =>
				function (this: any, type: number, message: string) {
					agent.log('error', 'webgpu', message ? `${KINDS[type] ?? 'Error'}: ${message}` : KINDS[type] || 'Error', agent.deviceContexts.get(this));
					return original.call(this, type, message);
				},
		);
		const statics = GPUDevice as any;
		const fromNative = statics.fromNative;
		statics.fromNative = function (...args: any[]) {
			const device = fromNative.apply(this, args);
			device?.lost?.then((info: any) => agent.log('error', 'webgpu', `Device lost (${info?.reason ?? 'unknown'}): ${info?.message ?? ''}`, agent.deviceContexts.get(device)));
			return device;
		};
		this.restores.push(() => (statics.fromNative = fromNative));
	}

	private installAnimationFrame() {
		const g = global as any;
		const request = g.requestAnimationFrame;
		const cancel = g.cancelAnimationFrame;
		if (typeof request !== 'function') return;
		let queue = new Map<number, (t: number) => void>();
		// Above any id handed out before enable().
		let nextId = 1e9;
		let scheduled = false;
		const dispatch = (ts: number) => {
			scheduled = false;
			const callbacks = queue;
			queue = new Map();
			this.frameStart(ts);
			const start = now();
			for (const cb of callbacks.values()) {
				try {
					cb(ts);
				} catch (e) {
					this.log('error', 'script', String((e as Error)?.stack ?? e));
					setTimeout(() => {
						throw e;
					});
				}
			}
			this.frameEnd(ts, now() - start);
		};
		const requestAnimationFrame = (cb: (t: number) => void) => {
			const id = nextId++;
			queue.set(id, cb);
			if (!scheduled) {
				scheduled = true;
				request(dispatch);
			}
			return id;
		};
		const cancelAnimationFrame = (id: number) => {
			if (!queue.delete(id) && id < 1e9) cancel?.(id);
		};
		const targets = [g, g.window && g.window !== g ? g.window : null].filter((t) => t && t.requestAnimationFrame === request);
		for (const t of targets) {
			t.requestAnimationFrame = requestAnimationFrame;
			t.cancelAnimationFrame = cancelAnimationFrame;
		}
		this.restores.push(() => {
			for (const t of targets) {
				t.requestAnimationFrame = request;
				t.cancelAnimationFrame = cancel;
			}
			for (const cb of queue.values()) request(cb);
		});
	}

	private frameStart(ts: number) {
		const cap = this.capture;
		if (cap && !cap.started) {
			cap.started = true;
			cap.start = now();
		}
		this.frameCalls = {};
	}

	private frameEnd(ts: number, scriptMs: number) {
		const t = ts;
		if (this.framesActive) {
			const sample: FrameSample = { t: this.time(), intervalMs: this.lastFrame ? t - this.lastFrame : 0, scriptMs };
			if (this.counting) sample.calls = this.frameCalls;
			this.samples.push(sample);
			if (this.samples.length > 600) this.samples.shift();
		}
		this.lastFrame = t;
		const cap = this.capture;
		if (cap?.started) this.finishCapture();
	}

	private captureFrame(params: Methods['capture.frame'][0]): Promise<FrameCapture> {
		if (this.capture) return Promise.reject(new Error('A capture is already running'));
		const tracked = this.contexts.get(params.contextId);
		if (!tracked?.ctx.deref()) return Promise.reject(new Error(`No context ${params.contextId}`));
		return new Promise((resolve, reject) => {
			const cap: Capture = {
				contextId: params.contextId,
				kind: tracked.info.kind,
				max: params.maxCalls ?? 20000,
				checkErrors: !!params.checkErrors,
				started: false,
				start: 0,
				calls: [],
				truncated: false,
				resolve,
				reject,
			};
			this.capture = cap;
			this.updateCallWrapping();
			// Apps that draw outside rAF: capture a fixed window instead of waiting for a frame.
			cap.timer = setTimeout(() => {
				if (this.capture !== cap) return;
				if (!cap.started) {
					cap.started = true;
					cap.start = now();
					cap.timer = setTimeout(() => this.capture === cap && this.finishCapture(), 100);
				} else {
					this.finishCapture();
				}
			}, 1000);
		});
	}

	private finishCapture() {
		const cap = this.capture!;
		clearTimeout(cap.timer);
		this.capture = null;
		this.updateCallWrapping();
		const result: FrameCapture = {
			contextId: cap.contextId,
			kind: cap.kind,
			frameStart: cap.start - this.t0,
			durationMs: now() - cap.start,
			calls: cap.calls.map((c) => {
				const call: CapturedCall = { name: c.name, args: formatArgs(c.self, c.name.replace(/ =$/, ''), c.args, (o) => this.resourceIds.get(o)), t: c.t, durUs: c.durUs };
				if (c.error) call.error = glName(c.self, c.error) ?? String(c.error);
				return call;
			}),
			truncated: cap.truncated,
		};
		// Before the frame is presented, so a WebGL buffer that isn't preserved still holds it.
		const canvas = this.contexts.get(cap.contextId)?.canvas.deref();
		if (canvas) {
			try {
				result.image = this.snapshot(canvas, 1024).image;
			} catch (e) {
				this.log('warn', 'agent', `Capture snapshot failed: ${(e as Error)?.message ?? e}`, cap.contextId);
			}
		}
		cap.resolve(result);
	}

	private updateCallWrapping() {
		const want = this.counting || this.capture !== null;
		if (want && !this.unwrapCalls) this.unwrapCalls = this.wrapCalls();
		else if (!want) this.stopCalls();
	}

	private stopCalls() {
		this.unwrapCalls?.();
		this.unwrapCalls = null;
	}

	private wrapCalls(): Restore {
		const agent = this;
		const saved: [any, string, PropertyDescriptor][] = [];
		const wrap = (proto: any, kind: 'canvas' | 'webgl' | 'webgpu') => {
			if (!proto) return;
			for (const key of Object.getOwnPropertyNames(proto)) {
				if (key === 'constructor' || key.startsWith('_') || key === 'native' || key === 'canvas' || key === 'isContextLost' || key === 'getContextAttributes') continue;
				const desc = Object.getOwnPropertyDescriptor(proto, key);
				if (!desc?.configurable) continue;
				if (typeof desc.value === 'function') {
					const fn = desc.value;
					Object.defineProperty(proto, key, {
						...desc,
						value: function (this: any) {
							return agent.onCall(this, key, fn, arguments, kind, false);
						},
					});
					saved.push([proto, key, desc]);
				} else if (desc.set && kind === 'canvas') {
					const set = desc.set;
					Object.defineProperty(proto, key, {
						...desc,
						set(this: any, value: any) {
							agent.onCall(this, key, set, [value], kind, true);
						},
					});
					saved.push([proto, key, desc]);
				}
			}
		};
		wrap(CanvasRenderingContext2D.prototype, 'canvas');
		wrap(OffscreenCanvasRenderingContext2D.prototype, 'canvas');
		wrap(WebGLRenderingContextBase.prototype, 'webgl');
		wrap(WebGL2RenderingContextBase.prototype, 'webgl');
		wrap(WebGLRenderingContext.prototype, 'webgl');
		wrap(WebGL2RenderingContext.prototype, 'webgl');
		for (const cls of [GPUDevice, GPUQueue, GPUCommandEncoder, GPURenderPassEncoder, GPUComputePassEncoder, GPURenderBundleEncoder]) wrap(cls.prototype, 'webgpu');
		return () => {
			for (let i = saved.length - 1; i >= 0; i--) Object.defineProperty(saved[i][0], saved[i][1], saved[i][2]);
		};
	}

	private onCall(self: any, name: string, fn: Function, args: ArrayLike<any>, kind: 'canvas' | 'webgl' | 'webgpu', setter: boolean) {
		// Only the outermost call: a method that calls another (or super) is one call.
		if (this.callDepth > 0) return fn.apply(self, args);
		const id = kind === 'webgpu' ? this.lastGpuContext : this.contextIds.get(self);
		if (this.counting && id !== undefined && id >= 0) this.frameCalls[id] = (this.frameCalls[id] ?? 0) + 1;
		const cap = this.capture;
		const recording = cap !== null && cap.started && (kind === 'webgpu' ? cap.kind === 'webgpu' : id === cap.contextId);
		const t0 = recording ? now() : 0;
		this.callDepth++;
		let result: any;
		try {
			result = fn.apply(self, args);
		} finally {
			this.callDepth--;
		}
		if (recording) {
			const t1 = now();
			if (cap.calls.length >= cap.max) {
				cap.truncated = true;
			} else {
				const call: RawCall = { name: setter ? `${name} =` : name, self, args: Array.prototype.slice.call(args), t: t0 - cap.start, durUs: Math.round((t1 - t0) * 1000) };
				if (cap.checkErrors && kind === 'webgl') {
					this.callDepth++;
					try {
						const error = self.getError();
						if (error) call.error = error;
					} finally {
						this.callDepth--;
					}
				}
				cap.calls.push(call);
			}
		}
		return result;
	}

	private memory(): MemoryInfo {
		const byContext: Record<number, number> = {};
		let totalBytes = 0;
		for (const r of this.resources.values()) {
			byContext[r.contextId] = (byContext[r.contextId] ?? 0) + r.bytes;
			totalBytes += r.bytes;
		}
		return { byContext, totalBytes, resourceCount: this.resources.size };
	}
}

const agent = new Agent();

export const CanvasDevtools = {
	enable(options?: CanvasDevtoolsOptions): number {
		return agent.enable(options);
	},
	disable() {
		agent.disable();
	},
	get enabled() {
		return agent.enabled;
	},
	log(message: string, level: LogLevel = 'info') {
		if (agent.enabled) agent.log(level, 'agent', message);
	},
};
