import { WebGLRenderingCommon } from './common';

import { WebGLShader } from '../WebGLShader';
import { WebGLFramebuffer } from '../WebGLFramebuffer';
import { WebGLTexture } from '../WebGLTexture';
import { WebGLProgram } from '../WebGLProgram';
import { WebGLUniformLocation } from '../WebGLUniformLocation';
import { WebGLActiveInfo } from '../WebGLActiveInfo';
import { WebGLRenderbuffer } from '../WebGLRenderbuffer';
import { WebGLShaderPrecisionFormat } from '../WebGLShaderPrecisionFormat';
import { WebGLBuffer } from '../WebGLBuffer';

import { ImageSource, profile, Screen } from '@nativescript/core';
import {
	ANGLE_instanced_arrays,
	EXT_blend_minmax,
	EXT_color_buffer_half_float,
	EXT_disjoint_timer_query,
	EXT_disjoint_timer_query_webgl2,
	EXT_texture_compression_bptc,
	WEBGL_multi_draw,
	EXT_shader_texture_lod,
	EXT_sRGB,
	EXT_texture_filter_anisotropic,
	KHR_parallel_shader_compile,
	OES_element_index_uint,
	OES_fbo_render_mipmap,
	OES_standard_derivatives,
	OES_texture_float,
	OES_texture_float_linear,
	OES_texture_half_float,
	OES_texture_half_float_linear,
	OES_vertex_array_object,
	WEBGL_color_buffer_float,
	EXT_color_buffer_float,
	WEBGL_compressed_texture_astc,
	WEBGL_compressed_texture_atc,
	WEBGL_debug_renderer_info,
	WEBGL_clip_cull_distance,
	WEBGL_compressed_texture_etc,
	WEBGL_compressed_texture_etc1,
	WEBGL_compressed_texture_pvrtc,
	WEBGL_compressed_texture_s3tc,
	WEBGL_compressed_texture_s3tc_srgb,
	WEBGL_depth_texture,
	WEBGL_draw_buffers,
	WEBGL_lose_context,
} from '../WebGLExtensions';
import { ImageAsset, fromSvgSource } from '../../ImageAsset';
import { ImageBitmap } from '../../ImageBitmap';

import { Helpers } from '../../helpers';
import { NAPI_HOST, POINTER_CONTEXT_HOST } from '../../platform';
import { imageAssetFor } from '../../platform/index';
import { isCanvasView, isOffscreenCanvas } from '../../Canvas/utils';
import { ElementImage, elementAsset, resolveElementSource } from '../../Canvas/drawable/common';
import { Op, WebGLCommands, flushWebGLCommands, isList, isWord, pending } from '../commands';

let recordByDefault = true;

/** Node-API bindings take a WebGPU canvas as a canvas source, other contexts as they are. */
function canvasTextureSource(canvas: any) {
	const native = canvas.native;
	const webgpu = canvas._contextId === 'webgpu' || (!!canvas._gpuContext && canvas._gpuContext.native === native);
	return NAPI_HOST && native && webgpu ? { __native__context: native } : native;
}

/** An image, canvas, video, bitmap or ImageData: not pixels in a buffer, an offset or null. */
function isTexImageSource(value: unknown): boolean {
	return !!value && typeof value === 'object' && !ArrayBuffer.isView(value) && !(value instanceof ArrayBuffer);
}

enum ContextType {
	None,
	Canvas,
	WebGL,
	WebGL2,
}

let ctor;
declare const NSCWebGLRenderingContext;
const FRAMEBUFFER = 0x8d40;
const READ_FRAMEBUFFER = 0x8ca8;
const DRAW_FRAMEBUFFER = 0x8ca9;
const FRAMEBUFFER_BINDING = 0x8ca6;
const READ_FRAMEBUFFER_BINDING = 0x8caa;
const PIXEL_PACK_BUFFER = 0x88eb;
const PIXEL_PACK_BUFFER_BINDING = 0x88ed;
const ARRAY_BUFFER = 0x8892;
const ELEMENT_ARRAY_BUFFER = 0x8893;

export class WebGLRenderingContextBase extends WebGLRenderingCommon {
	/**
	 * What this context last bound, which getParameter hands back as the web does. The native side
	 * reports bare names, which bind nothing when passed back, and on iOS names the view's own
	 * framebuffer when none is bound.
	 */
	protected _drawFramebuffer: WebGLFramebuffer | null = null;
	protected _readFramebuffer: WebGLFramebuffer | null = null;
	protected _pixelPackBuffer: WebGLBuffer | null = null;
	protected _arrayBuffer: WebGLBuffer | null = null;
	protected _renderbuffer: WebGLRenderbuffer | null = null;
	protected _program: WebGLProgram | null = null;
	protected _activeTexture = 0;
	protected _textures: Record<number, WebGLTexture | null>[] = [];
	// ELEMENT_ARRAY_BUFFER is vertex array state, so it is kept on the bound vertex array.
	_vertexArray: any = null;
	protected _defaultVertexArray: { _elementArrayBuffer?: WebGLBuffer | null } = {};
	/** Set while WEBGL_lose_context has the context lost. */
	_lost = false;
	_loseContext: WEBGL_lose_context | null = null;
	protected _xrCompatibleOverride = false;
	protected _xrFallbackError = 0;

	/** @internal WEBGL_lose_context lost the context. */
	_contextLost() {
		this._lost = true;
	}

	/** @internal The context came back as a new one: nothing is bound. */
	_contextRestored() {
		this._lost = false;
		this._drawFramebuffer = null;
		this._readFramebuffer = null;
		this._pixelPackBuffer = null;
		this._arrayBuffer = null;
		this._renderbuffer = null;
		this._program = null;
		this._activeTexture = 0;
		this._textures = [];
		this._vertexArray = null;
		this._defaultVertexArray = {};
		this._flipY = false;
	}

	/** A binding getParameter answers from what was bound; `undefined` for any other pname. */
	protected _trackedBinding(pname: number): WebGLFramebuffer | WebGLRenderbuffer | WebGLBuffer | WebGLProgram | WebGLTexture | null | undefined {
		switch (pname) {
			case FRAMEBUFFER_BINDING:
				return this._drawFramebuffer;
			case READ_FRAMEBUFFER_BINDING:
				return this._type === 'webgl2' ? this._readFramebuffer : undefined;
			case PIXEL_PACK_BUFFER_BINDING:
				return this._type === 'webgl2' ? this._pixelPackBuffer : undefined;
			case this.ARRAY_BUFFER_BINDING:
				return this._arrayBuffer;
			case this.ELEMENT_ARRAY_BUFFER_BINDING:
				return (this._vertexArray ?? this._defaultVertexArray)._elementArrayBuffer ?? null;
			case this.RENDERBUFFER_BINDING:
				return this._renderbuffer;
			case this.CURRENT_PROGRAM:
				return this._program;
			case this.TEXTURE_BINDING_2D:
				return this._textures[this._activeTexture]?.[this.TEXTURE_2D] ?? null;
			case this.TEXTURE_BINDING_CUBE_MAP:
				return this._textures[this._activeTexture]?.[this.TEXTURE_CUBE_MAP] ?? null;
			default:
				return undefined;
		}
	}
	public static isDebug = false;
	public static filter: 'both' | 'error' | 'args' = 'both';
	_context;

	static {
		Helpers.initialize();
	}
	_contextPtr: string;
	constructor(context, contextOptions?) {
		super(context);
		if (contextOptions) {
			let nativeContext = '0';
			if (__ANDROID__) {
				nativeContext = context.getNativeContextString();
			}

			if (POINTER_CONTEXT_HOST) {
				nativeContext = context.nativeContext.toString();
			}

			this._contextPtr = nativeContext;

			const ctx = BigInt(nativeContext);

			let direction = 0;

			if (__ANDROID__) {
				direction = (<any>org).nativescript.canvas.NSCCanvas.getDirection();
			} else {
				// todo
				//direction = 1;
			}

			this._context = global.CanvasModule.createWebGLContext(contextOptions, ctx, Screen.mainScreen.scale, -16777216, Screen.mainScreen.scale * 160, direction);
		} else {
			this._context = context;
		}
		this.recordCommands = recordByDefault;
	}

	/** Whether contexts created from now on record their small calls and run them in batches (where native can). Shared by WebGL 1 and 2. */
	static get recordCommands(): boolean {
		return recordByDefault;
	}

	static set recordCommands(value: boolean) {
		recordByDefault = !!value;
	}

	/** Where calls are recorded; null when each goes to native at once. */
	_commands: WebGLCommands | null = null;

	/** Whether this context records its small calls. Turning it off runs what it has recorded first; false where native cannot. */
	get recordCommands(): boolean {
		return this._commands !== null;
	}

	set recordCommands(value: boolean) {
		const context = this._context;
		// Recorded here already; the module's recorder would be a second buffer.
		if (context && context.recordCommands === true) {
			context.recordCommands = false;
		}
		const record = !!value && !!context && typeof context.__runCommands === 'function';
		if (record === (this._commands !== null)) {
			return;
		}
		flushWebGLCommands();
		this._commands = record ? new WebGLCommands(context) : null;
	}

