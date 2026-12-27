import type { XRPlatformHooks } from './src/native-backend';

declare const NSCCanvasWebXR: any;
declare const NSCCanvasWebXRSpace: any;

const visionOS = typeof NSCCanvasWebXRSpace !== 'undefined';

let installed = false;

export const platform: XRPlatformHooks = {
	colorFormat: 'bgra8unorm',
	prepare() {
		if (!installed) {
			NSCCanvasWebXR.install();
			if (visionOS) {
				NSCCanvasWebXRSpace.install();
			}
			installed = true;
		}
	},
	showCamera(canvas) {
		const view = canvas?.ios ?? canvas?.nativeViewProtected;
		if (view) {
			NSCCanvasWebXR.showCameraUnder(view);
		}
	},
	openSpace: visionOS ? () => new Promise((resolve, reject) => NSCCanvasWebXRSpace.open((error: string | null) => (error ? reject(new Error(error)) : resolve()))) : undefined,
};
