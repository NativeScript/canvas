import { createBackend } from './backend';
import { XRSystem, installWebXRGlobals as installGlobalsWithSystem, type XRBackend } from './common';

export * from './common';

export const xr = new XRSystem(createBackend());

export function installWebXRGlobals(target: Record<string, any> = globalThis as any): void {
	installGlobalsWithSystem(target, xr);
}

export function __setXRBackendForTesting(backend: XRBackend): void {
	xr.__setBackend(backend);
}

export function __getXRBackendForTesting(): XRBackend {
	return xr.__getBackend();
}
