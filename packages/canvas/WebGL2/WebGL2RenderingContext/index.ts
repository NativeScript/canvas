import { WebGLQuery } from '../WebGLQuery';
import { WebGLSampler } from '../WebGLSampler';
import { WebGLSync } from '../WebGLSync';
import { WebGLTransformFeedback } from '../WebGLTransformFeedback';
import { WebGLVertexArrayObject } from '../WebGLVertexArrayObject';
import { WebGLShader } from '../../WebGL/WebGLShader';
import { WebGLFramebuffer } from '../../WebGL/WebGLFramebuffer';
import { WebGLTexture } from '../../WebGL/WebGLTexture';
import { WebGLProgram } from '../../WebGL/WebGLProgram';
import { WebGLUniformLocation } from '../../WebGL/WebGLUniformLocation';
import { WebGLActiveInfo } from '../../WebGL/WebGLActiveInfo';
import { WebGLRenderbuffer } from '../../WebGL/WebGLRenderbuffer';
import { WebGLShaderPrecisionFormat } from '../../WebGL/WebGLShaderPrecisionFormat';
import { WebGLBuffer } from '../../WebGL/WebGLBuffer';

import { ImageAsset, fromSvgSource } from '../../ImageAsset';
import { ImageSource, Screen } from '@nativescript/core';
import { WebGL2RenderingContextBase } from './common';
import { installConstants } from '../../WebGL/WebGLRenderingContext';
import { ImageBitmap } from '../../ImageBitmap';

import { Helpers } from '../../helpers';
import { NAPI_HOST, POINTER_CONTEXT_HOST } from '../../platform';
import { imageAssetFor } from '../../platform/index';
import { isCanvasView, isOffscreenCanvas } from '../../Canvas/utils';
import { installSourceOffsets } from './source-offsets';
import { Op, isList, isWord } from '../../WebGL/commands';

export class WebGL2RenderingContext extends WebGL2RenderingContextBase {
	static {
		Helpers.initialize();
	}

	_context;
	_contextPtr: string;
	constructor(context, contextOptions, existing?: any) {
		super(null);
		if (existing) {
			this._context = existing;
			this.recordCommands = WebGL2RenderingContext.recordCommands;
			return;
		}
		let nativeContext = '0';
		if (__ANDROID__) {
			nativeContext = context.getNativeContextString();
		}

		if (POINTER_CONTEXT_HOST) {
			nativeContext = context.nativeContext.toString();
		}

		const ctx = BigInt(nativeContext);

		let direction = 0;
		if (__ANDROID__) {
			direction = (<any>org).nativescript.canvas.NSCCanvas.getDirection();
		} else {
			//direction = 1;
		}

		const native = global.CanvasModule.createWebGL2Context(contextOptions, ctx, Screen.mainScreen.scale, -16777216, Screen.mainScreen.scale * 160, direction);

		this._context = native;
		this._contextPtr = nativeContext;
		this.recordCommands = WebGL2RenderingContext.recordCommands;
	}

	/* Transform feedback */

	beginQuery(target: number, query: WebGLQuery): void {
		const value = query.native;
		this.native.beginQuery(target, value);
	}

	beginTransformFeedback(primitiveMode: number): void {
		this.native.beginTransformFeedback(primitiveMode);
	}

	bindBufferBase(target: number, index: number, buffer: WebGLBuffer | null): void {
		const commands = this._commands;
		const id = buffer ? buffer._bufferId : 0;
		if (commands && id !== undefined) {
			commands.u3(Op.BIND_BUFFER_BASE, target, index, id);
		} else {
			this.native.bindBufferBase(target, index, buffer ? buffer.native : null);
		}
	}

	bindBufferRange(target: number, index: number, buffer: WebGLBuffer | null, offset: number, size: number): void {
		const commands = this._commands;
		const id = buffer ? buffer._bufferId : 0;
		if (commands && id !== undefined && isWord(offset) && isWord(size)) {
			commands.u5(Op.BIND_BUFFER_RANGE, target, index, id, offset, size);
		} else {
			this.native.bindBufferRange(target, index, buffer ? buffer.native : null, offset, size);
		}
	}

	bindSampler(unit: number, sampler: WebGLSampler | null): void {
		const commands = this._commands;
		const id = sampler ? sampler._samplerId : 0;
		if (commands && id !== undefined) {
			commands.u2(Op.BIND_SAMPLER, unit, id);
		} else {
			this.native.bindSampler(unit, sampler ? sampler.native : null);
		}
	}

