import { DemoSharedBase } from '../utils';
import '@nativescript/canvas-polyfill';
import { xr, XRBoundedReferenceSpace, XRReferenceSpace, XRSession, XRWebGLLayer } from '@nativescript/canvas-webxr';

type RGB = [number, number, number];
type Mode = 'inline' | 'immersive-vr' | 'immersive-ar';

const PALETTES: RGB[][] = [
	[
		[0.12, 0.85, 0.96],
		[0.98, 0.45, 0.14],
		[0.55, 0.95, 0.25],
		[0.24, 0.42, 0.98],
		[0.94, 0.25, 0.72],
		[0.99, 0.82, 0.16],
	],
	[
		[0.96, 0.2, 0.3],
		[0.99, 0.84, 0.18],
		[0.64, 0.32, 0.98],
		[0.14, 0.86, 0.76],
		[1.0, 0.48, 0.34],
		[0.92, 0.95, 1.0],
	],
	[
		[0.1, 0.88, 0.48],
		[0.98, 0.74, 0.12],
		[0.22, 0.72, 1.0],
		[0.96, 0.32, 0.56],
		[0.44, 0.4, 0.98],
		[0.99, 0.56, 0.18],
	],
];

const VERTEX = `
attribute vec3 position;
attribute vec3 color;
uniform mat4 projection;
uniform mat4 view;
uniform mat4 model;
varying vec3 vColor;
void main() {
	gl_Position = projection * view * model * vec4(position, 1.0);
	vColor = color;
}`;

const FRAGMENT = `
precision mediump float;
varying vec3 vColor;
void main() {
	gl_FragColor = vec4(vColor, 1.0);
}`;

interface Mesh {
	positions: WebGLBuffer;
	colors: WebGLBuffer;
	count: number;
	mode: number;
}

function translateRotateScale(x: number, y: number, z: number, pitch: number, yaw: number, scale: number): Float32Array {
	const [cx, sx, cy, sy] = [Math.cos(pitch), Math.sin(pitch), Math.cos(yaw), Math.sin(yaw)];
	return new Float32Array([cy * scale, 0, -sy * scale, 0, sx * sy * scale, cx * scale, sx * cy * scale, 0, cx * sy * scale, -sx * scale, cx * cy * scale, 0, x, y, z, 1]);
}

/** Six faces, two triangles each. */
function cube(palette: RGB[]): { positions: number[]; colors: number[] } {
	const positions: number[] = [];
	const colors: number[] = [];
	for (let face = 0; face < 6; face++) {
		const axis = face >> 1;
		const side = face & 1 ? -0.5 : 0.5;
		const corners = [
			[-0.5, -0.5],
			[0.5, -0.5],
			[0.5, 0.5],
			[-0.5, -0.5],
			[0.5, 0.5],
			[-0.5, 0.5],
		];
		for (const [u, v] of corners) {
			const point = [0, 0, 0];
			point[axis] = side;
			point[(axis + 1) % 3] = u;
			point[(axis + 2) % 3] = v;
			positions.push(...point);
			colors.push(...palette[face]);
		}
	}
	return { positions, colors };
}

function grid(): { positions: number[]; colors: number[] } {
	const positions: number[] = [];
	const colors: number[] = [];
	for (let i = -6; i <= 6; i += 0.5) {
		positions.push(-6, 0, i, 6, 0, i, i, 0, -6, i, 0, 6);
		const color = Number.isInteger(i) ? [0.22, 0.52, 0.78] : [0.12, 0.24, 0.42];
		colors.push(...color, ...color, ...color, ...color);
	}
	return { positions, colors };
}

export class DemoSharedCanvasWebXR extends DemoSharedBase {
	status = 'Starting';
	pose = '';
	event = 'No input yet';

	private _canvas: any;
	private _gl: any;
	private _attributes: { position: number; color: number };
	private _uniforms: { projection: WebGLUniformLocation; view: WebGLUniformLocation; model: WebGLUniformLocation };
	private _cube: Mesh;
	private _grid: Mesh;
	private _ray: Mesh;
	private _bounds: Mesh | null = null;
	private _palette = 0;

	private _session: XRSession | null = null;
	private _space: XRReferenceSpace;
	private _layer: XRWebGLLayer;
	private _mode: Mode = 'inline';
	private _emulated = false;
	private _backendName = '';
	private _controller = 0;
	private _frames = 0;
	private _framesSince = 0;

	canvasLoaded(args: any) {
		this._canvas = args.object;
	}

	canvasLayoutChanged(args: any) {
		const canvas = args.object;
		const ratio = window.devicePixelRatio;
		canvas.width = Math.floor(canvas.clientWidth * ratio);
		canvas.height = Math.floor(canvas.clientHeight * ratio);
		if (!this._gl && canvas.width > 0 && canvas.height > 0) {
			this._canvas = canvas;
			this._setUp();
			this.startInline();
		}
	}

