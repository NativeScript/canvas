/**
 * Rapier and Jolt step cost: 1,000 awake boxes on a floor (a wall of them in 2D), 300 steps, then
 * every body's position and rotation read back each frame. Lines are
 * `PHYS|<round>|<engine>|settled ms/step|median ms/step|read ms/frame|getter ns`; the engines run
 * interleaved for several rounds so a busy device skews all of them, not one.
 *
 * Other builds of either engine (the wasm packages, where WebAssembly exists) can be passed in
 * to run the same scene side by side.
 */

import RAPIER from '@nativescript/canvas-rapier3d';
import RAPIER2D from '@nativescript/canvas-rapier2d';
import { initJoltSync } from '@nativescript/canvas-jolt';

const N = 1000;
const STEPS = 300;
const CALLS = 200_000;
const ROUNDS = 3;
let round = 0;
const now = () => performance.now();

export interface PhysicsBenchEngines {
	rapier?: Record<string, any>;
	rapier2d?: Record<string, any>;
	jolt?: Record<string, any>;
}

function report(name: string, steps: number[], reads: number[], callNs: number) {
	const sorted = [...steps].sort((a, b) => a - b);
	const settled = steps.slice(100);
	const mean = (xs: number[]) => xs.reduce((a, b) => a + b, 0) / xs.length;
	console.log(`PHYS|${round}|${name}|${mean(settled).toFixed(3)}|${sorted[sorted.length >> 1].toFixed(3)}|${mean(reads).toFixed(3)}|${callNs.toFixed(1)}`);
}

const spot = (i: number) => [((i % 10) - 4.5) * 1.1, 1 + Math.floor(i / 100) * 1.2, ((Math.floor(i / 10) % 10) - 4.5) * 1.1];
const spot2d = (i: number) => [((i % 25) - 12) * 1.1, 1 + Math.floor(i / 25) * 1.2];

/** `inline` passes hooks without opting any collider in: no JS calls, but the step stays on this thread. */
function rapier(name: string, R: any, hooks: boolean, inline = hooks, is2d = false) {
	const world = new R.World(is2d ? { x: 0, y: -9.81 } : { x: 0, y: -9.81, z: 0 });
	world.createCollider(is2d ? R.ColliderDesc.cuboid(50, 0.5).setTranslation(0, -0.5) : R.ColliderDesc.cuboid(50, 0.5, 50).setTranslation(0, -0.5, 0));
	const bodies = [];
	for (let i = 0; i < N; i++) {
		const at = is2d ? spot2d(i) : spot(i);
		const body = world.createRigidBody(R.RigidBodyDesc.dynamic().setCanSleep(false).setTranslation(...at));
		const collider = world.createCollider(is2d ? R.ColliderDesc.cuboid(0.5, 0.5) : R.ColliderDesc.cuboid(0.5, 0.5, 0.5), body);
		if (hooks) collider.setActiveHooks(R.ActiveHooks.FILTER_CONTACT_PAIRS);
		bodies.push(body);
	}
	const queue = new R.EventQueue(true);
	const filter = { filterContactPair: () => R.SolverFlags.COMPUTE_IMPULSE, filterIntersectionPair: () => true };
	const steps: number[] = [];
	const reads: number[] = [];
	let sink = 0;
	for (let s = 0; s < STEPS; s++) {
		let t = now();
		if (inline) world.step(queue, filter);
		else world.step();
		steps.push(now() - t);
		t = now();
		if (is2d) {
			for (const b of bodies) {
				const p = b.translation();
				sink += p.x + p.y + b.rotation();
			}
		} else {
			for (const b of bodies) {
				const p = b.translation();
				const q = b.rotation();
				sink += p.x + p.y + p.z + q.x + q.y + q.z + q.w;
			}
		}
		reads.push(now() - t);
	}
	const first = bodies[0];
	for (let i = 0; i < 20_000; i++) sink += first.mass();
	const t = now();
	for (let i = 0; i < CALLS; i++) sink += first.mass();
	report(name, steps, reads, ((now() - t) * 1e6) / CALLS);
	queue.free();
	world.free();
	return sink;
}

