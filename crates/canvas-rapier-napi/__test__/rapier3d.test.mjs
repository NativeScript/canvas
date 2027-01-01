// The rapier.js 3D wrapper (packages/canvas-rapier3d/src, generated from upstream src.ts) running on
// the Node-API raw layer, the way apps use @nativescript/canvas-rapier3d on Linux and Windows.
import assert from 'node:assert/strict';
import fs from 'node:fs';
import { createRequire } from 'node:module';
import os from 'node:os';
import path from 'node:path';
import test from 'node:test';
import url from 'node:url';

const here = path.dirname(url.fileURLToPath(import.meta.url));
const root = path.resolve(here, '../../..');
const file = { win32: 'canvas_rapier3d_napi.dll', darwin: 'libcanvas_rapier3d_napi.dylib', linux: 'libcanvas_rapier3d_napi.so' }[process.platform];
const addon = [process.env.CANVAS_RAPIER3D_NAPI_ADDON, path.join(root, 'target', 'debug', file), path.join(root, 'target', 'release-napi', file)].filter(Boolean).find((f) => fs.existsSync(f));
const native = { exports: {} };
process.dlopen(native, addon);
const { rbTranslation, rbRotation } = native.exports.RawRigidBodySet.prototype;

// Plain transpile, without the repo's tsconfig (its compiler plugins need the whole workspace
// installed): CI only installs typescript, found through NODE_PATH.
const ts = createRequire(import.meta.url)('typescript');
const pkg = path.join(root, 'packages/canvas-rapier3d');
const out = fs.mkdtempSync(path.join(os.tmpdir(), 'canvas-rapier3d-'));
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
	const world = new RAPIER.World({ x: 0, y: -9.81, z: 0 });
	world.createCollider(RAPIER.ColliderDesc.cuboid(10, 0.1, 10));
	return world;
}

function dropBall(world, y = 4) {
	const body = world.createRigidBody(RAPIER.RigidBodyDesc.dynamic().setTranslation(0, y, 0));
	const collider = world.createCollider(RAPIER.ColliderDesc.ball(0.5), body);
	return { body, collider };
}

test('installs global.CanvasRapier3DModule with the raw classes', () => {
	assert.equal(globalThis.CanvasRapier3DModule, native.exports);
	for (const name of ['RawDeserializedWorld', 'RawRigidBodySet', 'RawColliderSet', 'RawShape', 'RawPhysicsPipeline', 'RawEventQueue', 'RawKinematicCharacterController']) {
		assert.equal(typeof native.exports[name], 'function', name);
	}
	assert.equal(RAPIER.version(), '0.19.3');
	assert.equal(RAPIER.ShapeType.Cuboid, 1);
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
	assert.ok(Math.abs(body.linvel().y) < 0.05);
	assert.ok(body.isSleeping() || Math.abs(body.linvel().y) < 0.01);
	world.free();
});

test('ray casts hit, filter through a predicate callback, and report normals', () => {
	const world = groundWorld();
	const { collider } = dropBall(world, 3);
	world.step();
	const ray = new RAPIER.Ray({ x: 0, y: 10, z: 0 }, { x: 0, y: -1, z: 0 });
	const hit = world.castRay(ray, 100, true);
	assert.equal(hit.collider.handle, collider.handle);
	assert.ok(Math.abs(hit.timeOfImpact - (10 - 3.5)) < 0.05, `toi=${hit.timeOfImpact}`);

	const seen = [];
	const ground = world.castRayAndGetNormal(ray, 100, true, undefined, undefined, undefined, undefined, (c) => {
		seen.push(c.handle);
		return c.handle !== collider.handle;
	});
	assert.ok(seen.includes(collider.handle));
	assert.notEqual(ground.collider.handle, collider.handle);
	assert.ok(Math.abs(ground.normal.y - 1) < 1e-5);

	const all = [];
	world.intersectionsWithRay(ray, 100, true, (h) => {
		all.push(h.collider.handle);
		return true;
	});
	assert.equal(all.length, 2);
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
	let pairs = 0;
	world.contactPairsWith(collider, () => pairs++);
	assert.equal(pairs, 1);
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
	// Hooks run only with an event queue, as upstream.
	const queue = new RAPIER.EventQueue(true);
	for (let i = 0; i < 120; i++) world.step(queue, hooks);
	assert.ok(calls > 0);
	assert.ok(body.translation().y < -2, `fell through to y=${body.translation().y}`);
	queue.free();
	world.free();
});

