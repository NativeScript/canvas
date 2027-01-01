// PixiJS gets the canvas and the rest of what it expects of a browser from it.
import '@nativescript/canvas-pixi';
import { GPUBatchPipe } from '@nativescript/canvas-pixi/gpu-batch';
import * as P3 from '@pixi/3d';
import { Container, RenderTexture, WebGPURenderer } from 'pixi.js';
import { suite, test, ok, equal } from './harness';

const SIZE = 128;

async function makeRenderer() {
	const canvas = new (globalThis as any).OffscreenCanvas(SIZE, SIZE);
	canvas.style ??= {};
	const renderer = new WebGPURenderer();
	await renderer.init({ canvas, width: SIZE, height: SIZE, antialias: false });
	return renderer;
}

function makeView(renderer: WebGPURenderer, batch?: GPUBatchPipe) {
	const view = new P3.View3D({ width: SIZE, height: SIZE, pipes: batch ? [batch] : [], background: 0x223344, environment: { skyColor: 0xffffff, groundColor: 0x444444, intensity: 0.3 } });
	view.camera.fov = 50;
	view.camera.far = 200;
	const stage = new Container();
	stage.addChild(view);
	const texture = RenderTexture.create({ width: SIZE, height: SIZE });
	return {
		view,
		async shot() {
			renderer.render({ container: stage, target: texture });
			return pixels(renderer, texture);
		},
		dispose() {
			stage.destroy({ children: true });
			texture.destroy(true);
			batch?.destroy();
		},
	};
}

async function read(renderer: WebGPURenderer, size: number, copy: (encoder: GPUCommandEncoder, buffer: GPUBuffer) => void) {
	const { device } = renderer.gpu;
	const buffer = device.createBuffer({ size, usage: GPUBufferUsage.COPY_DST | GPUBufferUsage.MAP_READ });
	const encoder = device.createCommandEncoder();
	copy(encoder, buffer);
	device.queue.submit([encoder.finish()]);
	await buffer.mapAsync(GPUMapMode.READ);
	const bytes = buffer.getMappedRange().slice(0);
	buffer.destroy();
	return bytes;
}

async function pixels(renderer: WebGPURenderer, texture: RenderTexture) {
	return new Uint8Array(await read(renderer, SIZE * SIZE * 4, (encoder, buffer) => encoder.copyTextureToBuffer({ texture: renderer.texture.getGpuSource(texture.source) }, { buffer, bytesPerRow: SIZE * 4 }, [SIZE, SIZE])));
}

/** How many objects each of the draws of the camera has, in the order of the materials. */
async function drawn(renderer: WebGPURenderer, batch: GPUBatchPipe) {
	const view = [...(batch as any)._views.values()].find((view) => view.layout === (batch as any)._layouts.get(P3.RenderPassBit.OPAQUE));
	const args = new Uint32Array(await read(renderer, view.draws.size, (encoder, buffer) => encoder.copyBufferToBuffer(view.draws, 0, buffer, 0, view.draws.size)));
	return Array.from({ length: args.length / 5 }, (_, draw) => args[draw * 5 + 1]).join();
}

const move = (x: number, y: number, z: number) => new P3.Matrix4().makeTranslation(x, y, z).elements;
const matrixOf = (mesh: P3.Mesh3D) => new P3.Matrix4().compose(mesh.position, new P3.Quaternion().setFromEuler(mesh.rotation), mesh.scale).elements;
const different = (a: Uint8Array, b: Uint8Array) => a.reduce((sum, value, i) => sum + (Math.abs(value - b[i]) > 4 ? 1 : 0), 0);

