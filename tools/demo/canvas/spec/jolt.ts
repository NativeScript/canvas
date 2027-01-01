/**
 * @nativescript/canvas-jolt: the JoltPhysics.js API on the native engine (V8 bindings on
 * iOS/Android, Node-API on Linux/Windows). Mirrors crates/canvas-jolt-napi/__test__.
 */

import initJolt, { initJoltSync } from '@nativescript/canvas-jolt';
import { suite, test, ok, equal, throws } from './harness';

let Jolt: any;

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
	return { jolt, system, bodies };
}

function dropSphere({ bodies }: { bodies: any }, y = 5) {
	const settings = new Jolt.BodyCreationSettings(new Jolt.SphereShape(0.5, null), new Jolt.RVec3(0, y, 0), Jolt.Quat.prototype.sIdentity(), Jolt.EMotionType_Dynamic, LAYER_MOVING);
	const body = bodies.CreateBody(settings);
	Jolt.destroy(settings);
	bodies.AddBody(body.GetID(), Jolt.EActivation_Activate);
	return body;
}

function contactListener(overrides: Record<string, (...args: number[]) => any>) {
	const listener = new Jolt.ContactListenerJS();
	listener.OnContactValidate = () => Jolt.ValidateResult_AcceptAllContactsForThisBodyPair;
	listener.OnContactAdded = () => {};
	listener.OnContactPersisted = () => {};
	listener.OnContactRemoved = () => {};
	Object.assign(listener, overrides);
	return listener;
}