	private _setUp() {
		// The camera of an AR session shows through where nothing is drawn.
		const gl = (this._gl = this._canvas.getContext('webgl2', { alpha: true, antialias: true, xrCompatible: true }));
		const program = gl.createProgram();
		for (const [type, source] of [
			[gl.VERTEX_SHADER, VERTEX],
			[gl.FRAGMENT_SHADER, FRAGMENT],
		] as [number, string][]) {
			const shader = gl.createShader(type);
			gl.shaderSource(shader, source);
			gl.compileShader(shader);
			gl.attachShader(program, shader);
		}
		gl.linkProgram(program);
		if (!gl.getProgramParameter(program, gl.LINK_STATUS)) {
			throw new Error(gl.getProgramInfoLog(program));
		}
		gl.useProgram(program);
		this._attributes = { position: gl.getAttribLocation(program, 'position'), color: gl.getAttribLocation(program, 'color') };
		this._uniforms = {
			projection: gl.getUniformLocation(program, 'projection'),
			view: gl.getUniformLocation(program, 'view'),
			model: gl.getUniformLocation(program, 'model'),
		};
		this._cube = this._mesh(cube(PALETTES[0]), gl.TRIANGLES);
		this._grid = this._mesh(grid(), gl.LINES);
		this._ray = this._mesh({ positions: [0, 0, 0, 0, 0, -3], colors: [0.1, 1, 0.95, 1, 0.95, 0.2] }, gl.LINES);
	}

	private _mesh(data: { positions: number[]; colors: number[] }, mode: number): Mesh {
		const gl = this._gl;
		const buffer = (values: number[]) => {
			const result = gl.createBuffer();
			gl.bindBuffer(gl.ARRAY_BUFFER, result);
			gl.bufferData(gl.ARRAY_BUFFER, new Float32Array(values), gl.STATIC_DRAW);
			return result;
		};
		return { positions: buffer(data.positions), colors: buffer(data.colors), count: data.positions.length / 3, mode };
	}

	startInline() {
		this._start('inline', false);
	}

	/** A stereo headset with a floor, a play area and one controller, none of them real. */
	startEmulated() {
		this._start('immersive-vr', true);
	}

	async startImmersive() {
		xr.__getBackend().setEmulated?.(false);
		if (await xr.isSessionSupported('immersive-ar')) {
			this._start('immersive-ar', false);
		} else if (await xr.isSessionSupported('immersive-vr')) {
			this._start('immersive-vr', false);
		} else {
			this.set('event', 'No headset, and no AR on this device');
		}
	}

	select() {
		if (this._controller) {
			xr.__getBackend().emulatedTriggerSelect?.(this._session.__sessionId, this._controller, false);
		} else {
			this.set('event', 'The emulated headset has the controller this presses');
		}
	}

	async endSession() {
		const session = this._session;
		this._session = null;
		this._controller = 0;
		if (session && !session.__ended) {
			await session.end();
		}
		this.set('status', 'No session');
	}

	unloaded() {
		this.endSession();
	}

	private async _start(mode: Mode, emulated: boolean) {
		await this.endSession();
		try {
			const backend = xr.__getBackend();
			backend.setEmulated?.(emulated);
			const session = await xr.requestSession(mode, { optionalFeatures: ['local', 'local-floor', 'bounded-floor'] });
			const features = session.enabledFeatures;
			const spaceType = (['bounded-floor', 'local-floor', 'local'] as const).find((type) => mode !== 'inline' && features.includes(type)) ?? 'viewer';
			this._space = await session.requestReferenceSpace(spaceType);
			// Without antialiasing the layer can be copied to the canvas with blitFramebuffer.
			this._layer = new XRWebGLLayer(session, this._gl, { antialias: !emulated });
			session.updateRenderState({ baseLayer: this._layer, depthNear: 0.05, depthFar: 100, inlineVerticalFieldOfView: mode === 'inline' ? Math.PI / 3 : undefined });

			const outline = this._space instanceof XRBoundedReferenceSpace ? this._space.boundsGeometry : [];
			this._bounds = outline.length
				? this._mesh(
						{
							positions: outline.flatMap((point, i) => [point.x, 0.02, point.z, outline[(i + 1) % outline.length].x, 0.02, outline[(i + 1) % outline.length].z]),
							colors: outline.flatMap(() => [0.15, 1, 0.55, 0.15, 1, 0.55]),
						},
						this._gl.LINES,
					)
				: null;

			for (const type of ['selectstart', 'select', 'selectend', 'squeeze']) {
				session.addEventListener(type, (event: any) => this._onInput(type, event));
			}
			session.addEventListener('end', () => console.log(`WEBXR_DEMO end ${mode}`));
			if (emulated) {
				this._controller = backend.emulatedAddInputSource?.(session.__sessionId, 'right', 'tracked-pointer', ['generic-trigger-squeeze']) ?? 0;
			}

			this._session = session;
			this._mode = mode;
			this._emulated = emulated;
			this._backendName = backend.runtimeInfo().backend;
			this._frames = 0;
			const onFrame = (time: number, frame: any) => {
				if (this._session === session) {
					session.requestAnimationFrame(onFrame);
					this._draw(time, frame);
				}
			};
			session.requestAnimationFrame(onFrame);
			console.log(`WEBXR_DEMO start ${mode} emulated=${emulated} backend=${this._backendName} space=${spaceType} layer=${this._layer.framebufferWidth}x${this._layer.framebufferHeight}`);
		} catch (err) {
			console.error('WEBXR_DEMO', err);
			this.set('event', `${err}`);
		}
	}