	/** The native context, once every recorded call has run: anything that reaches it comes after them. */
	get native() {
		if (pending.length !== 0) {
			flushWebGLCommands();
		}
		return this._context;
	}

	get drawingBufferHeight() {
		if (this._lost) {
			return 0;
		}
		if (__ANDROID__) {
			return this._canvas?.drawingBufferHeight ?? this.native.drawingBufferHeight;
		}
		return this.native.drawingBufferHeight;
	}

	get drawingBufferWidth() {
		if (this._lost) {
			return 0;
		}
		if (__ANDROID__) {
			return this._canvas?.drawingBufferWidth ?? this.native.drawingBufferWidth;
		}
		return this.native.drawingBufferWidth;
	}

	__toDataURL() {
		return this.native.__toDataURL(arguments[0], arguments[1]);
	}

	@profile
	activeTexture(texture: number): void {
		const commands = this._commands;
		if (commands) {
			commands.u1(Op.ACTIVE_TEXTURE, texture);
		} else {
			this.native.activeTexture(texture);
		}
		this._activeTexture = texture - this.TEXTURE0;
	}

	@profile
	attachShader(program: WebGLProgram, shader: WebGLShader): void {
		const value = program.native;
		const value2 = shader.native;
		this.native.attachShader(value, value2);
	}

	@profile
	bindAttribLocation(program: WebGLProgram, index: number, name: string): void {
		const value = program.native;
		this.native.bindAttribLocation(value, index, name);
	}

	@profile
	bindBuffer(target: number, buffer: WebGLBuffer): void {
		const commands = this._commands;
		const id = buffer ? buffer._bufferId : 0;
		if (commands && id !== undefined) {
			commands.u2(Op.BIND_BUFFER, target, id);
		} else {
			this.native.bindBuffer(target, buffer ? buffer.native : 0);
		}
		if (target === PIXEL_PACK_BUFFER) {
			this._pixelPackBuffer = buffer ?? null;
		} else if (target === ARRAY_BUFFER) {
			this._arrayBuffer = buffer ?? null;
		} else if (target === ELEMENT_ARRAY_BUFFER) {
			(this._vertexArray ?? this._defaultVertexArray)._elementArrayBuffer = buffer ?? null;
		}
	}

	@profile
	bindFramebuffer(target: number, framebuffer: WebGLFramebuffer): void {
		const isOpaqueInactive = Boolean(framebuffer && (framebuffer as any).__xrOpaqueFramebuffer && !(framebuffer as any).__xrOpaqueActive);
		if (isOpaqueInactive && !(framebuffer as any).__xrOpaqueNative) {
			if (!this._xrFallbackError) {
				this._xrFallbackError = this.INVALID_OPERATION;
			}
			return;
		}
		const commands = this._commands;
		const id = framebuffer ? framebuffer._framebufferId : 0;
		if (commands && id !== undefined) {
			commands.u2(Op.BIND_FRAMEBUFFER, target, id);
		} else {
			this.native.bindFramebuffer(target, framebuffer ? framebuffer.native : 0);
		}
		if (isOpaqueInactive) {
			return;
		}
		if (target === FRAMEBUFFER || target === DRAW_FRAMEBUFFER) {
			this._drawFramebuffer = framebuffer ?? null;
		}
		if (target === FRAMEBUFFER || target === READ_FRAMEBUFFER) {
			this._readFramebuffer = framebuffer ?? null;
		}
	}

	@profile
	bindRenderbuffer(target: number, renderbuffer: WebGLRenderbuffer): void {
		const commands = this._commands;
		const id = renderbuffer ? renderbuffer._renderbufferId : 0;
		if (commands && id !== undefined) {
			commands.u2(Op.BIND_RENDERBUFFER, target, id);
		} else {
			this.native.bindRenderbuffer(target, renderbuffer ? renderbuffer.native : 0);
		}
		this._renderbuffer = renderbuffer ?? null;
	}

	@profile
	bindTexture(target: number, texture: WebGLTexture): void {
		const commands = this._commands;
		const id = texture ? texture._textureId : 0;
		if (commands && id !== undefined) {
			commands.u2(Op.BIND_TEXTURE, target, id);
		} else {
			this.native.bindTexture(target, texture ? texture.native : 0);
		}
		(this._textures[this._activeTexture] ??= {})[target] = texture ?? null;
	}

	@profile
	blendColor(red: number, green: number, blue: number, alpha: number): void {
		const commands = this._commands;
		if (commands) {
			commands.f4(Op.BLEND_COLOR, red, green, blue, alpha);
		} else {
			this.native.blendColor(red, green, blue, alpha);
		}
	}

	@profile
	blendEquationSeparate(modeRGB: number, modeAlpha: number): void {
		const commands = this._commands;
		if (commands) {
			commands.u2(Op.BLEND_EQUATION_SEPARATE, modeRGB, modeAlpha);
		} else {
			this.native.blendEquationSeparate(modeRGB, modeAlpha);
		}
	}

	@profile
	blendEquation(mode: number): void {
		const commands = this._commands;
		if (commands) {
			commands.u1(Op.BLEND_EQUATION, mode);
		} else {
			this.native.blendEquation(mode);
		}
	}

	@profile
	blendFuncSeparate(srcRGB: number = this.ONE, dstRGB: number = this.ZERO, srcAlpha: number = this.ONE, dstAlpha: number = this.ZERO): void {
		const commands = this._commands;
		if (commands) {
			commands.u4(Op.BLEND_FUNC_SEPARATE, srcRGB, dstRGB, srcAlpha, dstAlpha);
		} else {
			this.native.blendFuncSeparate(srcRGB, dstRGB, srcAlpha, dstAlpha);
		}
	}

	@profile
	blendFunc(sfactor: number = this.ONE, dfactor: number = this.ZERO): void {
		const commands = this._commands;
		if (commands) {
			commands.u2(Op.BLEND_FUNC, sfactor, dfactor);
		} else {
			this.native.blendFunc(sfactor, dfactor);
		}
	}

	bufferData(target: number, size: number, usage: number): void;

	bufferData(target: number, srcData: ArrayBuffer | ArrayBufferView, usage: number): void;

	@profile
	bufferData(target: any, srcData: any, usage: any) {
		this.native.bufferData(target, srcData, usage);
	}

	@profile
	bufferSubData(target: number, offset: number, srcData: ArrayBuffer | ArrayBufferView): void {
		this.native.bufferSubData(target, offset, srcData);
	}

	@profile
	checkFramebufferStatus(target: number): number {
		return this.native.checkFramebufferStatus(target);
	}

	@profile
	clearColor(red: number, green: number, blue: number, alpha: number): void {
		const commands = this._commands;
		if (commands) {
			commands.f4(Op.CLEAR_COLOR, red, green, blue, alpha);
		} else {
			this.native.clearColor(red, green, blue, alpha);
		}
	}

	@profile
	clearDepth(depth: number): void {
		const commands = this._commands;
		if (commands) {
			commands.f1(Op.CLEAR_DEPTH, depth);
		} else {
			this.native.clearDepth(depth);
		}
	}

	@profile
	clearStencil(stencil: number): void {
		const commands = this._commands;
		if (commands) {
			commands.u1(Op.CLEAR_STENCIL, stencil);
		} else {
			this.native.clearStencil(stencil);
		}
	}

	@profile
	clear(mask: number): void {
		const commands = this._commands;
		if (commands) {
			commands.u1(Op.CLEAR, mask);
		} else {
			this.native.clear(mask);
		}
	}

	@profile
	colorMask(red: boolean, green: boolean, blue: boolean, alpha: boolean): void {
		const commands = this._commands;
		if (commands) {
			commands.u4(Op.COLOR_MASK, red ? 1 : 0, green ? 1 : 0, blue ? 1 : 0, alpha ? 1 : 0);
		} else {
			this.native.colorMask(red, green, blue, alpha);
		}
	}

	@profile
	commit(): void {
		// NOOP
		this.native.commit();
	}

	@profile
	compileShader(shader: WebGLShader): void {
		const value = shader.native;
		this.native.compileShader(value);
	}

	@profile
	compressedTexImage2D(target: number, level: number, internalformat: number, width: number, height: number, border: number, pixels: ArrayBuffer | ArrayBufferView): void {
		this.native.compressedTexImage2D(target, level, internalformat, width, height, border, pixels);
	}

	@profile
	compressedTexSubImage2D(target: number, level: number, xoffset: number, yoffset: number, width: number, height: number, format: number, pixels: ArrayBufferView): void {
		this.native.compressedTexSubImage2D(target, level, xoffset, yoffset, width, height, format, pixels);
	}

	@profile
	copyTexImage2D(target: number, level: number, internalformat: number, x: number, y: number, width: number, height: number, border: number): void {
		this.native.copyTexImage2D(target, level, internalformat, x, y, width, height, border);
	}

	@profile
	copyTexSubImage2D(target: number, level: number, xoffset: number, yoffset: number, x: number, y: number, width: number, height: number): void {
		this.native.copyTexSubImage2D(target, level, xoffset, yoffset, x, y, width, height);
	}