	bindTransformFeedback(target: number, transformFeedback: WebGLTransformFeedback | null): void {
		const value = transformFeedback ? transformFeedback.native : null;
		this.native.bindTransformFeedback(target, value);
	}

	bindVertexArray(vertexArray: WebGLVertexArrayObject | null): void {
		const commands = this._commands;
		const id = vertexArray ? vertexArray._vertexArrayId : 0;
		if (commands && id !== undefined) {
			commands.u1(Op.BIND_VERTEX_ARRAY, id);
		} else {
			this.native.bindVertexArray(vertexArray ? vertexArray.native : null);
		}
		this._vertexArray = vertexArray ?? null;
	}

	blitFramebuffer(srcX0: number, srcY0: number, srcX1: number, srcY1: number, dstX0: number, dstY0: number, dstX1: number, dstY1: number, mask: number, filter: number): void {
		this.native.blitFramebuffer(srcX0, srcY0, srcX1, srcY1, dstX0, dstY0, dstX1, dstY1, mask, filter);
	}

	clearBufferfi(buffer: number, drawbuffer: number, depth: number, stencil: number): void {
		const commands = this._commands;
		if (commands) {
			commands.clearBufferfi(buffer, drawbuffer, depth, stencil);
		} else {
			this.native.clearBufferfi(buffer, drawbuffer, depth, stencil);
		}
	}

	clearBufferfv(buffer: number, drawbuffer: number, values: number[] | Float32Array): void {
		const commands = this._commands;
		if (commands && isList(values)) {
			commands.floats2(Op.CLEAR_BUFFERFV, buffer, drawbuffer, values);
		} else {
			this.native.clearBufferfv(buffer, drawbuffer, values);
		}
	}

	clearBufferiv(buffer: number, drawbuffer: number, values: number[] | Int32Array): void {
		const commands = this._commands;
		if (commands && isList(values)) {
			commands.words2(Op.CLEAR_BUFFERIV, buffer, drawbuffer, values);
		} else {
			this.native.clearBufferiv(buffer, drawbuffer, values);
		}
	}

	clearBufferuiv(buffer: number, drawbuffer: number, values: number[] | Uint32Array): void {
		const commands = this._commands;
		if (commands && isList(values)) {
			commands.words2(Op.CLEAR_BUFFERUIV, buffer, drawbuffer, values);
		} else {
			this.native.clearBufferuiv(buffer, drawbuffer, values);
		}
	}

	clientWaitSync(sync: WebGLSync, flags: number, timeout: number): number {
		const value = sync.native;
		return this.native.clientWaitSync(value, flags, timeout);
	}

	compressedTexImage3D(target: number, level: number, internalformat: number, width: number, height: number, depth: number, border: number, imageSize: number, offset: any);

	compressedTexImage3D(target: number, level: number, internalformat: number, width: number, height: number, depth: number, border: number, srcData: any, srcOffset: number = 0, srcLengthOverride: number = 0): void {
		this.native.compressedTexImage3D(target, level, internalformat, width, height, depth, border, srcData, srcOffset, srcLengthOverride);
	}

	compressedTexSubImage3D(target: number, level: number, xoffset: number, yoffset: number, zoffset: number, width: number, height: number, depth: number, format: number, imageSize: number, offset: any);

	compressedTexSubImage3D(target: number, level: number, xoffset: number, yoffset: number, zoffset: number, width: number, height: number, depth: number, format: number, srcData: any, srcOffset: number = 0, srcLengthOverride: number = 0): void {
		this.native.compressedTexSubImage3D(target, level, xoffset, yoffset, zoffset, width, height, depth, format, srcData, srcOffset, srcLengthOverride);
	}

	/* Transform feedback */

	/* Framebuffers and renderbuffers */

	copyBufferSubData(readTarget: number, writeTarget: number, readOffset: number, writeOffset: number, size: number): void {
		this.native.copyBufferSubData(readTarget, writeTarget, readOffset, writeOffset, size);
	}

	copyTexSubImage3D(target: number, level: number, xoffset: number, yoffset: number, zoffset: number, x: number, y: number, width: number, height: number): void {
		this.native.copyTexSubImage3D(target, level, xoffset, yoffset, zoffset, x, y, width, height);
	}

	createQuery(): WebGLQuery | null {
		const id = this.native.createQuery();
		return id ? new WebGLQuery(id) : null;
	}

	createSampler(): WebGLSampler | null {
		const id = this.native.createSampler();
		return id ? new WebGLSampler(id) : null;
	}

