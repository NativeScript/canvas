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
					equal(gpu.batches.length, 1, 'one batch for materials that differ in their values');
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
				Object.assign(meshes[3].material, { roughness: 0.1, metalness: 0.9, emissiveIntensity: 2 }).emissive.set(0x004400);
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

		test('GPUBatch draws what is outside the area of the shadow map', async () => {
			const renderer = await makeRenderer();
			const target = new THREE.RenderTarget(SIZE, SIZE);
			const scene = new THREE.Scene();
			const camera = new THREE.PerspectiveCamera(50, 1, 0.1, 200);
			camera.position.set(0, 0, 40);
			const sun = new THREE.DirectionalLight(0xffffff, 3);
			sun.position.set(0, 0, 30);
			sun.castShadow = true;
			Object.assign(sun.shadow.camera, { left: -4, right: 4, top: 4, bottom: -4, near: 1, far: 60 });
			sun.shadow.camera.updateProjectionMatrix();
			// Nothing else is in the scene, so the shadow map is rendered while the batch is being drawn.
			const batch = new GPUBatch(new THREE.MeshStandardMaterial(), { maxInstances: 2, maxViews: 2 });
			batch.castShadow = batch.receiveShadow = true;
			const box = batch.addGeometry(new THREE.BoxGeometry(6, 6, 6));
			for (const x of [0, 12]) batch.addInstance(box, new THREE.Matrix4().makeTranslation(x, 0, 0));
			scene.add(sun, batch);
			for (let frame = 0; frame < 2; frame++) {
				batch.update(renderer, camera, [sun]);
				renderer.setRenderTarget(target);
				renderer.render(scene, camera);
				const pixels = (await renderer.readRenderTargetPixelsAsync(target, 0, 0, SIZE, SIZE)) as Uint8Array;
				const red = (x: number) => pixels[((SIZE / 2) * SIZE + x) * 4];
				ok(red(SIZE / 2) > 40, `frame ${frame}: the box inside is drawn`);
				ok(red(SIZE / 2 + 41) > 40, `frame ${frame}: the box outside is drawn`);
			}
			batch.dispose();
			renderer.dispose();
		});

		test('materials with their own maps and values share a batch', async () => {
			const renderer = await makeRenderer();
			const target = new THREE.RenderTarget(SIZE, SIZE);
			const pattern = (seed: number, colorSpace: string, pixel: (on: boolean, i: number) => number[]) => {
				const data = new Uint8Array(16 * 16 * 4);
				for (let i = 0; i < 256; i++) data.set(pixel((((i & 15) >> (seed & 3)) ^ (i >> 5)) % 2 === 0, i), i * 4);
				const map = new THREE.DataTexture(data, 16, 16);
				Object.assign(map, { colorSpace, generateMipmaps: true, minFilter: THREE.LinearMipmapLinearFilter, magFilter: THREE.LinearFilter, wrapS: THREE.RepeatWrapping, wrapT: THREE.RepeatWrapping, needsUpdate: true });
				map.repeat.set(2, 1);
				return map;
			};
			const materials = Array.from({ length: 6 }, (_, i) => {
				const orm = pattern(i, THREE.NoColorSpace, (on) => [on ? 255 : 90, on ? 60 + i * 30 : 255, on ? 255 : 0, 255]);
				return new THREE.MeshStandardMaterial({
					color: new THREE.Color().setHSL(i / 6, 0.5, 0.7),
					map: pattern(i, THREE.SRGBColorSpace, (on, at) => (on ? [255, 40 * i, 120, 255] : [30 * i, at, 200, 255])),
					normalMap: pattern(i, THREE.NoColorSpace, (on) => [on ? 90 + i * 20 : 128, 128, 230, 255]),
					normalScale: new THREE.Vector2(i / 4, 1),
					emissiveMap: pattern(i + 1, THREE.SRGBColorSpace, (on) => [on ? 80 : 0, 0, on ? 0 : 20 * i, 255]),
					emissive: 0xffffff,
					emissiveIntensity: i / 5,
					roughnessMap: orm,
					metalnessMap: orm,
					aoMap: orm,
					aoMapIntensity: 1 - i / 8,
					roughness: 0.3 + i / 10,
					metalness: 0.8 - i / 10,
				});
			});
			const shots: Uint8Array[] = [];
			for (const batched of [false, true]) {
				const { scene, camera, sun, root, meshes } = makeWorld();
				meshes.forEach((mesh, i) => (mesh.material = materials[i % 6]));
				const gpu = batched ? new GPUScene(root) : null;
				if (gpu) {
					scene.add(gpu);
					equal(gpu.batches.length, 1, 'one batch');
				}
				gpu?.update(renderer, camera, [sun]);
				renderer.setRenderTarget(target);
				renderer.render(scene, camera);
				shots.push(await renderer.readRenderTargetPixelsAsync(target, 0, 0, SIZE, SIZE));
				gpu?.dispose();
			}
			const differing = shots[0].reduce((sum, value, at) => sum + (Math.abs(value - shots[1][at]) > 4 ? 1 : 0), 0);
			ok(differing < shots[0].length * 0.005, `${differing} of ${shots[0].length} channels differ`);

			let message = '';
			try {
				new GPUBatch([materials[0], new THREE.MeshStandardMaterial()], { maxInstances: 1 });
			} catch (e) {
				message = e.message;
			}
			ok(message.includes("'map'") || message.includes("'normalMap'"), `names what differs: ${message}`);
			renderer.dispose();
		});

		test('code can write the matrices itself', async () => {
			const renderer = await makeRenderer();
			const { camera } = makeWorld();
			camera.position.set(0, 0, 0);
			camera.lookAt(0, 0, -1);
			const batch = new GPUBatch([new THREE.MeshBasicMaterial(), new THREE.MeshBasicMaterial({ color: 0xff0000 })], { maxInstances: 10 });
			const id = batch.addGeometry(new THREE.BoxGeometry());
			for (let i = 0; i < 10; i++) batch.addInstance(id, new THREE.Matrix4().makeTranslation(0, 0, 5), undefined, i % 2);
			batch.update(renderer, camera);
			equal((await drawn(renderer, batch, 1)).join(), '0');
			for (const i of [3, 4, 5]) batch.matrices[i * 16 + 14] = -5;
			batch.matricesChanged(3, 3);
			batch.update(renderer, camera);
			equal((await drawn(renderer, batch, 1)).join(), '3');
			for (let i = 0; i < 10; i++) batch.matrices[i * 16 + 14] = -5;
			batch.matricesChanged();
			batch.update(renderer, camera);
			equal((await drawn(renderer, batch, 1)).join(), '10');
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
