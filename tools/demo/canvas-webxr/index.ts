import { DemoSharedBase } from '../utils';
import '@nativescript/canvas-polyfill';
import { Screen } from '@nativescript/core';
import { installWebXRGlobals, xr, XRBoundedReferenceSpace, XRReferenceSpace, XRSession, XRView, XRWebGLLayer } from '@nativescript/canvas-webxr';

declare const org: any;

interface Palette {
	name: string;
	faces: [number, number, number][];
}

const PALETTES: Palette[] = [
	{
		name: 'Cyber Cyan/Amber',
		faces: [
			[0.12, 0.85, 0.96], // Front: Cyan
			[0.98, 0.45, 0.14], // Back: Orange
			[0.55, 0.95, 0.25], // Top: Lime
			[0.24, 0.42, 0.98], // Bottom: Royal Blue
			[0.94, 0.25, 0.72], // Right: Magenta
			[0.99, 0.82, 0.16], // Left: Gold
		],
	},
	{
		name: 'Crimson/Violet',
		faces: [
			[0.96, 0.2, 0.3], // Front: Crimson
			[0.99, 0.84, 0.18], // Back: Electric Yellow
			[0.64, 0.32, 0.98], // Top: Violet
			[0.14, 0.86, 0.76], // Bottom: Teal
			[1.0, 0.48, 0.34], // Right: Coral
			[0.92, 0.95, 1.0], // Left: Ice White
		],
	},
	{
		name: 'Emerald/Gold',
		faces: [
			[0.1, 0.88, 0.48], // Front: Emerald
			[0.98, 0.74, 0.12], // Back: Amber Gold
			[0.22, 0.72, 1.0], // Top: Sky Blue
			[0.96, 0.32, 0.56], // Bottom: Rose
			[0.44, 0.4, 0.98], // Right: Indigo
			[0.99, 0.56, 0.18], // Left: Tangerine
		],
	},
];

interface GLResources {
	litProgram: WebGLProgram;
	litPosLoc: number;
	litNormalLoc: number;
	litColorLoc: number;
	litProjLoc: WebGLUniformLocation | null;
	litViewLoc: WebGLUniformLocation | null;
	litModelLoc: WebGLUniformLocation | null;
	litLightDirLoc: WebGLUniformLocation | null;

	lineProgram: WebGLProgram;
	linePosLoc: number;
	lineColorLoc: number;
	lineProjLoc: WebGLUniformLocation | null;
	lineViewLoc: WebGLUniformLocation | null;
	lineModelLoc: WebGLUniformLocation | null;

	cubePosBuf: WebGLBuffer | null;
	cubeNormBuf: WebGLBuffer | null;
	cubeColorBuf: WebGLBuffer | null;
	cubeIdxBuf: WebGLBuffer | null;
	cubeIndexCount: number;

	gridBuf: WebGLBuffer | null;
	gridColorBuf: WebGLBuffer | null;
	gridVertexCount: number;

	ringBuf: WebGLBuffer | null;
	ringColorBuf: WebGLBuffer | null;
	ringVertexCount: number;

	boundsBuf: WebGLBuffer | null;
	boundsColorBuf: WebGLBuffer | null;
	boundsVertexCount: number;

	rayBuf: WebGLBuffer | null;
	rayColorBuf: WebGLBuffer | null;
	rayVertexCount: number;

	pillarBuf: WebGLBuffer | null;
	pillarColorBuf: WebGLBuffer | null;
	pillarVertexCount: number;
}

function mat4Identity(): Float32Array {
	const m = new Float32Array(16);
	m[0] = 1;
	m[5] = 1;
	m[10] = 1;
	m[15] = 1;
	return m;
}

function mat4Multiply(a: Float32Array, b: Float32Array): Float32Array {
	const out = new Float32Array(16);
	for (let col = 0; col < 4; col++) {
		const b0 = b[col * 4];
		const b1 = b[col * 4 + 1];
		const b2 = b[col * 4 + 2];
		const b3 = b[col * 4 + 3];
		out[col * 4] = a[0] * b0 + a[4] * b1 + a[8] * b2 + a[12] * b3;
		out[col * 4 + 1] = a[1] * b0 + a[5] * b1 + a[9] * b2 + a[13] * b3;
		out[col * 4 + 2] = a[2] * b0 + a[6] * b1 + a[10] * b2 + a[14] * b3;
		out[col * 4 + 3] = a[3] * b0 + a[7] * b1 + a[11] * b2 + a[15] * b3;
	}
	return out;
}

function mat4TRS(tx: number, ty: number, tz: number, rx: number, ry: number, rz: number, scale: number): Float32Array {
	const cx = Math.cos(rx),
		sx = Math.sin(rx);
	const cy = Math.cos(ry),
		sy = Math.sin(ry);
	const cz = Math.cos(rz),
		sz = Math.sin(rz);

	// Rz * Ry * Rx * Scale
	const r00 = cy * cz * scale;
	const r01 = (cz * sx * sy - cx * sz) * scale;
	const r02 = (cx * cz * sy + sx * sz) * scale;

	const r10 = cy * sz * scale;
	const r11 = (cx * cz + sx * sy * sz) * scale;
	const r12 = (cx * sy * sz - cz * sx) * scale;

	const r20 = -sy * scale;
	const r21 = cy * sx * scale;
	const r22 = cx * cy * scale;

	const m = new Float32Array(16);
	m[0] = r00;
	m[1] = r10;
	m[2] = r20;
	m[3] = 0;
	m[4] = r01;
	m[5] = r11;
	m[6] = r21;
	m[7] = 0;
	m[8] = r02;
	m[9] = r12;
	m[10] = r22;
	m[11] = 0;
	m[12] = tx;
	m[13] = ty;
	m[14] = tz;
	m[15] = 1;
	return m;
}

function compileShader(gl: any, type: number, source: string): WebGLShader {
	const shader = gl.createShader(type);
	gl.shaderSource(shader, source);
	gl.compileShader(shader);
	if (!gl.getShaderParameter(shader, gl.COMPILE_STATUS)) {
		const info = gl.getShaderInfoLog(shader);
		gl.deleteShader(shader);
		throw new Error(`WebGL shader compile failed: ${info}`);
	}
	return shader;
}

