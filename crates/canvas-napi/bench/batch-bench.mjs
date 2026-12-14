// ns per call of the hot WebGL 2 calls made directly and recorded by batch.cjs (run once per
// batch of `ITERS` calls, the run included).
//
//   node --expose-gc bench/batch-bench.mjs
import { createRequire } from 'node:module';

const require = createRequire(import.meta.url);
const { batched } = require('./batch.cjs');
const { CanvasModule } = await import('../__test__/addon.mjs');

const ITERS = 20_000;
const REPS = 15;

const raw = CanvasModule.createWebGL2Context({ version: 2 }, 64, 64);
const shader = (type, source) => {
	const s = raw.createShader(type);
	raw.shaderSource(s, source);
	raw.compileShader(s);
	return s;
};
const program = raw.createProgram();
raw.attachShader(program, shader(0x8b31, '#version 300 es\nin vec2 p; uniform mat4 m; uniform mat3 n; void main() { gl_Position = m * vec4(n * vec3(p, 1.0), 1.0); }'));
raw.attachShader(program, shader(0x8b30, '#version 300 es\nprecision mediump float; uniform vec4 c; uniform float k; out vec4 o; void main() { o = c * k; }'));
raw.linkProgram(program);
raw.useProgram(program);
const m4 = raw.getUniformLocation(program, 'm');
const m3 = raw.getUniformLocation(program, 'n');
const c = raw.getUniformLocation(program, 'c');
const k = raw.getUniformLocation(program, 'k');
const vaos = [raw.createVertexArray(), raw.createVertexArray()];
for (const vao of vaos) {
	raw.bindVertexArray(vao);
	raw.bindBuffer(0x8892, raw.createBuffer());
	raw.bufferData(0x8892, new Float32Array([-1, -1, 1, -1, -1, 1]), 0x88e4);
	raw.enableVertexAttribArray(0);
	raw.vertexAttribPointer(0, 2, 0x1406, false, 0, 0);
	raw.bindBuffer(0x8893, raw.createBuffer());
	raw.bufferData(0x8893, new Uint16Array([0, 1, 2]), 0x88e4);
}
const gl = batched(raw);
const mat4 = new Float32Array(16).fill(0.5);
const mat3 = new Float32Array(9).fill(0.5);

const scenarios = {
	uniformMatrix4fv: (g, n) => {
		for (let i = 0; i < n; i++) g.uniformMatrix4fv(m4, false, mat4);
	},
	uniformMatrix3fv: (g, n) => {
		for (let i = 0; i < n; i++) g.uniformMatrix3fv(m3, false, mat3);
	},
	uniform4f: (g, n) => {
		for (let i = 0; i < n; i++) g.uniform4f(c, 1, 0.5, 0.25, 1);
	},
	uniform1f: (g, n) => {
		for (let i = 0; i < n; i++) g.uniform1f(k, i & 1);
	},
	bindVertexArray: (g, n) => {
		for (let i = 0; i < n; i++) g.bindVertexArray(vaos[i & 1]);
	},
	useProgram: (g, n) => {
		for (let i = 0; i < n; i++) g.useProgram(program);
	},
	enableDisable: (g, n) => {
		for (let i = 0; i < n; i++) {
			if (i & 1) g.enable(0x0b71);
			else g.disable(0x0b71);
		}
	},
	drawElements: (g, n) => {
		for (let i = 0; i < n; i++) g.drawElements(0x0004, 3, 0x1403, 0);
	},
	// What three.js does per mesh: matrices, a colour, the VAO, the draw.
	mesh: (g, n) => {
		for (let i = 0; i < n; i++) {
			g.uniformMatrix4fv(m4, false, mat4);
			g.uniformMatrix3fv(m3, false, mat3);
			g.uniform4f(c, 1, 0.5, 0.25, 1);
			g.bindVertexArray(vaos[i & 1]);
			g.drawElements(0x0004, 3, 0x1403, 0);
		}
	},
};

function measure(target, fn, flush) {
	const run = (n) => {
		fn(target, n);
		flush();
		raw.getError();
	};
	run(2000);
	run(2000);
	globalThis.gc?.();
	const samples = [];
	for (let r = 0; r < REPS; r++) {
		const start = process.hrtime.bigint();
		run(ITERS);
		samples.push(Number(process.hrtime.bigint() - start) / ITERS);
	}
	samples.sort((a, b) => a - b);
	return samples[REPS >> 1];
}

console.log(`${'call'.padEnd(18)} ${'direct'.padStart(9)} ${'batched'.padStart(9)}  (ns per call, median of ${REPS})`);
for (const [name, fn] of Object.entries(scenarios)) {
	const direct = measure(raw, fn, () => {});
	const batch = measure(gl, fn, gl.__flush);
	console.log(`${name.padEnd(18)} ${direct.toFixed(1).padStart(9)} ${batch.toFixed(1).padStart(9)}`);
}
const errors = raw.getError();
if (errors) console.log(`GL error 0x${errors.toString(16)}`);
