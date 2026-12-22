import { joltNative } from './native';
import { createJolt } from './src/glue';
import type Jolt from './src/types';

export type { default as Jolt } from './src/types';

let instance: typeof Jolt | undefined;

// Loading is synchronous: there is no wasm to fetch or compile.
export function initJoltSync(): typeof Jolt {
	if (!instance) {
		instance = createJolt(joltNative()) as typeof Jolt;
	}
	return instance;
}

// JoltPhysics.js's loader signature, so shared code runs unchanged; options are ignored.
export default function initJolt(_options?: unknown): Promise<typeof Jolt> {
	return new Promise((resolve) => resolve(initJoltSync()));
}