function linkProgram(gl: any, vsSrc: string, fsSrc: string): WebGLProgram {
	const vs = compileShader(gl, gl.VERTEX_SHADER, vsSrc);
	const fs = compileShader(gl, gl.FRAGMENT_SHADER, fsSrc);
	const program = gl.createProgram();
	gl.attachShader(program, vs);
	gl.attachShader(program, fs);
	gl.linkProgram(program);
	if (!gl.getProgramParameter(program, gl.LINK_STATUS)) {
		const info = gl.getProgramInfoLog(program);
		gl.deleteProgram(program);
		throw new Error(`WebGL program link failed: ${info}`);
	}
	gl.deleteShader(vs);
	gl.deleteShader(fs);
	return program;
}

function buildCubeColors(palette: Palette): Float32Array {
	const out: number[] = [];
	for (let f = 0; f < 6; f++) {
		const [r, g, b] = palette.faces[f];
		for (let v = 0; v < 4; v++) {
			out.push(r, g, b);
		}
	}
	return new Float32Array(out);
}

export class DemoSharedCanvasWebXR extends DemoSharedBase {
	private _canvas: any = null;
	private _gl: any = null;
	private _glLabel = 'WebGL';
	private _res: GLResources | null = null;
	private _initialized = false;
	private _disposed = false;

	private _session: XRSession | null = null;
	private _refSpace: XRReferenceSpace | null = null;
	private _layer: XRWebGLLayer | null = null;
	private _rafHandle = 0;
	private _sessionToken = 0;
	private _activeMode: 'idle' | 'inline' | 'immersive-vr' = 'idle';
	private _controllerSourceId = 0;

	private _frameCount = 0;
	private _fpsWindowCount = 0;
	private _fpsWindowStart = 0;
	private _currentFps = 0;
	private _lastHudUpdate = 0;
	private _startTime = 0;

	private _paletteIndex = 0;
	private _selectCount = 0;
	private _eventHistory: string[] = [];
	private _boundsPointCount = 0;
	private _opaqueFboValidated = false;
	private _lastStereoLogFrame = -1;

	// Bound UI properties
	nativeStatus = 'Native JNI: Checking...';
	nativeBadgeColor = '#334155';
	backendLine = 'Backend: initializing...';
	sessionLine = 'Mode: idle | Views: 0 | 0 FPS | Frame #0';
	poseLine = 'Pose: waiting for XRFrame...';
	eventLine = 'Events: tap Trigger Select in Stereo VR';
	eventBadgeColor = '#1e293b';
	stereoHint = 'INLINE XR VIEWPORT (viewer reference space)';
	stereoHintBg = '#0f2942';

	constructor() {
		super();
		installWebXRGlobals();
		this._refreshNativeStatus();
	}

	private _isAndroidNativeLoaded(): boolean | null {
		try {
			const mgr = org?.nativescript?.canvas?.webxr?.NSCWebXRManager?.getInstance?.();
			if (mgr && typeof mgr.isNativeLoaded === 'function') {
				return Boolean(mgr.isNativeLoaded());
			}
		} catch {
			// non-Android or unavailable
		}
		return null;
	}

	private _refreshNativeStatus(): void {
		const backend = xr.__getBackend();
		const info = backend.runtimeInfo();
		const androidLoaded = this._isAndroidNativeLoaded();
		const isNative = androidLoaded !== null ? androidLoaded : info.backend !== 'inline-ts' && info.backend !== 'android-java-inline';

		this.set('nativeStatus', isNative ? 'Native JNI: LOADED' : 'Native JNI: FALLBACK');
		this.set('nativeBadgeColor', isNative ? '#059669' : '#dc2626');
		this.set('backendLine', `Backend: ${info.backend} | Emulated: ${info.emulated ? 'ON' : 'OFF'} | ${this._glLabel}`);
		console.log(`WEBXR_DEMO|runtime nativeLoaded=${isNative} backend=${info.backend} emulated=${info.emulated} openxr=${info.openxrAvailable}`);
	}

	canvasLoaded(args: any): void {
		this._canvas = args.object;
		this._tryInitCanvas();
	}

	canvasLayoutChanged(args: any): void {
		this._canvas = args.object;
		const size = this._syncCanvasPixelSize();
		if (!this._initialized) {
			this._tryInitCanvas();
			return;
		}
		if (this._activeMode === 'inline' && this._session && !this._session.__ended && this._gl && this._layer && size.width > 0 && size.height > 0 && (this._layer.framebufferWidth !== size.width || this._layer.framebufferHeight !== size.height)) {
			const updatedLayer = new XRWebGLLayer(this._session, this._gl);
			this._layer = updatedLayer;
			this._session.updateRenderState({
				baseLayer: updatedLayer,
				depthNear: 0.1,
				depthFar: 100.0,
				inlineVerticalFieldOfView: Math.PI / 3,
			});
			const attrs = this._gl.getContextAttributes?.();
			this.set('stereoHint', `INLINE XR (viewer space, ${updatedLayer.framebufferWidth}x${updatedLayer.framebufferHeight}, xrCompatible=${Boolean(attrs?.xrCompatible)})`);
		}
	}

	private _syncCanvasPixelSize(): { width: number; height: number } {
		if (!this._canvas) {
			return { width: 0, height: 0 };
		}
		const measuredW = typeof this._canvas.getMeasuredWidth === 'function' ? this._canvas.getMeasuredWidth() : 0;
		const measuredH = typeof this._canvas.getMeasuredHeight === 'function' ? this._canvas.getMeasuredHeight() : 0;
		const scale = Screen?.mainScreen?.scale || (typeof window !== 'undefined' ? window.devicePixelRatio : 1) || 1;
		const pxW = measuredW > 0 ? Math.floor(measuredW) : Math.floor((this._canvas.clientWidth || 0) * scale);
		const pxH = measuredH > 0 ? Math.floor(measuredH) : Math.floor((this._canvas.clientHeight || 0) * scale);
		if (pxW > 0 && pxH > 0) {
			if (this._canvas.width !== pxW || this._canvas.height !== pxH) {
				this._canvas.width = pxW;
				this._canvas.height = pxH;
			}
		}
		const w = pxW > 0 ? pxW : this._gl?.drawingBufferWidth || this._canvas.width || 0;
		const h = pxH > 0 ? pxH : this._gl?.drawingBufferHeight || this._canvas.height || 0;
		return { width: w, height: h };
	}

