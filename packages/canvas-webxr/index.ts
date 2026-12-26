import { createBackend } from './backend';
import { XRSystem, installWebXRGlobals as installGlobalsWithSystem, type XRBackend } from './common';

export * from './common';
export { loadNativeNapiBackend } from './napi';
export type { NativeWebXRAddon } from './napi';

export const xr = new XRSystem(createBackend());

export function installWebXRGlobals(target: Record<string, any> = globalThis as any): void {
	installGlobalsWithSystem(target, xr);
}

/**
 * Test hook: replaces the active backend on the singleton `xr` instance.
 */
export function __setXRBackendForTesting(backend: XRBackend): void {
	xr.__setBackend(backend);
}

/**
 * Test hook: returns the active backend on the singleton `xr` instance.
 */
export function __getXRBackendForTesting(): XRBackend {
	return xr.__getBackend();
}