test('writeBodyMatrices writes what the getters return', () => {
	const world = new RAPIER.World({ x: 0, y: -9.81, z: 0 });
	const bodies = [0, 1, 2].map((i) => world.createRigidBody(RAPIER.RigidBodyDesc.dynamic().setTranslation(i * 3, 4 + i, -i).setRotation({ x: 0.5, y: 0.5, z: 0.5, w: 0.5 }).setAngvel({ x: 1, y: 2, z: 3 }).setAdditionalMass(1)));
	const handles = new Float64Array(bodies.map((body) => body.handle));
	const out = new Float32Array(48);
	assert.equal(RAPIER.writeBodyMatrices(world, handles, out), 3);
	assert.equal(RAPIER.writeBodyMatrices(world, handles, out), 0, 'nothing moved');
	for (let i = 0; i < 20; i++) world.step();

	const expected = (body, [sx, sy, sz]) => {
		const { x, y, z, w } = body.rotation();
		const t = body.translation();
		return [(1 - 2 * (y * y + z * z)) * sx, 2 * (x * y + z * w) * sx, 2 * (x * z - y * w) * sx, 0, 2 * (x * y - z * w) * sy, (1 - 2 * (x * x + z * z)) * sy, 2 * (y * z + x * w) * sy, 0, 2 * (x * z + y * w) * sz, 2 * (y * z - x * w) * sz, (1 - 2 * (x * x + y * y)) * sz, 0, t.x, t.y, t.z, 1];
	};
	const check = (scale) => bodies.forEach((body, i) => expected(body, scale(i)).forEach((v, k) => assert.ok(Math.abs(v - out[i * 16 + k]) < 1e-5, `body ${i}, element ${k}: ${out[i * 16 + k]}, expected ${v}`)));
	assert.equal(RAPIER.default.writeBodyMatrices(world, handles, out), 3);
	check(() => [1, 1, 1]);
	RAPIER.writeBodyMatrices(world, handles, out, new Float32Array([1, 2, 3]));
	check((i) => [i + 1, i + 1, i + 1]);
	RAPIER.writeBodyMatrices(world, handles, out, new Float32Array([1, 2, 3, 4, 5, 6, 7, 8, 9]));
	check((i) => [i * 3 + 1, i * 3 + 2, i * 3 + 3]);
	const tail = new Float32Array(20);
	RAPIER.writeBodyMatrices(world, handles.subarray(2), tail);
	assert.equal(tail[12], bodies[2].translation().x, 'a view into the handles');

	world.removeRigidBody(bodies[1]);
	out.fill(7);
	assert.equal(RAPIER.writeBodyMatrices(world, handles, out), 2, 'a removed body is skipped');
	assert.ok(out.subarray(16, 32).every((v) => v === 7));

	assert.throws(() => RAPIER.writeBodyMatrices(world, handles, new Float32Array(47)), RangeError);
	assert.throws(() => RAPIER.writeBodyMatrices(world, handles, out, new Float32Array(2)), RangeError);
	assert.throws(() => RAPIER.writeBodyMatrices(world, [1, 2, 3], out), TypeError);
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
	const body = world.createRigidBody(RAPIER.RigidBodyDesc.kinematicPositionBased().setTranslation(0, 1, 0));
	const collider = world.createCollider(RAPIER.ColliderDesc.capsule(0.5, 0.25), body);
	world.step();
	const controller = world.createCharacterController(0.01);
	controller.computeColliderMovement(collider, { x: 0.5, y: -5, z: 0 });
	const move = controller.computedMovement();
	assert.ok(Math.abs(move.x - 0.5) < 0.01, `x=${move.x}`);
	assert.ok(move.y > -0.2 && move.y < 0, `y=${move.y}`);
	assert.ok(controller.computedGrounded());
	assert.ok(controller.numComputedCollisions() >= 1);
	world.removeCharacterController(controller);
	world.free();
});

