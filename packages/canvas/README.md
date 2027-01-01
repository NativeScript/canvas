# NativeScript Canvas

**Powered by**

- [CanvasNative](src-native/canvas-native) - Rust ([Skia](https://github.com/rust-skia/rust-skia), [WGPU](https://github.com/gfx-rs/wgpu))
- [CanvasNative](src-native/canvas-ios) - IOS
- [CanvasNative](src-native/canvas-android) - Android

## Installation

```bash
ns plugin add @nativescript/canvas
```

_Note_ min ios support 11 | min android support 21

IMPORTANT: ensure you include xmlns:canvas="@nativescript/canvas" on the Page element for core {N}

## Usage


```xml
<canvas:Canvas id="canvas" style="width:100%; height:100%"  width="100%" height="100%" ready="canvasReady"/>
```

### 2D

```typescript
let ctx;
let canvas;
export function canvasReady(args) {
	console.log('canvas ready');
	canvas = args.object;
	console.log(canvas);
	ctx = canvas.getContext('2d');
	ctx.fillStyle = 'green';
	ctx.fillRect(10, 10, 150, 100);
}
```

#### Reading pixels back: `willReadFrequently`

[`willReadFrequently`](https://developer.mozilla.org/en-US/docs/Web/API/HTMLCanvasElement/getContext)
is a standard 2D context attribute, and it means here what it means on the web:
it tells the canvas you intend to read pixels back often, so it should be backed
by CPU memory rather than the GPU.

```typescript
ctx = canvas.getContext('2d', { willReadFrequently: true });
```

It is worth knowing what the trade actually costs on a phone. Measured on a
Galaxy A53, for a 64x64 region:

| | default | `willReadFrequently: true` |
| --- | --- | --- |
| `getImageData` | 412 µs | 3.8 µs |
| `putImageData` | 156 µs | 0.5 µs |
| `fillText` | 1.1 µs | 6.3 µs |
| `strokeRect` | 0.65 µs | 2.7 µs |

Pixel access gets two orders of magnitude faster, and ordinary drawing gets
several times slower. Reach for it when you are doing image processing,
hit-testing against pixel data, or anything else that calls `getImageData` in a
loop — and leave it off for normal drawing.

### WEBGL

```typescript
let gl;
let canvas;
export function canvasReady(args) {
	console.log('canvas ready');
	canvas = args.object;
	gl = canvas.getContext('webgl'); // 'webgl' || 'webgl2'
	gl.viewport(0, 0, gl.drawingBufferWidth, gl.drawingBufferHeight);
	// Set the clear color to darkish green.
	gl.clearColor(0.0, 0.5, 0.0, 1.0);
	// Clear the context with the newly set color. This is
	// the function call that actually does the drawing.
	gl.clear(gl.COLOR_BUFFER_BIT);
}
```

### OffscreenCanvas

A canvas with no view: draw with any context, then use it as an image (`drawImage`,
`createPattern`, `createImageBitmap`, `texImage2D`, `copyExternalImageToTexture`), hand its
frame over with `transferToImageBitmap()`, or encode it with `convertToBlob()`.

```typescript
import { OffscreenCanvas } from '@nativescript/canvas';

const sprite = new OffscreenCanvas(64, 64);
const ctx = sprite.getContext('2d');
ctx.fillStyle = 'tomato';
ctx.fillRect(0, 0, 64, 64);

// Later, on a visible canvas:
visible.getContext('2d').drawImage(sprite, 0, 0);

const blob = await sprite.convertToBlob({ type: 'image/png' });
```

`canvas.transferControlToOffscreen()` returns an OffscreenCanvas that draws into that canvas's
surface, so its frames show in the view. With the polyfill, `OffscreenCanvas` is also a global.

#### In a Worker

An OffscreenCanvas can move to a Worker, which then draws into it on its own thread: a transferred
canvas keeps showing the Worker's frames in its view. Where the runtime can transfer it (NativeScript
Windows, with transfer support in `postMessage`), it moves as on the web:

```typescript
// Main thread
const offscreen = canvas.transferControlToOffscreen();
worker.postMessage({ canvas: offscreen }, [offscreen]);
```

```typescript
// The Worker
import '@nativescript/canvas/worker';

self.onmessage = ({ data }) => {
	const canvas: OffscreenCanvas = data.canvas;
	const ctx = canvas.getContext('2d');
	const draw = () => {
		ctx.fillRect(0, 0, canvas.width, canvas.height);
		requestAnimationFrame(draw);
	};
	requestAnimationFrame(draw);
};
```

Elsewhere (the Android and iOS runtimes, for now), send a handle instead:

```typescript
// Main thread
worker.postMessage({ canvas: OffscreenCanvas._toHandle(offscreen) });

// The Worker
import { OffscreenCanvas } from '@nativescript/canvas/worker';
const canvas = OffscreenCanvas._fromHandle(data.canvas);
```

- `@nativescript/canvas/worker` is the canvas API without the `Canvas` view: import it first in the Worker.
- A transfer (or `_toHandle`) detaches the OffscreenCanvas it is given, and it can't have a context yet. A handle is received once; `OffscreenCanvas._releaseHandle(handle)` drops one nothing will receive.
- `2d`, `bitmaprenderer`, `webgl`, `webgl2` and `webgpu` all work there, as does `new OffscreenCanvas(w, h)` made in the Worker, which can be transferred back.
- Resizing it in the Worker resizes the view on the UI thread a moment later.

### Views in the canvas (HTML-in-Canvas)

The [HTML-in-Canvas](https://github.com/WICG/html-in-canvas) API, with NativeScript views as the elements (iOS, Android, Linux, Windows and HarmonyOS). With `content="drawable"` the canvas lays its children out (stacked, at its width) but never shows them; a context draws a snapshot of any descendant marked `drawable`, and touches reach the real view where it was drawn.

```xml
<canvas:Canvas content="drawable" loaded="onLoaded">
	<StackLayout id="form" drawable="true" width="280">
		<TextField hint="Name" />
		<Button text="Send" tap="send" />
	</StackLayout>
</canvas:Canvas>
```

```ts
const ctx = canvas.getContext('2d');
const form = canvas.getViewById('form');
canvas.on('paint', () => {
	ctx.reset();
	ctx.rotate(0.1);
	ctx.drawElementImage(form, 40, 40); // also makes the form hit-testable there
});
```

- `paint` fires after a frame's `requestAnimationFrame` callbacks when drawable views changed (`event.changedElements`), or after `canvas.requestPaint()`. Draw a view only once it has had its first snapshot, so from a `paint` event; earlier, `drawElementImage` throws `InvalidStateError`.
- Sizes are in canvas grid units: `canvas.getElementImageDefaultSize(view)` is the view's size there.
- WebGL: `gl.texElementSubImage2D(target, level, x, y, view)`. WebGPU: `device.queue.drawElementImageToTexture({ source: view }, { texture })`. Neither sets hit testing: call `canvas.updateElementGeometry(view, { canvasTransform })` yourself.
- `canvas.captureElementImage(view)` returns an `ElementImage` that outlives the frame and is what an OffscreenCanvas's 2D context draws.
- On Linux, GTK renders the snapshots from each view's render nodes, so GL content (other canvases) is in them. Hit testing follows the geometry of the canvas's own children only: a drawable view nested deeper gets input through its top-level ancestor's geometry.
- On Windows, snapshots come from XAML's `RenderTargetBitmap`, which is asynchronous: a `paint` event follows a change by a frame or more, and views are re-rendered and compared to notice changes. Other canvases (SwapChainPanel content) are not in them. As on Linux, hit testing follows the geometry of the canvas's own children only.
- On HarmonyOS, snapshots come from ArkUI's `componentSnapshot`, also asynchronous and compared, and hit testing is as on Linux.

### Mouse, pen, wheel and keyboard

`Canvas` raises the events a page would get, on every platform:

```ts
canvas.addEventListener('click', (event) => {}); // also dblclick, auxclick, contextmenu
canvas.addEventListener('wheel', (event) => zoom(event.deltaY));
canvas.addEventListener('pointermove', (event) => {
  if (event.pointerType === 'mouse' && event.buttons === 0) hover(event.clientX, event.clientY);
});
window.addEventListener('keydown', (event) => {
  if (event.code === 'Space') event.preventDefault();
});
```

- **Pointer type:** a mouse or trackpad reports `mouse` and raises no touch events. A stylus or Apple Pencil reports `pen`, with `pressure`, `tiltX` and `tiltY`.
- **Wheel:** a canvas takes the scroll from the views around it only while it has a `wheel` listener. On iPad a trackpad pinch is a wheel event with `ctrlKey`.
- **Keys:** they come from a hardware keyboard and go to the canvas last touched, then `document`, then `window`. A focused text field keeps its own. `preventDefault()` keeps a key from the rest of the app.

### Full screen

```ts
await canvas.requestFullscreen();
document.fullscreenElement === canvas;
await document.exitFullscreen();
```

This hides the status, navigation and action bars, or fills the screen with the window on Linux. The canvas keeps its place in the page's layout, so give it the whole page if it should cover the screen. Escape, the Android back button and leaving the page exit. Windows, tvOS, visionOS and Mac Catalyst report `document.fullscreenEnabled` as `false`.

### Keyboard, cursor and pointer lock (Windows and Linux)

While a canvas is loaded, its window's keys reach `window` and `document` listeners (with the polyfill) whatever has focus: `keydown`/`keyup` go to the focused canvas first, then `document`, then `window`, with `key`, `code`, `repeat` and the modifier flags. `stopPropagation()` stops it at the current target; `preventDefault()` keeps the key from the focused view (a text field, a button).

`canvas.style.cursor` (or CSS `cursor`) sets the cursor over the canvas: `none`, `default`, `pointer`, `crosshair`, `grab`, `grabbing`, `text`, `move`, the resize cursors and others.

```ts
canvas.addEventListener('pointerdown', () => canvas.requestPointerLock());
document.addEventListener('pointerlockchange', () => {
	const locked = document.pointerLockElement != null;
});
canvas.addEventListener('pointermove', (e) => camera.turn(e.movementX, e.movementY));
```

While locked the cursor is hidden and moves report their travel in `movementX`/`movementY` (`clientX`/`clientY` stay where the lock began). Esc, `document.exitPointerLock()` or the window losing focus release it. Under Wayland the compositor holds the pointer in place (`zwp_pointer_constraints_v1`) and reports its travel (`zwp_relative_pointer_v1`), so moves never stop at a screen edge, and `{ unadjustedMovement: true }` reports it without pointer acceleration; a compositor without these protocols rejects the request with `pointerlockerror`. Under X11 the pointer is grabbed in the window and on Windows clipped to the canvas; on both it goes back to the canvas center after each move and back where it was when the lock ends.

## Linux

On NativeScript Linux the canvas is a GTK 4 (>= 4.6) widget and `canvasnative.node` (a Node-API
module) renders 2D (Skia) and WebGL / WebGL 2 on GLES through the system EGL (Mesa). Frames are
shared with GTK as EGLImages, so they stay on the GPU; where GDK does not use EGL they are read
back into memory textures. WebGPU runs on Vulkan; its frames reach GTK through GL memory objects
(`GL_EXT_memory_object_fd`), also without a copy through the CPU. Build the module with
`tools/scripts/build-linux.sh`.

## HarmonyOS

The canvas is an ArkUI `XComponent`. `canvasnative.node` renders 2D (Skia) and WebGL / WebGL 2 on
the system's OpenGL ES and WebGPU on Vulkan, straight into the component's window. By default
ArkUI draws that window with the page, as a texture; `Canvas.useSurface = true`, set before a canvas
is created, hands it to the system as a surface instead. Where the system never returns a texture's
buffers, as in Oniro's OpenHarmony 7.0 emulator, animated 2D and WebGL canvases switch to a surface.
Build the module with `tools/scripts/build-harmonyos.sh`.

## WebGPU

_Note_ min ios support 11 | min android support 27

```typescript

// the webgpu type works as well but these exposes any non standard web api (native)

import type { GPUDevice, GPUAdapter } from '@nativescript/canvas';
import { Screen } from '@nativescript/core';

let canvas;
let device: GPUDevice;
export async function canvasReady(args) {
	console.log('canvas ready');
	canvas = args.object;

	const adapter: GPUAdapter = (await navigator.gpu.requestAdapter()) as never;
	device = (await adapter.requestDevice()) as never;
	// scaling the canvas to ensure everthing looks crisp
	const devicePixelRatio = Screen.mainScreen.scale;
	canvas.width = canvas.clientWidth * devicePixelRatio;
	canvas.height = canvas.clientHeight * devicePixelRatio;

	const context = canvas.getContext('webgpu');


	/// configureing the context
	// Passing in the following options will aollow the configure method to choose the best configs.
	// If unsure about what is supported try the following method

	const capabilities = this.getCapabilities(device);

	// cap.presentModes
	// cap.alphaModes
	// cap.format
	// cap.usages

	context.configure({
		device,
		format: presentationFormat,
	});

}
```




### Ray queries (native)

WebGPU has no ray tracing yet, so this is a native extension: wgpu's `wgpu-ray-query` feature. Shaders cast rays with `ray_query` against acceleration structures you build from your meshes. It needs a GPU with hardware ray tracing (Apple A13 / M1 and later on iOS 18 and macOS 15, Vulkan with `VK_KHR_ray_query`, D3D12 with DXR 1.1). The iOS simulator doesn't have it. On Windows it needs DXC, which the plugin ships next to the app; `<NSCanvasSkipDxc>true</NSCanvasSkipDxc>` in `App_Resources/Windows/before-plugins.props` leaves DXC out, along with ray queries and `shader-f16`. Guide: [WebGPU Ray Queries](https://canvas.nativescript.org/canvas/guides/webgpu-ray-queries).

```ts
const adapter = await navigator.gpu.requestAdapter();
if (adapter.features.has('wgpu-ray-query')) {
	const device = await adapter.requestDevice({ requiredFeatures: ['wgpu-ray-query'] });

	// Vertex and index buffers need GPUBufferUsage.BLAS_INPUT.
	const blas = device.createBlas({
		geometries: [{ vertexFormat: 'float32x3', vertexCount: 3, indexFormat: 'uint16', indexCount: 3, flags: GPUAccelerationStructureGeometryFlags.OPAQUE }],
	});
	const tlas = device.createTlas({ maxInstances: 16 });
	tlas.setInstance(0, { blas, transform: modelMatrix, customData: 1 });

	const encoder = device.createCommandEncoder();
	encoder.buildAccelerationStructures([{ blas, geometries: [{ vertexBuffer, indexBuffer }] }], [tlas]);
	device.queue.submit([encoder.finish()]);

	// Layout entry: { binding: 0, visibility: GPUShaderStage.COMPUTE, accelerationStructure: {} }
	// Bind group entry: { binding: 0, resource: tlas }
}
```

```wgsl
enable wgpu_ray_query;

@group(0) @binding(0) var scene: acceleration_structure;

fn hit(origin: vec3f, dir: vec3f) -> RayIntersection {
  var rq: ray_query;
  rayQueryInitialize(&rq, scene, RayDesc(RAY_FLAG_NONE, 0xFFu, 0.001, 1000.0, origin, dir));
  while (rayQueryProceed(&rq)) {}
  return rayQueryGetCommittedIntersection(&rq);
}
```

`tools/demo/canvas/webgpu/rayQuery.ts` traces shadows and reflections with it.

### Bindless textures, immediates and multi-draw (native)

These let one pipeline and one bind group draw many different objects. Check `adapter.features` first and name what you use in `requiredFeatures`.

| | Feature |
| --- | --- |
| Arrays of textures and samplers in one binding | `texture-binding-array`, and `sampled-texture-and-storage-buffer-array-non-uniform-indexing` to index them per pixel |
| Arrays of storage buffers | `buffer-binding-array` and `storage-resource-binding-array` |
| `setImmediates(rangeOffset, data, dataOffset?, size?)` on every pass and bundle encoder | always on where `device.features` has `immediates` |
| `multiDrawIndirect` and `multiDrawIndexedIndirect` | `multi-draw-indirect`, always on where listed |
| The same with the count in a buffer: `(args, offset, maxDrawCount, countBuffer, countOffset)` | `multi-draw-indirect-count`, not on Metal |

On Direct3D 12, draws that take their count from a buffer leave `firstVertex` and `firstInstance` out of `vertex_index` and `instance_index`. Use indexed draws and `firstIndex` there.

```ts
const layout = device.createBindGroupLayout({
	entries: [{ binding: 0, visibility: GPUShaderStage.FRAGMENT, texture: {}, count: 256 }],
});
const group = device.createBindGroup({ layout, entries: [{ binding: 0, resource: textureViews }] });
const pipelineLayout = device.createPipelineLayout({ bindGroupLayouts: [layout], immediateSize: 4 });

pass.setImmediates(0, new Uint32Array([material]));
```

```wgsl
enable wgpu_binding_array;

@group(0) @binding(0) var textures: binding_array<texture_2d<f32>, 256>;
var<immediate> material: u32;
```

### Subgroups

`subgroups` works as in the [spec](https://www.w3.org/TR/webgpu/#subgroups): request the feature, start the shader with `enable subgroups;`, and read the possible sizes from `adapter.info.subgroupMinSize` and `subgroupMaxSize`.

### One device on several threads (native)

A Worker can use the same `GPUDevice` as the UI thread, to upload, compile pipelines or record draws without holding up the UI. `shareGPUObject` gives a number to post, and `receiveGPUObject` turns it back into the object, once:

```ts
import { shareGPUObject } from '@nativescript/canvas';

worker.postMessage({
	device: shareGPUObject(device),
	vertices: shareGPUObject(device, vertexBuffer),
});
```

```ts
// The Worker
import '@nativescript/canvas/worker';
import { receiveGPUObject, shareGPUObject } from '@nativescript/canvas/worker';

self.onmessage = ({ data }) => {
	const device = receiveGPUObject(data.device);
	const vertices = receiveGPUObject<GPUBuffer>(data.vertices, device);
	device.queue.writeBuffer(vertices, 0, positions);

	const encoder = device.createCommandEncoder();
	// ...
	self.postMessage({ commands: shareGPUObject(device, encoder.finish()) });
};
```

- Devices, buffers, textures, samplers, bind groups, pipelines, their layouts, shader modules, render bundles and command buffers can be shared. Mapped buffers and a canvas's current texture can't.
- What the sending thread has queued comes before anything the receiving thread does with the object.
- Each thread has its own error scopes, `uncapturederror` and `lost`. `destroy()` on a device, buffer or texture destroys it for every thread.
- A command buffer moves: only the thread that receives it can submit it.
- `releaseGPUObject` drops a number nobody will receive.

## API

- 2D Similar to -> the [Web Spec](https://developer.mozilla.org/en-US/docs/Web/API/CanvasRenderingContext2D)
- WebGL Similar to -> the [Web Spec](https://developer.mozilla.org/en-US/docs/Web/API/WebGLRenderingContext)
- WebGL2 Similar to -> the [Web Spec](https://developer.mozilla.org/en-US/docs/Web/API/WebGL2RenderingContext)
- WebGPU Similar to -> the [Web Spec](https://developer.mozilla.org/en-US/docs/Web/API/WebGPU_API)
