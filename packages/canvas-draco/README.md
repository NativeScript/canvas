# @nativescript/canvas-draco

[Draco](https://github.com/google/draco) for NativeScript, with the same API as [draco3d](https://www.npmjs.com/package/draco3d). It runs as native code rather than WebAssembly, so it works on iOS, where V8 runs without a JIT and has no WebAssembly.

Runs on iOS, visionOS, tvOS, Mac Catalyst, Android, Windows, Xbox, Linux and HarmonyOS.

```bash
npm install @nativescript/canvas-draco
```

## With three.js

Import `DRACOLoader` from this package. It is three's own loader, decoding on native threads instead of in web workers:

```ts
import { GLTFLoader } from 'three/examples/jsm/loaders/GLTFLoader';
import { DRACOLoader } from '@nativescript/canvas-draco/three';

const loader = new GLTFLoader().setDRACOLoader(new DRACOLoader());
const { scene } = await loader.loadAsync('https://example.com/model.glb');
```

There are no decoder files to ship. `setDecoderPath`, `setDecoderConfig` and `setWorkerLimit` are accepted and have no effect.

## With Babylon.js

```ts
import { DracoDecoder, DracoEncoder } from '@babylonjs/core';
import { decoderConfiguration, encoderConfiguration } from '@nativescript/canvas-draco/babylon';

DracoDecoder.DefaultConfiguration = decoderConfiguration;
DracoEncoder.DefaultConfiguration = encoderConfiguration;
```

Set these before loading a model. The glTF loader then decodes on native threads. It works the same with the `babylonjs` package.

## With PlayCanvas

Call this package's `dracoInitialize` in place of PlayCanvas's:

```ts
import { dracoInitialize } from '@nativescript/canvas-draco/playcanvas';

dracoInitialize();
```

Container assets then decode on native threads. The URLs PlayCanvas's version takes are accepted and have no effect.

Load PlayCanvas with `import` in your app. `require('playcanvas')` gives you a second copy of the engine, which this call does not reach.

## With the draco3d API

```ts
import { createDecoderModule } from '@nativescript/canvas-draco';

const draco = await createDecoderModule({});

const decoder = new draco.Decoder();
const mesh = new draco.Mesh();
const status = decoder.DecodeArrayToMesh(bytes, bytes.length, mesh);
if (!status.ok()) {
  throw new Error(status.error_msg());
}

const size = mesh.num_faces() * 3 * 4;
const ptr = draco._malloc(size);
decoder.GetTrianglesUInt32Array(mesh, size, ptr);
const index = new Uint32Array(draco.HEAPF32.buffer, ptr, size / 4).slice();
draco._free(ptr);

draco.destroy(mesh);
draco.destroy(decoder);
```

`createEncoderModule` is the encoder's counterpart. Every class, method and enum of draco3d is here under the same name, generated from the same IDL files, and existing code ports as written. To redirect a library that imports `draco3d` itself, alias it in `webpack.config.js`:

```js
webpack.chainWebpack((config) => {
  config.resolve.alias.set('draco3d', '@nativescript/canvas-draco');
});
```

It matches draco3d 1.5.9 and produces the same bytes and values.

## Faster than the draco3d API

`decodeGeometry` decodes on a native thread and hands the results over without copying them, so the JavaScript thread stays free. It takes the same options as the tasks of three's `DRACOLoader`:

```ts
import { decodeGeometry } from '@nativescript/canvas-draco';

const { index, attributes } = await decodeGeometry(bytes, {
  attributeIDs: { position: 'POSITION', normal: 'NORMAL' },
  attributeTypes: { position: 'Float32Array', normal: 'Float32Array' },
});
// index.array: Uint32Array, or index is null for a point cloud
// attributes[i]: { name, array, count, itemSize, stride }
```

When you use the draco3d API, methods that take a pointer to write to, such as `GetTrianglesUInt32Array` and `GetAttributeDataArrayForAllPoints`, also accept a typed array. That fills it directly and skips the heap:

```ts
const index = new Uint32Array(mesh.num_faces() * 3);
decoder.GetTrianglesUInt32Array(mesh, index.byteLength, index);
```

## Differences from draco3d

- An object's `ptr` is an id, not a memory address. `_malloc`, `_free` and the `HEAP` views work as they do in draco3d, but hold only what you put there and what methods write to them.
- Using a destroyed or `null` object throws a JavaScript `Error`. Destroying an object twice does nothing.
- Encoding returns 0, its failure value, for geometry draco3d would read out of bounds, such as faces that refer to missing points.
- `wasmBinary` and `locateFile` have no effect.
- On Android, all methods except those that take or return a string use V8's fast API calls.