test('mesh, hull and compound shapes build from typed and plain arrays', () => {
	const world = new RAPIER.World({ x: 0, y: 0, z: 0 });
	const vertices = new Float32Array([0, 0, 0, 1, 0, 0, 0, 1, 0, 0, 0, 1]);
	const indices = new Uint32Array([0, 1, 2, 0, 1, 3, 0, 2, 3, 1, 2, 3]);
	const mesh = world.createCollider(RAPIER.ColliderDesc.trimesh(vertices, indices));
	assert.equal(mesh.shapeType(), RAPIER.ShapeType.TriMesh);
	assert.deepEqual(Array.from(mesh.vertices()), Array.from(vertices));
	assert.deepEqual(Array.from(mesh.indices()), Array.from(indices));
	const hull = RAPIER.ColliderDesc.convexHull(vertices);
	assert.equal(world.createCollider(hull).shapeType(), RAPIER.ShapeType.ConvexPolyhedron);
	assert.equal(native.exports.RawShape.convexHull(new Float32Array([0, 0, 0])), undefined);
	const plain = RAPIER.ColliderDesc.convexHull([0, 0, 0, 1, 0, 0, 0, 1, 0, 0, 0, 1]);
	assert.ok(plain);
	world.free();
});

test('snapshots round-trip the world state', () => {
	const world = groundWorld();
	const { body } = dropBall(world);
	for (let i = 0; i < 30; i++) world.step();
	const snapshot = world.takeSnapshot();
	assert.ok(snapshot instanceof Uint8Array && snapshot.length > 100);
	const copy = RAPIER.World.restoreSnapshot(snapshot);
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
	const t = new Float32Array(3), r = new Float32Array(4);
	rbTranslation.call(body.rawSet, body.handle, t);
	rbRotation.call(body.rawSet, body.handle, r);
	return [{ x: t[0], y: t[1], z: t[2] }, { x: r[0], y: r[1], z: r[2], w: r[3] }];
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
	bodies[3].setTranslation({ x: 5, y: 6, z: 7 }, true);
	assert.deepEqual(plain(bodies[3].translation()), { x: 5, y: 6, z: 7 });
	bodies[4].setRotation({ x: 0, y: 1, z: 0, w: 0 }, true);
	assert.deepEqual(plain(bodies[4].rotation()), { x: 0, y: 1, z: 0, w: 0 });
	check(bodies);

	const removed = bodies.splice(5, 1)[0];
	world.removeRigidBody(removed);
	assert.throws(() => removed.translation());
	const reused = world.createRigidBody(RAPIER.RigidBodyDesc.dynamic().setTranslation(0, 50, 0));
	assert.deepEqual(plain(reused.translation()), { x: 0, y: 50, z: 0 });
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

test('debug render returns line buffers', () => {
	const world = groundWorld();
	dropBall(world);
	const { vertices, colors } = world.debugRender();
	assert.ok(vertices instanceof Float32Array && vertices.length > 0);
	assert.equal(colors.length / 4, vertices.length / 3);
	world.free();
});

test('a throwing callback propagates its exception', () => {
	const world = groundWorld();
	dropBall(world, 3);
	world.step();
	const ray = new RAPIER.Ray({ x: 0, y: 10, z: 0 }, { x: 0, y: -1, z: 0 });
	assert.throws(
		() =>
			world.castRay(ray, 100, true, undefined, undefined, undefined, undefined, () => {
				throw new TypeError('from the predicate');
			}),
		{ name: 'TypeError', message: 'from the predicate' },
	);
	assert.ok(world.castRay(ray, 100, true));
	world.free();
});

test('panics and freed objects throw instead of crashing', () => {
	const world = groundWorld();
	assert.throws(() => world.bodies.raw.rbTranslation(12345, new Float32Array(3)));
	const vector = new native.exports.RawVector(1, 2, 3);
	vector.free();
	assert.throws(() => vector.x, /null pointer passed to rust/);
	const shape = native.exports.RawShape.ball(1);
	native.exports.RawShape.compound([shape], new Float32Array(3), new Float32Array([0, 0, 0, 1]));
	assert.throws(() => shape.shapeType(), /null pointer passed to rust/);
	world.free();
});
