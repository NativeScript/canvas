# @nativescript/canvas-three

## Installation

```bash
npm i three @nativescript/canvas-three
```

## Usage

```js
import * as THREE from '@nativescript/canvas-three';
```

## Creating a Renderer

#### Using WebGPU

Add the following to the webpackconfig.js

```js
const webpack = require('@nativescript/webpack');
const { resolve } = require('path');

module.exports = (env) => {
	....
  /// the path depends on the location of node_modules in this example it's in the root of the plugin repo in a simple project it would be './node_modules/three/build.three.webgpu.js' and not '../../node_modules/three/build.three.webgpu.js'
	webpack.chainWebpack((config) => {
    config.resolve.alias.set('three', resolve(__dirname, '..', '..', 'node_modules', 'three', 'build', 'three.webgpu.js'));
	});
```

```ts
const renderer = new THREE.WebGPURenderer({ canvas, antialias: false });
renderer.setPixelRatio(window.devicePixelRatio);
renderer.setSize(canvas.clientWidth, canvas.clientHeight, false);
await renderer.init();
// grab the webgpu context as it's needed to present/render to the screen this is currently needed for now until it's removed in the future
const context = canvas.getContext('webgpu');
/// at the end of your render loop add the following
// context.presentSurface();
// e.g

function render() {
	renderer.render(scene, camera);
	context.presentSurface();
}
```

####

Given a `gl (context)` from a
[`Canvas`](https://github.com/nativescript/canvas), return a
[`THREE.WebGLRenderer`](https://threejs.org/docs/#api/renderers/WebGLRenderer)
that draws into it.

```ts
import * as THREE from 'three';

var camera, scene, renderer;
var geometry, material, mesh;

canvas; // Canvas instance
init();
animate();

function init() {
	camera = new THREE.PerspectiveCamera(70, canvas.clientWidth / canvas.clientHeight, 0.01, 10);
	camera.position.z = 1;

	scene = new THREE.Scene();

	geometry = new THREE.BoxGeometry(0.2, 0.2, 0.2);
	material = new THREE.MeshNormalMaterial();

	mesh = new THREE.Mesh(geometry, material);
	scene.add(mesh);

	const renderer = new THREE.WebGLRenderer({ canvas, antialias: false });
	renderer.setPixelRatio(window.devicePixelRatio);
	renderer.setSize(canvas.clientWidth, canvas.clientHeight, false);
}

function animate() {
	requestAnimationFrame(animate);

	mesh.rotation.x += 0.01;
	mesh.rotation.y += 0.02;

	renderer.render(scene, camera);
}
```

## License

Apache License Version 2.0, January 2004

## Many objects: GPU batches

`GPUScene` draws thousands of separate meshes with a few draw calls. A compute shader culls them for each camera and shadow, picks the level of `LOD` objects and writes the draws, so the CPU does almost nothing per object. It needs `WebGPURenderer`, and is standard WebGPU, so it also works in a browser.

```ts
import { GPUScene } from '@nativescript/canvas-three/gpu-batch';

const batched = new GPUScene(level); // any Object3D with meshes in it
scene.add(level, batched);

renderer.setAnimationLoop(() => {
	moveThings(level); // move, hide and colour the originals as usual
	batched.update(renderer, camera, [sun]);
	renderer.render(scene, camera);
});
```

If everything in `level` is batched, leave it out of the scene: `update` still follows it, and three.js no longer walks it.

Meshes share a batch when their materials only differ in colour, roughness, metalness, emissive, normal scale and AO intensity, and in maps of the same size and format. Those maps are copied to a texture array, and changing a map later has no effect. Skinned, morphed, instanced, transparent and multi-material meshes are still drawn by three.js. The originals move to layer `BATCHED_LAYER`: enable it on a `Raycaster` to hit them.

With `GPUBatch` there are no objects at all, only ids, which is faster still:

```ts
import { GPUBatch } from '@nativescript/canvas-three/gpu-batch';

const batch = new GPUBatch(material, { maxInstances: 50000 });
const rock = batch.addGeometry([{ geometry: rockNear }, { geometry: rockFar, distance: 40 }], 300 /* not drawn past this distance */);
const id = batch.addInstance(rock, matrix, color);
scene.add(batch);

batch.setMatrixAt(id, matrix);
batch.update(renderer, camera, [sun]); // once per frame, before rendering
```

- Add every geometry before the first `update`. They need the same attributes.
- `batch.material` is a copy from the first `update` on: change that one.
- Give it a list of materials to let each object pick one: `new GPUBatch([wood, steel], options)`, then `batch.addInstance(rock, matrix, color, 1)` or `batch.setMaterialAt(id, 1)`. The same differences are allowed as above. After changing `wood` or `steel`, call `batch.updateMaterials()`.
- `batch.matrices` holds the matrices of all objects in the order of their ids, for code that writes many at once, such as a physics engine. Call `batch.matricesChanged()` afterwards.
- List the lights that cast shadows in `update`. Point lights aren't culled for.

`GPUOcclusion` also leaves out what is behind other objects. Give the same one to every batch, or to `GPUScene`:

```ts
import { GPUBatch, GPUOcclusion } from '@nativescript/canvas-three/gpu-batch';

const occlusion = new GPUOcclusion();
const batch = new GPUBatch(material, { maxInstances: 50000, occlusion });
occlusion.addOccluder(wall); // a mesh outside the batches that hides things
```

- It pays off where a lot is hidden, such as streets and rooms. In an open field it only costs the extra depth pass.
- Objects that come into view are drawn in that same frame.
- Objects seen through a gap thinner than a pixel of its depth image (512 by 256, or `new GPUOcclusion({ width, height })`) can be missed.
- It applies to the camera, not to shadows.
