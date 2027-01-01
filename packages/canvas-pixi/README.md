# @nativescript/canvas-pixi

## Installation

```bash
npm i three @nativescript/canvas-pixi
```

## Usage

```xml
<GridLayout width="100%" height="100%">
         <canvas:Canvas width="100%" height="100%" id="canvas" ready="onReady"/>
</GridLayout>
```

```typescript
import * as PIXI from "pixi.js";
import { TNSPIXIApplication } from "@nativescript/canvas-pixi";
// Create the Application by passing the canvas view object to it
 function onReady(args) {
   const canvas = args.object;
   const app = new TNSPIXIApplication({
           canvas,
           backgroundColor: 0x1099bb,
       });
       app.loader.add("bg_grass", "~/assets/images/bg_grass.jpg").load(build);
   
       function build() {
           // Create a new texture
           const texture = app.loader.resources.bg_grass.texture;
   
           // Create the simple plane
           const verticesX = 10;
           const verticesY = 10;
           const plane = new PIXI.SimplePlane(texture, verticesX, verticesY);
   
           plane.x = 100;
           plane.y = 100;
   
           app.stage.addChild(plane);
   
           // Get the buffer for vertice positions.
           const buffer = plane.geometry.getBuffer("aVertexPosition") as any;
   
           // Listen for animate update
           app.ticker.add((delta) => {
               // Randomize the vertice positions a bit to create movement.
               for (let i = 0; i < buffer.data.length; i++) {
                   buffer.data[i] += Math.random() - 0.5;
               }
               buffer.update();
           });
       }
}
```

## Many 3D objects: GPU batches

`GPUBatchPipe` draws tens of thousands of objects of a [PixiJS 3D](https://github.com/pixijs/3d) `View3D` with a few draw calls. A compute shader culls them for the camera and each shadow map, picks their level of detail and writes the draws, so the CPU does almost nothing per object. It needs `@pixi/3d` and WebGPU, and is standard WebGPU, so it also works in a browser.

```ts
import { GPUBatchPipe } from '@nativescript/canvas-pixi/gpu-batch';
import { Material3D, View3D } from '@pixi/3d';

const batch = new GPUBatchPipe({ maxInstances: 50000, occlusion: true });
const rock = batch.addGeometry([{ geometry: rockNear }, { geometry: rockFar, distance: 40 }], 300 /* not drawn past this distance */);
const id = batch.addInstance(rock, new Material3D({ baseColor: 0x888888 }), matrix.elements);

const view = new View3D({ pipes: [batch] }); // a view only takes pipes when it is made

batch.setMatrixAt(id, matrix.elements); // at any time
```

- Add every geometry before the first render. Objects can be added later, up to `maxInstances`.
- Objects can have any material that isn't blended, each costing a draw per geometry and level. They can't read `instance` data: `batch.setColorAt(id, r, g, b)` colours an object.
- `batch.matrices` holds the matrices of all objects in the order of their ids, for code that writes many at once, such as a physics engine. Call `batch.matricesChanged(first, count)` afterwards.
- Set `light.shadow.bounds` when there are more than a few objects, so that the light doesn't measure them.
- `occlusion` also leaves out what is behind other objects of the batch. It pays where much is hidden and the GPU shades hidden pixels, so measure it.
- Destroy the view first, then the batch.

## License

Apache License Version 2.0, January 2004