function jolt(name: string, Jolt: any, singleThreaded: boolean) {
	const settings = new Jolt.JoltSettings();
	if (singleThreaded) settings.mMaxWorkerThreads = 0;
	settings.mMaxBodies = 2048;
	const objectFilter = new Jolt.ObjectLayerPairFilterTable(2);
	objectFilter.EnableCollision(0, 1);
	objectFilter.EnableCollision(1, 1);
	const bp = new Jolt.BroadPhaseLayerInterfaceTable(2, 2);
	bp.MapObjectToBroadPhaseLayer(0, new Jolt.BroadPhaseLayer(0));
	bp.MapObjectToBroadPhaseLayer(1, new Jolt.BroadPhaseLayer(1));
	settings.mObjectLayerPairFilter = objectFilter;
	settings.mBroadPhaseLayerInterface = bp;
	settings.mObjectVsBroadPhaseLayerFilter = new Jolt.ObjectVsBroadPhaseLayerFilterTable(bp, 2, objectFilter, 2);
	const joltInterface = new Jolt.JoltInterface(settings);
	Jolt.destroy(settings);
	const bi = joltInterface.GetPhysicsSystem().GetBodyInterface();
	const identity = Jolt.Quat.prototype.sIdentity();
	const floor = new Jolt.BodyCreationSettings(new Jolt.BoxShape(new Jolt.Vec3(50, 0.5, 50), 0.05, null), new Jolt.RVec3(0, -0.5, 0), identity, Jolt.EMotionType_Static, 0);
	bi.AddBody(bi.CreateBody(floor).GetID(), Jolt.EActivation_DontActivate);
	Jolt.destroy(floor);
	const box = new Jolt.BoxShape(new Jolt.Vec3(0.5, 0.5, 0.5), 0.05, null);
	const bodies = [];
	for (let i = 0; i < N; i++) {
		const [x, y, z] = spot(i);
		const s = new Jolt.BodyCreationSettings(box, new Jolt.RVec3(x, y, z), identity, Jolt.EMotionType_Dynamic, 1);
		s.mAllowSleeping = false;
		const body = bi.CreateBody(s);
		Jolt.destroy(s);
		bi.AddBody(body.GetID(), Jolt.EActivation_Activate);
		bodies.push(body);
	}
	const steps: number[] = [];
	const reads: number[] = [];
	let sink = 0;
	for (let s = 0; s < STEPS; s++) {
		let t = now();
		joltInterface.Step(1 / 60, 1);
		steps.push(now() - t);
		t = now();
		for (const b of bodies) {
			const p = b.GetPosition();
			const q = b.GetRotation();
			sink += p.GetX() + p.GetY() + p.GetZ() + q.GetX() + q.GetY() + q.GetZ() + q.GetW();
		}
		reads.push(now() - t);
	}
	const mp = bodies[0].GetMotionProperties();
	for (let i = 0; i < 20_000; i++) sink += mp.GetInverseMass();
	const t = now();
	for (let i = 0; i < CALLS; i++) sink += mp.GetInverseMass();
	report(name, steps, reads, ((now() - t) * 1e6) / CALLS);
	for (const b of bodies) {
		bi.RemoveBody(b.GetID());
		bi.DestroyBody(b.GetID());
	}
	Jolt.destroy(joltInterface);
	return sink;
}

/** Runs one engine per macrotask so the log keeps up and the UI stays responsive between them. */
export async function runPhysicsBench(extra: PhysicsBenchEngines = {}) {
	await RAPIER.init();
	await RAPIER2D.init();
	const runs: [string, () => unknown][] = [
		['rapier', () => rapier('rapier', RAPIER, false)],
		['rapier-1t', () => rapier('rapier-1t', RAPIER, false, true)],
		['rapier+hooks', () => rapier('rapier+hooks', RAPIER, true)],
	];
	for (const [name, R] of Object.entries(extra.rapier ?? {})) {
		runs.push([name, () => rapier(name, R, false)], [`${name}+hooks`, () => rapier(`${name}+hooks`, R, true)]);
	}
	runs.push(['rapier2d', () => rapier('rapier2d', RAPIER2D, false, false, true)], ['rapier2d-1t', () => rapier('rapier2d-1t', RAPIER2D, false, true, true)]);
	for (const [name, R] of Object.entries(extra.rapier2d ?? {})) {
		runs.push([name, () => rapier(name, R, false, false, true)]);
	}
	const Jolt = initJoltSync();
	runs.push(['jolt', () => jolt('jolt', Jolt, false)], ['jolt-1t', () => jolt('jolt-1t', Jolt, true)]);
	for (const [name, J] of Object.entries(extra.jolt ?? {})) {
		runs.push([name, () => jolt(name, J, false)]);
	}
	console.log('PHYS|round|engine|settled ms/step|median ms/step|read ms/frame|getter ns');
	for (round = 1; round <= ROUNDS; round++) {
		for (const [name, run] of runs) {
			await new Promise((resolve) => setTimeout(resolve, 50));
			try {
				run();
			} catch (e) {
				console.log(`PHYS|${round}|${name}|error|${e?.message ?? e}`);
			}
		}
	}
	console.log('PHYS|done');
}
