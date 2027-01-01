// The rapier.js 2D wrapper (packages/canvas-rapier2d/src, generated from upstream src.ts) running on
// the Node-API raw layer, the way apps use @nativescript/canvas-rapier2d on Linux and Windows.
import assert from 'node:assert/strict';
import fs from 'node:fs';
import { createRequire } from 'node:module';
import os from 'node:os';
import path from 'node:path';
import test from 'node:test';
import url from 'node:url';

const here = path.dirname(url.fileURLToPath(import.meta.url));
const root = path.resolve(here, '../../..');
const file = { win32: 'canvas_rapier2d_napi.dll', darwin: 'libcanvas_rapier2d_napi.dylib', linux: 'libcanvas_rapier2d_napi.so' }[process.platform];
const addon = [process.env.CANVAS_RAPIER2D_NAPI_ADDON, path.join(root, 'target', 'debug', file), path.join(root, 'target', 'release-napi', file)].filter(Boolean).find((f) => fs.existsSync(f));
const native = { exports: {} };
process.dlopen(native, addon);
const { rbTranslation, rbRotation } = native.exports.RawRigidBodySet.prototype;

// Plain transpile, without the repo's tsconfig (its compiler plugins need the whole workspace
// installed): CI only installs typescript, found through NODE_PATH.
const ts = createRequire(import.meta.url)('typescript');
const pkg = path.join(root, 'packages/canvas-rapier2d');
const out = fs.mkdtempSync(path.join(os.tmpdir(), 'canvas-rapier2d-'));
for (const rel of ['index.ts', 'native.ts', ...fs.readdirSync(path.join(pkg, 'src'), { recursive: true }).map((f) => path.join('src', f))]) {
	if (!rel.endsWith('.ts') || rel.endsWith('.d.ts')) continue;
	const { outputText } = ts.transpileModule(fs.readFileSync(path.join(pkg, rel), 'utf8'), { compilerOptions: { module: ts.ModuleKind.CommonJS, target: ts.ScriptTarget.ES2020 } });
	fs.mkdirSync(path.dirname(path.join(out, rel)), { recursive: true });
	fs.writeFileSync(path.join(out, rel.replace(/\.ts$/, '.js')), outputText);
}
fs.writeFileSync(path.join(out, 'package.json'), '{"type":"commonjs"}');
const RAPIER = createRequire(import.meta.url)(path.join(out, 'index.js'));
await RAPIER.init();

function groundWorld() {
	const world = new RAPIER.World({ x: 0, y: -9.81 });
	world.createCollider(RAPIER.ColliderDesc.cuboid(10, 0.1));
	return world;
}

function dropBall(world, y = 4) {
	const body = world.createRigidBody(RAPIER.RigidBodyDesc.dynamic().setTranslation(0, y));
	const collider = world.createCollider(RAPIER.ColliderDesc.ball(0.5), body);
	return { body, collider };
}

test('installs global.CanvasRapier2DModule with the 2D raw classes', () => {
	assert.equal(globalThis.CanvasRapier2DModule, native.exports);
	for (const name of ['RawRigidBodySet', 'RawColliderSet', 'RawShape', 'RawPhysicsPipeline', 'RawEventQueue', 'RawKinematicCharacterController']) {
		assert.equal(typeof native.exports[name], 'function', name);
	}
	assert.equal(native.exports.RawDynamicRayCastVehicleController, undefined, '3D only');
	assert.equal(RAPIER.version(), '0.19.3');
	assert.equal(RAPIER.ShapeType.ConvexPolygon, 9);
});

test('a ball falls under gravity and comes to rest on the ground', () => {
	const world = groundWorld();
	const { body } = dropBall(world);
	world.step();
	const early = body.translation().y;
	assert.ok(early < 4 && early > 3.9, `after one step y=${early}`);
	for (let i = 0; i < 300; i++) world.step();
	const y = body.translation().y;
	assert.ok(Math.abs(y - 0.6) < 0.02, `rests at y=${y}`);
	assert.equal(body.translation().z, undefined);
	assert.equal(typeof body.rotation(), 'number');
	world.free();
});

test('a box tips over and spins about z', () => {
	const world = groundWorld();
	const body = world.createRigidBody(RAPIER.RigidBodyDesc.dynamic().setTranslation(0, 2).setRotation(0.6));
	world.createCollider(RAPIER.ColliderDesc.cuboid(0.5, 0.5), body);
	body.setAngvel(3, true);
	world.step();
	assert.ok(body.rotation() > 0.6, `rotation=${body.rotation()}`);
	assert.equal(typeof body.angvel(), 'number');
	world.free();
});

