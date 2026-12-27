import { Helpers } from '@nativescript/canvas/helpers';
import { InlineFallbackBackend } from './src/system';
import { NativeBackend } from './src/native-backend';
import type { NativeXRModule } from './src/native-module';
import type { XRBackend } from './src/types';
import { platform } from './platform';

/** Inline sessions only, in plain JS, with a canvas that has no WebXR runtime. */
export function createBackend(): XRBackend {
	let module: NativeXRModule | undefined;
	try {
		Helpers.initialize();
		module = (globalThis as any).CanvasModule?.webxr;
	} catch {
		// No native canvas here.
	}
	return module ? new NativeBackend(module, platform) : new InlineFallbackBackend();
}
