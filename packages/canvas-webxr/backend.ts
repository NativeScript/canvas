import { InlineFallbackBackend, type XRBackend } from './common';

/**
 * Default / Node fallback backend when no platform-specific bundle
 * (`.windows.ts`, `.linux.ts`, `.android.ts`, `.ios.ts`) is resolved.
 */
export function createBackend(): XRBackend {
	return new InlineFallbackBackend();
}