	createTransformFeedback(): WebGLTransformFeedback | null {
		const id = this.native.createTransformFeedback();
		return id ? new WebGLTransformFeedback(id) : null;
	}

	createVertexArray(): WebGLVertexArrayObject | null {
		const id = this.native.createVertexArray();
		return id ? new WebGLVertexArrayObject(id) : null;
	}

	deleteQuery(query: WebGLQuery | null): void {
		if (!query) {
			return;
		}
		const value = query.native;
		this.native.deleteQuery(value);
	}

	deleteSampler(sampler: WebGLSampler | null): void {
		if (!sampler) {
			return;
		}
		const value = sampler.native;
		this.native.deleteSampler(value);
	}

	deleteSync(sync: WebGLSync | null): void {
		if (!sync) {
			return;
		}
		const value = sync.native;
		this.native.deleteSync(value);
	}

	deleteTransformFeedback(transformFeedback: WebGLTransformFeedback | null): void {
		if (!transformFeedback) {
			return;
		}
		const value = transformFeedback.native;
		this.native.deleteTransformFeedback(value);
	}

	deleteVertexArray(vertexArray: WebGLVertexArrayObject | null): void {
		if (!vertexArray) {
			return;
		}
		const value = vertexArray.native;
		this.native.deleteVertexArray(value);
		if (this._vertexArray === vertexArray) {
			this._vertexArray = null;
		}
	}

	drawArraysInstanced(mode: number, first: number, count: number, instanceCount: number): void {
		const commands = this._commands;
		if (commands) {
			commands.u4(Op.DRAW_ARRAYS_INSTANCED, mode, first, count, instanceCount);
		} else {
			this.native.drawArraysInstanced(mode, first, count, instanceCount);
		}
	}

	drawBuffers(buffers: number[]): void {
		const commands = this._commands;
		if (commands && isList(buffers)) {
			commands.words0(Op.DRAW_BUFFERS, buffers);
		} else {
			this.native.drawBuffers(buffers);
		}
	}

	drawElementsInstanced(mode: number, count: number, type: number, offset: number, instanceCount: number): void {
		const commands = this._commands;
		if (commands && isWord(offset)) {
			commands.u5(Op.DRAW_ELEMENTS_INSTANCED, mode, count, type, offset, instanceCount);
		} else {
			this.native.drawElementsInstanced(mode, count, type, offset, instanceCount);
		}
	}

	drawRangeElements(mode: number, start: number, end: number, count: number, type: number, offset: number): void {
		const commands = this._commands;
		if (commands && isWord(offset)) {
			commands.u6(Op.DRAW_RANGE_ELEMENTS, mode, start, end, count, type, offset);
		} else {
			this.native.drawRangeElements(mode, start, end, count, type, offset);
		}
	}

	endQuery(target: number): void {
		this.native.endQuery(target);
	}

	endTransformFeedback(): void {
		this.native.endTransformFeedback();
	}

	fenceSync(condition: number, flags: number): WebGLSync | null {
		const sync = this.native.fenceSync(condition, flags);
		return sync ? new WebGLSync(sync) : null;
	}

	framebufferTextureLayer(target: number, attachment: number, texture: WebGLTexture | null, level: number, layer: number): void {
		// null detaches.
		const value = texture ? texture.native : 0;
		this.native.framebufferTextureLayer(target, attachment, value, level, layer);
	}

	/* Framebuffers and renderbuffers */

	/* Uniforms */

	getActiveUniformBlockName(program: WebGLProgram, uniformBlockIndex: number): string {
		const value = program.native;
		return this.native.getActiveUniformBlockName(value, uniformBlockIndex);
	}

	getActiveUniformBlockParameter(program: WebGLProgram, uniformBlockIndex: number, pname: number): any {
		const value = program.native;
		return this.native.getActiveUniformBlockParameter(value, uniformBlockIndex, pname);
	}

	getActiveUniforms(program: WebGLProgram, uniformIndices: number[], pname: number): any {
		const value = program.native;
		return this.native.getActiveUniforms(value, uniformIndices, pname);
	}

	getBufferSubData(target: number, srcByteOffset: number, dstData: ArrayBuffer, dstOffset: number = 0, length: number = 0): void {
		if (NAPI_HOST) {
			// The Node-API binding takes dstOffset and length in bytes.
			const size = (dstData as any).BYTES_PER_ELEMENT ?? 1;
			this.native.getBufferSubData(target, srcByteOffset, dstData, dstOffset * size, length * size);
			return;
		}
		this.native.getBufferSubData(target, srcByteOffset, dstData, dstOffset, length);
	}