	private _tryInitCanvas(): void {
		if (this._initialized || this._disposed || !this._canvas) {
			return;
		}
		const size = this._syncCanvasPixelSize();
		if (size.width <= 0 || size.height <= 0) {
			setTimeout(() => this._tryInitCanvas(), 60);
			return;
		}

		this._initialized = true;
		try {
			let gl = this._canvas.getContext('webgl2', { antialias: true, alpha: false, depth: true });
			if (gl) {
				this._glLabel = 'WebGL2';
			} else {
				gl = this._canvas.getContext('webgl', { antialias: true, alpha: false, depth: true });
				this._glLabel = 'WebGL1';
			}
			if (!gl) {
				throw new Error('Failed to create WebGL context on <Canvas>');
			}
			this._gl = gl;
			this._res = this._createGLResources(gl);
			this._startTime = performance.now();
			this._refreshNativeStatus();
			console.log(`WEBXR_DEMO|gl_ready api=${this._glLabel} size=${gl.drawingBufferWidth || this._canvas.width}x${gl.drawingBufferHeight || this._canvas.height}`);

			// Auto-start Inline XR so the demo is alive immediately on open
			void this.startInline();
		} catch (err) {
			console.error('WEBXR_DEMO|init_error', err);
			this.set('eventLine', `Init Error: ${String(err)}`);
			this.set('eventBadgeColor', '#991b1b');
		}
	}

