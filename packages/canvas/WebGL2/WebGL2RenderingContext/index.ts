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
import { ImageBitmap } from '../../ImageBitmap';

import { Helpers } from '../../helpers';
import { NAPI_HOST, POINTER_CONTEXT_HOST } from '../../platform';
import { imageAssetFor } from '../../platform/index';
import { isCanvasView, isOffscreenCanvas } from '../../Canvas/utils';
import { installSourceOffsets } from './source-offsets';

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
	}

	/* Transform feedback */

	beginQuery(target: number, query: WebGLQuery): void {
		const value = query.native;
		this.native.beginQuery(target, value);
	}

	beginTransformFeedback(primitiveMode: number): void {
		this.native.beginTransformFeedback(primitiveMode);
	}

	bindBufferBase(target: number, index: number, buffer: WebGLBuffer): void {
		const value = buffer ? buffer.native : null;
		this.native.bindBufferBase(target, index, value);
	}

	bindBufferRange(target: number, index: number, buffer: WebGLBuffer, offset: number, size: number): void {
		const value = buffer ? buffer.native : null;
		this.native.bindBufferRange(target, index, value, offset, size);
	}

	bindSampler(unit: number, sampler: WebGLSampler): void {
		const value = sampler ? sampler.native : null;
		this.native.bindSampler(unit, value);
	}

	bindTransformFeedback(target: number, transformFeedback: WebGLTransformFeedback): void {
		const value = transformFeedback ? transformFeedback.native : null;
		this.native.bindTransformFeedback(target, value);
	}

	bindVertexArray(vertexArray: WebGLVertexArrayObject): void {
		const value = vertexArray ? vertexArray.native : null;
		this.native.bindVertexArray(value);
		this._vertexArray = vertexArray ?? null;
	}

	blitFramebuffer(srcX0: number, srcY0: number, srcX1: number, srcY1: number, dstX0: number, dstY0: number, dstX1: number, dstY1: number, mask: number, filter: number): void {
		this.native.blitFramebuffer(srcX0, srcY0, srcX1, srcY1, dstX0, dstY0, dstX1, dstY1, mask, filter);
	}

	clearBufferfi(buffer: number, drawbuffer: number, depth: number, stencil: number): void {
		this.native.clearBufferfi(buffer, drawbuffer, depth, stencil);
	}

	clearBufferfv(buffer: number, drawbuffer: number, values: number[] | Float32Array): void {
		this.native.clearBufferfv(buffer, drawbuffer, values);
	}

	clearBufferiv(buffer: number, drawbuffer: number, values: number[] | Int32Array): void {
		this.native.clearBufferiv(buffer, drawbuffer, values);
	}

	clearBufferuiv(buffer: number, drawbuffer: number, values: number[] | Uint32Array): void {
		this.native.clearBufferuiv(buffer, drawbuffer, values);
	}

	clientWaitSync(sync: WebGLSync, flags: number, timeout: number): number {
		const value = sync.native;
		return this.native.clientWaitSync(value, flags, timeout);
	}

	compressedTexSubImage3D(target: number, level: number, xoffset: number, yoffset: number, zoffset: number, width: number, height: number, depth: number, format: number, imageSize: number, offset: any);

	compressedTexSubImage3D(target: number, level: number, xoffset: number, yoffset: number, zoffset: number, width: number, height: number, depth: number, format: number, srcData: any, srcOffset: number = 0, srcLengthOverride: number = 0): void {
		this.native.compressedTexSubImage3D(target, level, xoffset, yoffset, zoffset, width, height, depth, format, srcData, srcOffset);
	}

	/* Transform feedback */

	/* Framebuffers and renderbuffers */

	copyBufferSubData(readTarget: number, writeTarget: number, readOffset: number, writeOffset: number, size: number): void {
		this.native.copyBufferSubData(readTarget, writeTarget, readOffset, writeOffset, size);
	}

	copyTexSubImage3D(target: number, level: number, xoffset: number, yoffset: number, zoffset: number, x: number, y: number, width: number, height: number): void {
		this.native.copyTexSubImage3D(target, level, xoffset, yoffset, zoffset, x, y, width, height);
	}

	createQuery(): WebGLQuery {
		return new WebGLQuery(this.native.createQuery());
	}

	createSampler(): WebGLSampler {
		return new WebGLSampler(this.native.createSampler());
	}

	createTransformFeedback(): WebGLTransformFeedback {
		return new WebGLTransformFeedback(this.native.createTransformFeedback());
	}

	createVertexArray(): WebGLVertexArrayObject {
		return new WebGLVertexArrayObject(this.native.createVertexArray());
	}

	deleteQuery(query: WebGLQuery): void {
		if (!query) {
			return;
		}
		const value = query.native;
		this.native.deleteQuery(value);
	}

	deleteSampler(sampler: WebGLSampler): void {
		if (!sampler) {
			return;
		}
		const value = sampler.native;
		this.native.deleteSampler(value);
	}

	deleteSync(sync: WebGLSync): void {
		if (!sync) {
			return;
		}
		const value = sync.native;
		this.native.deleteSync(value);
	}

	deleteTransformFeedback(transformFeedback: WebGLTransformFeedback): void {
		if (!transformFeedback) {
			return;
		}
		const value = transformFeedback.native;
		this.native.deleteTransformFeedback(value);
	}

	deleteVertexArray(vertexArray: WebGLVertexArrayObject): void {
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
		this.native.drawArraysInstanced(mode, first, count, instanceCount);
	}

	drawBuffers(buffers: number[]): void {
		this.native.drawBuffers(buffers);
	}

	drawElementsInstanced(mode: number, count: number, type: number, offset: number, instanceCount: number): void {
		this.native.drawElementsInstanced(mode, count, type, offset, instanceCount);
	}

	drawRangeElements(mode: number, start: number, end: number, count: number, type: number, offset: number): void {
		this.native.drawRangeElements(mode, start, end, count, type, offset);
	}

	endQuery(target: number): void {
		this.native.endQuery(target);
	}

	endTransformFeedback(): void {
		this.native.endTransformFeedback();
	}

	fenceSync(condition: number, flags: number): WebGLSync {
		return new WebGLSync(this.native.fenceSync(condition, flags));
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
			return new WebGLBuffer(param);
		}
		return param;
	}

	getInternalformatParameter(target: number, internalformat: number, pname: number): any {
		return this.native.getInternalformatParameter(target, internalformat, pname);
	}

	getQueryParameter(query: WebGLQuery, pname: number): any {
		const value = query.native;
		const result = this.native.getQueryParameter(value, pname);
		if (result === 0) {
			return null;
		}
		return result;
	}

	//@ts-ignore
	getParameter(pname: number): number[] | number | WebGLBuffer | WebGLProgram | WebGLFramebuffer | WebGLRenderbuffer | WebGLTexture | Uint32Array | Int32Array | Float32Array | string | null {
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
		const query = this.native.getQuery(target, pname);
		if (query) {
			return new WebGLQuery(query);
		}
		return null;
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

	isQuery(query: WebGLQuery): boolean {
		if (!query) {
			return false;
		}
		const value = query.native;
		return this.native.isQuery(value);
	}

	isSampler(sampler: WebGLSampler): boolean {
		if (!sampler) {
			return false;
		}
		const value = sampler.native;
		return this.native.isSampler(value);
	}

	isSync(sync: WebGLSync): boolean {
		if (!sync) {
			return false;
		}
		const value = sync.native;
		return this.native.isSync(value);
	}

	isTransformFeedback(transformFeedback: WebGLTransformFeedback): boolean {
		if (!transformFeedback) {
			return false;
		}
		const value = transformFeedback.native;
		return this.native.isTransformFeedback(value);
	}

	isVertexArray(vertexArray: WebGLVertexArrayObject): boolean {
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
		this.native.readBuffer(src);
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

	texImage3D(target: number, level: number, internalformat: number, width: number, height: number, depth: number, border: number, format: number, type: number, source: any): void {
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
			this.native.texImage3D(target, level, internalformat, width, height, depth, border, format, type, source);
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

	uniform1ui(location: WebGLUniformLocation, v0: number): void {
		if (!location) {
			return;
		}
		const value = location.native;
		this.native.uniform1ui(value, v0);
	}

	uniform1uiv(location: WebGLUniformLocation, data: Uint32Array): void {
		if (!location) {
			return;
		}
		const value = location.native;
		this.native.uniform1uiv(value, data);
	}

	uniform2ui(location: WebGLUniformLocation, v0: number, v1: number): void {
		if (!location) {
			return;
		}
		const value = location.native;
		this.native.uniform2ui(value, v0, v1);
	}

	uniform2uiv(location: WebGLUniformLocation, data: Uint32Array): void {
		if (!location) {
			return;
		}
		const value = location.native;
		this.native.uniform2uiv(value, data);
	}

	/* Sync objects */

	/* Miscellaneous constants */

	uniform3ui(location: WebGLUniformLocation, v0: number, v1: number, v2: number): void {
		if (!location) {
			return;
		}
		const value = location.native;
		this.native.uniform3ui(value, v0, v1, v2);
	}

	uniform3uiv(location: WebGLUniformLocation, data: Uint32Array): void {
		if (!location) {
			return;
		}
		const value = location.native;
		this.native.uniform3uiv(value, data);
	}

	uniform4ui(location: WebGLUniformLocation, v0: number, v1: number, v2: number, v3: number): void {
		if (!location) {
			return;
		}
		const value = location.native;
		this.native.uniform4ui(value, v0, v1, v2, v3);
	}

	uniform4uiv(location: WebGLUniformLocation, data: Uint32Array): void {
		if (!location) {
			return;
		}
		const value = location.native;
		this.native.uniform4uiv(value, data);
	}

	uniformBlockBinding(program: WebGLProgram, uniformBlockIndex: number, uniformBlockBinding: number): void {
		const value = program.native;
		this.native.uniformBlockBinding(value, uniformBlockIndex, uniformBlockBinding);
	}

	uniformMatrix2x3fv(location: WebGLUniformLocation, transpose: boolean, data: Float32Array): void {
		if (!location) {
			return;
		}
		const value = location.native;
		this.native.uniformMatrix2x3fv(value, transpose, data);
	}

	uniformMatrix2x4fv(location: WebGLUniformLocation, transpose: boolean, data: Float32Array): void {
		if (!location) {
			return;
		}
		const value = location.native;
		this.native.uniformMatrix2x4fv(value, transpose, data);
	}

	uniformMatrix3x2fv(location: WebGLUniformLocation, transpose: boolean, data: Float32Array): void {
		if (!location) {
			return;
		}
		const value = location.native;
		this.native.uniformMatrix3x2fv(value, transpose, data);
	}

	uniformMatrix3x4fv(location: WebGLUniformLocation, transpose: boolean, data: Float32Array): void {
		if (!location) {
			return;
		}
		const value = location.native;
		this.native.uniformMatrix3x4fv(value, transpose, data);
	}

	uniformMatrix4x2fv(location: WebGLUniformLocation, transpose: boolean, data: Float32Array): void {
		if (!location) {
			return;
		}
		const value = location.native;
		this.native.uniformMatrix4x2fv(value, transpose, data);
	}

	uniformMatrix4x3fv(location: WebGLUniformLocation, transpose: boolean, data: Float32Array): void {
		if (!location) {
			return;
		}
		const value = location.native;
		this.native.uniformMatrix4x3fv(value, transpose, data);
	}

	vertexAttribIPointer(index: number, size: number, type: number, stride: number, offset: number): void {
		this.native.vertexAttribIPointer(index, size, type, stride, offset);
	}

	vertexAttribDivisor(index: number, divisor: number): void {
		this.native.vertexAttribDivisor(index, divisor);
	}

	vertexAttribI4i(index: number, v0: number, v1: number, v2: number, v3: number): void {
		this.native.vertexAttribI4i(index, v0, v1, v2, v3);
	}

	vertexAttribI4iv(index: number, value: number[] | Int32Array): void {
		this.native.vertexAttribI4iv(index, value);
	}

	vertexAttribI4ui(index: number, v0: number, v1: number, v2: number, v3: number): void {
		this.native.vertexAttribI4ui(index, v0, v1, v2, v3);
	}

	vertexAttribI4uiv(index: number, value: number[] | Uint32Array): void {
		this.native.vertexAttribI4uiv(index, value);
	}

	/* Miscellaneous constants */
}

// WebGL2-only overloads.
installSourceOffsets(WebGL2RenderingContext.prototype);