	getFragDataLocation(program: WebGLProgram, name: string): number {
		const value = program.native;
		return this.native.getFragDataLocation(value, name);
	}

	getIndexedParameter(target: number, index: number): any {
		const param = this.native.getIndexedParameter(target, index);
		if (target === this.TRANSFORM_FEEDBACK_BUFFER_BINDING || target === this.UNIFORM_BUFFER_BINDING) {
			return param?.__id ? new WebGLBuffer(param) : null;
		}
		return param;
	}

	getInternalformatParameter(target: number, internalformat: number, pname: number): any {
		return this.native.getInternalformatParameter(target, internalformat, pname);
	}

	getQueryParameter(query: WebGLQuery, pname: number): any {
		const value = query.native;
		return this.native.getQueryParameter(value, pname);
	}

	//@ts-ignore
	getParameter(pname: number): number[] | number | WebGLBuffer | WebGLProgram | WebGLFramebuffer | WebGLRenderbuffer | WebGLTexture | Uint32Array | Int32Array | Float32Array | string | null {
		if (this._lost) {
			return null;
		}
		const tracked = this._trackedBinding(pname);
		if (tracked !== undefined) {
			return tracked;
		}
		const value = this.native.getParameter(pname);
		switch (pname) {
			case this.COPY_READ_BUFFER_BINDING:
			case this.COPY_WRITE_BUFFER_BINDING:
				if (value) {
					return new WebGLBuffer(value);
				}
				return null;
			case this.DRAW_FRAMEBUFFER_BINDING:
				if (value) {
					return new WebGLFramebuffer(value);
				}
				return null;
			default:
				return (this as any)._handleGetParameter(pname, value);
		}
	}

	getQuery(target: number, pname: number): any {
		const value = this.native.getQuery(target, pname);
		if (pname !== this.CURRENT_QUERY) {
			return value ?? null;
		}
		return value ? new WebGLQuery(value) : null;
	}

	getSamplerParameter(sampler: WebGLSampler, pname: number): any {
		const value = sampler.native;
		return this.native.getSamplerParameter(value, pname);
	}

	getSyncParameter(sync: WebGLSync, pname: number): any {
		const value = sync.native;
		return this.native.getSyncParameter(value, pname);
	}

	getTransformFeedbackVarying(program: WebGLProgram, index: number): any {
		const value = program.native;
		const info = this.native.getTransformFeedbackVarying(value, index);
		if (info) {
			return new WebGLActiveInfo(info);
		}
		return null;
	}

	getUniformBlockIndex(program: WebGLProgram, uniformBlockName: string): number {
		const value = program.native;
		return this.native.getUniformBlockIndex(value, uniformBlockName);
	}

	getUniformIndices(program: WebGLProgram, uniformNames: string[]): number[] {
		const value = program.native;
		return this.native.getUniformIndices(value, uniformNames);
	}

	invalidateFramebuffer(target: number, attachments: number[]): void {
		this.native.invalidateFramebuffer(target, attachments);
	}

	invalidateSubFramebuffer(target: number, attachments: number[], x: number, y: number, width: number, height: number): void {
		this.native.invalidateSubFramebuffer(target, attachments, x, y, width, height);
	}

	isQuery(query: WebGLQuery | null): boolean {
		if (!query) {
			return false;
		}
		const value = query.native;
		return this.native.isQuery(value);
	}

	isSampler(sampler: WebGLSampler | null): boolean {
		if (!sampler) {
			return false;
		}
		const value = sampler.native;
		return this.native.isSampler(value);
	}

	isSync(sync: WebGLSync | null): boolean {
		if (!sync) {
			return false;
		}
		const value = sync.native;
		return this.native.isSync(value);
	}

	isTransformFeedback(transformFeedback: WebGLTransformFeedback | null): boolean {
		if (!transformFeedback) {
			return false;
		}
		const value = transformFeedback.native;
		return this.native.isTransformFeedback(value);
	}

	isVertexArray(vertexArray: WebGLVertexArrayObject | null): boolean {
		if (!vertexArray) {
			return false;
		}
		const value = vertexArray.native;
		return this.native.isVertexArray(value);
	}

	pauseTransformFeedback(): void {
		this.native.pauseTransformFeedback();
	}

