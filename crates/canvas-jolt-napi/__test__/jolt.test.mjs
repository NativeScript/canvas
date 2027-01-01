// The JoltPhysics.js glue (packages/canvas-jolt/src/glue.ts) on the Node-API binding, the way apps
// use @nativescript/canvas-jolt on Linux and Windows.
import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import test from 'node:test';
import url from 'node:url';
import { Worker } from 'node:worker_threads';

const here = path.dirname(url.fileURLToPath(import.meta.url));
const root = path.resolve(here, '../../..');
const file = { win32: 'canvas_jolt_napi.dll', darwin: 'libcanvas_jolt_napi.dylib', linux: 'libcanvas_jolt_napi.so' }[process.platform];
const addon = [process.env.CANVAS_JOLT_NAPI_ADDON, path.join(root, 'target', 'debug', file), path.join(root, 'target', 'release-napi', file)].filter(Boolean).find((f) => fs.existsSync(f));
const native = { exports: {} };
process.dlopen(native, addon);

const glue = url.pathToFileURL(path.join(root, 'packages/canvas-jolt/src/glue.ts')).href;
const { createJolt } = await import(glue);
const Jolt = createJolt(native.exports);

const LAYER_NON_MOVING = 0;
const LAYER_MOVING = 1;

function world() {
	const settings = new Jolt.JoltSettings();
	const objectFilter = new Jolt.ObjectLayerPairFilterTable(2);
	objectFilter.EnableCollision(LAYER_NON_MOVING, LAYER_MOVING);
	objectFilter.EnableCollision(LAYER_MOVING, LAYER_MOVING);
	const bpInterface = new Jolt.BroadPhaseLayerInterfaceTable(2, 2);
	bpInterface.MapObjectToBroadPhaseLayer(LAYER_NON_MOVING, new Jolt.BroadPhaseLayer(0));
	bpInterface.MapObjectToBroadPhaseLayer(LAYER_MOVING, new Jolt.BroadPhaseLayer(1));
	settings.mObjectLayerPairFilter = objectFilter;
	settings.mBroadPhaseLayerInterface = bpInterface;
	settings.mObjectVsBroadPhaseLayerFilter = new Jolt.ObjectVsBroadPhaseLayerFilterTable(settings.mBroadPhaseLayerInterface, 2, settings.mObjectLayerPairFilter, 2);
	const jolt = new Jolt.JoltInterface(settings);
	Jolt.destroy(settings);
	const system = jolt.GetPhysicsSystem();
	const bodies = system.GetBodyInterface();

	const floor = bodies.CreateBody(new Jolt.BodyCreationSettings(new Jolt.BoxShape(new Jolt.Vec3(100, 1, 100), 0.05, null), new Jolt.RVec3(0, -1, 0), new Jolt.Quat(0, 0, 0, 1), Jolt.EMotionType_Static, LAYER_NON_MOVING));
	bodies.AddBody(floor.GetID(), Jolt.EActivation_DontActivate);
	return { jolt, system, bodies, floor };
}

function dropSphere({ bodies }, y = 5) {
	const settings = new Jolt.BodyCreationSettings(new Jolt.SphereShape(0.5, null), new Jolt.RVec3(0, y, 0), Jolt.Quat.prototype.sIdentity(), Jolt.EMotionType_Dynamic, LAYER_MOVING);
	const body = bodies.CreateBody(settings);
	Jolt.destroy(settings);
	bodies.AddBody(body.GetID(), Jolt.EActivation_Activate);
	return body;
}

test('installs global.CanvasJoltModule with one object per interface', () => {
	assert.equal(globalThis.CanvasJoltModule, native.exports);
	assert.equal(typeof native.exports.Vec3.GetX_0, 'function');
	assert.equal(typeof native.exports.__runtime.setDispatcher, 'function');
});

test('enum constants are module properties', () => {
	assert.deepEqual([Jolt.EMotionType_Static, Jolt.EMotionType_Kinematic, Jolt.EMotionType_Dynamic], [0, 1, 2]);
	assert.equal(Jolt.EActivation_Activate, 0);
});

test('overloads by argument count, operators, statics on the prototype and the class', () => {
	const a = new Jolt.Vec3();
	const b = new Jolt.Vec3(1, 2, 3);
	assert.deepEqual([b.GetX(), b.GetY(), b.GetZ()], [1, 2, 3]);
	a.Set(4, 5, 6);
	const sum = a.AddVec3(b);
	assert.deepEqual([sum.GetX(), sum.GetY(), sum.GetZ()], [5, 7, 9]);
	assert.equal(b.Length(), Math.fround(Math.sqrt(14)));
	assert.equal(Jolt.Vec3.prototype.sZero().Length(), 0);
	assert.equal(Jolt.Vec3.sOne().GetY(), 1);
	assert.equal(new Jolt.Vec3(1, 2, 3).Equals(b), true);
	Jolt.destroy(a);
	Jolt.destroy(b);
});

