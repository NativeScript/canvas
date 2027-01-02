import type { DrawableController } from './common';

export * from './common';

/** NUI views can't be drawn into a canvas yet. */
export function createDrawableController(_canvas: any): DrawableController | null {
	return null;
}