	readBuffer(src: number): void {
		const commands = this._commands;
		if (commands) {
			commands.u1(Op.READ_BUFFER, src);
		} else {
			this.native.readBuffer(src);
		}
	}

	renderbufferStorageMultisample(target: number, samples: number, internalFormat: number, width: number, height: number): void {
		this.native.renderbufferStorageMultisample(target, samples, internalFormat, width, height);
	}

	resumeTransformFeedback(): void {
		this.native.resumeTransformFeedback();
	}

	samplerParameterf(sampler: WebGLSampler, pname: number, param: number): void {
		const value = sampler.native;
		this.native.samplerParameterf(value, pname, param);
	}

	/* Uniforms */

	/* Sync objects */

	samplerParameteri(sampler: WebGLSampler, pname: number, param: number): void {
		const value = sampler.native;
		this.native.samplerParameteri(value, pname, param);
	}

	texImage3D(target: number, level: number, internalformat: number, width: number, height: number, depth: number, border: number, format: number, type: number, offset: any);

	texImage3D(target: number, level: number, internalformat: number, width: number, height: number, depth: number, border: number, format: number, type: number, source: any, srcOffset: number = 0): void {
		if (source === null || source === undefined) {
			if (__ANDROID__) {
				this.native.texImage3D(target, level, internalformat, width, height, depth, border, format, type, 0);
			} else {
				this.native.texImage3D(target, level, internalformat, width, height, depth, border, format, type, null);
			}
			return;
		}
		source = fromSvgSource(source);
		if (source && typeof source.tagName === 'string' && (source.tagName === 'VID' || source.tagName === 'VIDEO') && source._video && typeof source._video.getFrameForTexImage3D === 'function') {
			source._video.getFrameForTexImage3D(this.native, this, target, level, internalformat, width, height, depth, border, format, type);
			return;
		}
		if (source && typeof source.getFrameForTexImage3D === 'function') {
			source.getFrameForTexImage3D(this.native, this, target, level, internalformat, width, height, depth, border, format, type);
			return;
		}
		if (typeof source === 'number') {
			this.native.texImage3D(target, level, internalformat, width, height, depth, border, format, type, source);
		} else if (source && source.buffer) {
			this.native.texImage3D(target, level, internalformat, width, height, depth, border, format, type, source, srcOffset);
		} else if (source?._type === '2d' || source?._type?.indexOf('webgl') > -1 || source?._type === 'webgpu') {
			this.native.texImage3D(target, level, internalformat, width, height, depth, border, format, type, (source as any).native);
		} else if (__ANDROID__ && source instanceof android.graphics.Bitmap) {
			this.native.texImage3D(target, level, internalformat, width, height, depth, border, format, type, source);
		} else if (source instanceof ImageSource) {
			this.native.texImage3D(target, level, internalformat, width, height, depth, border, format, type, NAPI_HOST ? imageAssetFor(source)?.native : source.android);
		} else if (source instanceof ImageAsset) {
			this.native.texImage3D(target, level, internalformat, width, height, depth, border, format, type, source.native);
		} else if (isCanvasView(source) || isOffscreenCanvas(source)) {
			this.native.texImage3D(target, level, internalformat, width, height, depth, border, format, type, source.native);
		} else if (source instanceof ImageBitmap) {
			this.native.texImage3D(target, level, internalformat, width, height, depth, border, format, type, source.native);
		} else if (source && typeof source.tagName === 'string' && (source.tagName === 'IMG' || source.tagName === 'IMAGE')) {
			if (source._imageSource instanceof ImageSource) {
				this.native.texImage3D(target, level, internalformat, width, height, depth, border, format, type, NAPI_HOST ? imageAssetFor(source._imageSource)?.native : source._imageSource.android);
			} else if (__ANDROID__ && source._image instanceof android.graphics.Bitmap) {
				this.native.texImage3D(target, level, internalformat, width, height, depth, border, format, type, source._image);
			} else if (source._asset instanceof ImageAsset) {
				this.native.texImage3D(target, level, internalformat, width, height, depth, border, format, type, source._asset.native);
			} else if (typeof source.src === 'string') {
				const result = ImageSource.fromFileSync(source.src);
				this.native.texImage3D(target, level, internalformat, width, height, depth, border, format, type, result ? (NAPI_HOST ? imageAssetFor(result)?.native : result.android) : null);
			}
		} else if (source && typeof source.tagName === 'string' && source.tagName === 'CANVAS' && isCanvasView(source._canvas)) {
			this.native.texImage3D(target, level, internalformat, width, height, depth, border, format, type, source._canvas.native);
		}
	}