	@profile
	createBuffer(): WebGLBuffer | null {
		const id = this.native.createBuffer();
		return id ? new WebGLBuffer(id) : null;
	}

	@profile
	createFramebuffer(): WebGLFramebuffer | null {
		const id = this.native.createFramebuffer();
		return id ? new WebGLFramebuffer(id) : null;
	}

	@profile
	createProgram(): WebGLProgram | null {
		const id = this.native.createProgram();
		return id ? new WebGLProgram(id) : null;
	}

	@profile
	createRenderbuffer(): WebGLRenderbuffer | null {
		const id = this.native.createRenderbuffer();
		return id ? new WebGLRenderbuffer(id) : null;
	}

	@profile
	createShader(type: number): WebGLShader | null {
		const id = this.native.createShader(type);
		return id ? new WebGLShader(id) : null;
	}

	@profile
	createTexture(): WebGLTexture | null {
		const id = this.native.createTexture();
		return id ? new WebGLTexture(id) : null;
	}

	@profile
	cullFace(mode: number): void {
		const commands = this._commands;
		if (commands) {
			commands.u1(Op.CULL_FACE, mode);
		} else {
			this.native.cullFace(mode);
		}
	}

	@profile
	deleteBuffer(buffer: WebGLBuffer): void {
		if (!buffer) {
			return;
		}
		const value = buffer.native;
		this.native.deleteBuffer(value);
		if (this._pixelPackBuffer === buffer) {
			this._pixelPackBuffer = null;
		}
		if (this._arrayBuffer === buffer) {
			this._arrayBuffer = null;
		}
		const vertexArray = this._vertexArray ?? this._defaultVertexArray;
		if (vertexArray._elementArrayBuffer === buffer) {
			vertexArray._elementArrayBuffer = null;
		}
	}

	@profile
	deleteFramebuffer(frameBuffer: WebGLFramebuffer): void {
		if (!frameBuffer) {
			return;
		}
		if ((frameBuffer as any).__xrOpaqueFramebuffer && !(frameBuffer as any).__xrOpaqueNative) {
			if (!this._xrFallbackError) {
				this._xrFallbackError = this.INVALID_OPERATION;
			}
			return;
		}
		const value = frameBuffer.native;
		this.native.deleteFramebuffer(value);
		if ((frameBuffer as any).__xrOpaqueFramebuffer) {
			return;
		}
		// Deleting a bound framebuffer unbinds it.
		if (this._drawFramebuffer === frameBuffer) {
			this._drawFramebuffer = null;
		}
		if (this._readFramebuffer === frameBuffer) {
			this._readFramebuffer = null;
		}
	}

	@profile
	deleteProgram(program: WebGLProgram): void {
		if (!program) {
			return;
		}
		const value = program.native;
		this.native.deleteProgram(value);
	}

	@profile
	deleteRenderbuffer(renderBuffer: WebGLRenderbuffer): void {
		if (!renderBuffer) {
			return;
		}
		const value = renderBuffer.native;
		this.native.deleteRenderbuffer(value);
		if (this._renderbuffer === renderBuffer) {
			this._renderbuffer = null;
		}
	}

	@profile
	deleteShader(shader: WebGLShader | null): void {
		if (!shader) {
			return;
		}
		this.native.deleteShader(shader.native);
	}

	@profile
	deleteTexture(texture: WebGLTexture): void {
		if (!texture) {
			return;
		}
		const value = texture.native;
		this.native.deleteTexture(value);
		// Deleting a texture unbinds it from every unit.
		for (const unit of this._textures) {
			for (const target in unit) {
				if (unit[target] === texture) {
					unit[target] = null;
				}
			}
		}
	}

	@profile
	depthFunc(func: number): void {
		const commands = this._commands;
		if (commands) {
			commands.u1(Op.DEPTH_FUNC, func);
		} else {
			this.native.depthFunc(func);
		}
	}

	@profile
	depthMask(flag: boolean): void {
		const commands = this._commands;
		if (commands) {
			commands.u1(Op.DEPTH_MASK, flag ? 1 : 0);
		} else {
			this.native.depthMask(flag);
		}
	}

	@profile
	depthRange(zNear: number, zFar: number): void {
		const commands = this._commands;
		if (commands) {
			commands.f2(Op.DEPTH_RANGE, zNear, zFar);
		} else {
			this.native.depthRange(zNear, zFar);
		}
	}

	@profile
	detachShader(program: WebGLProgram, shader: WebGLShader): void {
		const value = program.native;
		const value2 = shader.native;
		this.native.detachShader(value, value2);
	}

	@profile
	disableVertexAttribArray(index: number): void {
		const commands = this._commands;
		if (commands) {
			commands.u1(Op.DISABLE_VERTEX_ATTRIB_ARRAY, index);
		} else {
			this.native.disableVertexAttribArray(index);
		}
	}

	@profile
	disable(cap: number): void {
		const commands = this._commands;
		if (commands) {
			commands.u1(Op.DISABLE, cap);
		} else {
			this.native.disable(cap);
		}
	}

	@profile
	drawArrays(mode: number, first: number, count: number): void {
		const commands = this._commands;
		if (commands) {
			commands.u3(Op.DRAW_ARRAYS, mode, first, count);
		} else {
			this.native.drawArrays(mode, first, count);
		}
	}

	@profile
	drawElements(mode: number, count: number, type: number, offset: number): void {
		const commands = this._commands;
		if (commands && isWord(offset)) {
			commands.u4(Op.DRAW_ELEMENTS, mode, count, type, offset);
		} else {
			this.native.drawElements(mode, count, type, offset);
		}
	}

	@profile
	enableVertexAttribArray(index: number): void {
		const commands = this._commands;
		if (commands) {
			commands.u1(Op.ENABLE_VERTEX_ATTRIB_ARRAY, index);
		} else {
			this.native.enableVertexAttribArray(index);
		}
	}

	@profile
	enable(cap: number): void {
		const commands = this._commands;
		if (commands) {
			commands.u1(Op.ENABLE, cap);
		} else {
			this.native.enable(cap);
		}
	}

	@profile
	finish(): void {
		this.native.finish();
	}

	@profile
	flush(): void {
		this.native.flush();
	}

	@profile
	framebufferRenderbuffer(target: number, attachment: number, renderbuffertarget: number, renderbuffer: WebGLRenderbuffer | null): void {
		// null detaches.
		const value = renderbuffer ? renderbuffer.native : 0;
		this.native.framebufferRenderbuffer(target, attachment, renderbuffertarget, value);
	}

	@profile
	framebufferTexture2D(target: number, attachment: number, textarget: number, texture: WebGLTexture | null, level: number): void {
		// null detaches.
		const value = texture ? texture.native : 0;
		this.native.framebufferTexture2D(target, attachment, textarget, value, level);
	}

	@profile
	frontFace(mode: number): void {
		const commands = this._commands;
		if (commands) {
			commands.u1(Op.FRONT_FACE, mode);
		} else {
			this.native.frontFace(mode);
		}
	}

	@profile
	generateMipmap(target: number): void {
		this.native.generateMipmap(target);
	}

	@profile
	getActiveAttrib(program: WebGLProgram, index: number): WebGLActiveInfo {
		const value = program.native;
		const attrib = this.native.getActiveAttrib(value, index);
		return new WebGLActiveInfo(attrib);
	}

	@profile
	getActiveUniform(program: WebGLProgram, index: number): WebGLActiveInfo {
		const value = program.native;
		const uniform = this.native.getActiveUniform(value, index);
		return new WebGLActiveInfo(uniform);
	}

	@profile
	getAttachedShaders(program: WebGLProgram): WebGLShader[] {
		const value = program.native;
		return this.native.getAttachedShaders(value).map((shader) => new WebGLShader(shader));
	}

	@profile
	getAttribLocation(program: WebGLProgram, name: string): number {
		const value = program.native;
		return this.native.getAttribLocation(value, name);
	}

	@profile
	getBufferParameter(target: number, pname: number): number {
		return this.native.getBufferParameter(target, pname);
	}

	@profile
	getContextAttributes(): any {
		const attrs = this.native.getContextAttributes();
		if (attrs && this._xrCompatibleOverride) {
			attrs.xrCompatible = true;
		}
		return attrs;
	}

	makeXRCompatible(): Promise<void> {
		if (this.isContextLost()) {
			const err = typeof DOMException !== 'undefined' ? new DOMException('Cannot make a lost WebGL context XR-compatible', 'InvalidStateError') : Object.assign(new Error('Cannot make a lost WebGL context XR-compatible'), { name: 'InvalidStateError' });
			return Promise.reject(err);
		}
		const native = this.native;
		if (native && typeof native.setXRCompatible === 'function') {
			native.setXRCompatible(true);
		} else {
			this._xrCompatibleOverride = true;
		}
		return Promise.resolve();
	}

