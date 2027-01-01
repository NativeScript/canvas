/**
 * @nativescript/canvas-rapier2d: the rapier.js 2D wrapper on the native raw layer (V8 bindings on
 * iOS/Android, Node-API on Linux/Windows). Mirrors crates/canvas-rapier-napi/__test__/rapier2d.test.mjs.
 */

import RAPIER from '@nativescript/canvas-rapier2d';
import { suite, test, ok, equal, throws } from './harness';

function groundWorld() {
	const world = new RAPIER.World({ x: 0, y: -9.81 });
	world.createCollider(RAPIER.ColliderDesc.cuboid(10, 0.1));
	return world;
}

function dropBall(world: InstanceType<typeof RAPIER.World>, y = 4) {
	const body = world.createRigidBody(RAPIER.RigidBodyDesc.dynamic().setTranslation(0, y));
	const collider = world.createCollider(RAPIER.ColliderDesc.ball(0.5), body);
	return { body, collider };
}

const near = (actual: number, expected: number, epsilon: number, what: string) => ok(Math.abs(actual - expected) < epsilon, `${what}: ${actual}, expected ${expected}`);

export function registerRapier2DSpec() {
	suite('rapier2d', () => {
		test('init resolves and installs the 2D raw module', async () => {
			await RAPIER.init();
			equal(RAPIER.version(), '0.19.3', 'version');
			const raw = (global as any).CanvasRapier2DModule;
			equal(typeof raw.RawRigidBodySet, 'function', 'RawRigidBodySet');
			equal(raw.RawDynamicRayCastVehicleController, undefined, '3D only');
		});

		test('a ball falls under gravity and comes to rest on the ground', () => {
			const world = groundWorld();
			const { body } = dropBall(world);
			world.step();
			const early = body.translation().y;
			ok(early < 4 && early > 3.9, `after one step y=${early}`);
			for (let i = 0; i < 300; i++) world.step();
			near(body.translation().y, 0.6, 0.02, 'resting y');
			equal(typeof body.rotation(), 'number', 'rotation is an angle');
			world.free();
		});

		test('ray casts hit and filter through a predicate', () => {
			const world = groundWorld();
			const { collider } = dropBall(world, 3);
			world.step();
			const ray = new RAPIER.Ray({ x: 0, y: 10 }, { x: 0, y: -1 });
			const hit = world.castRay(ray, 100, true);
			equal(hit.collider.handle, collider.handle, 'ball first');
			near(hit.timeOfImpact, 6.5, 0.05, 'toi');
			const ground = world.castRayAndGetNormal(ray, 100, true, undefined, undefined, undefined, undefined, (c) => c.handle !== collider.handle);
			ok(ground.collider.handle !== collider.handle, 'filtered');
			near(ground.normal.y, 1, 1e-5, 'normal');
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

		test('collision events and physics hooks', () => {
			const world = groundWorld();
			const { collider } = dropBall(world, 1);
			collider.setActiveEvents(RAPIER.ActiveEvents.COLLISION_EVENTS);
			const queue = new RAPIER.EventQueue(true);
			let started = 0;
			for (let i = 0; i < 60; i++) {
				world.step(queue);
				queue.drainCollisionEvents((_h1, _h2, s) => (started += s ? 1 : 0));
			}
			ok(started >= 1, 'collision started');

			const other = dropBall(world, 3);
			other.collider.setActiveHooks(RAPIER.ActiveHooks.FILTER_CONTACT_PAIRS);
			let calls = 0;
			const hooks = { filterContactPair: () => (calls++, null), filterIntersectionPair: () => true };
			for (let i = 0; i < 120; i++) world.step(queue, hooks);
			ok(calls > 0, 'hook called');
			ok(other.body.translation().y < -2, `fell through to ${other.body.translation().y}`);
			queue.free();
			world.free();
		});

		test('setStepThreads: steps settle at any thread count', () => {
			try {
				for (const threads of [1, 2, 0]) {
					RAPIER.setStepThreads(threads);
					const world = groundWorld();
					const boxes = [];
					for (let i = 0; i < 16; i++) {
						const body = world.createRigidBody(RAPIER.RigidBodyDesc.dynamic().setTranslation(i * 1.1 - 8.25, 2));
						world.createCollider(RAPIER.ColliderDesc.cuboid(0.5, 0.5), body);
						boxes.push(body);
					}
					for (let i = 0; i < 200; i++) world.step();
					for (const body of boxes) near(body.translation().y, 0.6, 0.02, `threads=${threads}: y`);
					world.free();
				}
			} finally {
				RAPIER.setStepThreads(0);
			}
		});

		test('the character controller stops at the ground', () => {
			const world = groundWorld();
			const body = world.createRigidBody(RAPIER.RigidBodyDesc.kinematicPositionBased().setTranslation(0, 1));
			const collider = world.createCollider(RAPIER.ColliderDesc.capsule(0.5, 0.25), body);
			world.step();
			const controller = world.createCharacterController(0.01);
			controller.computeColliderMovement(collider, { x: 0.5, y: -5 });
			const move = controller.computedMovement();
			near(move.x, 0.5, 0.01, 'x');
			ok(move.y > -0.2 && move.y < 0, `y=${move.y}`);
			ok(controller.computedGrounded(), 'grounded');
			world.removeCharacterController(controller);
			world.free();
		});

		test('snapshots round-trip and debug render returns 2D lines', () => {
			const world = groundWorld();
			const { body } = dropBall(world);
			for (let i = 0; i < 30; i++) world.step();
			const copy = RAPIER.World.restoreSnapshot(world.takeSnapshot());
			const restored = copy.getRigidBody(body.handle);
			equal(restored.translation().y, body.translation().y, 'restored y');
			const { vertices, colors } = world.debugRender();
			ok(vertices.length > 0, 'vertices');
			equal(colors.length / 4, vertices.length / 2, 'one color per 2D vertex');
			copy.free();
			world.free();
		});

		test('a throwing callback propagates its exception', () => {
			const world = groundWorld();
			dropBall(world, 3);
			world.step();
			const ray = new RAPIER.Ray({ x: 0, y: 10 }, { x: 0, y: -1 });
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
			const buffer = new Float32Array(2);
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
			world.free();
		});
	});
}