	texStorage2D(target: number, levels: number, internalformat: number, width: number, height: number): void {
		this.native.texStorage2D(target, levels, internalformat, width, height);
	}

	texStorage3D(target: number, levels: number, internalformat: number, width: number, height: number, depth: number): void {
		this.native.texStorage3D(target, levels, internalformat, width, height, depth);
	}

	texSubImage3D(target: number, level: number, xoffset: number, yoffset: number, zoffset: number, width: number, height: number, depth: number, format: number, type: number, offset: any);

	texSubImage3D(target: number, level: number, xoffset: number, yoffset: number, zoffset: number, width: number, height: number, depth: number, format: number, type: number, srcData: any);

	texSubImage3D(target: number, level: number, xoffset: number, yoffset: number, zoffset: number, width: number, height: number, depth: number, format: number, type: number, srcData: any, srcOffset: number = 0): void {
		if (srcData && typeof srcData.tagName === 'string' && (srcData.tagName === 'VID' || srcData.tagName === 'VIDEO') && srcData._video && typeof srcData._video.getFrameForTexSubImage3D === 'function') {
			srcData._video.getFrameForTexSubImage3D(this.native, this, target, level, xoffset, yoffset, zoffset, width, height, depth, format, type);
			return;
		}
		if (srcData && typeof srcData.getFrameForTexSubImage3D === 'function') {
			srcData.getFrameForTexSubImage3D(this.native, this, target, level, xoffset, yoffset, zoffset, width, height, depth, format, type);
			return;
		}
		if (typeof srcData === 'number') {
			this.native.texSubImage3D(target, level, xoffset, yoffset, zoffset, width, height, depth, format, type, srcData);
		} else if (srcData && srcData.buffer) {
			this.native.texSubImage3D(target, level, xoffset, yoffset, zoffset, width, height, depth, format, type, srcData, srcOffset);
		} else if (srcData?._type === '2d' || srcData?._type?.indexOf('webgl') > -1 || srcData?._type === 'webgpu') {
			this.native.texSubImage3D(target, level, xoffset, yoffset, zoffset, width, height, depth, format, type, (srcData as any).native);
		} else if (__ANDROID__ && srcData instanceof android.graphics.Bitmap) {
			this.native.texSubImage3D(target, level, xoffset, yoffset, zoffset, width, height, depth, format, type, srcData);
		} else if (srcData instanceof ImageSource) {
			this.native.texSubImage3D(target, level, xoffset, yoffset, zoffset, width, height, depth, format, type, NAPI_HOST ? imageAssetFor(srcData)?.native : srcData.android);
		} else if (srcData instanceof ImageAsset) {
			this.native.texSubImage3D(target, level, xoffset, yoffset, zoffset, width, height, depth, format, type, srcData.native);
		} else if (isCanvasView(srcData) || isOffscreenCanvas(srcData)) {
			this.native.texSubImage3D(target, level, xoffset, yoffset, zoffset, width, height, depth, format, type, srcData.native);
		} else if (srcData instanceof ImageBitmap) {
			this.native.texSubImage3D(target, level, xoffset, yoffset, zoffset, width, height, depth, format, type, srcData.native);
		} else if (srcData && typeof srcData.tagName === 'string' && (srcData.tagName === 'IMG' || srcData.tagName === 'IMAGE')) {
			if (srcData._imageSource instanceof ImageSource) {
				this.native.texSubImage3D(target, level, xoffset, yoffset, zoffset, width, height, depth, format, type, NAPI_HOST ? imageAssetFor(srcData._imageSource)?.native : srcData._imageSource.android);
			} else if (__ANDROID__ && srcData._image instanceof android.graphics.Bitmap) {
				this.native.texSubImage3D(target, level, xoffset, yoffset, zoffset, width, height, depth, format, type, srcData._image);
			} else if (srcData._asset instanceof ImageAsset) {
				this.native.texSubImage3D(target, level, xoffset, yoffset, zoffset, width, height, depth, format, type, srcData._asset.native);
			} else if (typeof srcData.src === 'string') {
				const result = ImageSource.fromFileSync(srcData.src);
				this.native.texSubImage3D(target, level, xoffset, yoffset, zoffset, width, height, depth, format, type, result ? (NAPI_HOST ? imageAssetFor(result)?.native : result.android) : null);
			}
		} else if (srcData && typeof srcData.tagName === 'string' && srcData.tagName === 'CANVAS' && isCanvasView(srcData._canvas)) {
			this.native.texSubImage3D(target, level, xoffset, yoffset, zoffset, width, height, depth, format, type, srcData._canvas.native);
		}
	}

