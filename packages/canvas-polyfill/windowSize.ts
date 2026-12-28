import { Screen, Utils } from '@nativescript/core';

declare const __WINDOWS__: boolean;
declare const __LINUX__: boolean;

export const desktop = (typeof __WINDOWS__ !== 'undefined' && __WINDOWS__) || (typeof __LINUX__ !== 'undefined' && __LINUX__);

/** The app window in CSS pixels, or the screen before there is one. */
export function windowSize(): { width: number; height: number } {
	const screen = Screen.mainScreen;
	let width = 0;
	let height = 0;
	// The desktop screens already report the window.
	if (!desktop) {
		try {
			if (__APPLE__) {
				const size = (Utils as any).ios.getWindow()?.bounds?.size;
				width = size?.width ?? 0;
				height = size?.height ?? 0;
			} else if (__ANDROID__) {
				const view = (Utils as any).android.getCurrentActivity()?.getWindow()?.getDecorView();
				width = (view?.getWidth() ?? 0) / screen.scale;
				height = (view?.getHeight() ?? 0) / screen.scale;
			}
		} catch (e) {}
	}
	return width > 0 && height > 0 ? { width, height } : { width: screen.widthDIPs, height: screen.heightDIPs };
}
