import { native_ } from './Constants';
import { NAPI_HOST } from '../platform';
import { GPUAdapter } from './GPUAdapter';
let gpu;
export class GPU {
	private _wgslLanguageFeatures = new Set();
	static [native_];

	get native() {
		if (!gpu) {
			gpu = new global.CanvasModule.GPU();
		}
		return gpu;
	}
	get wgslLanguageFeatures() {
		return this._wgslLanguageFeatures;
	}

	getPreferredCanvasFormat() {
		// BGRA is the native swapchain format on Apple and on Windows (DXGI); the native module knows.
		if (__APPLE__) {
			return 'bgra8unorm';
		}
		if (NAPI_HOST) {
			return this.native?.getPreferredCanvasFormat?.() ?? 'bgra8unorm';
		}
		return 'rgba8unorm';
	}

	/** `nativeLimits` (non-standard): `adapter.limits` reports the backend's own binding limits, not browser-capped ones. */
	requestAdapter(options: { powerPreference?: 'low-power' | 'high-performance'; isFallbackAdapter?: boolean; featureLevel?: 'core' | 'compatibility'; nativeLimits?: boolean; xrCompatible?: boolean } = { powerPreference: undefined, isFallbackAdapter: false }) {
		// The headset's GPU is only known once navigator.xr has set the runtime up.
		const ready = options?.xrCompatible ? Promise.resolve((globalThis as any).navigator?.xr?.isSessionSupported('immersive-vr')).catch(() => false) : null;
		return ready ? ready.then(() => this._requestAdapter(options)) : this._requestAdapter(options);
	}

	private _requestAdapter(options: any) {
		return new Promise<GPUAdapter | null>((resolve, reject) => {
			this.native.requestAdapter(options, (error: any, adapter: any) => {
				if (error) {
					reject(error);
				} else if (!adapter) {
					resolve(null);
				} else {
					const ret = GPUAdapter.fromNative(adapter);
					ret.__xrCompatible = options?.xrCompatible === true;
					resolve(ret);
				}
			});
		});
	}
}