	/** @internal */
	__createXROpaqueFramebuffer(colorTexture: number = 0, depthTexture: number = 0, width: number = 1, height: number = 1, depth: boolean = true, stencil: boolean = false, antialias: boolean = false): WebGLFramebuffer | null {
		const native = this.native;
		let fb: WebGLFramebuffer | null = null;
		let hasNativeOpaque = false;
		if (native && typeof native.__createXROpaqueFramebuffer === 'function') {
			hasNativeOpaque = true;
			const nativeFbo = native.__createXROpaqueFramebuffer(colorTexture >>> 0, depthTexture >>> 0, Math.max(1, width >>> 0), Math.max(1, height >>> 0), Boolean(depth), Boolean(stencil), Boolean(antialias));
			fb = nativeFbo ? new WebGLFramebuffer(nativeFbo) : null;
		} else {
			fb = this.createFramebuffer();
		}
		if (fb) {
			(fb as any).__xrOpaqueFramebuffer = true;
			(fb as any).__xrOpaqueActive = false;
			(fb as any).__xrOpaqueNative = hasNativeOpaque;
		}
		return fb;
	}

	/** @internal */
	__setXROpaqueFramebufferActive(framebuffer: WebGLFramebuffer | null, active: boolean): void {
		if (!framebuffer) {
			return;
		}
		flushWebGLCommands();
		const isActive = Boolean(active);
		(framebuffer as any).__xrOpaqueActive = isActive;
		const native = this.native;
		if (native && typeof native.__setXROpaqueFramebufferActive === 'function') {
			native.__setXROpaqueFramebufferActive(framebuffer.native, isActive);
		} else if (!isActive && native && typeof native.bindFramebuffer === 'function') {
			const unbindDraw = this._drawFramebuffer === framebuffer;
			const unbindRead = this._readFramebuffer === framebuffer;
			if (unbindDraw && unbindRead) {
				native.bindFramebuffer(FRAMEBUFFER, 0);
			} else if (unbindDraw) {
				native.bindFramebuffer(DRAW_FRAMEBUFFER, 0);
			} else if (unbindRead) {
				native.bindFramebuffer(READ_FRAMEBUFFER, 0);
			}
		}
		if (!isActive) {
			if (this._drawFramebuffer === framebuffer) {
				this._drawFramebuffer = null;
			}
			if (this._readFramebuffer === framebuffer) {
				this._readFramebuffer = null;
			}
		}
	}

	/** @internal */
	__attachXRColorTexture(framebuffer: WebGLFramebuffer | null, glTexture: number): void {
		if (!framebuffer) {
			return;
		}
		flushWebGLCommands();
		const native = this.native;
		if (native && typeof native.__attachXRColorTexture === 'function') {
			native.__attachXRColorTexture(framebuffer.native, glTexture >>> 0);
		}
	}

	/** @internal */
	__attachXRD3D11Texture(framebuffer: WebGLFramebuffer | null, d3d11TexturePtr: number): void {
		if (!framebuffer || !(d3d11TexturePtr > 0)) {
			return;
		}
		flushWebGLCommands();
		const native = this.native;
		if (native && typeof native.__attachXRD3D11Texture === 'function') {
			native.__attachXRD3D11Texture(framebuffer.native, d3d11TexturePtr);
		}
	}

	/** @internal */
	__destroyXROpaqueFramebuffer(framebuffer: WebGLFramebuffer | null): void {
		if (!framebuffer) {
			return;
		}
		flushWebGLCommands();
		(framebuffer as any).__xrOpaqueActive = false;
		const native = this.native;
		if (native && typeof native.__destroyXROpaqueFramebuffer === 'function') {
			native.__destroyXROpaqueFramebuffer(framebuffer.native);
		} else if (native && typeof native.deleteFramebuffer === 'function') {
			native.deleteFramebuffer(framebuffer.native);
		}
		if (this._drawFramebuffer === framebuffer) {
			this._drawFramebuffer = null;
		}
		if (this._readFramebuffer === framebuffer) {
			this._readFramebuffer = null;
		}
	}

	/** @internal */
	__getXRGraphicsBinding(): Record<string, any> | null {
		const native = this.native;
		if (native && typeof native.__getXRGraphicsBinding === 'function') {
			return native.__getXRGraphicsBinding() ?? null;
		}
		return null;
	}

	/** @internal */
	__flushXR(): void {
		flushWebGLCommands();
		const native = this.native;
		if (native && typeof native.__flushXR === 'function') {
			native.__flushXR();
		} else if (native && typeof native.flush === 'function') {
			native.flush();
		}
	}

	@profile
	getError(): number {
		if (this._xrFallbackError) {
			const err = this._xrFallbackError;
			this._xrFallbackError = 0;
			return err;
		}
		return this.native.getError();
	}

	@profile
	getExtension(name: string) {
		const ext = this.native.getExtension(name);
		if (ext) {
			const ext_name = ext.ext_name;
			switch (ext_name) {
				case 'ANGLE_instanced_arrays':
					return new ANGLE_instanced_arrays(ext);
				case 'EXT_blend_minmax':
					return new EXT_blend_minmax(ext);
				case 'EXT_color_buffer_half_float':
					return new EXT_color_buffer_half_float(ext);
				case 'EXT_disjoint_timer_query':
					return new EXT_disjoint_timer_query(ext);
				case 'EXT_disjoint_timer_query_webgl2':
					return new EXT_disjoint_timer_query_webgl2(ext);
				case 'EXT_texture_compression_bptc':
					return new EXT_texture_compression_bptc(ext);
				case 'EXT_sRGB':
					return new EXT_sRGB(ext);
				case 'EXT_shader_texture_lod':
					return new EXT_shader_texture_lod(ext);
				case 'EXT_texture_filter_anisotropic':
					return new EXT_texture_filter_anisotropic(ext);
				case 'KHR_parallel_shader_compile':
					return new KHR_parallel_shader_compile(ext);
				case 'OES_element_index_uint':
					return new OES_element_index_uint(ext);
				case 'OES_fbo_render_mipmap':
					return new OES_fbo_render_mipmap(ext);
				case 'OES_standard_derivatives':
					return new OES_standard_derivatives(ext);
				case 'OES_texture_float':
					return new OES_texture_float(ext);
				case 'OES_texture_float_linear':
					return new OES_texture_float_linear(ext);
				case 'OES_texture_half_float':
					return new OES_texture_half_float(ext);
				case 'OES_texture_half_float_linear':
					return new OES_texture_half_float_linear(ext);
				case 'OES_vertex_array_object':
					return new OES_vertex_array_object(ext, this);
				case 'WEBGL_color_buffer_float':
					return new WEBGL_color_buffer_float(ext);
				case 'EXT_color_buffer_float':
					return new EXT_color_buffer_float(ext);
				case 'WEBGL_compressed_texture_atc':
					return new WEBGL_compressed_texture_atc(ext);
				case 'WEBGL_compressed_texture_etc':
					return new WEBGL_compressed_texture_etc(ext);
				case 'WEBGL_compressed_texture_etc1':
					return new WEBGL_compressed_texture_etc1(ext);
				case 'WEBGL_compressed_texture_pvrtc':
					return new WEBGL_compressed_texture_pvrtc(ext);
				case 'WEBGL_compressed_texture_s3tc':
					return new WEBGL_compressed_texture_s3tc(ext);
				case 'WEBGL_compressed_texture_s3tc_srgb':
					return new WEBGL_compressed_texture_s3tc_srgb(ext);
				case 'WEBGL_multi_draw':
					return new WEBGL_multi_draw(ext);
				case 'WEBGL_compressed_texture_astc':
					return new WEBGL_compressed_texture_astc(ext);
				case 'WEBGL_debug_renderer_info':
					return new WEBGL_debug_renderer_info(ext);
				case 'WEBGL_clip_cull_distance':
					return new WEBGL_clip_cull_distance();
				case 'WEBGL_lose_context':
					// One per context, so restoreContext still reaches it after a loss.
					return (this._loseContext ??= new WEBGL_lose_context(ext, this));
				case 'WEBGL_depth_texture':
					return new WEBGL_depth_texture(ext);
				case 'WEBGL_draw_buffers':
					return new WEBGL_draw_buffers(ext);
			}
		}
		return null;
	}

	@profile
	getFramebufferAttachmentParameter(target: number, attachment: number, pname: number): number | WebGLRenderbuffer | WebGLTexture {
		const param = this.native.getFramebufferAttachmentParameter(target, attachment, pname);
		if (param && typeof param === 'object') {
			if (param.isRenderbuffer || param.constructor?.name === 'WebGLRenderbuffer') {
				return new WebGLRenderbuffer(param);
			}
			return new WebGLTexture(param);
		}
		return param;
	}

	_handleGetParameter(pname, value) {
		switch (pname) {
			case this.COLOR_WRITEMASK:
			case this.COLOR_CLEAR_VALUE:
			case this.BLEND_COLOR:
			case this.ALIASED_LINE_WIDTH_RANGE:
			case this.ALIASED_POINT_SIZE_RANGE:
			case this.DEPTH_RANGE:
				return value;
			case this.COMPRESSED_TEXTURE_FORMATS:
				return value;
			case this.FRAMEBUFFER_BINDING:
				if (value) {
					return new WebGLFramebuffer(value);
				}
				return null;
			case this.VIEWPORT:
			case this.SCISSOR_BOX:
			case this.MAX_VIEWPORT_DIMS:
				return value;
			case this.VERSION:
				if (this._type === 'webgl2') {
					return 'WebGL 2.0 (OpenGL ES 3.0 NativeScript)';
				} else {
					return 'WebGL 1.0 (OpenGL ES 2.0 NativeScript)';
				}
			default:
				return value;
		}
	}