	private _onInput(type: string, event: any) {
		if (type === 'select') {
			this._palette = (this._palette + 1) % PALETTES.length;
			this._cube = this._mesh(cube(PALETTES[this._palette]), this._gl.TRIANGLES);
		}
		const source = event.inputSource;
		this.set('event', `${type}: ${source.handedness} ${source.targetRayMode}`);
		console.log(`WEBXR_DEMO ${type} ${source.handedness} ${source.targetRayMode}`);
	}

	private _draw(time: number, frame: any) {
		const gl = this._gl;
		const layer = this._layer;
		const pose = frame.getViewerPose(this._space);
		if (!pose) {
			return;
		}
		gl.bindFramebuffer(gl.FRAMEBUFFER, layer.framebuffer);
		gl.enable(gl.DEPTH_TEST);
		if (this._mode === 'immersive-ar') {
			gl.clearColor(0, 0, 0, 0);
		} else {
			gl.clearColor(0.05, 0.08, 0.17, 1);
		}
		gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
		for (const view of pose.views) {
			const viewport = layer.getViewport(view);
			gl.viewport(viewport.x, viewport.y, viewport.width, viewport.height);
			gl.uniformMatrix4fv(this._uniforms.projection, false, view.projectionMatrix);
			gl.uniformMatrix4fv(this._uniforms.view, false, view.transform.inverse.matrix);
			this._drawScene(time / 1000, frame);
		}
		if (this._emulated) {
			this._mirror();
		}
		this._report(time, pose);
	}

	private _drawScene(seconds: number, frame: any) {
		const floor = this._mode === 'inline' ? -1.2 : 0;
		if (this._mode === 'immersive-ar') {
			this._drawMesh(this._cube, translateRotateScale(0, 0, -1, seconds * 0.6, seconds, 0.2));
		} else {
			this._drawMesh(this._grid, translateRotateScale(0, floor, 0, 0, 0, 1));
			this._drawMesh(this._cube, translateRotateScale(0, floor + 1.4, -2.2, seconds * 0.6, seconds, 0.6));
		}
		if (this._bounds) {
			this._drawMesh(this._bounds, translateRotateScale(0, 0, 0, 0, 0, 1));
		}
		for (const source of this._session.inputSources) {
			const ray = frame.getPose(source.targetRaySpace, this._space);
			if (ray) {
				this._drawMesh(this._ray, ray.transform.matrix);
			}
		}
	}

	private _drawMesh(mesh: Mesh, model: Float32Array) {
		const gl = this._gl;
		for (const [buffer, location] of [
			[mesh.positions, this._attributes.position],
			[mesh.colors, this._attributes.color],
		] as [WebGLBuffer, number][]) {
			gl.bindBuffer(gl.ARRAY_BUFFER, buffer);
			gl.enableVertexAttribArray(location);
			gl.vertexAttribPointer(location, 3, gl.FLOAT, false, 0, 0);
		}
		gl.uniformMatrix4fv(this._uniforms.model, false, model);
		gl.drawArrays(mesh.mode, 0, mesh.count);
	}

	/** An immersive layer is only seen in the headset, so show what the emulated one gets. */
	private _mirror() {
		const gl = this._gl;
		const { framebuffer, framebufferWidth, framebufferHeight } = this._layer;
		const width = gl.drawingBufferWidth;
		const height = Math.floor((width * framebufferHeight) / framebufferWidth);
		const y = Math.floor((gl.drawingBufferHeight - height) / 2);
		gl.bindFramebuffer(gl.DRAW_FRAMEBUFFER, null);
		gl.clearColor(0, 0, 0, 1);
		gl.clear(gl.COLOR_BUFFER_BIT);
		gl.bindFramebuffer(gl.READ_FRAMEBUFFER, framebuffer);
		gl.blitFramebuffer(0, 0, framebufferWidth, framebufferHeight, 0, y, width, y + height, gl.COLOR_BUFFER_BIT, gl.LINEAR);
	}

	private _report(time: number, pose: any) {
		if (this._frames++ % 60 !== 0) {
			return;
		}
		const fps = this._frames > 1 ? Math.round(60000 / (time - this._framesSince)) : 0;
		this._framesSince = time;
		const { position, orientation } = pose.transform;
		const list = (...values: number[]) => values.map((value) => value.toFixed(2)).join(', ');
		this.set('status', `${this._mode}${this._emulated ? ' (emulated)' : ''}, ${this._backendName}, ${pose.views.length} view(s), ${fps} fps`);
		this.set('pose', `position ${list(position.x, position.y, position.z)}  orientation ${list(orientation.x, orientation.y, orientation.z, orientation.w)}`);
		console.log(`WEBXR_DEMO frame ${this._frames} ${this.status} ${this.pose} glError=${this._gl.getError()}`);
	}
}
