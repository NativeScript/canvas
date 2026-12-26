# @nativescript/canvas-webxr

Spec-compliant [W3C WebXR Device API](https://www.w3.org/TR/webxr/), [WebXR Augmented Reality Module](https://www.w3.org/TR/webxr-ar-module-1/), and [WebXR Gamepads Module](https://www.w3.org/TR/webxr-gamepads-module-1/) implementation for NativeScript Canvas (`navigator.xr`).

```javascript
ns plugin add @nativescript/canvas-webxr
```

## Usage

With `@nativescript/canvas-polyfill`:

```ts
if (await navigator.xr.isSessionSupported('immersive-vr')) {
	const gl = canvas.getContext('webgl2', { xrCompatible: true });
	const session = await navigator.xr.requestSession('immersive-vr', {
		optionalFeatures: ['local-floor', 'bounded-floor'],
	});
	session.updateRenderState({ baseLayer: new XRWebGLLayer(session, gl) });
	const refSpace = await session.requestReferenceSpace('local');

	const onXRFrame = (time: DOMHighResTimeStamp, frame: XRFrame) => {
		session.requestAnimationFrame(onXRFrame);
		const pose = frame.getViewerPose(refSpace);
		if (!pose) return;
		const layer = session.renderState.baseLayer;
		gl.bindFramebuffer(gl.FRAMEBUFFER, layer.framebuffer);
		for (const view of pose.views) {
			const vp = layer.getViewport(view);
			gl.viewport(vp.x, vp.y, vp.width, vp.height);
			// render using view.projectionMatrix and view.transform.inverse.matrix
		}
	};
	session.requestAnimationFrame(onXRFrame);
}
```

Without the polyfill:

```ts
import { xr, XRWebGLLayer, installWebXRGlobals } from '@nativescript/canvas-webxr';

installWebXRGlobals();
const supported = await xr.isSessionSupported('inline');
```

## Platform Backends

| Platform | Backend | Notes |
| --- | --- | --- |
| Windows | OpenXR (`canvaswebxr.node`, `XR_KHR_D3D11_enable`) + `inline` | Dynamically probes `openxr_loader.dll`; cleanly falls back to `inline` when no OpenXR runtime/HMD is present. |
| Linux (WSLg) | OpenXR (`canvaswebxr.node`, `XR_MNDX_egl_enable` / `XR_KHR_opengl_es_enable`) + `inline` | Works with Monado / OpenXR runtimes via `XR_RUNTIME_JSON`; falls back to `inline`. |
| Android | OpenXR (`libcanvaswebxr.so`, `XR_KHR_android_create_instance` + `XR_KHR_opengl_es_enable`) + `SensorManager` `inline` | `NSCWebXRManager` feeds 3DoF rotation vector for `inline` sessions when active. |
| iOS | ARKit (`ARWorldTrackingConfiguration`) + `CoreMotion` `inline` | Supports `'immersive-ar'` (`alpha-blend`, `screen-space`) and `'inline'`. |

## License

Apache License Version 2.0
