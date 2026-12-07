/**
 * What `create*` costs the calling thread while the GPU is busy: every frame draws a heavy
 * fragment shader (calibrated to a slow GPU frame), then the next frame times each create call.
 *
 * CREATE|<threaded>|frame|<median frame ms>|passes|<n>
 * CREATE|<threaded>|<call>|<median ms>|<p95 ms>|<max ms>|<total ms>|<calls>
 */
export async function runCreateBench(canvas: any, threaded: boolean, frames = 60) {
	const gl = canvas.getContext('webgl2', { threaded, antialias: false }) as WebGL2RenderingContext;
	if (!gl) {
		console.log(`CREATE|${threaded}|error|no context`);
		return;
	}
	const program = link(
		gl,
		`#version 300 es
		in vec2 p;
		void main() { gl_Position = vec4(p, 0.0, 1.0); }`,
		`#version 300 es
		precision highp float;
		uniform float t;
		out vec4 o;
		void main() {
			vec2 q = gl_FragCoord.xy * 0.01;
			float a = 0.0;
			for (int i = 0; i < 256; i++) {
				a += sin(q.x * float(i) + t) * cos(q.y * float(i) - t);
			}
			o = vec4(fract(a), 0.0, 0.0, 1.0);
		}`,
	);
	const buffer = gl.createBuffer();
	gl.bindBuffer(gl.ARRAY_BUFFER, buffer);
	gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 3, -1, -1, 3]), gl.STATIC_DRAW);
	gl.enableVertexAttribArray(0);
	gl.vertexAttribPointer(0, 2, gl.FLOAT, false, 0, 0);
	gl.useProgram(program);
	const t = gl.getUniformLocation(program, 't');
	gl.viewport(0, 0, gl.drawingBufferWidth, gl.drawingBufferHeight);

	let passes = 1;
	let n = 0;
	const draw = () => {
		gl.uniform1f(t, n++ * 0.01);
		for (let i = 0; i < passes; i++) gl.drawArrays(gl.TRIANGLES, 0, 3);
	};
	const frame = () => new Promise<number>((resolve) => requestAnimationFrame(resolve));

	// Grow the load until a frame takes about 25 ms.
	for (let round = 0; round < 12; round++) {
		const times: number[] = [];
		let last = await frame();
		for (let i = 0; i < 10; i++) {
			draw();
			const now = await frame();
			times.push(now - last);
			last = now;
		}
		if (median(times) >= 25) break;
		passes *= 2;
	}

	const calls: Record<string, () => () => void> = {
		createShader: () => {
			const o = gl.createShader(gl.FRAGMENT_SHADER);
			return () => gl.deleteShader(o);
		},
		createProgram: () => {
			const o = gl.createProgram();
			return () => gl.deleteProgram(o);
		},
		createBuffer: () => {
			const o = gl.createBuffer();
			return () => gl.deleteBuffer(o);
		},
		createTexture: () => {
			const o = gl.createTexture();
			return () => gl.deleteTexture(o);
		},
		createVertexArray: () => {
			const o = gl.createVertexArray();
			return () => gl.deleteVertexArray(o);
		},
		createFramebuffer: () => {
			const o = gl.createFramebuffer();
			return () => gl.deleteFramebuffer(o);
		},
	};
	const samples: Record<string, number[]> = {};
	for (const name in calls) samples[name] = [];
	const intervals: number[] = [];

	let last = await frame();
	for (let f = 0; f < frames; f++) {
		// The previous frame is still on the GPU.
		const release: (() => void)[] = [];
		for (const name in calls) {
			const t0 = performance.now();
			release.push(calls[name]());
			samples[name].push(performance.now() - t0);
		}
		release.forEach((r) => r());
		draw();
		const now = await frame();
		intervals.push(now - last);
		last = now;
	}

	console.log(`CREATE|${threaded}|frame|${median(intervals).toFixed(1)}|passes|${passes}`);
	for (const name in samples) {
		const s = samples[name];
		const total = s.reduce((a, b) => a + b, 0);
		console.log(`CREATE|${threaded}|${name}|${median(s).toFixed(3)}|${percentile(s, 0.95).toFixed(3)}|${Math.max(...s).toFixed(3)}|${total.toFixed(2)}|${s.length}`);
	}
	console.log(`CREATE|${threaded}|done`);
}

function link(gl: WebGL2RenderingContext, vertex: string, fragment: string) {
	const program = gl.createProgram();
	for (const [type, source] of [
		[gl.VERTEX_SHADER, vertex],
		[gl.FRAGMENT_SHADER, fragment],
	] as const) {
		const shader = gl.createShader(type);
		gl.shaderSource(shader, source);
		gl.compileShader(shader);
		gl.attachShader(program, shader);
	}
	gl.bindAttribLocation(program, 0, 'p');
	gl.linkProgram(program);
	if (!gl.getProgramParameter(program, gl.LINK_STATUS)) {
		throw new Error(gl.getProgramInfoLog(program) ?? 'link failed');
	}
	return program;
}

function median(values: number[]) {
	return percentile(values, 0.5);
}

function percentile(values: number[], p: number) {
	const sorted = [...values].sort((a, b) => a - b);
	return sorted[Math.min(sorted.length - 1, Math.floor(sorted.length * p))];
}