	transformFeedbackVaryings(program: WebGLProgram, varyings: string[], bufferMode: number): void {
		const value = program.native;
		this.native.transformFeedbackVaryings(value, varyings, bufferMode);
	}

	uniform1ui(location: WebGLUniformLocation | null, v0: number): void {
		if (!location) {
			return;
		}
		const commands = this._commands;
		const id = location._locationId;
		if (commands && id !== undefined) {
			commands.u2(Op.UNIFORM1UI, id, v0);
		} else {
			this.native.uniform1ui(location.native, v0);
		}
	}

	uniform1uiv(location: WebGLUniformLocation | null, data: Uint32Array): void {
		if (!location) {
			return;
		}
		const commands = this._commands;
		const id = location._locationId;
		if (commands && id !== undefined && isList(data)) {
			commands.words1(Op.UNIFORM1UIV, id, data);
		} else {
			this.native.uniform1uiv(location.native, data);
		}
	}

	uniform2ui(location: WebGLUniformLocation | null, v0: number, v1: number): void {
		if (!location) {
			return;
		}
		const commands = this._commands;
		const id = location._locationId;
		if (commands && id !== undefined) {
			commands.u3(Op.UNIFORM2UI, id, v0, v1);
		} else {
			this.native.uniform2ui(location.native, v0, v1);
		}
	}

	uniform2uiv(location: WebGLUniformLocation | null, data: Uint32Array): void {
		if (!location) {
			return;
		}
		const commands = this._commands;
		const id = location._locationId;
		if (commands && id !== undefined && isList(data)) {
			commands.words1(Op.UNIFORM2UIV, id, data);
		} else {
			this.native.uniform2uiv(location.native, data);
		}
	}

	/* Sync objects */

	/* Miscellaneous constants */

	uniform3ui(location: WebGLUniformLocation | null, v0: number, v1: number, v2: number): void {
		if (!location) {
			return;
		}
		const commands = this._commands;
		const id = location._locationId;
		if (commands && id !== undefined) {
			commands.u4(Op.UNIFORM3UI, id, v0, v1, v2);
		} else {
			this.native.uniform3ui(location.native, v0, v1, v2);
		}
	}

	uniform3uiv(location: WebGLUniformLocation | null, data: Uint32Array): void {
		if (!location) {
			return;
		}
		const commands = this._commands;
		const id = location._locationId;
		if (commands && id !== undefined && isList(data)) {
			commands.words1(Op.UNIFORM3UIV, id, data);
		} else {
			this.native.uniform3uiv(location.native, data);
		}
	}

	uniform4ui(location: WebGLUniformLocation | null, v0: number, v1: number, v2: number, v3: number): void {
		if (!location) {
			return;
		}
		const commands = this._commands;
		const id = location._locationId;
		if (commands && id !== undefined) {
			commands.u5(Op.UNIFORM4UI, id, v0, v1, v2, v3);
		} else {
			this.native.uniform4ui(location.native, v0, v1, v2, v3);
		}
	}

	uniform4uiv(location: WebGLUniformLocation | null, data: Uint32Array): void {
		if (!location) {
			return;
		}
		const commands = this._commands;
		const id = location._locationId;
		if (commands && id !== undefined && isList(data)) {
			commands.words1(Op.UNIFORM4UIV, id, data);
		} else {
			this.native.uniform4uiv(location.native, data);
		}
	}

	uniformBlockBinding(program: WebGLProgram, uniformBlockIndex: number, uniformBlockBinding: number): void {
		const value = program.native;
		this.native.uniformBlockBinding(value, uniformBlockIndex, uniformBlockBinding);
	}

	uniformMatrix2x3fv(location: WebGLUniformLocation | null, transpose: boolean, data: Float32Array): void {
		if (!location) {
			return;
		}
		const commands = this._commands;
		const id = location._locationId;
		if (commands && id !== undefined && isList(data)) {
			commands.floats2(Op.UNIFORM_MATRIX2X3FV, id, transpose ? 1 : 0, data);
		} else {
			this.native.uniformMatrix2x3fv(location.native, transpose, data);
		}
	}