test('ray casts hit, filter through a predicate callback, and report normals', () => {
	const world = groundWorld();
	const { collider } = dropBall(world, 3);
	world.step();
	const ray = new RAPIER.Ray({ x: 0, y: 10 }, { x: 0, y: -1 });
	const hit = world.castRay(ray, 100, true);
	assert.equal(hit.collider.handle, collider.handle);
	assert.ok(Math.abs(hit.timeOfImpact - (10 - 3.5)) < 0.05, `toi=${hit.timeOfImpact}`);
	const ground = world.castRayAndGetNormal(ray, 100, true, undefined, undefined, undefined, undefined, (c) => c.handle !== collider.handle);
	assert.notEqual(ground.collider.handle, collider.handle);
	assert.ok(Math.abs(ground.normal.y - 1) < 1e-5);
	world.free();
});

test('collision events drain through the callback', () => {
	const world = groundWorld();
	const { collider } = dropBall(world, 1);
	collider.setActiveEvents(RAPIER.ActiveEvents.COLLISION_EVENTS);
	const queue = new RAPIER.EventQueue(true);
	const events = [];
	for (let i = 0; i < 120; i++) {
		world.step(queue);
		queue.drainCollisionEvents((h1, h2, started) => events.push([h1, h2, started]));
	}
	assert.ok(events.length >= 1);
	assert.equal(events[0][2], true);
	assert.ok(events[0].includes(collider.handle));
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
	assert.ok(calls > 0);
	assert.ok(body.translation().y < -2, `fell through to y=${body.translation().y}`);
	queue.free();
	world.free();
});

test('writeBodyMatrices writes what the getters return and keeps z', () => {
	const world = new RAPIER.World({ x: 0, y: -9.81 });
	const bodies = [0, 1].map((i) => world.createRigidBody(RAPIER.RigidBodyDesc.dynamic().setTranslation(i * 3, 4).setRotation(i + 0.5).setAngvel(2).setAdditionalMass(1)));
	const handles = new Float64Array(bodies.map((body) => body.handle));
	const out = new Float32Array(32);
	out[14] = 5;
	for (let i = 0; i < 20; i++) world.step();
	assert.equal(RAPIER.writeBodyMatrices(world, handles, out, new Float32Array([2, 3, 1, 4, 5, 1])), 2);
	assert.equal(RAPIER.writeBodyMatrices(world, handles, out, new Float32Array([2, 3, 1, 4, 5, 1])), 0, 'nothing moved');
	bodies.forEach((body, i) => {
		const [c, s] = [Math.cos(body.rotation()), Math.sin(body.rotation())];
		const [sx, sy] = i ? [4, 5] : [2, 3];
		const { x, y } = body.translation();
		[c * sx, s * sx, 0, 0, -s * sy, c * sy, 0, 0, 0, 0, 1, 0, x, y, i ? 0 : 5, 1].forEach((v, k) => assert.ok(Math.abs(v - out[i * 16 + k]) < 1e-5, `body ${i}, element ${k}: ${out[i * 16 + k]}, expected ${v}`));
	});
	world.free();
});

test('setStepThreads: steps settle and hooks run at any thread count', () => {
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
			for (const body of boxes) assert.ok(Math.abs(body.translation().y - 0.6) < 0.02, `threads=${threads}: y=${body.translation().y}`);
			const { collider } = dropBall(world, 6);
			collider.setActiveHooks(RAPIER.ActiveHooks.FILTER_CONTACT_PAIRS);
			let calls = 0;
			const hooks = { filterContactPair: () => (calls++, RAPIER.SolverFlags.COMPUTE_IMPULSE), filterIntersectionPair: () => true };
			const queue = new RAPIER.EventQueue(true);
			for (let i = 0; i < 120; i++) world.step(queue, hooks);
			assert.ok(calls > 0, `threads=${threads}: hook called`);
			queue.free();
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
	assert.ok(Math.abs(move.x - 0.5) < 0.01, `x=${move.x}`);
	assert.ok(move.y > -0.2 && move.y < 0, `y=${move.y}`);
	assert.ok(controller.computedGrounded());
	world.removeCharacterController(controller);
	world.free();
});

