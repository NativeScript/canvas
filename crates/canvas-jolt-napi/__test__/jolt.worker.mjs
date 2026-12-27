// Makes and destroys worlds, alongside other threads doing the same (jolt.test.mjs).
import process from 'node:process';
import { parentPort, workerData } from 'node:worker_threads';

const native = { exports: {} };
process.dlopen(native, workerData.addon);
const { createJolt } = await import(workerData.glue);
const Jolt = createJolt(native.exports);

Atomics.add(workerData.ready, 0, 1);
while (Atomics.load(workerData.ready, 0) < workerData.threads);

let y = 0;
for (let round = 0; round < 10; round++) {
	const settings = new Jolt.JoltSettings();
	const objectFilter = new Jolt.ObjectLayerPairFilterTable(1);
	objectFilter.EnableCollision(0, 0);
	const bpInterface = new Jolt.BroadPhaseLayerInterfaceTable(1, 1);
	bpInterface.MapObjectToBroadPhaseLayer(0, new Jolt.BroadPhaseLayer(0));
	settings.mObjectLayerPairFilter = objectFilter;
	settings.mBroadPhaseLayerInterface = bpInterface;
	settings.mObjectVsBroadPhaseLayerFilter = new Jolt.ObjectVsBroadPhaseLayerFilterTable(bpInterface, 1, objectFilter, 1);
	const jolt = new Jolt.JoltInterface(settings);
	Jolt.destroy(settings);
	const bodies = jolt.GetPhysicsSystem().GetBodyInterface();
	const add = (shape, height, motion) => {
		const body = bodies.CreateBody(new Jolt.BodyCreationSettings(shape, new Jolt.RVec3(0, height, 0), new Jolt.Quat(0, 0, 0, 1), motion, 0));
		bodies.AddBody(body.GetID(), Jolt.EActivation_Activate);
		return body;
	};
	add(new Jolt.BoxShape(new Jolt.Vec3(100, 1, 100), 0.05, null), -1, Jolt.EMotionType_Static);
	const ball = add(new Jolt.SphereShape(0.5, null), 1, Jolt.EMotionType_Dynamic);
	for (let i = 0; i < 60; i++) jolt.Step(1 / 60, 1);
	y = ball.GetPosition().GetY();
	Jolt.destroy(jolt);
}
parentPort.postMessage(y);