	uniformMatrix2x4fv(location: WebGLUniformLocation | null, transpose: boolean, data: Float32Array): void {
		if (!location) {
			return;
		}
		const commands = this._commands;
		const id = location._locationId;
		if (commands && id !== undefined && isList(data)) {
			commands.floats2(Op.UNIFORM_MATRIX2X4FV, id, transpose ? 1 : 0, data);
		} else {
			this.native.uniformMatrix2x4fv(location.native, transpose, data);
		}
	}

	uniformMatrix3x2fv(location: WebGLUniformLocation | null, transpose: boolean, data: Float32Array): void {
		if (!location) {
			return;
		}
		const commands = this._commands;
		const id = location._locationId;
		if (commands && id !== undefined && isList(data)) {
			commands.floats2(Op.UNIFORM_MATRIX3X2FV, id, transpose ? 1 : 0, data);
		} else {
			this.native.uniformMatrix3x2fv(location.native, transpose, data);
		}
	}

	uniformMatrix3x4fv(location: WebGLUniformLocation | null, transpose: boolean, data: Float32Array): void {
		if (!location) {
			return;
		}
		const commands = this._commands;
		const id = location._locationId;
		if (commands && id !== undefined && isList(data)) {
			commands.floats2(Op.UNIFORM_MATRIX3X4FV, id, transpose ? 1 : 0, data);
		} else {
			this.native.uniformMatrix3x4fv(location.native, transpose, data);
		}
	}

	uniformMatrix4x2fv(location: WebGLUniformLocation | null, transpose: boolean, data: Float32Array): void {
		if (!location) {
			return;
		}
		const commands = this._commands;
		const id = location._locationId;
		if (commands && id !== undefined && isList(data)) {
			commands.floats2(Op.UNIFORM_MATRIX4X2FV, id, transpose ? 1 : 0, data);
		} else {
			this.native.uniformMatrix4x2fv(location.native, transpose, data);
		}
	}

	uniformMatrix4x3fv(location: WebGLUniformLocation | null, transpose: boolean, data: Float32Array): void {
		if (!location) {
			return;
		}
		const commands = this._commands;
		const id = location._locationId;
		if (commands && id !== undefined && isList(data)) {
			commands.floats2(Op.UNIFORM_MATRIX4X3FV, id, transpose ? 1 : 0, data);
		} else {
			this.native.uniformMatrix4x3fv(location.native, transpose, data);
		}
	}

	vertexAttribIPointer(index: number, size: number, type: number, stride: number, offset: number): void {
		const commands = this._commands;
		if (commands && isWord(offset)) {
			commands.u5(Op.VERTEX_ATTRIB_I_POINTER, index, size, type, stride, offset);
		} else {
			this.native.vertexAttribIPointer(index, size, type, stride, offset);
		}
	}

	vertexAttribDivisor(index: number, divisor: number): void {
		const commands = this._commands;
		if (commands) {
			commands.u2(Op.VERTEX_ATTRIB_DIVISOR, index, divisor);
		} else {
			this.native.vertexAttribDivisor(index, divisor);
		}
	}

	vertexAttribI4i(index: number, v0: number, v1: number, v2: number, v3: number): void {
		const commands = this._commands;
		if (commands) {
			commands.u5(Op.VERTEX_ATTRIB_I4I, index, v0, v1, v2, v3);
		} else {
			this.native.vertexAttribI4i(index, v0, v1, v2, v3);
		}
	}

	vertexAttribI4iv(index: number, value: number[] | Int32Array): void {
		const commands = this._commands;
		if (commands && isList(value) && value.length >= 4) {
			commands.u5(Op.VERTEX_ATTRIB_I4I, index, value[0], value[1], value[2], value[3]);
		} else {
			this.native.vertexAttribI4iv(index, value);
		}
	}

	vertexAttribI4ui(index: number, v0: number, v1: number, v2: number, v3: number): void {
		const commands = this._commands;
		if (commands) {
			commands.u5(Op.VERTEX_ATTRIB_I4UI, index, v0, v1, v2, v3);
		} else {
			this.native.vertexAttribI4ui(index, v0, v1, v2, v3);
		}
	}

	vertexAttribI4uiv(index: number, value: number[] | Uint32Array): void {
		const commands = this._commands;
		if (commands && isList(value) && value.length >= 4) {
			commands.u5(Op.VERTEX_ATTRIB_I4UI, index, value[0], value[1], value[2], value[3]);
		} else {
			this.native.vertexAttribI4uiv(index, value);
		}
	}

	/* Miscellaneous constants */
}

// WebGL2-only overloads.
installSourceOffsets(WebGL2RenderingContext.prototype);
installConstants(WebGL2RenderingContext);