	@profile
	getParameter(pname: number): number[] | number | WebGLBuffer | WebGLProgram | WebGLFramebuffer | WebGLRenderbuffer | WebGLTexture | Uint32Array | Int32Array | Float32Array | string | null {
		if (this._lost) {
			return null;
		}
		const tracked = this._trackedBinding(pname);
		if (tracked !== undefined) {
			return tracked;
		}
		const value = this.native.getParameter(pname);
		return this._handleGetParameter(pname, value);
	}

	@profile
	getProgramInfoLog(program: WebGLProgram): string {
		const value = program.native;
		return this.native.getProgramInfoLog(value);
	}

	@profile
	getProgramParameter(program: WebGLProgram, pname: number): number | boolean {
		const value = program.native;
		const result = this.native.getProgramParameter(value, pname);
		return result;
	}

	@profile
	getRenderbufferParameter(target: number, pname: number): number {
		return this.native.getRenderbufferParameter(target, pname);
	}

	@profile
	getShaderInfoLog(shader: WebGLShader): string {
		const value = shader.native;
		return this.native.getShaderInfoLog(value);
	}

	@profile
	getShaderParameter(shader: WebGLShader, pname: number): boolean | number {
		const value = shader.native;
		const result = this.native.getShaderParameter(value, pname);
		return result;
	}

	@profile
	getShaderPrecisionFormat(shaderType: number, precisionType: number): WebGLShaderPrecisionFormat {
		const precision = this.native.getShaderPrecisionFormat(shaderType, precisionType);
		return new WebGLShaderPrecisionFormat(precision);
	}

	@profile
	getShaderSource(shader: WebGLShader): string {
		const value = shader ? shader.native : 0;
		return this.native.getShaderSource(value);
	}

	@profile
	getSupportedExtensions(): string[] {
		return this.native.getSupportedExtensions();
	}

	@profile
	getTexParameter(target: number, pname: number): number {
		return this.native.getTexParameter(target, pname);
	}

	@profile
	getUniformLocation(program: WebGLProgram, name: string): WebGLUniformLocation {
		const value = program.native;
		const id = this.native.getUniformLocation(value, name);
		if (id === null || id === undefined || id === -1) {
			return null;
		}
		return new WebGLUniformLocation(id);
	}

	@profile
	getUniform(program: WebGLProgram, location: WebGLUniformLocation): any {
		const value = program.native;
		const value2 = location.native;
		const uniform = this.native.getUniform(value, value2);
		// if (uniform && uniform.length) {
		// 	return uniform;
		// }
		return uniform;
	}

	@profile
	getVertexAttribOffset(index: number, pname: number): number {
		return this.native.getVertexAttribOffset(index, pname);
	}

	@profile
	getVertexAttrib(index: number, pname: number): number[] | boolean | number | Float32Array {
		const value = this.native.getVertexAttrib(index, pname);
		if (pname === this.CURRENT_VERTEX_ATTRIB) {
			return value;
		}
		return value;
	}

	@profile
	hint(target: number, mode: number): void {
		const commands = this._commands;
		if (commands) {
			commands.u2(Op.HINT, target, mode);
		} else {
			this.native.hint(target, mode);
		}
	}

	@profile
	isBuffer(buffer: WebGLBuffer): boolean {
		if (!buffer) {
			return false;
		}
		const value = buffer.native;
		return this.native.isBuffer(value);
	}

	@profile
	isContextLost(): boolean {
		return this.native.isContextLost();
	}

	@profile
	isEnabled(cap: number): boolean {
		return this.native.isEnabled(cap);
	}

	@profile
	isFramebuffer(framebuffer: WebGLFramebuffer): boolean {
		const value = framebuffer ? framebuffer.native : 0;
		return this.native.isFramebuffer(value);
	}

	@profile
	isProgram(program: WebGLProgram): boolean {
		if (!program) {
			return false;
		}
		const value = program.native;
		return this.native.isProgram(value);
	}

	@profile
	isRenderbuffer(renderbuffer: WebGLRenderbuffer): boolean {
		if (!renderbuffer) {
			return false;
		}
		const value = renderbuffer.native;
		return this.native.isRenderbuffer(value);
	}

	@profile
	isShader(shader: WebGLShader): boolean {
		if (!shader) {
			return false;
		}
		const value = shader.native;
		return this.native.isShader(value);
	}

	@profile
	isTexture(texture: WebGLTexture): boolean {
		if (!texture) {
			return false;
		}
		const value = texture.native;
		return this.native.isTexture(value);
	}

	@profile
	lineWidth(width: number): void {
		const commands = this._commands;
		if (commands) {
			commands.f1(Op.LINE_WIDTH, width);
		} else {
			this.native.lineWidth(width);
		}
	}

	@profile
	linkProgram(program: WebGLProgram): void {
		const value = program ? program.native : 0;
		this.native.linkProgram(value);
	}

	_flipY = false;
	@profile
	pixelStorei(pname: number, param: any): void {
		if (pname === this.UNPACK_FLIP_Y_WEBGL || pname === this.UNPACK_PREMULTIPLY_ALPHA_WEBGL) {
			if (pname === this.UNPACK_FLIP_Y_WEBGL) {
				this._flipY = param;
			}
			this.native.pixelStorei(pname, param);
		} else if (pname === this.PACK_ALIGNMENT || pname === this.UNPACK_ALIGNMENT || pname === this.UNPACK_COLORSPACE_CONVERSION_WEBGL) {
			if (pname === this.UNPACK_COLORSPACE_CONVERSION_WEBGL) {
				param = 0x9244;
			} else if (pname === this.PACK_ALIGNMENT || pname === this.UNPACK_ALIGNMENT) {
				//param = 1;
			}
			this.native.pixelStorei(pname, param);
		} else {
			this.native.pixelStorei(pname, param);
		}
	}

	@profile
	polygonOffset(factor: number, units: number): void {
		const commands = this._commands;
		if (commands) {
			commands.f2(Op.POLYGON_OFFSET, factor, units);
		} else {
			this.native.polygonOffset(factor, units);
		}
	}

	@profile
	readPixels(x: number, y: number, width: number, height: number, format: number, type: number, pixels: ArrayBuffer | ArrayBufferView): void {
		this.native.readPixels(x, y, width, height, format, type, pixels);
	}

	@profile
	renderbufferStorage(target: number, internalFormat: number, width: number, height: number): void {
		if (internalFormat === this.DEPTH_STENCIL) {
			// DEPTH24_STENCIL8 = 35056
			// DEPTH24_STENCIL8_OES = 0x88F0
			internalFormat = 0x88f0;
		}
		this.native.renderbufferStorage(target, internalFormat, width, height);
	}

	@profile
	sampleCoverage(value: number, invert: boolean): void {
		const commands = this._commands;
		if (commands) {
			commands.sampleCoverage(value, invert);
		} else {
			this.native.sampleCoverage(value, invert);
		}
	}

	@profile
	scissor(x: number, y: number, width: number, height: number): void {
		const commands = this._commands;
		if (commands) {
			commands.u4(Op.SCISSOR, x, y, width, height);
		} else {
			this.native.scissor(x, y, width, height);
		}
	}

	@profile
	shaderSource(shader: WebGLShader, source: string): void {
		const value = shader ? shader.native : 0;
		this.native.shaderSource(value, source);
	}

	@profile
	stencilFuncSeparate(face: number, func: number, ref: number, mask: number): void {
		const commands = this._commands;
		if (commands) {
			commands.u4(Op.STENCIL_FUNC_SEPARATE, face, func, ref, mask);
		} else {
			this.native.stencilFuncSeparate(face, func, ref, mask);
		}
	}

	@profile
	stencilFunc(func: number, ref: number, mask: number): void {
		const commands = this._commands;
		if (commands) {
			commands.u3(Op.STENCIL_FUNC, func, ref, mask);
		} else {
			this.native.stencilFunc(func, ref, mask);
		}
	}

	@profile
	stencilMaskSeparate(face: number, mask: number): void {
		const commands = this._commands;
		if (commands) {
			commands.u2(Op.STENCIL_MASK_SEPARATE, face, mask);
		} else {
			this.native.stencilMaskSeparate(face, mask);
		}
	}

	@profile
	stencilMask(mask: number): void {
		const commands = this._commands;
		if (commands) {
			commands.u1(Op.STENCIL_MASK, mask);
		} else {
			this.native.stencilMask(mask);
		}
	}

	@profile
	stencilOpSeparate(face: number, fail: number, zfail: number, zpass: number): void {
		const commands = this._commands;
		if (commands) {
			commands.u4(Op.STENCIL_OP_SEPARATE, face, fail, zfail, zpass);
		} else {
			this.native.stencilOpSeparate(face, fail, zfail, zpass);
		}
	}

