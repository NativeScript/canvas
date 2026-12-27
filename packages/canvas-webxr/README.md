# @nativescript/canvas-webxr

The [WebXR Device API](https://www.w3.org/TR/webxr/) for NativeScript Canvas, with the [Augmented Reality](https://www.w3.org/TR/webxr-ar-module-1/) and [Gamepads](https://www.w3.org/TR/webxr-gamepads-module-1/) modules.

```bash
ns plugin add @nativescript/canvas-webxr
```

It needs the `@nativescript/canvas` of the same version: the XR runtime and its bindings are part of canvas. This package adds the API, and what an app without XR should not carry: the OpenXR loader and the ARKit code.

## Usage

`@nativescript/canvas-polyfill` sets up `navigator.xr` and the `XR*` globals when this package is installed:

```ts
import '@nativescript/canvas-polyfill';

const gl = canvas.getContext('webgl2', { xrCompatible: true });
const session = await navigator.xr.requestSession('immersive-vr', {
	optionalFeatures: ['local-floor', 'bounded-floor'],
});
session.updateRenderState({ baseLayer: new XRWebGLLayer(session, gl) });
const space = await session.requestReferenceSpace('local');

session.requestAnimationFrame(function onFrame(time, frame) {
	session.requestAnimationFrame(onFrame);
	const pose = frame.getViewerPose(space);
	if (!pose) return;
	const layer = session.renderState.baseLayer;
	gl.bindFramebuffer(gl.FRAMEBUFFER, layer.framebuffer);
	gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
	for (const view of pose.views) {
		const { x, y, width, height } = layer.getViewport(view);
		gl.viewport(x, y, width, height);
		// Draw with view.projectionMatrix and view.transform.inverse.matrix.
	}
});
```

Without the polyfill, import what you need:

```ts
import { xr, XRWebGLLayer } from '@nativescript/canvas-webxr';
```

Or call `installWebXRGlobals()` for the same globals.

### WebGPU

Immersive sessions can be drawn with WebGPU through the [WebXR/WebGPU binding](https://immersive-web.github.io/webxr-webgpu-binding/). Each eye is an array layer of the projection layer's texture, and `view.projectionMatrix` has WebGPU's depth range, 0 to 1.

```ts
const session = await navigator.xr.requestSession('immersive-vr', { requiredFeatures: ['webgpu'] });
const adapter = await navigator.gpu.requestAdapter({ xrCompatible: true });
const device = await adapter.requestDevice();
const binding = new XRGPUBinding(session, device);
const layer = binding.createProjectionLayer({
	colorFormat: binding.getPreferredColorFormat(),
	depthStencilFormat: 'depth24plus',
});
session.updateRenderState({ layers: [layer] });
const space = await session.requestReferenceSpace('local');

session.requestAnimationFrame(function onFrame(time, frame) {
	session.requestAnimationFrame(onFrame);
	const pose = frame.getViewerPose(space);
	if (!pose) return;
	const encoder = device.createCommandEncoder();
	for (const view of pose.views) {
		const image = binding.getViewSubImage(layer, view);
		const eye = image.getViewDescriptor();
		const pass = encoder.beginRenderPass({
			colorAttachments: [{ view: image.colorTexture.createView(eye), loadOp: 'clear', storeOp: 'store' }],
			depthStencilAttachment: { view: image.depthStencilTexture.createView(eye), depthLoadOp: 'clear', depthClearValue: 1, depthStoreOp: 'store' },
		});
		const { x, y, width, height } = image.viewport;
		pass.setViewport(x, y, width, height, 0, 1);
		// Draw with view.projectionMatrix and view.transform.inverse.matrix.
		pass.end();
	}
	device.queue.submit([encoder.finish()]);
});
```

The texture holds an earlier frame's image until it is drawn to, so start with `loadOp: 'clear'`. A session has one projection layer. The `layers` and `space-warp` features are not supported.

## Platforms

| Platform | `inline` | `immersive-vr` | `immersive-ar` |
| --- | --- | --- | --- |
| Android | Rotation sensors | OpenXR | OpenXR, on headsets with passthrough or a see-through display |
| iOS | Core Motion | No | ARKit |
| visionOS | Yes | Compositor Services, WebGPU only | No |
| tvOS, Mac Catalyst | Yes | No | No |
| Windows x64 | Yes | OpenXR (Direct3D) | OpenXR, on headsets with a see-through blend mode |
| Linux | Yes | OpenXR | OpenXR, on headsets with a see-through blend mode |
| Windows arm64, Xbox | Yes | No | No |

`isSessionSupported()` answers for the device the app runs on. Without an OpenXR runtime, only `inline` is supported.

Sessions render with WebGL and WebGL2, or with WebGPU when requested with the `webgpu` feature. On Windows, WebGPU sessions use Direct3D 12; on Android and Linux, Vulkan; on iOS and visionOS, Metal.

### Android

The OpenXR loader comes from Maven (`org.khronos.openxr:openxr_loader_for_android`), with the permissions and queries it needs in its manifest. It targets API 24 and later. The package lets apps with a lower `minSdkVersion` build with it, and devices below 24 get inline sessions only.

A headset opens an activity as an immersive app when its intent filter in `App_Resources/Android/src/main/AndroidManifest.xml` has this category:

```xml
<category android:name="org.khronos.openxr.intent.category.IMMERSIVE_HMD" />
```

On Meta Quest, `immersive-ar` shows the room through the headset's passthrough (`XR_FB_passthrough`).

### iOS

`immersive-ar` needs a camera usage description in `App_Resources/iOS/Info.plist`. Without one it reports as not supported.

```xml
<key>NSCameraUsageDescription</key>
<string>Shows 3D objects in your room.</string>
```

The camera is shown under the canvas and the layer's `framebuffer` is `null`: draw to the canvas, made with `alpha: true`, and clear with an alpha of 0. Touches arrive as `screen` input sources.

With WebGPU, configure the canvas with the device before `createProjectionLayer()`, with `alphaMode: 'premultiplied'` and the layer's color format. The layer's `colorTexture` is then the canvas's current texture:

```ts
context.configure({ device, format: binding.getPreferredColorFormat(), alphaMode: 'premultiplied' });
```

### visionOS

An immersive session is shown in a scene of the app. Add `CanvasWebXRSpace()` to `App_Resources/visionOS/src/NativeScriptApp.swift`; without it `immersive-vr` reports as not supported.

```swift
var body: some Scene {
    NativeScriptMainWindow()
    CanvasWebXRSpace()
}
```

Sessions are drawn with WebGPU, so request the `webgpu` feature. The layer's color format is `bgra8unorm`, which is what `getPreferredColorFormat()` returns.

The app's windows stay in view during the session. Pinches arrive as `transient-pointer` input sources: the target ray is where the person looked, and the grip is the hand. The simulator shows one view instead of two.

### Windows

`openxr_loader.dll` ships in the package and is copied next to the app.

### Linux

Install the loader (`libopenxr-loader1` on Debian and Ubuntu) and a runtime, such as Monado.

## Testing without a headset

An emulated headset with two views, a floor and a play area stands in for the device:

```ts
import { xr } from '@nativescript/canvas-webxr';

xr.__getBackend().setEmulated(true);
const session = await xr.requestSession('immersive-vr');
```

## License

Apache License Version 2.0
