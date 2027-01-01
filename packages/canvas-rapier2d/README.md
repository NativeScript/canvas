# @nativescript/canvas-rapier2d

[Rapier](https://rapier.rs) 2D physics for NativeScript, with the same API as [`@dimforge/rapier2d-compat`](https://rapier.rs/docs/user_guides/javascript/getting_started_js). The engine runs as native code rather than WebAssembly, so it works on iOS, where V8 runs without a JIT and has no WebAssembly.

Runs on iOS, visionOS, tvOS, Mac Catalyst, Android, Windows, Xbox, Linux and HarmonyOS. For 3D, use [`@nativescript/canvas-rapier3d`](../canvas-rapier3d); both can be installed in one app.

```bash
npm install @nativescript/canvas-rapier2d
```

## Usage

```ts
import RAPIER from '@nativescript/canvas-rapier2d';

await RAPIER.init();

const world = new RAPIER.World({ x: 0, y: -9.81 });
world.createCollider(RAPIER.ColliderDesc.cuboid(10, 0.1));

const body = world.createRigidBody(RAPIER.RigidBodyDesc.dynamic().setTranslation(0, 4));
world.createCollider(RAPIER.ColliderDesc.ball(0.5), body);

function frame() {
  world.step();
  const { x, y } = body.translation();
  const angle = body.rotation();
  // draw the sprite for `body` at x, y, rotated by angle (radians)
  requestAnimationFrame(frame);
}
requestAnimationFrame(frame);
```

The TypeScript wrapper is rapier.js's own, unchanged, so the [rapier.js guide](https://rapier.rs/docs/user_guides/javascript/getting_started_js) and its examples apply as written. The engine loads when the package is imported, so `init()` resolves at once and is optional: there is no WebAssembly to fetch. Keep it in code shared with the web.

It matches the API of rapier.js 0.19.3.

## Drawing many bodies

`RAPIER.writeBodyMatrices` writes the matrices of all bodies in one call, straight into the array of a three.js `InstancedMesh`:

```ts
const handles = new Float64Array(bodies.map((body) => body.handle));

// after world.step()
if (RAPIER.writeBodyMatrices(world, handles, mesh.instanceMatrix.array) > 0) {
  mesh.instanceMatrix.needsUpdate = true;
}
```

It returns how many matrices changed, which is 0 once everything sleeps. A fourth argument scales them: one number per body, or three. z is left as it is, free to use for layers. rapier.js has no such call.

## Differences from rapier.js

- Errors inside the engine throw a JavaScript `Error` instead of aborting the WebAssembly instance, and calls on a freed object throw rather than reading freed memory.
- On Android, hot calls such as `translation()` and `setLinvel()` use V8's fast API calls.
- `world.step()` runs on up to four cores, with the SIMD solver of `@dimforge/rapier2d-simd-compat`. A step given physics hooks (`filterContactPair`, `filterIntersectionPair`) runs on the JavaScript thread instead, so the hooks can be called. `RAPIER.setStepThreads(n)` changes the thread count: `1` keeps every step on the JavaScript thread and `0` restores the default. rapier.js has no such call, so use `RAPIER.setStepThreads?.(1)` in code shared with the web.