	@profile
	stencilOp(fail: number, zfail: number, zpass: number): void {
		const commands = this._commands;
		if (commands) {
			commands.u3(Op.STENCIL_OP, fail, zfail, zpass);
		} else {
			this.native.stencilOp(fail, zfail, zpass);
		}
	}

	texImage2D(target: number, level: number, internalformat: number, format: number, type: number, pixels: any): void;

	texImage2D(target: number, level: number, internalformat: number, width: number, height: number, border: number, format: number, type: number, pixels: ArrayBufferView): void;

	@profile
	texImage2D(target: any, level: any, internalformat: any, width: any, height: any, border: any, format?: any, type?: any, pixels?: any) {
		const length = arguments.length;
		if (length === 9) {
			pixels = fromSvgSource(pixels);
			if (NAPI_HOST && isTexImageSource(pixels)) {
				// WebGL2's sized form with an image or canvas (PixiJS uploads text this way). Node-API hosts take
				// sources in the unsized form only, which sizes the texture from the source as the sized one does.
				this.texImage2D(target, level, internalformat, format, type ?? internalformat, pixels);
			} else if (pixels && typeof pixels.tagName === 'string' && (pixels.tagName === 'VID' || pixels.tagName === 'VIDEO') && pixels._video && typeof pixels._video.getCurrentFrame === 'function') {
				pixels._video.getCurrentFrame(this.native, this, target, level, internalformat, width, height);
			} else if (pixels && typeof pixels.getCurrentFrame === 'function') {
				pixels.getCurrentFrame(this.native, this, target, level, internalformat, width, height);
			} else if (pixels?._type === '2d' || pixels?._type?.indexOf('webgl') > -1 || pixels?._type === 'webgpu') {
				this.native.texImage2D(target, level, internalformat, width, height, border, format, type ?? internalformat, (pixels as any).native);
			} else if (pixels instanceof ImageAsset) {
				this.native.texImage2D(target, level, internalformat, width, height, border, format, type ?? internalformat, pixels.native);
			} else if (pixels instanceof ImageBitmap) {
				this.native.texImage2D(target, level, internalformat, width, height, border, format, type ?? internalformat, pixels.native);
			} else if (isCanvasView(pixels) || isOffscreenCanvas(pixels)) {
				this.native.texImage2D(target, level, internalformat, width, height, border, format, type ?? internalformat, canvasTextureSource(pixels));
			} else if (__ANDROID__ && pixels instanceof android.graphics.Bitmap) {
				(<any>org).nativescript.canvas.NSCWebGLRenderingContext.texImage2D(java.lang.Long.valueOf(this._contextPtr), target, level, internalformat, width, height, pixels, this.native.__flipY);
				//this.native.texImage2D(target, level, internalformat, width, height, pixels);
			} else if (__APPLE__ && pixels instanceof UIImage) {
				this.native.texImage2D(target, level, internalformat, width, height, pixels);
			} else if (pixels instanceof ImageSource && NAPI_HOST) {
				const asset = imageAssetFor(pixels);
				if (asset) {
					this.native.texImage2D(target, level, internalformat, width, height, border, format, type ?? internalformat, asset.native);
				}
			} else if (pixels instanceof ImageSource) {
				if (__ANDROID__) {
					(<any>org).nativescript.canvas.NSCWebGLRenderingContext.texImage2D(java.lang.Long.valueOf(this._contextPtr), target, level, internalformat, width, height, pixels.android, this.native.__flipY);
				}
			} else if (pixels && typeof pixels.tagName === 'string' && (pixels.tagName === 'IMG' || pixels.tagName === 'IMAGE')) {
				if (pixels._asset instanceof ImageAsset) {
					this.native.texImage2D(target, level, internalformat, width, height, border, format, type, pixels._asset.native);
				} else if (pixels._imageSource instanceof ImageSource && NAPI_HOST) {
					const asset = imageAssetFor(pixels._imageSource);
					if (asset) {
						this.native.texImage2D(target, level, internalformat, width, height, border, format, type, asset.native);
					}
				} else if (pixels._imageSource instanceof ImageSource) {
					if (__ANDROID__) {
						(<any>org).nativescript.canvas.NSCWebGLRenderingContext.texImage2D(java.lang.Long.valueOf(this._contextPtr), target, level, internalformat, width, height, pixels._imageSource.android, this.native.__flipY);
					}
				} else if (__ANDROID__ && pixels._image instanceof android.graphics.Bitmap) {
					(<any>org).nativescript.canvas.NSCWebGLRenderingContext.texImage2D(java.lang.Long.valueOf(this._contextPtr), target, level, internalformat, width, height, pixels._image, this.native.__flipY);
				} else if (__APPLE__ && pixels._image instanceof UIImage) {
					this.native.texImage2D(target, level, internalformat, width, height, pixels._image);
				} else if (typeof pixels.src === 'string') {
					if (__ANDROID__) {
						(<any>org).nativescript.canvas.NSCWebGLRenderingContext.texImage2D(java.lang.Long.valueOf(this._contextPtr), target, level, internalformat, width, height, ImageSource.fromFileSync(pixels.src).android, this.native.__flipY);
					}
				}
			} else if (pixels && typeof pixels.tagName === 'string' && pixels.tagName === 'CANVAS' && isCanvasView(pixels._canvas)) {
				this.native.texImage2D(target, level, internalformat, width, height, border, format, type, pixels._canvas.native);
			} else if (pixels instanceof ImageData) {
				this.native.texImage2D(target, level, internalformat, width, height, border, format, type, (<any>pixels).native);
			} else {
				this.native.texImage2D(target, level, internalformat, width, height, border, format, type, pixels);
			}
		} else if (length === 6) {
			border = fromSvgSource(border);
			if (border && typeof border.tagName === 'string' && (border.tagName === 'VID' || border.tagName === 'VIDEO') && border._video && typeof border._video.getCurrentFrame === 'function') {
				border._video.getCurrentFrame(this.native, this, target, level, internalformat, width, height);
			} else if (border && typeof border.getCurrentFrame === 'function') {
				border.getCurrentFrame(this.native, this, target, level, internalformat, width, height);
			} else if (border?._type === '2d' || border?._type?.indexOf('webgl') > -1 || border?._type === 'webgpu') {
				this.native.texImage2D(target, level, internalformat, width, height, (border as any).native);
			} else if (border instanceof ImageAsset) {
				this.native.texImage2D(target, level, internalformat, width, height, border.native);
			} else if (border instanceof ImageBitmap) {
				this.native.texImage2D(target, level, internalformat, width, height, border.native);
			} else if (isCanvasView(border) || isOffscreenCanvas(border)) {
				this.native.texImage2D(target, level, internalformat, width, height, canvasTextureSource(border));
			} else if (__ANDROID__ && border instanceof android.graphics.Bitmap) {
				(<any>org).nativescript.canvas.NSCWebGLRenderingContext.texImage2D(java.lang.Long.valueOf(this._contextPtr), target, level, internalformat, width, height, border, this.native.__flipY);
			} else if (__APPLE__ && border instanceof UIImage) {
				this.native.texImage2D(target, level, internalformat, width, height, border);
			} else if (border instanceof ImageSource) {
				if (__ANDROID__) {
					(<any>org).nativescript.canvas.NSCWebGLRenderingContext.texImage2D(java.lang.Long.valueOf(this._contextPtr), target, level, internalformat, width, height, border.android, this.native.__flipY);
				}
			} else if (border && typeof border.tagName === 'string' && (border.tagName === 'IMG' || border.tagName === 'IMAGE')) {
				if (border._asset instanceof ImageAsset) {
					this.native.texImage2D(target, level, internalformat, width, height, border._asset.native);
				} else if (border._imageSource instanceof ImageSource) {
					if (__ANDROID__) {
						(<any>org).nativescript.canvas.NSCWebGLRenderingContext.texImage2D(java.lang.Long.valueOf(this._contextPtr), target, level, internalformat, width, height, border._imageSource.android, this.native.__flipY);
					}
				} else if (__ANDROID__ && border._image instanceof android.graphics.Bitmap) {
					(<any>org).nativescript.canvas.NSCWebGLRenderingContext.texImage2D(java.lang.Long.valueOf(this._contextPtr), target, level, internalformat, width, height, border._image, this.native.__flipY);
				} else if (__APPLE__ && border._image instanceof UIImage) {
					this.native.texImage2D(target, level, internalformat, width, height, border._image);
				} else if (typeof border.src === 'string') {
					if (__ANDROID__) {
						(<any>org).nativescript.canvas.NSCWebGLRenderingContext.texImage2D(java.lang.Long.valueOf(this._contextPtr), target, level, internalformat, width, height, ImageSource.fromFileSync(border.src).android, this.native.__flipY);
					}
				}
			} else if (border && typeof border.tagName === 'string' && border.tagName === 'CANVAS' && isCanvasView(border._canvas)) {
				this.native.texImage2D(target, level, internalformat, width, height, border._canvas.native);
			} else if (border instanceof ImageData) {
				this.native.texImage2D(target, level, internalformat, width, height, (<any>border).native);
			}
		}
	}