test('[Value] returns share one temp, like emscripten', () => {
	const v = new Jolt.Vec3(1, 2, 3);
	const n1 = v.Normalized();
	const n2 = new Jolt.Vec3(0, 3, 0).Normalized();
	assert.equal(n1, n2);
	assert.equal(n1.GetY(), 1);
});

test('wrapPointer, castObject, compare, getPointer, getClass, NULL', () => {
	const shape = new Jolt.SphereShape(2, null);
	const ptr = Jolt.getPointer(shape);
	assert.equal(typeof ptr, 'number');
	assert.equal(Jolt.wrapPointer(ptr, Jolt.SphereShape), shape);
	const asShape = Jolt.castObject(shape, Jolt.Shape);
	assert.ok(Jolt.compare(asShape, shape));
	assert.equal(Jolt.getClass(asShape), Jolt.Shape);
	assert.equal(asShape.GetSubType(), Jolt.EShapeSubType_Sphere);
	assert.equal(Jolt.getPointer(Jolt.NULL), 0);
	assert.throws(() => Jolt.destroy(Jolt.wrapPointer(ptr, Jolt.Body)), /Cannot destroy object/);
});

test('attributes are properties with get_/set_ accessors', () => {
	const s = new Jolt.BodyCreationSettings();
	s.mFriction = 0.25;
	assert.equal(s.get_mFriction(), 0.25);
	s.set_mRestitution(0.5);
	assert.equal(s.mRestitution, 0.5);
	s.mPosition = new Jolt.RVec3(1, 2, 3);
	assert.equal(s.mPosition.GetY(), 2);
	Jolt.destroy(s);
});

test('a sphere falls onto the floor', () => {
	const w = world();
	const sphere = dropSphere(w);
	for (let i = 0; i < 180; i++) w.jolt.Step(1 / 60, 1);
	const y = sphere.GetPosition().GetY();
	assert.ok(Math.abs(y - 0.5) < 0.05, `resting at ${y}`);
	assert.equal(w.bodies.IsActive(sphere.GetID()), false);
	Jolt.destroy(w.jolt);
});

test('worlds are made and destroyed on several threads at once', async () => {
	const threads = 4;
	const workerData = { addon, glue, threads, ready: new Int32Array(new SharedArrayBuffer(4)) };
	const heights = await Promise.all(
		Array.from({ length: threads }, () => {
			const worker = new Worker(new URL('./jolt.worker.mjs', import.meta.url), { workerData });
			return new Promise((resolve, reject) => worker.once('message', resolve).once('error', reject));
		}),
	);
	for (const y of heights) assert.ok(Math.abs(y - 0.5) < 0.05, `resting at ${y}`);
});

test('stacked boxes rest on each other', () => {
	const w = world();
	const box = new Jolt.BoxShape(new Jolt.Vec3(0.5, 0.5, 0.5), 0.05, null);
	const stack = [0.6, 1.8, 3.0].map((y) => {
		const settings = new Jolt.BodyCreationSettings(box, new Jolt.RVec3(0, y, 0), Jolt.Quat.prototype.sIdentity(), Jolt.EMotionType_Dynamic, LAYER_MOVING);
		const body = w.bodies.CreateBody(settings);
		Jolt.destroy(settings);
		w.bodies.AddBody(body.GetID(), Jolt.EActivation_Activate);
		return body;
	});
	for (let i = 0; i < 240; i++) w.jolt.Step(1 / 60, 1);
	stack.forEach((body, i) => {
		const y = body.GetPosition().GetY();
		assert.ok(Math.abs(y - (0.5 + i)) < 0.05, `box ${i} resting at ${y}`);
	});
	Jolt.destroy(w.jolt);
});

