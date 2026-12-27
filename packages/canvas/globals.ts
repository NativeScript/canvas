// None of these is, or loads, a view.
import { TextEncoder } from './TextEncoder';
import { TextDecoder } from './TextDecoder';
import { ImageBitmap } from './ImageBitmap';
import { ImageBitmapRenderingContext } from './ImageBitmapRenderingContext';
import { OffscreenCanvas, OffscreenCanvasRenderingContext2D } from './OffscreenCanvas';
import { ImageAsset } from './ImageAsset';
import { CanvasPattern, CanvasGradient, Path2D, ImageData, DOMMatrix } from './Canvas2D';
import { CanvasRenderingContext2D } from './Canvas2D/CanvasRenderingContext2D';
import { WebGLRenderingContext } from './WebGL/WebGLRenderingContext';
import { WebGL2RenderingContext } from './WebGL2/WebGL2RenderingContext';
import { GPUAccelerationStructureFlags, GPUAccelerationStructureGeometryFlags, GPUAccelerationStructureInstanceFlags, GPUBufferUsage, GPUColorWrite, GPUMapMode, GPUShaderStage, GPUTextureUsage } from './WebGPU/Constants';
import * as WebGPU from './WebGPU';

function webGPUInterfaces() {
	const interfaces = {};
	for (const name of Object.keys(WebGPU)) {
		if (name.startsWith('GPU') && typeof WebGPU[name] === 'function') {
			interfaces[name] = WebGPU[name];
		}
	}
	return interfaces;
}

export function installCanvasGlobals() {
	const values = {
		...webGPUInterfaces(),
		OffscreenCanvas,
		OffscreenCanvasRenderingContext2D,
		CanvasRenderingContext2D,
		WebGLRenderingContext,
		WebGL2RenderingContext,
		CanvasPattern,
		CanvasGradient,
		TextEncoder,
		TextDecoder,
		Path2D,
		ImageData,
		DOMMatrix,
		ImageBitmap,
		ImageBitmapRenderingContext,
		ImageAsset,
		GPUBufferUsage,
		GPUTextureUsage,
		GPUMapMode,
		GPUShaderStage,
		GPUColorWrite,
		GPUAccelerationStructureFlags,
		GPUAccelerationStructureGeometryFlags,
		GPUAccelerationStructureInstanceFlags,
	};
	for (const name of Object.keys(values)) {
		Object.defineProperty(global, name, {
			value: values[name],
			configurable: true,
			writable: true,
		});
	}
	// Runtimes with transfer hooks (NativeScript Windows) then move it with postMessage(…, [canvas]).
	(global as any).__nsRegisterTransferable?.('OffscreenCanvas', {
		test: (value: any) => value instanceof OffscreenCanvas,
		detach: (canvas: OffscreenCanvas) => OffscreenCanvas._toHandle(canvas),
		attach: (handle: number) => OffscreenCanvas._fromHandle(handle),
		release: (handle: number) => OffscreenCanvas._releaseHandle(handle),
	});
}
