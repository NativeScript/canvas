# @nativescript/canvas-jolt

[Jolt Physics](https://github.com/jrouwe/JoltPhysics) for NativeScript, with the same API as [JoltPhysics.js](https://github.com/jrouwe/JoltPhysics.js). The engine runs as native code rather than WebAssembly, so it works on iOS, where V8 runs without a JIT and has no WebAssembly.

Runs on iOS, visionOS, tvOS, Mac Catalyst, Android, Windows, Xbox, Linux and HarmonyOS.

```bash
npm install @nativescript/canvas-jolt
```

## Usage

```ts
import initJolt from '@nativescript/canvas-jolt';

const Jolt = await initJolt();

const LAYER_NON_MOVING = 0;
const LAYER_MOVING = 1;

const settings = new Jolt.JoltSettings();
const objectFilter = new Jolt.ObjectLayerPairFilterTable(2);
objectFilter.EnableCollision(LAYER_NON_MOVING, LAYER_MOVING);
objectFilter.EnableCollision(LAYER_MOVING, LAYER_MOVING);
const bpInterface = new Jolt.BroadPhaseLayerInterfaceTable(2, 2);
bpInterface.MapObjectToBroadPhaseLayer(LAYER_NON_MOVING, new Jolt.BroadPhaseLayer(0));
bpInterface.MapObjectToBroadPhaseLayer(LAYER_MOVING, new Jolt.BroadPhaseLayer(1));
settings.mObjectLayerPairFilter = objectFilter;
settings.mBroadPhaseLayerInterface = bpInterface;
settings.mObjectVsBroadPhaseLayerFilter = new Jolt.ObjectVsBroadPhaseLayerFilterTable(bpInterface, 2, objectFilter, 2);

const jolt = new Jolt.JoltInterface(settings);
Jolt.destroy(settings);
const bodies = jolt.GetPhysicsSystem().GetBodyInterface();

const ball = bodies.CreateBody(new Jolt.BodyCreationSettings(new Jolt.SphereShape(0.5, null), new Jolt.RVec3(0, 4, 0), new Jolt.Quat(0, 0, 0, 1), Jolt.EMotionType_Dynamic, LAYER_MOVING));
bodies.AddBody(ball.GetID(), Jolt.EActivation_Activate);

function frame() {
  jolt.Step(1 / 60, 1);
  const p = ball.GetPosition();
  // move the mesh drawn for `ball` to p.GetX(), p.GetY(), p.GetZ()
  requestAnimationFrame(frame);
}
requestAnimationFrame(frame);
```

`initJolt()` exists so code written for JoltPhysics.js runs unchanged. Loading is synchronous, so `initJoltSync()` returns the same module without a promise:

```ts
import { initJoltSync } from '@nativescript/canvas-jolt';

const Jolt = initJoltSync();
```

Every class, method, enum and helper JoltPhysics.js exposes is here under the same name (`Jolt.destroy`, `Jolt.wrapPointer`, `Jolt.castObject`, `Jolt.getPointer`, `Jolt.NULL`, the `JS*` callback classes), generated from the same `JoltJS.idl`, so its examples port as written. Types come with the package.

It matches the API of JoltPhysics.js 1.1.0 (Jolt 5.6).

## Drawing many bodies

Reading positions and rotations body by body takes around ten calls each. `Jolt.writeBodyMatrices` writes the matrices of all of them in one, straight into the array of a three.js `InstancedMesh`:

```ts
const ids = new Uint32Array(bodies.map((body) => body.GetID().GetIndexAndSequenceNumber()));
const system = jolt.GetPhysicsSystem();

// after jolt.Step()
if (Jolt.writeBodyMatrices(system, ids, mesh.instanceMatrix.array) > 0) {
  mesh.instanceMatrix.needsUpdate = true;
}
```

It returns how many matrices changed, which is 0 once everything sleeps. A fourth argument scales them: one number per body, or three.

## Differences from JoltPhysics.js

- Memory is native, not a WebAssembly heap. `Jolt.HEAPF32` and the other heap views do not exist; `Jolt._malloc` and `Jolt._free` allocate raw memory, and `Jolt.memoryView(ptr, byteLength)` returns an `ArrayBuffer` over it, for buffers such as triangle lists.
- Calling a method on a destroyed or `null` object throws a JavaScript `Error` instead of crashing.
- While a `JS*` callback object (for example `ContactListenerJS`) is alive, `JoltInterface.Step` runs on one thread, so callbacks always run on the JavaScript thread.
- An exception thrown inside a callback is rethrown from the call that triggered it, such as `Step`.
- `Jolt.writeBodyMatrices` is an addition, see below.
- On Android, calls that cannot reach JavaScript (most getters, setters and math) use V8's fast API calls.