test('JS contact listeners run on the JS thread', () => {
	const w = world();
	const listener = new Jolt.ContactListenerJS();
	const seen = { added: 0, validate: 0 };
	listener.OnContactValidate = (body1, body2, baseOffset, result) => {
		seen.validate++;
		assert.equal(typeof body1, 'number');
		return Jolt.ValidateResult_AcceptAllContactsForThisBodyPair;
	};
	listener.OnContactAdded = (body1, body2, manifold, settings) => {
		seen.added++;
		const b1 = Jolt.wrapPointer(body1, Jolt.Body);
		const b2 = Jolt.wrapPointer(body2, Jolt.Body);
		assert.ok(b1.GetID().GetIndexAndSequenceNumber() !== b2.GetID().GetIndexAndSequenceNumber());
		Jolt.wrapPointer(settings, Jolt.ContactSettings).mCombinedRestitution = 0;
	};
	listener.OnContactPersisted = () => {};
	listener.OnContactRemoved = () => {};
	w.system.SetContactListener(listener);
	dropSphere(w, 2);
	for (let i = 0; i < 120; i++) w.jolt.Step(1 / 60, 1);
	assert.ok(seen.added >= 1, `added ${seen.added}`);
	assert.ok(seen.validate >= 1, `validated ${seen.validate}`);
	Jolt.destroy(w.jolt);
	Jolt.destroy(listener);
});

test('an exception thrown by a listener surfaces from Step', () => {
	const w = world();
	const listener = new Jolt.ContactListenerJS();
	let calls = 0;
	listener.OnContactValidate = () => Jolt.ValidateResult_AcceptAllContactsForThisBodyPair;
	listener.OnContactAdded = () => {
		calls++;
		throw new RangeError('from the listener');
	};
	listener.OnContactPersisted = () => {};
	listener.OnContactRemoved = () => {};
	w.system.SetContactListener(listener);
	dropSphere(w, 1);
	dropSphere(w, 1).SetLinearVelocity(new Jolt.Vec3(0, -5, 0));
	assert.throws(() => {
		for (let i = 0; i < 120; i++) w.jolt.Step(1 / 60, 1);
	}, (e) => e instanceof RangeError && e.message === 'from the listener');
	assert.equal(calls, 1, 'no listener runs after one threw');
	w.jolt.Step(1 / 60, 1);
	Jolt.destroy(w.jolt);
	Jolt.destroy(listener);
});

test('a listener missing a method throws like emscripten', () => {
	const w = world();
	const listener = new Jolt.ContactListenerJS();
	listener.OnContactValidate = () => Jolt.ValidateResult_AcceptAllContactsForThisBodyPair;
	w.system.SetContactListener(listener);
	dropSphere(w, 1);
	assert.throws(() => {
		for (let i = 0; i < 120; i++) w.jolt.Step(1 / 60, 1);
	}, /you forgot ContactListenerJS::OnContactAdded/);
	Jolt.destroy(w.jolt);
	Jolt.destroy(listener);
});

test('JS filters run during queries', () => {
	const w = world();
	const sphere = dropSphere(w, 3);
	w.jolt.Step(1 / 60, 1);
	const filter = new Jolt.BodyFilterJS();
	const rejected = [];
	filter.ShouldCollide = (id) => {
		const body = Jolt.wrapPointer(id, Jolt.BodyID);
		rejected.push(body.GetIndex());
		return false;
	};
	filter.ShouldCollideLocked = () => false;
	const ray = new Jolt.RRayCast(new Jolt.RVec3(0, 10, 0), new Jolt.Vec3(0, -20, 0));
	const collector = new Jolt.CastRayClosestHitCollisionCollector();
	const query = w.system.GetNarrowPhaseQuery();
	query.CastRay(ray, new Jolt.RayCastSettings(), collector, new Jolt.BroadPhaseLayerFilter(), new Jolt.ObjectLayerFilter(), filter, new Jolt.ShapeFilter());
	assert.equal(collector.HadHit(), false);
	assert.ok(rejected.length >= 1);
	const all = new Jolt.CastRayClosestHitCollisionCollector();
	query.CastRay(ray, new Jolt.RayCastSettings(), all, new Jolt.BroadPhaseLayerFilter(), new Jolt.ObjectLayerFilter(), new Jolt.BodyFilter(), new Jolt.ShapeFilter());
	assert.equal(all.HadHit(), true);
	assert.equal(all.mHit.mBodyID.GetIndexAndSequenceNumber(), sphere.GetID().GetIndexAndSequenceNumber());
	Jolt.destroy(w.jolt);
});

test('calls on a null object throw instead of crashing', () => {
	assert.throws(() => Jolt.wrapPointer(0, Jolt.Vec3).GetX(), /Vec3\.GetX: this is null/);
	const v = new Jolt.Vec3(1, 1, 1);
	assert.throws(() => v.AddVec3(Jolt.NULL), /argument 1 is null/);
});