export function registerPixiGPUBatchSpec() {
	suite('pixi.gpubatch', () => {
		test('draws what meshes do, with their shadows, and follows changes', async () => {
			const renderer = await makeRenderer();
			const shots: Uint8Array[][] = [];
			for (const batched of [false, true]) {
				const shapes = [new P3.CubeGeometry({ width: 1.6, height: 1.6, depth: 1.6 }), new P3.SphereGeometry({ radius: 1, widthSegments: 16, heightSegments: 12 })];
				// Meshes with dynamic geometries are drawn without a base vertex, which the iOS simulator doesn't have.
				const geometries = batched ? shapes : shapes.map((shape) => new P3.Geometry3D({ attributes: shape.attributes, indices: shape.indices, bounds3D: shape.bounds3D, dynamic: true }));
				const materials = [0xff4422, 0x22ff66, 0x3366ff].map((baseColor, i) => new P3.Material3D({ baseColor, roughness: 0.3 + i / 4, metallic: i / 3 }));
				const batch = batched ? new GPUBatchPipe({ maxInstances: 24 }) : undefined;
				const ids = batch && geometries.map((geometry) => batch.addGeometry(geometry));
				const { view, shot, dispose } = makeView(renderer, batch);
				view.camera.position.set(0, 8, 20);
				view.camera.lookAt({ x: 0, y: 0, z: 0 });
				const sun = new P3.DirectionalLight({ intensity: 3, castShadow: true });
				sun.position.set(10, 20, 5);
				view.root.addChild(sun);
				sun.lookAt({ x: 0, y: 0, z: 0 });
				sun.shadow.bounds = new P3.Box(new P3.Vector3(-12, -3, -12), new P3.Vector3(12, 6, 12));
				const meshes = Array.from({ length: 24 }, (_, i) => {
					const mesh = new P3.Mesh3D({ geometry: geometries[i % 2], material: materials[i % 3], castShadow: true, receiveShadow: true });
					mesh.position.set((i % 6) * 3 - 7.5, 1, ((i / 6) | 0) * 4 - 6);
					mesh.rotation.set(i, i * 2, 0);
					mesh.scale.set(1, 1 + (i % 4) / 4, 1);
					if (batch) batch.addInstance(ids![i % 2], materials[i % 3], matrixOf(mesh));
					else view.root.addChild(mesh);
					return mesh;
				});
				const taken = [await shot()];
				meshes[0].position.y = 4;
				meshes[1].visible = false;
				meshes[2].material = materials[0];
				if (batch) {
					batch.setMatrixAt(0, matrixOf(meshes[0]));
					batch.setVisibleAt(1, false);
					batch.setMaterialAt(2, materials[0]);
				}
				materials[1].baseColor = 0xffffff;
				view.fog = { color: 0x8899aa, near: 15, far: 40 } as any;
				taken.push(await shot());
				shots.push(taken);
				dispose();
			}
			for (const i of [0, 1]) {
				const differing = different(shots[0][i], shots[1][i]);
				ok(differing < SIZE * SIZE * 4 * 0.005, `shot ${i}: ${differing} channels differ`);
			}
			ok(different(shots[1][0], shots[1][1]) > 1000, 'the changes show');
			renderer.destroy();
		});

		test('culls, hides and picks levels on the GPU', async () => {
			const renderer = await makeRenderer();
			const batch = new GPUBatchPipe({ maxInstances: 400 });
			const ball = batch.addGeometry([{ geometry: new P3.SphereGeometry({ radius: 0.5, widthSegments: 16, heightSegments: 12 }) }, { geometry: new P3.SphereGeometry({ radius: 0.5, widthSegments: 5, heightSegments: 4 }), distance: 20 }], 100);
			const material = new P3.FlatMaterial({ baseColor: 0xffffff });
			const at = (z: number) => batch.addInstance(ball, material, move(0, 0, z));
			for (let i = 0; i < 100; i++) at(-5); // near
			for (let i = 0; i < 90; i++) at(-50); // far
			for (let i = 0; i < 80; i++) at(5); // behind
			for (let i = 0; i < 30; i++) at(-150); // past maxDistance
			const { view, shot, dispose } = makeView(renderer, batch);
			await shot();
			equal(await drawn(renderer, batch), '100,90');

			batch.setVisibleAt(0, false);
			batch.setMatrixAt(1, move(0, 0, -30));
			await shot();
			equal(await drawn(renderer, batch), '98,91');

			for (let i = 100; i < 190; i++) batch.matrices[i * 16 + 14] = -3;
			batch.matricesChanged(100, 90);
			await shot();
			equal(await drawn(renderer, batch), '188,1', 'code can write the matrices itself');

			at(-6);
			await shot();
			equal(await drawn(renderer, batch), '189,1', 'an object added later is drawn');

			view.camera.lookAt({ x: 0, y: 0, z: 1 });
			await shot();
			equal(await drawn(renderer, batch), '80,0');
			dispose();
			renderer.destroy();
		});

		test('objects have colors, and a texture can be replaced', async () => {
			const renderer = await makeRenderer();
			const batch = new GPUBatchPipe({ maxInstances: 2, castShadow: false });
			const box = batch.addGeometry(new P3.CubeGeometry({ width: 4, height: 4, depth: 1 }));
			const solid = (color: number[]) => {
				const texture = RenderTexture.create({ width: 4, height: 4 });
				renderer.render({ container: new Container(), target: texture, clearColor: color as any });
				return texture;
			};
			const material = new P3.FlatMaterial({ baseColorTexture: solid([1, 1, 1, 1]) });
			for (const x of [-3, 3]) batch.addInstance(box, material, move(x, 0, -10));
			batch.setColorAt(0, 1, 0, 0);
			batch.setColorAt(1, 0, 1, 0);
			const { view, shot, dispose } = makeView(renderer, batch);
			const at = (shot: Uint8Array, x: number) => [0, 1, 2].map((i) => (shot[((SIZE / 2) * SIZE + x) * 4 + i] > 128 ? 1 : 0)).join('');
			const first = await shot();
			ok(at(first, 40) !== at(first, 88), 'the colors differ');
			equal(different(first, await shot()), 0, 'the recorded draws show the same');
			view.unload();
			equal(different(first, await shot()), 0, 'and so they do after the view was unloaded');
			material.textures.baseColor = solid([0, 0, 0, 1]);
			const second = await shot();
			equal(at(second, 40) + at(second, 88), '000000', 'the new texture shows');
			dispose();
			renderer.destroy();
		});

		test('leaves out what is behind other objects, without a frame of delay', async () => {
			const renderer = await makeRenderer();
			const batch = new GPUBatchPipe({ maxInstances: 200, castShadow: false, occlusion: true });
			const wall = batch.addInstance(batch.addGeometry(new P3.CubeGeometry({ width: 8, height: 8, depth: 0.5 })), new P3.FlatMaterial({ baseColor: 0x000000 }), move(0, 0, -10));
			const ball = batch.addGeometry(new P3.SphereGeometry({ radius: 0.5, widthSegments: 16, heightSegments: 12 }));
			const white = new P3.FlatMaterial({ baseColor: 0xffffff });
			for (let i = 0; i < 100; i++) batch.addInstance(ball, white, move((i % 10) * 0.6 - 2.7, ((i / 10) | 0) * 0.6 - 2.7, -20));
			for (let i = 0; i < 5; i++) batch.addInstance(ball, white, move(i - 2, 0, -5)); // in front
			for (let i = 0; i < 3; i++) batch.addInstance(ball, white, move(7.5, i * 2, -20)); // beside it
			const { shot, dispose } = makeView(renderer, batch);
			const before = await shot();
			equal(await drawn(renderer, batch), '1,108', 'nothing is known in the first frame');
			equal(different(before, await shot()), 0, 'the picture is the same');
			equal(await drawn(renderer, batch), '1,8');

			batch.setMatrixAt(wall, move(40, 0, -10));
			const moved = await shot();
			equal(await drawn(renderer, batch), '0,108');
			batch.occlusion = false;
			equal(different(moved, await shot()), 0, 'what the wall hid shows in the frame it moves');
			batch.setMatrixAt(wall, move(0, 0, -10));
			await shot();
			await shot();
			equal(await drawn(renderer, batch), '1,108', 'it can be turned off');
			dispose();
			renderer.destroy();
		});

		test('says what it can not draw', () => {
			const batch = new GPUBatchPipe({ maxInstances: 1 });
			const box = batch.addGeometry(new P3.CubeGeometry());
			const message = (run: () => void) => {
				try {
					run();
				} catch (e) {
					return e.message as string;
				}
				return '';
			};
			ok(message(() => batch.addInstance(box, new P3.Material3D({ alphaMode: 'blend' }))).includes('blended'));
			batch.addInstance(box, new P3.Material3D());
			ok(message(() => batch.addInstance(box, new P3.Material3D())).includes('maxInstances'));
			ok(message(() => batch.addInstance(7, new P3.Material3D())).includes('geometry 7'));
		});
	});
}
