# @nativescript/canvas-gltf

The decoders compressed glTF models need, as native code for NativeScript: KTX2 and [Basis Universal](https://github.com/BinomialLLC/basis_universal) textures, [meshopt](https://github.com/zeux/meshoptimizer) buffers and Zstandard. The usual decoders are WebAssembly, which is not available on iOS, where V8 runs without a JIT. This package works on every platform and decodes textures on native threads.

Runs on iOS, visionOS, tvOS, Mac Catalyst, Android, Windows, Xbox, Linux and HarmonyOS.

```bash
npm install @nativescript/canvas-gltf
```

For `KHR_draco_mesh_compression`, use [@nativescript/canvas-draco](https://www.npmjs.com/package/@nativescript/canvas-draco).

## With three.js

Import `KTX2Loader` and `MeshoptDecoder` from this package:

```ts
import { GLTFLoader } from 'three/examples/jsm/loaders/GLTFLoader';
import { KTX2Loader, MeshoptDecoder } from '@nativescript/canvas-gltf/three';

const ktx2Loader = new KTX2Loader().detectSupport(renderer);
const loader = new GLTFLoader().setKTX2Loader(ktx2Loader).setMeshoptDecoder(MeshoptDecoder);
const { scene } = await loader.loadAsync('https://example.com/model.glb');
```

`KTX2Loader` is three's own loader with its transcoding worker replaced, and it picks the same GPU formats. There are no transcoder files to ship: `setTranscoderPath` is accepted and has no effect.

## With Babylon.js

```ts
import { KhronosTextureContainer2, MeshoptCompression } from '@babylonjs/core';
import { useNativeDecoders } from '@nativescript/canvas-gltf/babylon';

useNativeDecoders({ KhronosTextureContainer2, MeshoptCompression });
```

Call it before loading a model. It works the same with the `babylonjs` package, and either class can be left out.

## With PlayCanvas

Call this package's `basisInitialize` in place of PlayCanvas's:

```ts
import { basisInitialize, MeshoptDecoder } from '@nativescript/canvas-gltf/playcanvas';

basisInitialize();
```

PlayCanvas 2 also reads meshopt buffers, given a decoder:

```ts
import { meshoptInitialize } from 'playcanvas';

meshoptInitialize({ decoder: MeshoptDecoder });
```

Load PlayCanvas with `import` in your app. `require('playcanvas')` gives you a second copy of the engine, which this call does not reach.

## Transcoding textures yourself

```ts
import { readTextureInfo, transcodeTexture, TextureFormat } from '@nativescript/canvas-gltf';

const info = readTextureInfo(bytes); // null when it is not a Basis Universal texture
// { width, height, levels, layers, faces, hasAlpha, hdr, srgb, encoding, ... }

const { images } = await transcodeTexture(bytes, TextureFormat.ASTC_4x4_RGBA);
for (const [level, { data, width, height }] of images[0].entries()) {
  gl.compressedTexImage2D(gl.TEXTURE_2D, level, astc.COMPRESSED_RGBA_ASTC_4x4_KHR, width, height, 0, data);
}
```

`images` has one entry per cube face, each a list of mipmap levels. The layers of an array texture follow each other in a level's `data`. `transcodeTexture` takes `.ktx2` and `.basis` files holding ETC1S, UASTC or UASTC HDR 4x4 textures, and rejects when the file is damaged.

| `TextureFormat` | For |
| --- | --- |
| `ASTC_4x4_RGBA` | Phones, tablets and Apple silicon |
| `ETC1_RGB`, `ETC2_RGBA`, `EAC_R11`, `EAC_RG11` | Any OpenGL ES 3 device |
| `BC7_RGBA`, `BC1_RGB`, `BC3_RGBA`, `BC4_R`, `BC5_RG` | Desktop GPUs |
| `PVRTC1_4_RGB`, `PVRTC1_4_RGBA` | Older Apple GPUs, power-of-two sizes only |
| `BC6H`, `ASTC_HDR_4x4_RGBA`, `RGB_HALF`, `RGBA_HALF`, `RGB_9E5` | HDR textures |
| `RGBA32`, `RGB565`, `RGBA4444` | Any GPU, uncompressed |

## meshopt

`MeshoptDecoder` has the API of the [meshoptimizer](https://www.npmjs.com/package/meshoptimizer) package's decoder, so it goes wherever a library takes one:

```ts
import { MeshoptDecoder } from '@nativescript/canvas-gltf';

const vertices = new Uint8Array(count * stride);
MeshoptDecoder.decodeVertexBuffer(vertices, count, stride, source, 'OCTAHEDRAL');

// On a native thread:
const decoded = await MeshoptDecoder.decodeGltfBufferAsync(count, stride, source, 'ATTRIBUTES', 'OCTAHEDRAL');
```

`ready` is already resolved and `supported` is always `true`. `useWorkers` is accepted and has no effect: `decodeGltfBufferAsync` always runs on native threads.

## Zstandard

```ts
import { decompressZstd } from '@nativescript/canvas-gltf';

const bytes = decompressZstd(compressed, uncompressedSize);
```
