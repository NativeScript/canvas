import { BATCHED_LAYER, GPUBatch, GPUOcclusion, GPUScene } from '@nativescript/canvas-three/gpu-batch';
import * as THREE from 'three/webgpu';
import { suite, test, ok, equal } from './harness';

const SIZE = 128;

async function makeRenderer() {
	const canvas = new (globalThis as any).OffscreenCanvas(SIZE, SIZE);
	canvas.style ??= {};
	const renderer: any = new THREE.WebGPURenderer({ canvas, antialias: false });
	renderer.setSize(SIZE, SIZE, false);
	renderer.shadowMap.enabled = true;
	await renderer.init();
	return renderer;
}

function makeWorld() {
	const scene = new THREE.Scene();
	scene.background = new THREE.Color(0x223344);
	const camera = new THREE.PerspectiveCamera(50, 1, 0.1, 200);
	camera.position.set(0, 8, 20);
	camera.lookAt(0, 0, 0);
	const sun = new THREE.DirectionalLight(0xffffff, 3);
	sun.position.set(10, 20, 5);
	sun.castShadow = true;
	Object.assign(sun.shadow.camera, { left: -20, right: 20, top: 20, bottom: -20, near: 1, far: 60 });
	sun.shadow.camera.updateProjectionMatrix();
	const root = new THREE.Group();
	scene.add(sun, new THREE.HemisphereLight(0xffffff, 0x444444, 1), root);
	const geometries = [new THREE.BoxGeometry(1.6, 1.6, 1.6), new THREE.SphereGeometry(1, 16, 12)];
	const meshes = Array.from({ length: 24 }, (_, i) => {
		const mesh = new THREE.Mesh(geometries[i % 2], new THREE.MeshStandardMaterial({ color: new THREE.Color().setHSL(i / 24, 0.8, 0.5) }));
		mesh.position.set((i % 6) * 3 - 7.5, 1, ((i / 6) | 0) * 4 - 6);
		mesh.rotation.set(i, i * 2, 0);
		mesh.castShadow = mesh.receiveShadow = true;
		root.add(mesh);
		return mesh;
	});
	return { scene, camera, sun, root, meshes };
}

/** How many objects each level draws for the first camera. */
async function drawn(renderer: any, batch: GPUBatch, levels: number) {
	const args = new Uint32Array(await renderer.getArrayBufferAsync((batch.geometry as any).indirect));
	return Array.from({ length: levels }, (_, level) => args[level * 5 + 1]);
}