	@profile
	texParameterf(target: number, pname: number, param: number): void {
		this.native.texParameterf(target, pname, param);
	}

	@profile
	texParameteri(target: number, pname: number, param: number): void {
		this.native.texParameteri(target, pname, param);
	}

	texElementSubImage2D(target: number, level: number, xoffset: number, yoffset: number, element: any, config: { sx?: number; sy?: number; swidth?: number; sheight?: number; width?: number; height?: number } = {}): void {
		const owner = (this as any)._canvas;
		if (isOffscreenCanvas(owner) && !(element instanceof ElementImage)) {
			throw new TypeError("Failed to execute 'texElementSubImage2D' on 'WebGLRenderingContext': parameter 5 is not of type 'ElementImage'.");
		}
		const source = resolveElementSource(owner, element, 'texElementSubImage2D');
		const cropped = config.sx !== undefined || config.sy !== undefined || config.swidth !== undefined || config.sheight !== undefined;
		const crop = cropped ? { x: config.sx ?? 0, y: config.sy ?? 0, width: config.swidth ?? source.width - (config.sx ?? 0), height: config.sheight ?? source.height - (config.sy ?? 0) } : null;
		const { asset } = elementAsset(source, 'texElementSubImage2D', crop, config.width, config.height);
		this.texSubImage2D(target, level, xoffset, yoffset, this.RGBA, this.UNSIGNED_BYTE, asset);
	}

	texSubImage2D(target: number, level: number, xoffset: number, yoffset: number, width: number, height: number, format: number, type: number, pixels: ArrayBufferView): void;

	texSubImage2D(target: number, level: number, xoffset: number, yoffset: number, format: number, type: number, pixels: any): void;

	@profile
	texSubImage2D(target: any, level: any, xoffset: any, yoffset: any, width: any, height: any, format: any, type?: any, pixels?: any) {
		const length = arguments.length;
		if (length === 9) {
			pixels = fromSvgSource(pixels);
			if (NAPI_HOST && isTexImageSource(pixels)) {
				// As in texImage2D: sources go through the unsized form on Node-API hosts.
				this.texSubImage2D(target, level, xoffset, yoffset, format, type, pixels);
			} else if (pixels && typeof pixels.tagName === 'string' && (pixels.tagName === 'VID' || pixels.tagName === 'VIDEO') && pixels._video && typeof pixels._video.getCurrentFrame === 'function') {
				pixels._video.getCurrentFrame(this.native, this, target, level, format, format);
			} else if (pixels && typeof pixels.getCurrentFrame === 'function') {
				pixels.getCurrentFrame(this.native, this, target, level, format, format);
			} else {
				this.native.texSubImage2D(target, level, xoffset, yoffset, width, height, format, type, pixels);
			}
		} else if (length === 7) {
			format = fromSvgSource(format);
			if (format?._type === '2d' || format?._type?.indexOf('webgl') > -1 || format?._type === 'webgpu') {
				this.native.texSubImage2D(target, level, xoffset, yoffset, width, height, (format as any).native);
			} else if (format && typeof format.tagName === 'string' && (format.tagName === 'VID' || format.tagName === 'VIDEO') && format._video && typeof format._video.getCurrentFrame === 'function') {
				format._video.getCurrentFrame(this.native, this, target, level, width, height);
			} else if (format && typeof format.getCurrentFrame === 'function') {
				format.getCurrentFrame(this.native, this, target, level, width, height);
			} else if (__ANDROID__ && format instanceof android.graphics.Bitmap) {
				// todo
				this.native.texSubImage2D(target, level, xoffset, yoffset, width, height, format);
			} else if (format instanceof ImageSource) {
				if (__ANDROID__) {
					this.native.texSubImage2D(target, level, xoffset, yoffset, width, height, format.android);
				}
				if (__APPLE__) {
					this.native.texSubImage2D(target, level, xoffset, yoffset, width, height, format.ios);
				}
			} else if (format instanceof ImageAsset) {
				this.native.texSubImage2D(target, level, xoffset, yoffset, width, height, format.native);
			} else if (isCanvasView(format) || isOffscreenCanvas(format)) {
				this.native.texSubImage2D(target, level, xoffset, yoffset, width, height, canvasTextureSource(format));
			} else if (format instanceof ImageBitmap) {
				this.native.texSubImage2D(target, level, xoffset, yoffset, width, height, format.native);
			} else if (format && typeof format.tagName === 'string' && (format.tagName === 'IMG' || format.tagName === 'IMAGE')) {
				if (format._imageSource instanceof ImageSource) {
					if (__ANDROID__) {
						this.native.texSubImage2D(target, level, xoffset, yoffset, width, height, format._imageSource.android);
					}
					if (__APPLE__) {
						this.native.texSubImage2D(target, level, xoffset, yoffset, width, height, format._imageSource.ios);
					}
				} else if (__ANDROID__ && format._image instanceof android.graphics.Bitmap) {
					this.native.texSubImage2D(target, level, xoffset, yoffset, width, height, format._image);
				} else if (__APPLE__ && format._image instanceof UIImage) {
					this.native.texSubImage2D(target, level, xoffset, yoffset, width, height, format._image);
				} else if (format._asset instanceof ImageAsset) {
					this.native.texSubImage2D(target, level, xoffset, yoffset, width, height, format._asset.native);
				} else if (typeof format.src === 'string') {
					const result = ImageSource.fromFileSync(format.src);
					if (__ANDROID__ && result.android) {
						this.native.texSubImage2D(target, level, xoffset, yoffset, width, height, result.android);
					}
					if (__APPLE__ && result.ios) {
						this.native.texSubImage2D(target, level, xoffset, yoffset, width, height, result.ios);
					}
				}
			} else if (format && typeof format.tagName === 'string' && format.tagName === 'CANVAS' && isCanvasView(format._canvas)) {
				this.native.texSubImage2D(target, level, xoffset, yoffset, width, height, format._canvas.native);
			} else if (format instanceof ImageData) {
				this.native.texSubImage2D(target, level, xoffset, yoffset, width, height, (<any>format).native);
			}
		}
	}

	@profile
	uniform1f(location: WebGLUniformLocation, v0: number): void {
		if (!location) {
			return;
		}
		const commands = this._commands;
		const id = location._locationId;
		if (commands && id !== undefined) {
			commands.if1(Op.UNIFORM1F, id, v0);
		} else {
			this.native.uniform1f(location.native, v0);
		}
	}

	@profile
	uniform1iv(location: WebGLUniformLocation, value: number[] | Int32Array): void {
		if (!location) {
			return;
		}
		const commands = this._commands;
		const id = location._locationId;
		if (commands && id !== undefined && isList(value)) {
			commands.words1(Op.UNIFORM1IV, id, value);
		} else {
			this.native.uniform1iv(location.native, value);
		}
	}

	@profile
	uniform1fv(location: WebGLUniformLocation, value: number[] | Float32Array): void {
		if (!location) {
			return;
		}
		const commands = this._commands;
		const id = location._locationId;
		if (commands && id !== undefined && isList(value)) {
			commands.floats1(Op.UNIFORM1FV, id, value);
		} else {
			this.native.uniform1fv(location.native, value);
		}
	}

	@profile
	uniform1i(location: WebGLUniformLocation, v0: number): void {
		if (!location) {
			return;
		}
		const commands = this._commands;
		const id = location._locationId;
		if (commands && id !== undefined) {
			commands.u2(Op.UNIFORM1I, id, Number(v0));
		} else {
			this.native.uniform1i(location.native, Number(v0));
		}
	}

	@profile
	uniform2f(location: WebGLUniformLocation, v0: number, v1: number): void {
		if (!location) {
			return;
		}
		const commands = this._commands;
		const id = location._locationId;
		if (commands && id !== undefined) {
			commands.if2(Op.UNIFORM2F, id, v0, v1);
		} else {
			this.native.uniform2f(location.native, v0, v1);
		}
	}

	@profile
	uniform2iv(location: WebGLUniformLocation, value: number[] | Int32Array): void {
		if (!location) {
			return;
		}
		const commands = this._commands;
		const id = location._locationId;
		if (commands && id !== undefined && isList(value)) {
			commands.words1(Op.UNIFORM2IV, id, value);
		} else {
			this.native.uniform2iv(location.native, value);
		}
	}

	@profile
	uniform2fv(location: WebGLUniformLocation, value: number[] | Float32Array): void {
		if (!location) {
			return;
		}
		const commands = this._commands;
		const id = location._locationId;
		if (commands && id !== undefined && isList(value)) {
			commands.floats1(Op.UNIFORM2FV, id, value);
		} else {
			this.native.uniform2fv(location.native, value);
		}
	}

	@profile
	uniform2i(location: WebGLUniformLocation, v0: number, v1: number): void {
		if (!location) {
			return;
		}
		const commands = this._commands;
		const id = location._locationId;
		if (commands && id !== undefined) {
			commands.u3(Op.UNIFORM2I, id, v0, v1);
		} else {
			this.native.uniform2i(location.native, v0, v1);
		}
	}

