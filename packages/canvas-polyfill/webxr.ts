let webxrModule: { xr?: any; XRSystem?: any } | null | undefined;
let xrSystem: any;

export function webxr() {
	if (webxrModule === undefined) {
		webxrModule = null;
		try {
			// @ts-ignore
			webxrModule = require('@nativescript/canvas-webxr');
		} catch (_e) {}
	}
	return webxrModule;
}

export function getXRSystem() {
	if (xrSystem === undefined) {
		const mod = webxr();
		if (mod?.xr) {
			xrSystem = mod.xr;
		} else if (typeof mod?.XRSystem === 'function') {
			xrSystem = new mod.XRSystem();
		} else {
			xrSystem = null;
		}
	}
	return xrSystem;
}