test('convex hulls and polylines build from typed and plain arrays', () => {
	const world = new RAPIER.World({ x: 0, y: 0 });
	const points = new Float32Array([0, 0, 1, 0, 0, 1, 1, 1]);
	assert.equal(world.createCollider(RAPIER.ColliderDesc.convexHull(points)).shapeType(), RAPIER.ShapeType.ConvexPolygon);
	assert.ok(RAPIER.ColliderDesc.convexHull([0, 0, 1, 0, 0, 1]));
	const line = world.createCollider(RAPIER.ColliderDesc.polyline(points));
	assert.equal(line.shapeType(), RAPIER.ShapeType.Polyline);
	assert.deepEqual(Array.from(line.vertices()), Array.from(points));
	world.free();
});

test('snapshots round-trip the world state', () => {
	const world = groundWorld();
	const { body } = dropBall(world);
	for (let i = 0; i < 30; i++) world.step();
	const copy = RAPIER.World.restoreSnapshot(world.takeSnapshot());
	const restored = copy.getRigidBody(body.handle);
	assert.deepEqual(restored.translation(), body.translation());
	world.step();
	copy.step();
	assert.deepEqual(restored.translation(), body.translation());
	copy.free();
	world.free();
});

const plain = (v) => (typeof v === 'number' ? v : { ...v });

function nativePose(body) {
	const t = new Float32Array(2);
	rbTranslation.call(body.rawSet, body.handle, t);
	return [{ x: t[0], y: t[1] }, rbRotation.call(body.rawSet, body.handle)];
}

test('poses match the native getters across steps, setters, removal, hooks and snapshots', () => {
	const world = groundWorld();
	const balls = [];
	for (let i = 0; i < 100; i++) balls.push(dropBall(world, 1 + i * 1.1));
	const bodies = balls.map((b) => b.body);
	const check = (list) => {
		for (const b of list) assert.deepEqual([plain(b.translation()), plain(b.rotation())], nativePose(b));
	};
	for (let i = 0; i < 10; i++) world.step();
	check(bodies);
	bodies[3].setTranslation({ x: 5, y: 6 }, true);
	assert.deepEqual(plain(bodies[3].translation()), { x: 5, y: 6 });
	bodies[4].setRotation(1.5, true);
	assert.equal(bodies[4].rotation(), Math.fround(1.5));
	check(bodies);

	const removed = bodies.splice(5, 1)[0];
	world.removeRigidBody(removed);
	assert.throws(() => removed.translation());
	const reused = world.createRigidBody(RAPIER.RigidBodyDesc.dynamic().setTranslation(0, 50));
	assert.deepEqual(plain(reused.translation()), { x: 0, y: 50 });
	bodies.push(reused);
	check(bodies);

	balls[0].collider.setActiveHooks(RAPIER.ActiveHooks.FILTER_CONTACT_PAIRS);
	let seen = 0;
	const hooks = {
		filterContactPair() {
			check([bodies[0], bodies[1]]);
			seen++;
			return RAPIER.SolverFlags.COMPUTE_IMPULSE;
		},
		filterIntersectionPair: () => true,
	};
	const queue = new RAPIER.EventQueue(true);
	for (let i = 0; i < 60; i++) {
		world.step(queue, hooks);
		check(bodies);
	}
	assert.ok(seen > 0);

	const copy = RAPIER.World.restoreSnapshot(world.takeSnapshot());
	const restored = bodies.map((b) => copy.getRigidBody(b.handle));
	check(restored);
	for (let i = 0; i < restored.length; i++) assert.deepEqual(restored[i].translation(), bodies[i].translation());
	queue.free();
	copy.free();
	world.free();
});

test('debug render returns 2D line buffers', () => {
	const world = groundWorld();
	dropBall(world);
	const { vertices, colors } = world.debugRender();
	assert.ok(vertices instanceof Float32Array && vertices.length > 0);
	assert.equal(colors.length / 4, vertices.length / 2);
	world.free();
});

test('a throwing callback propagates its exception, and freed objects throw', () => {
	const world = groundWorld();
	dropBall(world, 3);
	world.step();
	const ray = new RAPIER.Ray({ x: 0, y: 10 }, { x: 0, y: -1 });
	assert.throws(
		() =>
			world.castRay(ray, 100, true, undefined, undefined, undefined, undefined, () => {
				throw new TypeError('from the predicate');
			}),
		{ name: 'TypeError', message: 'from the predicate' },
	);
	assert.ok(world.castRay(ray, 100, true));
	const vector = new native.exports.RawVector(1, 2);
	vector.free();
	assert.throws(() => vector.x, /null pointer passed to rust/);
	world.free();
});
