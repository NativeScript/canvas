/**
 * @nativescript/canvas-rapier3d: the rapier.js 3D wrapper on the native raw layer (V8 bindings on
 * iOS/Android, Node-API on Linux/Windows). Mirrors crates/canvas-rapier-napi/__test__/rapier3d.test.mjs.
 */

import RAPIER from '@nativescript/canvas-rapier3d';
import { suite, test, ok, equal, throws } from './harness';

function groundWorld() {
	const world = new RAPIER.World({ x: 0, y: -9.81, z: 0 });
	world.createCollider(RAPIER.ColliderDesc.cuboid(10, 0.1, 10));
	return world;
}

function dropBall(world: InstanceType<typeof RAPIER.World>, y = 4) {
	const body = world.createRigidBody(RAPIER.RigidBodyDesc.dynamic().setTranslation(0, y, 0));
	const collider = world.createCollider(RAPIER.ColliderDesc.ball(0.5), body);
	return { body, collider };
}

const near = (actual: number, expected: number, epsilon: number, what: string) => ok(Math.abs(actual - expected) < epsilon, `${what}: ${actual}, expected ${expected}`);

export function registerRapier3DSpec() {
	suite('rapier3d', () => {
		test('init resolves and installs the raw module', async () => {
			await RAPIER.init();
			equal(RAPIER.version(), '0.19.3', 'version');
			equal(typeof (global as any).CanvasRapier3DModule.RawRigidBodySet, 'function', 'RawRigidBodySet');
		});

		test('a ball falls under gravity and comes to rest on the ground', () => {
			const world = groundWorld();
			const { body } = dropBall(world);
			world.step();
			const early = body.translation().y;
			ok(early < 4 && early > 3.9, `after one step y=${early}`);
			for (let i = 0; i < 300; i++) world.step();
			near(body.translation().y, 0.6, 0.02, 'resting y');
			world.free();
		});

		test('ray casts hit, filter through a predicate, report normals', () => {
			const world = groundWorld();
			const { collider } = dropBall(world, 3);
			world.step();
			const ray = new RAPIER.Ray({ x: 0, y: 10, z: 0 }, { x: 0, y: -1, z: 0 });
			const hit = world.castRay(ray, 100, true);
			equal(hit.collider.handle, collider.handle, 'first hit');
			near(hit.timeOfImpact, 6.5, 0.05, 'toi');
			const ground = world.castRayAndGetNormal(ray, 100, true, undefined, undefined, undefined, undefined, (c) => c.handle !== collider.handle);
			ok(ground.collider.handle !== collider.handle, 'predicate skipped the ball');
			near(ground.normal.y, 1, 1e-5, 'normal');
			let count = 0;
			world.intersectionsWithRay(ray, 100, true, () => {
				count++;
				return true;
			});
			equal(count, 2, 'intersections');
			world.free();
		});

		test('writeBodyMatrices writes what the getters return', () => {
			const world = groundWorld();
			const bodies = [2, 5, 8].map((y) => dropBall(world, y).body);
			const handles = new Float64Array(bodies.map((body) => body.handle));
			const out = new Float32Array(48);
			for (let i = 0; i < 20; i++) world.step();
			equal(RAPIER.writeBodyMatrices(world, handles, out, new Float32Array([2, 3, 4])), 3, 'all moved');
			bodies.forEach((body, i) => {
				equal(out[i * 16 + 13], body.translation().y, `y of ${i}`);
				near(Math.hypot(out[i * 16], out[i * 16 + 1], out[i * 16 + 2]), i + 2, 1e-5, `scale of ${i}`);
			});
			equal(RAPIER.writeBodyMatrices(world, handles, out, new Float32Array([2, 3, 4])), 0, 'none moved');
			world.removeRigidBody(bodies[1]);
			out.fill(7);
			equal(RAPIER.writeBodyMatrices(world, handles, out), 2, 'a removed body is skipped');
			equal(out[16], 7, 'and keeps its matrix');
			world.free();
		});

		test('collision events and contact pairs', () => {
			const world = groundWorld();
			const { collider } = dropBall(world, 1);
			collider.setActiveEvents(RAPIER.ActiveEvents.COLLISION_EVENTS);
			const queue = new RAPIER.EventQueue(true);
			const events: [number, number, boolean][] = [];
			for (let i = 0; i < 120; i++) {
				world.step(queue);
				queue.drainCollisionEvents((h1, h2, started) => events.push([h1, h2, started]));
			}
			ok(events.length >= 1 && events[0][2] === true, 'a started event');
			let pairs = 0;
			world.contactPairsWith(collider, () => pairs++);
			equal(pairs, 1, 'contact pairs');
			queue.free();
			world.free();
		});

		test('physics hooks can drop a contact pair', () => {
			const world = groundWorld();
			const { body, collider } = dropBall(world, 1);
			collider.setActiveHooks(RAPIER.ActiveHooks.FILTER_CONTACT_PAIRS);
			let calls = 0;
			const hooks = {
				filterContactPair() {
					calls++;
					return null;
				},
				filterIntersectionPair() {
					return true;
				},
			};
			const queue = new RAPIER.EventQueue(true);
			for (let i = 0; i < 120; i++) world.step(queue, hooks);
			ok(calls > 0, 'hook called');
			ok(body.translation().y < -2, `fell through to ${body.translation().y}`);
			queue.free();
			world.free();
		});

	test('setStepThreads: steps settle and hooks run at any thread count', () => {
		try {
			for (const threads of [1, 2, 0]) {
				RAPIER.setStepThreads(threads);
				const world = groundWorld();
				const boxes = [];
				for (let i = 0; i < 64; i++) {
					const body = world.createRigidBody(RAPIER.RigidBodyDesc.dynamic().setTranslation((i % 8) * 1.1 - 3.85, 2, Math.floor(i / 8) * 1.1 - 3.85));
					world.createCollider(RAPIER.ColliderDesc.cuboid(0.5, 0.5, 0.5), body);
					boxes.push(body);
				}
				for (let i = 0; i < 200; i++) world.step();
				for (const body of boxes) near(body.translation().y, 0.6, 0.02, `threads=${threads}: y`);
				const { collider } = dropBall(world, 6);
				collider.setActiveHooks(RAPIER.ActiveHooks.FILTER_CONTACT_PAIRS);
				let calls = 0;
				const hooks = { filterContactPair: () => (calls++, RAPIER.SolverFlags.COMPUTE_IMPULSE), filterIntersectionPair: () => true };
				const queue = new RAPIER.EventQueue(true);
				for (let i = 0; i < 120; i++) world.step(queue, hooks);
				ok(calls > 0, `threads=${threads}: hook called`);
				queue.free();
				world.free();
			}
		} finally {
			RAPIER.setStepThreads(0);
		}
	});

		test('the character controller stops at the ground', () => {
			const world = groundWorld();
			const body = world.createRigidBody(RAPIER.RigidBodyDesc.kinematicPositionBased().setTranslation(0, 1, 0));
			const collider = world.createCollider(RAPIER.ColliderDesc.capsule(0.5, 0.25), body);
			world.step();
			const controller = world.createCharacterController(0.01);
			controller.computeColliderMovement(collider, { x: 0.5, y: -5, z: 0 });
			const move = controller.computedMovement();
			near(move.x, 0.5, 0.01, 'x');
			ok(move.y > -0.2 && move.y < 0, `y=${move.y}`);
			ok(controller.computedGrounded(), 'grounded');
			world.removeCharacterController(controller);
			world.free();
		});

		test('mesh, hull and compound shapes', () => {
			const world = new RAPIER.World({ x: 0, y: 0, z: 0 });
			const vertices = new Float32Array([0, 0, 0, 1, 0, 0, 0, 1, 0, 0, 0, 1]);
			const indices = new Uint32Array([0, 1, 2, 0, 1, 3, 0, 2, 3, 1, 2, 3]);
			const mesh = world.createCollider(RAPIER.ColliderDesc.trimesh(vertices, indices));
			equal(mesh.shapeType(), RAPIER.ShapeType.TriMesh, 'trimesh');
			equal(Array.from(mesh.vertices()).join(), Array.from(vertices).join(), 'vertices');
			equal(world.createCollider(RAPIER.ColliderDesc.convexHull(vertices)).shapeType(), RAPIER.ShapeType.ConvexPolyhedron, 'hull');
			const raw = (global as any).CanvasRapier3DModule;
			equal(raw.RawShape.convexHull(new Float32Array([0, 0, 0])), undefined, 'degenerate hull');
			const shape = raw.RawShape.ball(1);
			raw.RawShape.compound([shape], new Float32Array(3), new Float32Array([0, 0, 0, 1]));
			throws(() => shape.shapeType(), 'null pointer passed to rust', 'compound took the shape');
			world.free();
		});

		test('snapshots round-trip the world', () => {
			const world = groundWorld();
			const { body } = dropBall(world);
			for (let i = 0; i < 30; i++) world.step();
			const snapshot = world.takeSnapshot();
			ok(snapshot instanceof Uint8Array && snapshot.length > 100, 'snapshot bytes');
			const copy = RAPIER.World.restoreSnapshot(snapshot);
			const restored = copy.getRigidBody(body.handle);
			world.step();
			copy.step();
			equal(JSON.stringify(restored.translation()), JSON.stringify(body.translation()), 'same state after a step');
			copy.free();
			world.free();
		});

		test('debug render returns line buffers', () => {
			const world = groundWorld();
			dropBall(world);
			const { vertices, colors } = world.debugRender();
			ok(vertices instanceof Float32Array && vertices.length > 0, 'vertices');
			equal(colors.length / 4, vertices.length / 3, 'one color per vertex');
			world.free();
		});

		test('a throwing callback propagates its exception', () => {
			const world = groundWorld();
			dropBall(world, 3);
			world.step();
			const ray = new RAPIER.Ray({ x: 0, y: 10, z: 0 }, { x: 0, y: -1, z: 0 });
			const thrown = throws(() =>
				world.castRay(ray, 100, true, undefined, undefined, undefined, undefined, () => {
					throw new TypeError('from the predicate');
				}),
			);
			equal(thrown.message, 'from the predicate', 'message');
			ok(world.castRay(ray, 100, true), 'next cast works');
			world.free();
		});

		test('hot calls stay correct, and still throw, once optimized', () => {
			const world = groundWorld();
			const { body } = dropBall(world);
			const raw = world.bodies.raw;
			const buffer = new Float32Array(4);
			const read = (handle: number) => {
				raw.rbTranslation(handle, buffer);
				return buffer[1] + raw.rbMass(handle);
			};
			let sum = 0;
			let at = -1;
			// The bad handle arrives inside the loop, once the call sites are optimized.
			try {
				for (let i = 0; i < 300000; i++) {
					sum += read(i === 250000 ? 12345 : body.handle);
					at = i;
				}
			} catch (e) {
				ok(String(e).length > 0, 'panic message');
			}
			equal(at, 249999, 'threw on the bad handle');
			near(sum / 250000, 4 + body.mass(), 1e-4, 'average');

			const Raw = (global as any).CanvasRapier3DModule;
			const live = new Raw.RawRigidBodySet();
			const dead = new Raw.RawRigidBodySet();
			dead.free();
			let calls = 0;
			// Freed beforehand: a free() in the loop would deoptimize it before the call under test.
			const thrown = throws(() => {
				for (let i = 0; i < 300000; i++) {
					calls += (i === 250000 ? dead : live).len() + 1;
				}
			});
			ok(/null pointer passed to rust/.test(thrown.message), thrown.message);
			equal(calls, 250000, 'threw on the first call after free');
			world.free();
		});
	});
}