test('writeBodyMatrices writes what the getters return', () => {
	const w = world();
	const settings = new Jolt.BodyCreationSettings(new Jolt.BoxShape(new Jolt.Vec3(0.5, 0.5, 0.5), 0.05, null), new Jolt.RVec3(0, 4, 0), new Jolt.Quat(0.5, 0.5, 0.5, 0.5), Jolt.EMotionType_Dynamic, LAYER_MOVING);
	settings.mAngularVelocity = new Jolt.Vec3(1, 2, 3);
	const bodies = [0, 1, 2].map((i) => {
		settings.mPosition = new Jolt.RVec3(i * 3, 4 + i, -i);
		const body = w.bodies.CreateBody(settings);
		w.bodies.AddBody(body.GetID(), Jolt.EActivation_Activate);
		return body;
	});
	const ids = new Uint32Array(bodies.map((body) => body.GetID().GetIndexAndSequenceNumber()));
	const out = new Float32Array(48);
	assert.equal(Jolt.writeBodyMatrices(w.system, ids, out), 3);
	assert.equal(Jolt.writeBodyMatrices(w.system, ids, out), 0, 'nothing moved');
	for (let i = 0; i < 20; i++) w.jolt.Step(1 / 60, 1);

	const expected = (body, [sx, sy, sz]) => {
		const p = body.GetPosition();
		const at = [p.GetX(), p.GetY(), p.GetZ()];
		const q = body.GetRotation();
		const [x, y, z, r] = [q.GetX(), q.GetY(), q.GetZ(), q.GetW()];
		return [(1 - 2 * (y * y + z * z)) * sx, 2 * (x * y + z * r) * sx, 2 * (x * z - y * r) * sx, 0, 2 * (x * y - z * r) * sy, (1 - 2 * (x * x + z * z)) * sy, 2 * (y * z + x * r) * sy, 0, 2 * (x * z + y * r) * sz, 2 * (y * z - x * r) * sz, (1 - 2 * (x * x + y * y)) * sz, 0, ...at, 1];
	};
	const check = (scale) => bodies.forEach((body, i) => expected(body, scale(i)).forEach((v, k) => assert.ok(Math.abs(v - out[i * 16 + k]) < 1e-5, `body ${i}, element ${k}: ${out[i * 16 + k]}, expected ${v}`)));
	assert.equal(Jolt.writeBodyMatrices(w.system, ids, out), 3);
	check(() => [1, 1, 1]);
	Jolt.writeBodyMatrices(w.system, ids, out, new Float32Array([1, 2, 3]));
	check((i) => [i + 1, i + 1, i + 1]);
	Jolt.writeBodyMatrices(w.system, ids, out, new Float32Array([1, 2, 3, 4, 5, 6, 7, 8, 9]));
	check((i) => [i * 3 + 1, i * 3 + 2, i * 3 + 3]);

	w.bodies.RemoveBody(bodies[1].GetID());
	w.bodies.DestroyBody(bodies[1].GetID());
	out.fill(7);
	assert.equal(Jolt.writeBodyMatrices(w.system, ids, out), 2, 'a destroyed body is skipped');
	assert.ok(out.subarray(16, 32).every((v) => v === 7));

	assert.throws(() => Jolt.writeBodyMatrices(w.system, ids, new Float32Array(47)), RangeError);
	assert.throws(() => Jolt.writeBodyMatrices(w.system, ids, out, new Float32Array(2)), RangeError);
	assert.throws(() => Jolt.writeBodyMatrices(w.system, [1, 2, 3], out), TypeError);
	assert.throws(() => Jolt.writeBodyMatrices(Jolt.NULL, ids, out), /PhysicsSystem is null/);
	Jolt.destroy(settings);
	Jolt.destroy(w.jolt);
});

test('strings, malloc and memoryView', () => {
	const s = new Jolt.JPHString('hello', 5);
	assert.equal(s.c_str(), 'hello');
	assert.equal(s.size(), 5);
	const ptr = Jolt._malloc(16);
	const view = new Float32Array(Jolt.memoryView(ptr, 16));
	view.set([1, 2, 3, 4]);
	assert.deepEqual([...new Float32Array(Jolt.memoryView(ptr, 16))], [1, 2, 3, 4]);
	Jolt._free(ptr);
	const shape = new Jolt.BoxShape(new Jolt.Vec3(1, 1, 1), 0, null);
	const tris = new Jolt.ShapeGetTriangles(shape, Jolt.AABox.prototype.sBiggest(), shape.GetCenterOfMass(), Jolt.Quat.prototype.sIdentity(), new Jolt.Vec3(1, 1, 1));
	const verts = new Float32Array(Jolt.memoryView(tris.GetVerticesData(), tris.GetVerticesSize()));
	assert.equal(verts.length, 12 * 3 * 3);
	assert.ok(verts.every((x) => Math.abs(Math.abs(x) - 1) < 1e-6));
});
