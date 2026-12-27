export * from './src/types';
export { createDOMException, mapNativeError, assertValidSessionMode, assertValidReferenceSpaceType, XR_SESSION_MODES, XR_REFERENCE_SPACE_TYPES } from './src/errors';
export type { XRDOMExceptionName } from './src/errors';
export { XREvent, XREventTarget, XRSessionEvent, XRInputSourceEvent, XRInputSourcesChangeEvent, XRReferenceSpaceEvent } from './src/events';
export type { XREventInit, XREventListener, XRSessionEventInit, XRInputSourceEventInit, XRInputSourcesChangeEventInit, XRReferenceSpaceEventInit } from './src/events';
export { XRDOMPointReadOnly, createDOMPointReadOnly, XRRigidTransform, IDENTITY_TRANSFORM, multiplyTransforms, multiplyQuaternions, rotateVectorByQuaternion, perspectiveFromVerticalFov } from './src/math';
export { XRSpace, XRReferenceSpace, XRBoundedReferenceSpace, parseBoundsGeometry } from './src/space';
export { XRPose, XRView, XRViewerPose } from './src/pose';
export { XRInputSource, XRInputSourceArray } from './src/input';
export { XRRenderState } from './src/render-state';
export { XRViewport, XRLayer, XRWebGLLayer } from './src/layer';
export { XRCompositionLayer, XRProjectionLayer, XRSubImage, XRGPUSubImage, XRGPUBinding } from './src/gpu-layer';
export { XRFrame } from './src/frame';
export { XRSession } from './src/session';
export { XRSystem, InlineFallbackBackend } from './src/system';
export { NativeBackend } from './src/native-backend';
export type { NativeXRModule } from './src/native-module';

import { XRSessionEvent, XRInputSourceEvent, XRInputSourcesChangeEvent, XRReferenceSpaceEvent } from './src/events';
import { XRFrame } from './src/frame';
import { XRInputSource, XRInputSourceArray } from './src/input';
import { XRCompositionLayer, XRGPUBinding, XRGPUSubImage, XRProjectionLayer, XRSubImage } from './src/gpu-layer';
import { XRLayer, XRViewport, XRWebGLLayer } from './src/layer';
import { XRRigidTransform } from './src/math';
import { XRPose, XRView, XRViewerPose } from './src/pose';
import { XRRenderState } from './src/render-state';
import { XRSession } from './src/session';
import { XRBoundedReferenceSpace, XRReferenceSpace, XRSpace } from './src/space';
import { InlineFallbackBackend, XRSystem } from './src/system';
import type { XRBackend } from './src/types';

export function createXRSystem(backend: XRBackend = new InlineFallbackBackend()): XRSystem {
	return new XRSystem(backend);
}

export function installWebXRGlobals(target: Record<string, any> = globalThis as any, xrInstance?: XRSystem): void {
	const ctors: Record<string, any> = {
		XRSystem,
		XRSession,
		XRFrame,
		XRSpace,
		XRReferenceSpace,
		XRBoundedReferenceSpace,
		XRRigidTransform,
		XRPose,
		XRViewerPose,
		XRView,
		XRViewport,
		XRLayer,
		XRWebGLLayer,
		XRCompositionLayer,
		XRProjectionLayer,
		XRSubImage,
		XRGPUSubImage,
		XRGPUBinding,
		XRRenderState,
		XRInputSource,
		XRInputSourceArray,
		XRSessionEvent,
		XRInputSourceEvent,
		XRInputSourcesChangeEvent,
		XRReferenceSpaceEvent,
	};

	for (const [key, value] of Object.entries(ctors)) {
		if (!(key in target) || target[key] === undefined) {
			try {
				Object.defineProperty(target, key, {
					value,
					writable: true,
					configurable: true,
					enumerable: false,
				});
			} catch {
				target[key] = value;
			}
		}
	}

	if (xrInstance) {
		const nav = target.navigator;
		if (nav && typeof nav === 'object') {
			try {
				Object.defineProperty(nav, 'xr', {
					value: xrInstance,
					writable: false,
					configurable: true,
					enumerable: true,
				});
			} catch {
				// Ignore if navigator.xr is non-configurable
			}
		}
	}
}