	@profile
	uniform3f(location: WebGLUniformLocation, v0: number, v1: number, v2: number): void {
		if (!location) {
			return;
		}
		const commands = this._commands;
		const id = location._locationId;
		if (commands && id !== undefined) {
			commands.if3(Op.UNIFORM3F, id, v0, v1, v2);
		} else {
			this.native.uniform3f(location.native, v0, v1, v2);
		}
	}

	@profile
	uniform3iv(location: WebGLUniformLocation, value: number[] | Int32Array): void {
		if (!location) {
			return;
		}
		const commands = this._commands;
		const id = location._locationId;
		if (commands && id !== undefined && isList(value)) {
			commands.words1(Op.UNIFORM3IV, id, value);
		} else {
			this.native.uniform3iv(location.native, value);
		}
	}

	@profile
	uniform3fv(location: WebGLUniformLocation, value: number[] | Float32Array): void {
		if (!location) {
			return;
		}
		const commands = this._commands;
		const id = location._locationId;
		if (commands && id !== undefined && isList(value)) {
			commands.floats1(Op.UNIFORM3FV, id, value);
		} else {
			this.native.uniform3fv(location.native, value);
		}
	}

	@profile
	uniform3i(location: WebGLUniformLocation, v0: number, v1: number, v2: number): void {
		if (!location) {
			return;
		}
		const commands = this._commands;
		const id = location._locationId;
		if (commands && id !== undefined) {
			commands.u4(Op.UNIFORM3I, id, v0, v1, v2);
		} else {
			this.native.uniform3i(location.native, v0, v1, v2);
		}
	}

	@profile
	uniform4f(location: WebGLUniformLocation, v0: number, v1: number, v2: number, v3: number): void {
		if (!location) {
			return;
		}
		const commands = this._commands;
		const id = location._locationId;
		if (commands && id !== undefined) {
			commands.if4(Op.UNIFORM4F, id, v0, v1, v2, v3);
		} else {
			this.native.uniform4f(location.native, v0, v1, v2, v3);
		}
	}

	@profile
	uniform4iv(location: WebGLUniformLocation, value: number[] | Int32Array): void {
		if (!location) {
			return;
		}
		const commands = this._commands;
		const id = location._locationId;
		if (commands && id !== undefined && isList(value)) {
			commands.words1(Op.UNIFORM4IV, id, value);
		} else {
			this.native.uniform4iv(location.native, value);
		}
	}

	@profile
	uniform4fv(location: WebGLUniformLocation, value: number[] | Float32Array): void {
		if (!location) {
			return;
		}
		const commands = this._commands;
		const id = location._locationId;
		if (commands && id !== undefined && isList(value)) {
			commands.floats1(Op.UNIFORM4FV, id, value);
		} else {
			this.native.uniform4fv(location.native, value);
		}
	}

	@profile
	uniform4i(location: WebGLUniformLocation, v0: number, v1: number, v2: number, v3: number): void {
		if (!location) {
			return;
		}
		const commands = this._commands;
		const id = location._locationId;
		if (commands && id !== undefined) {
			commands.u5(Op.UNIFORM4I, id, v0, v1, v2, v3);
		} else {
			this.native.uniform4i(location.native, v0, v1, v2, v3);
		}
	}

	@profile
	uniformMatrix2fv(location: WebGLUniformLocation, transpose: boolean, value: number[] | Float32Array): void {
		if (!location) {
			return;
		}
		const commands = this._commands;
		const id = location._locationId;
		if (commands && id !== undefined && isList(value)) {
			commands.floats2(Op.UNIFORM_MATRIX2FV, id, transpose ? 1 : 0, value);
		} else {
			this.native.uniformMatrix2fv(location.native, transpose, value);
		}
	}

	@profile
	uniformMatrix3fv(location: WebGLUniformLocation, transpose: boolean, value: number[] | Float32Array): void {
		if (!location) {
			return;
		}
		const commands = this._commands;
		const id = location._locationId;
		if (commands && id !== undefined && isList(value)) {
			commands.floats2(Op.UNIFORM_MATRIX3FV, id, transpose ? 1 : 0, value);
		} else {
			this.native.uniformMatrix3fv(location.native, transpose, value);
		}
	}

	@profile
	uniformMatrix4fv(location: WebGLUniformLocation, transpose: boolean, value: number[] | Float32Array): void {
		if (!location) {
			return;
		}
		const commands = this._commands;
		const id = location._locationId;
		if (commands && id !== undefined && isList(value)) {
			commands.floats2(Op.UNIFORM_MATRIX4FV, id, transpose ? 1 : 0, value);
		} else {
			this.native.uniformMatrix4fv(location.native, transpose, value);
		}
	}

	@profile
	useProgram(program: WebGLProgram): void {
		const commands = this._commands;
		const id = program ? program._programId : 0;
		if (commands && id !== undefined) {
			commands.u1(Op.USE_PROGRAM, id);
		} else {
			this.native.useProgram(program ? program.native : 0);
		}
		this._program = program ?? null;
	}

	@profile
	validateProgram(program: WebGLProgram): void {
		const value = program.native;
		this.native.validateProgram(value);
	}

	@profile
	vertexAttrib1f(index: number, v0: number): void {
		const commands = this._commands;
		if (commands) {
			commands.if1(Op.VERTEX_ATTRIB1F, index, v0);
		} else {
			this.native.vertexAttrib1f(index, v0);
		}
	}

	@profile
	vertexAttrib1fv(index: number, value: number[] | Float32Array): void {
		const commands = this._commands;
		if (commands && isList(value) && value.length >= 1) {
			commands.if1(Op.VERTEX_ATTRIB1F, index, value[0]);
		} else {
			this.native.vertexAttrib1fv(index, value);
		}
	}

	@profile
	vertexAttrib2f(index: number, v0: number, v1: number): void {
		const commands = this._commands;
		if (commands) {
			commands.if2(Op.VERTEX_ATTRIB2F, index, v0, v1);
		} else {
			this.native.vertexAttrib2f(index, v0, v1);
		}
	}

	@profile
	vertexAttrib2fv(index: number, value: number[] | Float32Array): void {
		const commands = this._commands;
		if (commands && isList(value) && value.length >= 2) {
			commands.if2(Op.VERTEX_ATTRIB2F, index, value[0], value[1]);
		} else {
			this.native.vertexAttrib2fv(index, value);
		}
	}

	@profile
	vertexAttrib3f(index: number, v0: number, v1: number, v2: number): void {
		const commands = this._commands;
		if (commands) {
			commands.if3(Op.VERTEX_ATTRIB3F, index, v0, v1, v2);
		} else {
			this.native.vertexAttrib3f(index, v0, v1, v2);
		}
	}

	@profile
	vertexAttrib3fv(index: number, value: number[] | Float32Array): void {
		const commands = this._commands;
		if (commands && isList(value) && value.length >= 3) {
			commands.if3(Op.VERTEX_ATTRIB3F, index, value[0], value[1], value[2]);
		} else {
			this.native.vertexAttrib3fv(index, value);
		}
	}

	@profile
	vertexAttrib4f(index: number, v0: number, v1: number, v2: number, v3: number): void {
		const commands = this._commands;
		if (commands) {
			commands.if4(Op.VERTEX_ATTRIB4F, index, v0, v1, v2, v3);
		} else {
			this.native.vertexAttrib4f(index, v0, v1, v2, v3);
		}
	}

	@profile
	vertexAttrib4fv(index: number, value: number[] | Float32Array): void {
		const commands = this._commands;
		if (commands && isList(value) && value.length >= 4) {
			commands.if4(Op.VERTEX_ATTRIB4F, index, value[0], value[1], value[2], value[3]);
		} else {
			this.native.vertexAttrib4fv(index, value);
		}
	}

	@profile
	vertexAttribPointer(index: number, size: number, type: number, normalized: boolean, stride: number, offset: number): void {
		const commands = this._commands;
		if (commands && isWord(offset)) {
			commands.u6(Op.VERTEX_ATTRIB_POINTER, index, size, type, normalized ? 1 : 0, stride, offset);
		} else {
			this.native.vertexAttribPointer(index, size, type, !!normalized, stride, offset);
		}
	}

	@profile
	viewport(x: number, y: number, width: number, height: number): void {
		const commands = this._commands;
		if (commands) {
			commands.u4(Op.VIEWPORT, x, y, width, height);
		} else {
			this.native.viewport(x, y, width, height);
		}
	}

	protected _glCheckError(message: string) {
		if (!WebGLRenderingContext.isDebug) {
			return;
		}
		if (WebGLRenderingContext.filter === 'both' || WebGLRenderingContext.filter === 'error') {
			console.log(message, this.getError());
		}
	}

	protected _checkArgs(message, args) {
		if (!WebGLRenderingContext.isDebug) {
			return;
		}
		if (WebGLRenderingContext.filter === 'both' || WebGLRenderingContext.filter === 'args') {
			console.log('/**** ', message, ' ****/');
			console.dir(args);
			console.log('/**** ', message, ' ****/');
		}
	}
}

export class WebGLRenderingContext extends WebGLRenderingContextBase {}