export function registerThreeGPUBatchSpec() {
	suite('three.gpubatch', () => {
		test('GPUScene draws what the meshes do, and follows their changes', async () => {
			const renderer = await makeRenderer();
			const target = new THREE.RenderTarget(SIZE, SIZE);
			const shots: Uint8Array[][] = [];
			for (const batched of [false, true]) {
				const { scene, camera, sun, root, meshes } = makeWorld();
				const gpu = batched ? new GPUScene(root) : null;
				if (gpu) {
					scene.add(gpu);
					equal(gpu.batches.length, 1, 'one batch for materials that differ in colour');
					ok(meshes[0].layers.isEnabled(BATCHED_LAYER) && !meshes[0].layers.isEnabled(0), 'the originals are not drawn');
				}
				const shot = async () => {
					gpu?.update(renderer, camera, [sun]);
					renderer.setRenderTarget(target);
					renderer.render(scene, camera);
					return (await renderer.readRenderTargetPixelsAsync(target, 0, 0, SIZE, SIZE)) as Uint8Array;
				};
				const taken = [await shot()];
				meshes[0].position.y = 4;
				meshes[1].visible = false;
				meshes[2].material.color.set(0xff00ff);
				root.rotation.y = 0.6;
				taken.push(await shot());
				shots.push(taken);
				gpu?.dispose();
			}
			for (const i of [0, 1]) {
				const [meshes, batch] = [shots[0][i], shots[1][i]];
				const differing = meshes.reduce((sum, value, at) => sum + (Math.abs(value - batch[at]) > 4 ? 1 : 0), 0);
				ok(differing < meshes.length * 0.005, `shot ${i}: ${differing} of ${meshes.length} channels differ`);
			}
			renderer.dispose();
		});

		test('GPUBatch culls, hides and picks levels on the GPU', async () => {
			const renderer = await makeRenderer();
			const { camera } = makeWorld();
			camera.position.set(0, 0, 0);
			camera.lookAt(0, 0, -1);
			const batch = new GPUBatch(new THREE.MeshBasicMaterial(), { maxInstances: 300 });
			const near = new THREE.SphereGeometry(0.5, 16, 12);
			const far = new THREE.OctahedronGeometry(0.5);
			const id = batch.addGeometry(
				[{ geometry: near }, { geometry: far, distance: 20 }],
				100,
			);
			const at = (z: number) => batch.addInstance(id, new THREE.Matrix4().makeTranslation(0, 0, z));
			for (let i = 0; i < 100; i++) at(-5); // near
			for (let i = 0; i < 90; i++) at(-50); // far
			for (let i = 0; i < 80; i++) at(5); // behind
			for (let i = 0; i < 30; i++) at(-150); // past maxDistance
			batch.update(renderer, camera);
			equal((await drawn(renderer, batch, 2)).join(), '100,90');

			batch.setVisibleAt(0, false);
			batch.setMatrixAt(1, new THREE.Matrix4().makeTranslation(0, 0, -30));
			batch.update(renderer, camera);
			equal((await drawn(renderer, batch, 2)).join(), '98,91');

			camera.lookAt(0, 0, 1);
			batch.update(renderer, camera);
			equal((await drawn(renderer, batch, 2)).join(), '80,0');
			batch.dispose();
			renderer.dispose();
		});

		test('GPUOcclusion leaves out what is behind other objects, without a frame of delay', async () => {
			const renderer = await makeRenderer();
			const target = new THREE.RenderTarget(SIZE, SIZE);
			const scene = new THREE.Scene();
			const camera = new THREE.PerspectiveCamera(50, 1, 0.1, 200);
			const occlusion = new GPUOcclusion();
			const options = { maxInstances: 200, occlusion };
			const walls = new GPUBatch(new THREE.MeshBasicMaterial({ color: 0x0000ff }), options);
			const balls = new GPUBatch(new THREE.MeshBasicMaterial({ color: 0xff0000 }), options);
			const wall = walls.addInstance(walls.addGeometry(new THREE.BoxGeometry(8, 8, 0.5)), new THREE.Matrix4().makeTranslation(0, 0, -10));
			const ball = balls.addGeometry(new THREE.SphereGeometry(0.5, 16, 12));
			for (let i = 0; i < 100; i++) balls.addInstance(ball, new THREE.Matrix4().makeTranslation((i % 10) * 0.6 - 2.7, ((i / 10) | 0) * 0.6 - 2.7, -20));
			for (let i = 0; i < 5; i++) balls.addInstance(ball, new THREE.Matrix4().makeTranslation(i - 2, 0, -5)); // in front
			for (let i = 0; i < 3; i++) balls.addInstance(ball, new THREE.Matrix4().makeTranslation(7.5, i * 2, -20)); // beside it
			scene.add(walls, balls);
			const red = async () => {
				walls.update(renderer, camera);
				balls.update(renderer, camera);
				renderer.setRenderTarget(target);
				renderer.render(scene, camera);
				const pixels = await renderer.readRenderTargetPixelsAsync(target, 0, 0, SIZE, SIZE);
				let count = 0;
				for (let i = 0; i < pixels.length; i += 4) count += pixels[i] > 128 ? 1 : 0;
				return count;
			};
			const before = await red();
			equal((await drawn(renderer, balls, 1)).join(), '108', 'nothing is known in the first frame');
			equal(await red(), before, 'the picture is the same');
			equal((await drawn(renderer, balls, 1)).join(), '8');
			equal((await drawn(renderer, walls, 1)).join(), '1');

			walls.setMatrixAt(wall, new THREE.Matrix4().makeTranslation(40, 0, -10));
			const moved = await red();
			equal((await drawn(renderer, balls, 1)).join(), '108');
			occlusion.enabled = false;
			ok(moved > before && moved === (await red()), 'what the wall hid shows in the frame it moves');
			occlusion.enabled = true;

			walls.setMatrixAt(wall, new THREE.Matrix4().makeTranslation(0, 0, 10));
			const screen = new THREE.Mesh(new THREE.PlaneGeometry(8, 8));
			screen.position.z = -10;
			occlusion.addOccluder(screen);
			await red();
			equal((await drawn(renderer, balls, 1)).join(), '8', 'a mesh outside the batches hides too');
			occlusion.enabled = false;
			await red();
			equal((await drawn(renderer, balls, 1)).join(), '108');
			walls.dispose();
			balls.dispose();
			occlusion.dispose();
			renderer.dispose();
		});
	});
}
