import type { XRPlatformHooks } from './src/native-backend';

declare const NSCCanvasWebXR: any;

let installed = false;

export const platform: XRPlatformHooks = {
	prepare() {
		if (!installed) {
			NSCCanvasWebXR.install();
			installed = true;
		}
	},
	showCamera(canvas) {
		const view = canvas?.ios ?? canvas?.nativeViewProtected;
		if (view) {
			NSCCanvasWebXR.showCameraUnder(view);
		}
	},
};
