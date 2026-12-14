// WebGL contexts on several JS threads at once (worker_threads). On Windows they share one ANGLE
// display, whose D3D11 device context is not thread safe.
import assert from 'node:assert/strict';
import test from 'node:test';
import url from 'node:url';
import { Worker, isMainThread, parentPort, workerData } from 'node:worker_threads';

const SIZE = 16;
const ITERATIONS = 300;
const WORKERS = 3;

/** Draws a full-canvas triangle in a different colour each iteration and reads it back. */
async function work(id) {
	const { CanvasModule } = await import('./addon.mjs');
	const gl = CanvasModule.createWebGL2Context({ version: 2 }, SIZE, SIZE);
	if (!gl) throw new Error(`thread ${id}: no WebGL 2 context`);
	const shader = (type, source) => {
		const s = gl.createShader(type);
		gl.shaderSource(s, source);
		gl.compileShader(s);
		return s;
	};
	const program = gl.createProgram();
	gl.attachShader(program, shader(0x8b31, '#version 300 es\nin vec2 p; void main() { gl_Position = vec4(p, 0.0, 1.0); }'));
	// Each thread compiles its own shader, so compiles overlap draws.
	gl.attachShader(program, shader(0x8b30, `#version 300 es\nprecision mediump float; uniform vec4 c; out vec4 o; void main() { o = c; } // ${id}`));
	gl.linkProgram(program);
	if (!gl.getProgramParameter(program, 0x8b82)) throw new Error(`thread ${id}: link failed: ${gl.getProgramInfoLog(program)}`);
	gl.useProgram(program);
	const colour = gl.getUniformLocation(program, 'c');
	gl.bindVertexArray(gl.createVertexArray());
	gl.bindBuffer(0x8892, gl.createBuffer());
	gl.bufferData(0x8892, new Float32Array([-1, -1, 3, -1, -1, 3]), 0x88e4);
	gl.enableVertexAttribArray(0);
	gl.vertexAttribPointer(0, 2, 0x1406, false, 0, 0);

	const px = new Uint8Array(4);
	for (let i = 0; i < ITERATIONS; i++) {
		const r = (i * 7 + id * 50) % 256;
		const g = (i * 13 + id * 90) % 256;
		gl.uniform4f(colour, r / 255, g / 255, 1, 1);
		gl.drawArrays(0x0004, 0, 3);
		if (i % 10 === 0) {
			gl.readPixels(SIZE / 2, SIZE / 2, 1, 1, 0x1908, 0x1401, px);
			if (Math.abs(px[0] - r) > 1 || Math.abs(px[1] - g) > 1 || px[2] !== 255) {
				throw new Error(`thread ${id} iteration ${i}: drew [${r}, ${g}, 255], read [${px}]`);
			}
		}
	}
	const error = gl.getError();
	if (error) throw new Error(`thread ${id}: GL error 0x${error.toString(16)}`);
	return ITERATIONS;
}

if (!isMainThread) {
	await new Promise((resolve) => parentPort.once('message', resolve));
	parentPort.postMessage(await work(workerData.id));
} else {
	test('WebGL contexts on the main thread and in workers draw and read back at the same time', async () => {
		const workers = Array.from({ length: WORKERS }, (_, i) => new Worker(url.fileURLToPath(import.meta.url), { workerData: { id: i + 1 } }));
		const done = workers.map(
			(worker) =>
				new Promise((resolve, reject) => {
					worker.once('message', resolve);
					worker.once('error', reject);
					worker.once('exit', (code) => code !== 0 && reject(new Error(`worker exited with ${code}`)));
				}),
		);
		workers.forEach((worker) => worker.postMessage('go'));
		const counts = await Promise.all([work(0), ...done]);
		assert.deepEqual(counts, Array(WORKERS + 1).fill(ITERATIONS));
		await Promise.all(workers.map((worker) => worker.terminate()));
	});
}
