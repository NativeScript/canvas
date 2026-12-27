import { Application, Utils } from '@nativescript/core';
import type { XRPlatformHooks } from './src/native-backend';

declare const org: any;

let initialized = false;
let screenAngle: number | undefined;

export const platform: XRPlatformHooks = {
	prepare() {
		const activity = initialized ? null : (Application.android.foregroundActivity ?? Application.android.startActivity);
		if (activity) {
			org.nativescript.canvas.NSCCanvas.nativeInitWebXR(activity);
			initialized = true;
		}
	},
	// A flip between the two landscapes sends no orientation event, so ask.
	beforeFrame(module) {
		const windows = Utils.android.getApplicationContext().getSystemService('window');
		const angle = windows.getDefaultDisplay().getRotation() * 90;
		if (angle !== screenAngle) {
			screenAngle = angle;
			module.setScreenAngle?.(angle);
		}
	},
};