export function registerJoltSpec() {
	suite('jolt', () => {
		test('initJolt resolves with the module', async () => {
			Jolt = await initJolt();
			equal(typeof (global as any).CanvasJoltModule.Vec3.GetX_0, 'function', 'native Vec3');
			equal(Jolt.EMotionType_Dynamic, 2, 'enum constant');
			equal(await initJolt(), Jolt, 'one module');
			equal(initJoltSync(), Jolt, 'sync returns the same module');
		});

		test('overloads, operators, statics, [Value] temps', () => {
			const b = new Jolt.Vec3(1, 2, 3);
			const sum = new Jolt.Vec3().AddVec3(b);
			equal(sum.GetZ(), 3, 'operator +');
			equal(Jolt.Vec3.sOne().GetY(), 1, 'static');
			equal(b.Normalized(), new Jolt.Vec3(0, 2, 0).Normalized(), 'one temp per [Value] method');
			Jolt.destroy(b);
		});

		test('wrapPointer, castObject, compare, attributes', () => {
			const shape = new Jolt.SphereShape(2, null);
			equal(Jolt.wrapPointer(Jolt.getPointer(shape), Jolt.SphereShape), shape, 'cached wrapper');
			const asShape = Jolt.castObject(shape, Jolt.Shape);
			ok(Jolt.compare(asShape, shape), 'compare');
			equal(asShape.GetSubType(), Jolt.EShapeSubType_Sphere, 'virtual call through the base');
			const s = new Jolt.BodyCreationSettings();
			s.mFriction = 0.25;
			equal(s.get_mFriction(), 0.25, 'attribute');
			s.mPosition = new Jolt.RVec3(1, 2, 3);
			equal(s.mPosition.GetY(), 2, '[Value] attribute');
			Jolt.destroy(s);
		});

		test('a sphere falls onto the floor and sleeps', () => {
			const w = world();
			const sphere = dropSphere(w);
			for (let i = 0; i < 180; i++) w.jolt.Step(1 / 60, 1);
			const y = sphere.GetPosition().GetY();
			ok(Math.abs(y - 0.5) < 0.05, `resting at ${y}`);
			equal(w.bodies.IsActive(sphere.GetID()), false, 'asleep');
			Jolt.destroy(w.jolt);
		});

		test('writeBodyMatrices writes what the getters return', () => {
			const w = world();
			const spheres = [2, 5, 8].map((y) => dropSphere(w, y));
			const ids = new Uint32Array(spheres.map((body) => body.GetID().GetIndexAndSequenceNumber()));
			const out = new Float32Array(48);
			equal(Jolt.writeBodyMatrices(w.system, ids, out, new Float32Array([2, 3, 4])), 3, 'all are new');
			for (let i = 0; i < 20; i++) w.jolt.Step(1 / 60, 1);
			equal(Jolt.writeBodyMatrices(w.system, ids, out, new Float32Array([2, 3, 4])), 3, 'all moved');
			spheres.forEach((body, i) => {
				equal(out[i * 16 + 13], body.GetPosition().GetY(), `y of ${i}`);
				ok(Math.abs(Math.hypot(out[i * 16], out[i * 16 + 1], out[i * 16 + 2]) - (i + 2)) < 1e-5, `scale of ${i}`);
			});
			equal(Jolt.writeBodyMatrices(w.system, ids, out, new Float32Array([2, 3, 4])), 0, 'none moved');
			w.bodies.RemoveBody(spheres[1].GetID());
			w.bodies.DestroyBody(spheres[1].GetID());
			out.fill(7);
			equal(Jolt.writeBodyMatrices(w.system, ids, out), 2, 'a destroyed body is skipped');
			equal(out[16], 7, 'and keeps its matrix');
			ok(throws(() => Jolt.writeBodyMatrices(w.system, ids, new Float32Array(47))) instanceof RangeError, 'too small');
			Jolt.destroy(w.jolt);
		});

		test('JS contact listeners run, and their exceptions surface from Step', () => {
			const w = world();
			let added = 0;
			const listener = contactListener({
				OnContactAdded: (body1, body2, manifold, settings) => {
					added++;
					ok(Jolt.wrapPointer(body1, Jolt.Body).GetID().GetIndex() !== Jolt.wrapPointer(body2, Jolt.Body).GetID().GetIndex(), 'two bodies');
					Jolt.wrapPointer(settings, Jolt.ContactSettings).mCombinedRestitution = 0;
				},
			});
			w.system.SetContactListener(listener);
			dropSphere(w, 2);
			for (let i = 0; i < 120; i++) w.jolt.Step(1 / 60, 1);
			ok(added >= 1, `added ${added}`);

			const thrower = contactListener({
				OnContactAdded: () => {
					throw new RangeError('from the listener');
				},
			});
			w.system.SetContactListener(thrower);
			dropSphere(w, 1);
			const e = throws(() => {
				for (let i = 0; i < 120; i++) w.jolt.Step(1 / 60, 1);
			});
			ok(e instanceof RangeError && e.message === 'from the listener', `rethrown: ${e}`);
			w.jolt.Step(1 / 60, 1);
			Jolt.destroy(w.jolt);
			Jolt.destroy(listener);
			Jolt.destroy(thrower);
		});

		test('JS filters run during ray casts', () => {
			const w = world();
			const sphere = dropSphere(w, 3);
			w.jolt.Step(1 / 60, 1);
			const filter = new Jolt.BodyFilterJS();
			let asked = 0;
			filter.ShouldCollide = () => {
				asked++;
				return false;
			};
			filter.ShouldCollideLocked = () => false;
			const ray = new Jolt.RRayCast(new Jolt.RVec3(0, 10, 0), new Jolt.Vec3(0, -20, 0));
			const query = w.system.GetNarrowPhaseQuery();
			const none = new Jolt.CastRayClosestHitCollisionCollector();
			query.CastRay(ray, new Jolt.RayCastSettings(), none, new Jolt.BroadPhaseLayerFilter(), new Jolt.ObjectLayerFilter(), filter, new Jolt.ShapeFilter());
			equal(none.HadHit(), false, 'filtered out');
			ok(asked >= 1, 'filter asked');
			const hit = new Jolt.CastRayClosestHitCollisionCollector();
			query.CastRay(ray, new Jolt.RayCastSettings(), hit, new Jolt.BroadPhaseLayerFilter(), new Jolt.ObjectLayerFilter(), new Jolt.BodyFilter(), new Jolt.ShapeFilter());
			equal(hit.mHit.mBodyID.GetIndexAndSequenceNumber(), sphere.GetID().GetIndexAndSequenceNumber(), 'hit the sphere');
			Jolt.destroy(w.jolt);
		});

		test('strings and memoryView', () => {
			equal(new Jolt.JPHString('hello', 5).c_str(), 'hello', 'c_str');
			const shape = new Jolt.BoxShape(new Jolt.Vec3(1, 1, 1), 0, null);
			const tris = new Jolt.ShapeGetTriangles(shape, Jolt.AABox.prototype.sBiggest(), shape.GetCenterOfMass(), Jolt.Quat.prototype.sIdentity(), new Jolt.Vec3(1, 1, 1));
			const verts = new Float32Array(Jolt.memoryView(tris.GetVerticesData(), tris.GetVerticesSize()));
			equal(verts.length, 108, 'box triangles');
			ok(verts.every((x) => Math.abs(Math.abs(x) - 1) < 1e-6), 'unit box');
		});

		test('hot calls stay correct, and still throw, once optimized', () => {
			const live = new Jolt.Vec3(1, 2, 3);
			// Built like `live` so the call site stays monomorphic; a wrapPointer object would deopt it.
			const dead = new Jolt.Vec3(0, 0, 0);
			Jolt.destroy(dead);
			dead.ptr = 0;
			let sum = 0;
			let at = -1;
			// The null receiver arrives inside the loop, once the call site is optimized.
			try {
				for (let i = 0; i < 300000; i++) {
					sum += (i === 250000 ? dead : live).GetY();
					at = i;
				}
			} catch (e) {
				ok(String(e).indexOf('Vec3.GetY: this is null') !== -1, `message: ${e}`);
			}
			equal(at, 249999, 'threw on the null receiver');
			equal(sum, 500000, 'sum');
			Jolt.destroy(live);
		});
	});
}