	private _createGLResources(gl: any): GLResources {
		const litVS = `
			attribute vec3 aPosition;
			attribute vec3 aNormal;
			attribute vec3 aColor;
			uniform mat4 uProjection;
			uniform mat4 uView;
			uniform mat4 uModel;
			uniform vec3 uLightDir;
			varying vec3 vColor;
			void main() {
				vec4 worldPos = uModel * vec4(aPosition, 1.0);
				gl_Position = uProjection * uView * worldPos;
				vec3 worldNormal = normalize(mat3(uModel) * aNormal);
				float diff = max(dot(worldNormal, normalize(uLightDir)), 0.0);
				float rim = 0.22 * max(dot(worldNormal, normalize(vec3(-0.6, 0.5, 0.6))), 0.0);
				float lighting = 0.38 + 0.68 * diff + rim;
				vColor = aColor * lighting;
			}
		`;
		const litFS = `
			precision mediump float;
			varying vec3 vColor;
			void main() {
				gl_FragColor = vec4(vColor, 1.0);
			}
		`;
		const lineVS = `
			attribute vec3 aPosition;
			attribute vec3 aColor;
			uniform mat4 uProjection;
			uniform mat4 uView;
			uniform mat4 uModel;
			varying vec3 vColor;
			void main() {
				gl_Position = uProjection * uView * uModel * vec4(aPosition, 1.0);
				vColor = aColor;
			}
		`;
		const lineFS = `
			precision mediump float;
			varying vec3 vColor;
			void main() {
				gl_FragColor = vec4(vColor, 1.0);
			}
		`;

		const litProgram = linkProgram(gl, litVS, litFS);
		const lineProgram = linkProgram(gl, lineVS, lineFS);

		// Unit cube (-0.5..0.5)
		const cubePositions = new Float32Array([
			// Front (+Z)
			-0.5, -0.5, 0.5, 0.5, -0.5, 0.5, 0.5, 0.5, 0.5, -0.5, 0.5, 0.5,
			// Back (-Z)
			-0.5, -0.5, -0.5, -0.5, 0.5, -0.5, 0.5, 0.5, -0.5, 0.5, -0.5, -0.5,
			// Top (+Y)
			-0.5, 0.5, -0.5, -0.5, 0.5, 0.5, 0.5, 0.5, 0.5, 0.5, 0.5, -0.5,
			// Bottom (-Y)
			-0.5, -0.5, -0.5, 0.5, -0.5, -0.5, 0.5, -0.5, 0.5, -0.5, -0.5, 0.5,
			// Right (+X)
			0.5, -0.5, -0.5, 0.5, 0.5, -0.5, 0.5, 0.5, 0.5, 0.5, -0.5, 0.5,
			// Left (-X)
			-0.5, -0.5, -0.5, -0.5, -0.5, 0.5, -0.5, 0.5, 0.5, -0.5, 0.5, -0.5,
		]);
		const cubeNormals = new Float32Array([0, 0, 1, 0, 0, 1, 0, 0, 1, 0, 0, 1, 0, 0, -1, 0, 0, -1, 0, 0, -1, 0, 0, -1, 0, 1, 0, 0, 1, 0, 0, 1, 0, 0, 1, 0, 0, -1, 0, 0, -1, 0, 0, -1, 0, 0, -1, 0, 1, 0, 0, 1, 0, 0, 1, 0, 0, 1, 0, 0, -1, 0, 0, -1, 0, 0, -1, 0, 0, -1, 0, 0]);
		const cubeIndices = new Uint16Array([0, 1, 2, 0, 2, 3, 4, 5, 6, 4, 6, 7, 8, 9, 10, 8, 10, 11, 12, 13, 14, 12, 14, 15, 16, 17, 18, 16, 18, 19, 20, 21, 22, 20, 22, 23]);

		const cubePosBuf = gl.createBuffer();
		gl.bindBuffer(gl.ARRAY_BUFFER, cubePosBuf);
		gl.bufferData(gl.ARRAY_BUFFER, cubePositions, gl.STATIC_DRAW);

		const cubeNormBuf = gl.createBuffer();
		gl.bindBuffer(gl.ARRAY_BUFFER, cubeNormBuf);
		gl.bufferData(gl.ARRAY_BUFFER, cubeNormals, gl.STATIC_DRAW);

		const cubeColorBuf = gl.createBuffer();
		gl.bindBuffer(gl.ARRAY_BUFFER, cubeColorBuf);
		gl.bufferData(gl.ARRAY_BUFFER, buildCubeColors(PALETTES[this._paletteIndex]), gl.DYNAMIC_DRAW);

		const cubeIdxBuf = gl.createBuffer();
		gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, cubeIdxBuf);
		gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, cubeIndices, gl.STATIC_DRAW);

		// Floor grid on Y=0 extending -6..6
		const gridPos: number[] = [];
		const gridCol: number[] = [];
		const extent = 6;
		const step = 0.5;
		for (let i = -extent; i <= extent + 0.001; i += step) {
			const isMajor = Math.abs(Math.round(i) - i) < 0.01;
			const c = isMajor ? [0.22, 0.52, 0.78] : [0.12, 0.24, 0.42];
			// X-line
			gridPos.push(-extent, 0, i, extent, 0, i);
			gridCol.push(c[0], c[1], c[2], c[0], c[1], c[2]);
			// Z-line
			gridPos.push(i, 0, -extent, i, 0, extent);
			gridCol.push(c[0], c[1], c[2], c[0], c[1], c[2]);
		}
		const gridBuf = gl.createBuffer();
		gl.bindBuffer(gl.ARRAY_BUFFER, gridBuf);
		gl.bufferData(gl.ARRAY_BUFFER, new Float32Array(gridPos), gl.STATIC_DRAW);

		const gridColorBuf = gl.createBuffer();
		gl.bindBuffer(gl.ARRAY_BUFFER, gridColorBuf);
		gl.bufferData(gl.ARRAY_BUFFER, new Float32Array(gridCol), gl.STATIC_DRAW);

		// Glowing orbital ring around the cube
		const ringPos: number[] = [];
		const ringCol: number[] = [];
		const segs = 48;
		const rad = 0.92;
		for (let s = 0; s < segs; s++) {
			const a0 = (s / segs) * Math.PI * 2;
			const a1 = ((s + 1) / segs) * Math.PI * 2;
			ringPos.push(Math.cos(a0) * rad, 0, Math.sin(a0) * rad);
			ringPos.push(Math.cos(a1) * rad, 0, Math.sin(a1) * rad);
			const t = s / segs;
			ringCol.push(0.25 + 0.7 * t, 0.85, 1.0 - 0.5 * t);
			ringCol.push(0.25 + 0.7 * t, 0.85, 1.0 - 0.5 * t);
		}
		const ringBuf = gl.createBuffer();
		gl.bindBuffer(gl.ARRAY_BUFFER, ringBuf);
		gl.bufferData(gl.ARRAY_BUFFER, new Float32Array(ringPos), gl.STATIC_DRAW);

		const ringColorBuf = gl.createBuffer();
		gl.bindBuffer(gl.ARRAY_BUFFER, ringColorBuf);
		gl.bufferData(gl.ARRAY_BUFFER, new Float32Array(ringCol), gl.STATIC_DRAW);

		// Bounded-floor polygon buffer (populated dynamically from XRBoundedReferenceSpace.boundsGeometry)
		const boundsBuf = gl.createBuffer();
		const boundsColorBuf = gl.createBuffer();

		// Controller target ray (local space: origin (0,0,0) -> (0,0,-3.2)) + cross reticle
		const rayPos = new Float32Array([0, 0, 0, 0, 0, -3.2, -0.012, 0, 0, -0.012, 0, -3.2, 0.012, 0, 0, 0.012, 0, -3.2, -0.06, 0, -1.8, 0.06, 0, -1.8, 0, -0.06, -1.8, 0, 0.06, -1.8]);
		const rayCol = new Float32Array([0.1, 1.0, 0.95, 1.0, 0.95, 0.2, 0.1, 0.85, 1.0, 0.9, 0.6, 1.0, 0.1, 0.85, 1.0, 0.9, 0.6, 1.0, 1.0, 0.95, 0.2, 1.0, 0.95, 0.2, 1.0, 0.95, 0.2, 1.0, 0.95, 0.2]);
		const rayBuf = gl.createBuffer();
		gl.bindBuffer(gl.ARRAY_BUFFER, rayBuf);
		gl.bufferData(gl.ARRAY_BUFFER, rayPos, gl.STATIC_DRAW);

		const rayColorBuf = gl.createBuffer();
		gl.bindBuffer(gl.ARRAY_BUFFER, rayColorBuf);
		gl.bufferData(gl.ARRAY_BUFFER, rayCol, gl.STATIC_DRAW);

		// Foreground depth reference markers (makes 64mm IPD stereo parallax pop clearly)
		const pillarPos = new Float32Array([-0.55, 0.85, -1.1, -0.55, 1.65, -1.1, 0.55, 0.85, -1.1, 0.55, 1.65, -1.1]);
		const pillarCol = new Float32Array([0.2, 0.95, 0.65, 0.2, 0.95, 0.65, 0.95, 0.45, 0.85, 0.95, 0.45, 0.85]);
		const pillarBuf = gl.createBuffer();
		gl.bindBuffer(gl.ARRAY_BUFFER, pillarBuf);
		gl.bufferData(gl.ARRAY_BUFFER, pillarPos, gl.STATIC_DRAW);

		const pillarColorBuf = gl.createBuffer();
		gl.bindBuffer(gl.ARRAY_BUFFER, pillarColorBuf);
		gl.bufferData(gl.ARRAY_BUFFER, pillarCol, gl.STATIC_DRAW);

		return {
			litProgram,
			litPosLoc: gl.getAttribLocation(litProgram, 'aPosition'),
			litNormalLoc: gl.getAttribLocation(litProgram, 'aNormal'),
			litColorLoc: gl.getAttribLocation(litProgram, 'aColor'),
			litProjLoc: gl.getUniformLocation(litProgram, 'uProjection'),
			litViewLoc: gl.getUniformLocation(litProgram, 'uView'),
			litModelLoc: gl.getUniformLocation(litProgram, 'uModel'),
			litLightDirLoc: gl.getUniformLocation(litProgram, 'uLightDir'),

			lineProgram,
			linePosLoc: gl.getAttribLocation(lineProgram, 'aPosition'),
			lineColorLoc: gl.getAttribLocation(lineProgram, 'aColor'),
			lineProjLoc: gl.getUniformLocation(lineProgram, 'uProjection'),
			lineViewLoc: gl.getUniformLocation(lineProgram, 'uView'),
			lineModelLoc: gl.getUniformLocation(lineProgram, 'uModel'),

			cubePosBuf,
			cubeNormBuf,
			cubeColorBuf,
			cubeIdxBuf,
			cubeIndexCount: cubeIndices.length,

			gridBuf,
			gridColorBuf,
			gridVertexCount: gridPos.length / 3,

			ringBuf,
			ringColorBuf,
			ringVertexCount: ringPos.length / 3,

			boundsBuf,
			boundsColorBuf,
			boundsVertexCount: 0,

			rayBuf,
			rayColorBuf,
			rayVertexCount: rayPos.length / 3,

			pillarBuf,
			pillarColorBuf,
			pillarVertexCount: pillarPos.length / 3,
		};
	}

	private _updateCubePalette(): void {
		if (!this._gl || !this._res) return;
		const gl = this._gl;
		gl.bindBuffer(gl.ARRAY_BUFFER, this._res.cubeColorBuf);
		gl.bufferData(gl.ARRAY_BUFFER, buildCubeColors(PALETTES[this._paletteIndex]), gl.DYNAMIC_DRAW);
	}

	private _uploadBoundsGeometry(points: ReadonlyArray<{ x: number; y: number; z: number }>): void {
		if (!this._gl || !this._res) return;
		const gl = this._gl;
		const pos: number[] = [];
		const col: number[] = [];
		const n = points.length;
		if (n >= 2) {
			// Perimeter at floor (y+0.03) and elevated rail (y+0.35) plus corner vertical posts
			for (let i = 0; i < n; i++) {
				const a = points[i];
				const b = points[(i + 1) % n];
				// Floor loop (bright neon green)
				pos.push(a.x, a.y + 0.03, a.z, b.x, b.y + 0.03, b.z);
				col.push(0.15, 1.0, 0.55, 0.15, 1.0, 0.55);
				// Upper guardian rail (cyan-green)
				pos.push(a.x, a.y + 0.45, a.z, b.x, b.y + 0.45, b.z);
				col.push(0.1, 0.9, 0.8, 0.1, 0.9, 0.8);
				// Corner vertical post
				pos.push(a.x, a.y + 0.03, a.z, a.x, a.y + 0.75, a.z);
				col.push(0.2, 1.0, 0.65, 0.9, 1.0, 0.35);
			}
		}
		gl.bindBuffer(gl.ARRAY_BUFFER, this._res.boundsBuf);
		gl.bufferData(gl.ARRAY_BUFFER, new Float32Array(pos), gl.DYNAMIC_DRAW);
		gl.bindBuffer(gl.ARRAY_BUFFER, this._res.boundsColorBuf);
		gl.bufferData(gl.ARRAY_BUFFER, new Float32Array(col), gl.DYNAMIC_DRAW);
		this._res.boundsVertexCount = pos.length / 3;
	}

	private async _endActiveSession(bumpToken = true): Promise<void> {
		if (bumpToken) {
			this._sessionToken++;
		}
		const prev = this._session;
		this._session = null;
		this._refSpace = null;
		this._layer = null;
		this._controllerSourceId = 0;
		this._boundsPointCount = 0;
		this._opaqueFboValidated = false;
		if (prev && !prev.__ended) {
			if (this._rafHandle) {
				try {
					prev.cancelAnimationFrame(this._rafHandle);
				} catch {
					// ignore
				}
				this._rafHandle = 0;
			}
			try {
				await prev.end();
			} catch (err) {
				console.error('WEBXR_DEMO|end_error', err);
			}
		}
		this._activeMode = 'idle';
	}

	async startInline(): Promise<void> {
		if (!this._gl || !this._res) {
			this._tryInitCanvas();
			return;
		}
		const token = ++this._sessionToken;
		await this._endActiveSession(false);
		if (this._disposed || token !== this._sessionToken) return;

		try {
			this._syncCanvasPixelSize();
			const backend = xr.__getBackend();
			backend.setEmulated?.(false);
			await this._gl.makeXRCompatible();
			const attrs = this._gl.getContextAttributes?.();
			const supported = await xr.isSessionSupported('inline');
			if (!supported) {
				throw new Error('inline XR session not supported');
			}

			const session = await xr.requestSession('inline', { optionalFeatures: ['local'] });
			if (this._disposed || token !== this._sessionToken) {
				await session.end();
				return;
			}

			const refSpace = await session.requestReferenceSpace('viewer');
			const layer = new XRWebGLLayer(session, this._gl);
			session.updateRenderState({
				baseLayer: layer,
				depthNear: 0.1,
				depthFar: 100.0,
				inlineVerticalFieldOfView: Math.PI / 3,
			});

			session.addEventListener('end', () => {
				console.log(`WEBXR_DEMO|session_end mode=inline id=${session.__sessionId}`);
			});

			this._session = session;
			this._refSpace = refSpace;
			this._layer = layer;
			this._activeMode = 'inline';
			this._frameCount = 0;
			this._fpsWindowCount = 0;
			this._fpsWindowStart = performance.now();
			this._boundsPointCount = 0;
			this._uploadBoundsGeometry([]);

			this._refreshNativeStatus();
			this.set('stereoHint', `INLINE XR (viewer space, ${layer.framebufferWidth}x${layer.framebufferHeight}, xrCompatible=${Boolean(attrs?.xrCompatible)})`);
			this.set('stereoHintBg', '#0f2942');
			console.log(`WEBXR_DEMO|start_inline sessionId=${session.__sessionId} xrCompatible=${Boolean(attrs?.xrCompatible)} fb=${layer.framebufferWidth}x${layer.framebufferHeight}`);

			this._scheduleXRFrame(token);
		} catch (err) {
			console.error('WEBXR_DEMO|start_inline_error', err);
			this.set('eventLine', `Inline Error: ${String(err)}`);
			this.set('eventBadgeColor', '#991b1b');
		}
	}

	async startStereoVR(): Promise<void> {
		if (!this._gl || !this._res) {
			this._tryInitCanvas();
			return;
		}
		const token = ++this._sessionToken;
		await this._endActiveSession(false);
		if (this._disposed || token !== this._sessionToken) return;

		try {
			this._syncCanvasPixelSize();
			const backend = xr.__getBackend();
			backend.setEmulated?.(true);
			await this._gl.makeXRCompatible();
			const attrs = this._gl.getContextAttributes?.();
			if (!attrs?.xrCompatible) {
				throw new Error('WebGL context did not become xrCompatible');
			}

			const supported = await xr.isSessionSupported('immersive-vr');
			if (!supported) {
				throw new Error('immersive-vr not supported even with emulated backend enabled');
			}

			const session = await xr.requestSession('immersive-vr', {
				requiredFeatures: ['local-floor'],
				optionalFeatures: ['bounded-floor'],
			});
			if (this._disposed || token !== this._sessionToken) {
				await session.end();
				return;
			}

			const useBounded = session.enabledFeatures.includes('bounded-floor');
			const refSpace = await session.requestReferenceSpace(useBounded ? 'bounded-floor' : 'local-floor');
			if (refSpace instanceof XRBoundedReferenceSpace) {
				this._boundsPointCount = refSpace.boundsGeometry.length;
				this._uploadBoundsGeometry(refSpace.boundsGeometry);
			} else {
				this._boundsPointCount = 0;
				this._uploadBoundsGeometry([]);
			}

			const layer = new XRWebGLLayer(session, this._gl);
			session.updateRenderState({
				baseLayer: layer,
				depthNear: 0.1,
				depthFar: 100.0,
			});

			// Add tracked right-hand controller via real Rust/JNI emulated helper
			this._controllerSourceId = backend.emulatedAddInputSource?.(session.__sessionId, 'right', 'tracked-pointer', ['generic-trigger-squeeze']) ?? 0;

			// Slight downward gaze (-10 deg pitch) so cube + bounded-floor + controller ray all frame together
			const pitchHalf = -0.14 * 0.5;
			backend.emulatedSetViewerPose?.(session.__sessionId, [0, 0, 0.35], [Math.sin(pitchHalf), 0, 0, Math.cos(pitchHalf)]);

			this._eventHistory = [];
			const recordInputEvent = (ev: any) => {
				this._eventHistory.push(ev.type);
				if (this._eventHistory.length > 6) {
					this._eventHistory = this._eventHistory.slice(-6);
				}
				const seq = this._eventHistory.slice(-3).join(' -> ');
				if (ev.type === 'select') {
					this._selectCount++;
					this._paletteIndex = (this._paletteIndex + 1) % PALETTES.length;
					this._updateCubePalette();
				}
				const paletteName = PALETTES[this._paletteIndex].name;
				this.set('eventLine', `XRInputSourceEvent: ${seq} (#${this._selectCount}, ${paletteName})`);
				this.set('eventBadgeColor', '#7c2d12');
				console.log(`WEBXR_DEMO|input_event type=${ev.type} hand=${ev.inputSource?.handedness} mode=${ev.inputSource?.targetRayMode} selectCount=${this._selectCount} palette=${paletteName}`);
			};

			session.addEventListener('selectstart', recordInputEvent);
			session.addEventListener('select', recordInputEvent);
			session.addEventListener('selectend', recordInputEvent);
			session.addEventListener('inputsourceschange', (ev: any) => {
				console.log(`WEBXR_DEMO|inputsourceschange added=${ev.added?.length ?? 0} removed=${ev.removed?.length ?? 0}`);
			});
			session.addEventListener('end', () => {
				console.log(`WEBXR_DEMO|session_end mode=immersive-vr id=${session.__sessionId}`);
			});

			this._session = session;
			this._refSpace = refSpace;
			this._layer = layer;
			this._activeMode = 'immersive-vr';
			this._frameCount = 0;
			this._fpsWindowCount = 0;
			this._fpsWindowStart = performance.now();
			this._opaqueFboValidated = false;
			this._lastStereoLogFrame = -1;

			this._refreshNativeStatus();
			this.set('stereoHint', `LEFT EYE (asymmetric)  |  RIGHT EYE (64mm IPD)  •  Layer ${layer.framebufferWidth}x${layer.framebufferHeight}`);
			this.set('stereoHintBg', '#2e1065');
			this.set('eventLine', `Controller #${this._controllerSourceId} (right) ready — tap Trigger Select`);
			this.set('eventBadgeColor', '#1e3a5f');
			console.log(`WEBXR_DEMO|start_stereo sessionId=${session.__sessionId} refSpace=${useBounded ? 'bounded-floor' : 'local-floor'} boundsPts=${this._boundsPointCount} layer=${layer.framebufferWidth}x${layer.framebufferHeight} controllerId=${this._controllerSourceId}`);

			this._scheduleXRFrame(token);
		} catch (err) {
			console.error('WEBXR_DEMO|start_stereo_error', err);
			this.set('eventLine', `Stereo VR Error: ${String(err)}`);
			this.set('eventBadgeColor', '#991b1b');
		}
	}

	triggerSelect(): void {
		if (!this._session || this._session.__ended) {
			this.set('eventLine', 'No active session — start Stereo VR first');
			this.set('eventBadgeColor', '#7f1d1d');
			return;
		}
		if (this._activeMode !== 'immersive-vr' || this._controllerSourceId <= 0) {
			// Auto-switch to Stereo VR or inform clearly
			this.set('eventLine', 'Switch to Stereo VR to fire native controller select events');
			this.set('eventBadgeColor', '#78350f');
			return;
		}
		const backend = xr.__getBackend();
		console.log(`WEBXR_DEMO|trigger_select sessionId=${this._session.__sessionId} sourceId=${this._controllerSourceId}`);
		backend.emulatedTriggerSelect?.(this._session.__sessionId, this._controllerSourceId, false);
	}

	async endSession(): Promise<void> {
		await this._endActiveSession();
		const backend = xr.__getBackend();
		backend.setEmulated?.(false);
		this._refreshNativeStatus();
		this.set('sessionLine', 'Mode: idle (session ended) | Views: 0 | 0 FPS');
		this.set('poseLine', 'Pose: session ended — tap Inline XR or Stereo VR');
		this.set('stereoHint', 'SESSION ENDED — tap Inline XR or Stereo VR to restart');
		this.set('stereoHintBg', '#1e293b');
		if (this._gl) {
			const gl = this._gl;
			gl.bindFramebuffer(gl.FRAMEBUFFER, null);
			gl.disable(gl.SCISSOR_TEST);
			gl.clearColor(0.06, 0.08, 0.12, 1.0);
			gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
		}
	}

	unloaded(): void {
		this._disposed = true;
		void this._endActiveSession();
	}

	private _scheduleXRFrame(token: number): void {
		if (!this._session || this._session.__ended || token !== this._sessionToken) {
			return;
		}
		this._rafHandle = this._session.requestAnimationFrame((time: number, frame: any) => {
			if (this._disposed || token !== this._sessionToken || !this._session || !this._refSpace || !this._layer) {
				return;
			}
			this._onXRFrame(time, frame);
			if (!this._session.__ended && token === this._sessionToken) {
				this._scheduleXRFrame(token);
			}
		});
	}

	private _onXRFrame(_time: number, frame: any): void {
		const gl = this._gl;
		const res = this._res;
		const session = this._session;
		const refSpace = this._refSpace;
		const layer = this._layer;
		if (!gl || !res || !session || !refSpace || !layer) {
			return;
		}

		const pose = frame.getViewerPose(refSpace);
		if (!pose) {
			return;
		}

		const now = performance.now();
		const elapsedSec = (now - this._startTime) * 0.001;
		this._frameCount++;
		this._fpsWindowCount++;
		if (now - this._fpsWindowStart >= 500) {
			this._currentFps = Math.round((this._fpsWindowCount * 1000) / Math.max(1, now - this._fpsWindowStart));
			this._fpsWindowCount = 0;
			this._fpsWindowStart = now;
		}

		const canvasW = gl.drawingBufferWidth || this._canvas.width || 600;
		const canvasH = gl.drawingBufferHeight || this._canvas.height || 600;

		gl.enable(gl.DEPTH_TEST);
		gl.depthFunc(gl.LEQUAL);
		gl.depthMask(true);

		if (this._activeMode === 'immersive-vr') {
			// Validate real XRWebGLLayer opaque FBO & per-view getViewport(view) inside active XRFrame
			if (!this._opaqueFboValidated && layer.framebuffer) {
				gl.bindFramebuffer(gl.FRAMEBUFFER, layer.framebuffer);
				const fboErr = gl.getError();
				this._opaqueFboValidated = true;
				const vps = pose.views.map((v: XRView) => {
					const vp = layer.getViewport(v);
					return `${v.eye}:${vp?.x},${vp?.y},${vp?.width}x${vp?.height}`;
				});
				console.log(`WEBXR_DEMO|stereo_validated opaqueFboErr=${fboErr} views=${pose.views.length} viewports=[${vps.join(' ')}]`);
			}

			// Present both real stereo XRViews side-by-side onto the visible <Canvas> default framebuffer
			gl.bindFramebuffer(gl.FRAMEBUFFER, null);
			gl.disable(gl.SCISSOR_TEST);
			gl.viewport(0, 0, canvasW, canvasH);
			gl.clearColor(0.03, 0.04, 0.08, 1.0);
			gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);

			const pad = Math.max(4, Math.floor(canvasW * 0.01));
			const divider = Math.max(4, Math.floor(canvasW * 0.008));
			const eyeW = Math.max(1, Math.floor((canvasW - pad * 2 - divider) / 2));
			// Match the ~1:1 asymmetric HMD frustum aspect ratio cleanly on portrait screens
			const eyeH = Math.min(canvasH - pad * 2, Math.max(1, Math.floor(eyeW * 1.18)));
			const eyeY = Math.floor((canvasH - eyeH) / 2);

			// Draw glowing center divider & eye outer frame via scissor clears
			gl.enable(gl.SCISSOR_TEST);
			const divX = pad + eyeW;
			gl.scissor(divX, eyeY, divider, eyeH);
			gl.clearColor(0.2, 0.85, 1.0, 1.0);
			gl.clear(gl.COLOR_BUFFER_BIT);

			const border = 2;
			for (let i = 0; i < pose.views.length; i++) {
				const view: XRView = pose.views[i];
				// Always query real XRWebGLLayer.getViewport(view) per frame
				const xrVp = layer.getViewport(view);
				const isLeft = view.eye === 'left' || i === 0;
				const vx = isLeft ? pad : pad + eyeW + divider;
				const vy = eyeY;

				// Outer subtle eye border (cyan for left eye, violet for right eye)
				gl.scissor(Math.max(0, vx - border), Math.max(0, vy - border), eyeW + border * 2, eyeH + border * 2);
				if (isLeft) {
					gl.clearColor(0.12, 0.65, 0.95, 1.0);
				} else {
					gl.clearColor(0.7, 0.32, 0.98, 1.0);
				}
				gl.clear(gl.COLOR_BUFFER_BIT);

				// Eye viewport
				gl.viewport(vx, vy, eyeW, eyeH);
				gl.scissor(vx, vy, eyeW, eyeH);
				if (isLeft) {
					gl.clearColor(0.04, 0.09, 0.19, 1.0);
				} else {
					gl.clearColor(0.11, 0.06, 0.19, 1.0);
				}
				gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);

				this._drawScene(gl, res, view.projectionMatrix, view.transform.inverse.matrix, elapsedSec, true, frame, refSpace);

				if (this._lastStereoLogFrame < 0 && i === pose.views.length - 1 && xrVp) {
					this._lastStereoLogFrame = this._frameCount;
					console.log(`WEBXR_DEMO|stereo_frame #${this._frameCount} eyes=${pose.views.length} xrVpLast=${xrVp.width}x${xrVp.height} screenEye=${eyeW}x${eyeH}`);
				}
			}
			gl.disable(gl.SCISSOR_TEST);
		} else {
			// Inline XR: bind baseLayer.framebuffer (null = default visible canvas framebuffer)
			gl.bindFramebuffer(gl.FRAMEBUFFER, layer.framebuffer);
			gl.disable(gl.SCISSOR_TEST);
			const view: XRView = pose.views[0];
			const vp = layer.getViewport(view);
			const vx = vp ? vp.x : 0;
			const vy = vp ? vp.y : 0;
			const vw = vp && vp.width > 0 ? Math.min(vp.width, canvasW) : canvasW;
			const vh = vp && vp.height > 0 ? Math.min(vp.height, canvasH) : canvasH;
			gl.viewport(vx, vy, vw, vh);
			gl.clearColor(0.05, 0.08, 0.17, 1.0);
			gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);

			this._drawScene(gl, res, view.projectionMatrix, view.transform.inverse.matrix, elapsedSec, false, frame, refSpace);

			if (this._frameCount === 1 || this._frameCount === 30) {
				console.log(`WEBXR_DEMO|inline_frame #${this._frameCount} vp=${vw}x${vh} views=${pose.views.length}`);
			}
		}

		// Throttle HUD label updates to ~8 Hz for crisp performance
		if (now - this._lastHudUpdate >= 120 || this._frameCount === 1) {
			this._lastHudUpdate = now;
			const eyeNames = pose.views.map((v: XRView) => v.eye).join(',');
			const p = pose.transform.position;
			const o = pose.transform.orientation;
			const inputsCount = session.inputSources ? session.inputSources.length : 0;
			this.set('sessionLine', `Mode: ${this._activeMode} | Views: ${pose.views.length} (${eyeNames}) | ${this._currentFps} FPS | #${this._frameCount}`);
			this.set('poseLine', `Pose: (${p.x.toFixed(2)}, ${p.y.toFixed(2)}, ${p.z.toFixed(2)}) q(${o.x.toFixed(2)},${o.y.toFixed(2)},${o.z.toFixed(2)},${o.w.toFixed(2)}) | Bounds: ${this._boundsPointCount} | In: ${inputsCount}`);
		}
	}

	private _drawScene(gl: any, res: GLResources, projection: Float32Array, viewMatrix: Float32Array, t: number, isFloorSpace: boolean, frame: any, refSpace: XRReferenceSpace): void {
		const floorY = isFloorSpace ? 0.0 : -1.15;
		const cubeY = isFloorSpace ? 1.32 + Math.sin(t * 1.8) * 0.08 : 0.12 + Math.sin(t * 1.8) * 0.08;
		const cubeZ = isFloorSpace ? -2.0 : -3.8;
		const cubeScale = isFloorSpace ? 0.68 : 0.88;

		// 1. Draw floor grid + bounded-floor + orbital ring + controller ray (line shader)
		gl.useProgram(res.lineProgram);
		gl.uniformMatrix4fv(res.lineProjLoc, false, projection);
		gl.uniformMatrix4fv(res.lineViewLoc, false, viewMatrix);

		// Floor grid
		const floorModel = mat4TRS(0, floorY, 0, 0, 0, 0, 1);
		gl.uniformMatrix4fv(res.lineModelLoc, false, floorModel);
		this._drawLines(gl, res, res.gridBuf, res.gridColorBuf, res.gridVertexCount);

		// Bounded-floor polygon from XRBoundedReferenceSpace.boundsGeometry
		if (isFloorSpace && res.boundsVertexCount > 0) {
			gl.uniformMatrix4fv(res.lineModelLoc, false, mat4Identity());
			this._drawLines(gl, res, res.boundsBuf, res.boundsColorBuf, res.boundsVertexCount);
			this._drawLines(gl, res, res.pillarBuf, res.pillarColorBuf, res.pillarVertexCount);
		}

		// Orbital wireframe ring around the cube
		const ringModel = mat4TRS(0, cubeY, cubeZ, 0.35 + Math.sin(t * 0.7) * 0.18, t * 0.9, 0.2, cubeScale * 1.15);
		gl.uniformMatrix4fv(res.lineModelLoc, false, ringModel);
		this._drawLines(gl, res, res.ringBuf, res.ringColorBuf, res.ringVertexCount);

		// Tracked input sources (controller target ray + grip prism)
		const session = this._session;
		const gripMatrices: Float32Array[] = [];
		if (session && session.inputSources && session.inputSources.length > 0) {
			for (let i = 0; i < session.inputSources.length; i++) {
				const src = session.inputSources[i];
				if (src.targetRaySpace) {
					const rayPose = frame.getPose(src.targetRaySpace, refSpace);
					if (rayPose) {
						gl.uniformMatrix4fv(res.lineModelLoc, false, rayPose.transform.matrix);
						this._drawLines(gl, res, res.rayBuf, res.rayColorBuf, res.rayVertexCount);
					}
				}
				if (src.gripSpace) {
					const gripPose = frame.getPose(src.gripSpace, refSpace);
					if (gripPose) {
						gripMatrices.push(gripPose.transform.matrix);
					}
				}
			}
		}

		// 2. Draw main lit rotating 3D cube (lit shader)
		gl.useProgram(res.litProgram);
		gl.uniformMatrix4fv(res.litProjLoc, false, projection);
		gl.uniformMatrix4fv(res.litViewLoc, false, viewMatrix);
		gl.uniform3f(res.litLightDirLoc, 0.65, 0.85, 0.7);

		const cubeModel = mat4TRS(0, cubeY, cubeZ, t * 0.65, t * 1.05, t * 0.25, cubeScale);
		gl.uniformMatrix4fv(res.litModelLoc, false, cubeModel);
		this._drawCube(gl, res);

		// Draw small glowing satellite cubes for depth cue / parallax
		const sat1 = mat4TRS(-1.15, cubeY - 0.12, cubeZ + 0.35, -t * 0.9, t * 1.4, 0, cubeScale * 0.28);
		gl.uniformMatrix4fv(res.litModelLoc, false, sat1);
		this._drawCube(gl, res);

		const sat2 = mat4TRS(1.15, cubeY + 0.16, cubeZ + 0.25, t * 1.1, -t * 0.8, 0, cubeScale * 0.28);
		gl.uniformMatrix4fv(res.litModelLoc, false, sat2);
		this._drawCube(gl, res);

		// Draw controller grip handle(s) at real XRInputSource.gripSpace pose
		const gripScale = mat4TRS(0, 0, 0, 0, 0, 0, 0.11);
		for (const gm of gripMatrices) {
			gl.uniformMatrix4fv(res.litModelLoc, false, mat4Multiply(gm, gripScale));
			this._drawCube(gl, res);
		}
	}

	private _drawLines(gl: any, res: GLResources, posBuf: WebGLBuffer | null, colBuf: WebGLBuffer | null, count: number): void {
		if (!posBuf || !colBuf || count <= 0) return;
		gl.bindBuffer(gl.ARRAY_BUFFER, posBuf);
		gl.vertexAttribPointer(res.linePosLoc, 3, gl.FLOAT, false, 0, 0);
		gl.enableVertexAttribArray(res.linePosLoc);

		gl.bindBuffer(gl.ARRAY_BUFFER, colBuf);
		gl.vertexAttribPointer(res.lineColorLoc, 3, gl.FLOAT, false, 0, 0);
		gl.enableVertexAttribArray(res.lineColorLoc);

		gl.drawArrays(gl.LINES, 0, count);

		gl.disableVertexAttribArray(res.linePosLoc);
		gl.disableVertexAttribArray(res.lineColorLoc);
	}

	private _drawCube(gl: any, res: GLResources): void {
		gl.bindBuffer(gl.ARRAY_BUFFER, res.cubePosBuf);
		gl.vertexAttribPointer(res.litPosLoc, 3, gl.FLOAT, false, 0, 0);
		gl.enableVertexAttribArray(res.litPosLoc);

		gl.bindBuffer(gl.ARRAY_BUFFER, res.cubeNormBuf);
		gl.vertexAttribPointer(res.litNormalLoc, 3, gl.FLOAT, false, 0, 0);
		gl.enableVertexAttribArray(res.litNormalLoc);

		gl.bindBuffer(gl.ARRAY_BUFFER, res.cubeColorBuf);
		gl.vertexAttribPointer(res.litColorLoc, 3, gl.FLOAT, false, 0, 0);
		gl.enableVertexAttribArray(res.litColorLoc);

		gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, res.cubeIdxBuf);
		gl.drawElements(gl.TRIANGLES, res.cubeIndexCount, gl.UNSIGNED_SHORT, 0);

		gl.disableVertexAttribArray(res.litPosLoc);
		gl.disableVertexAttribArray(res.litNormalLoc);
		gl.disableVertexAttribArray(res.litColorLoc);
	}
}
