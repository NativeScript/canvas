declare const __non_webpack_require__: any, CanvasJoltModule: any, NSCCanvasJolt: any;
declare const __ANDROID__: boolean, __APPLE__: boolean, __WINDOWS__: boolean, __LINUX__: boolean, __HARMONYOS__: boolean;

let loaded: any;

// Each platform's binding installs global.CanvasJoltModule.
export function joltNative(): any {
	if (loaded) {
		return loaded;
	}
	if (typeof CanvasJoltModule === 'undefined') {
		if (typeof __ANDROID__ !== 'undefined' && __ANDROID__) {
			__non_webpack_require__('system_lib://libcanvasjoltnativev8.so');
		} else if (typeof __APPLE__ !== 'undefined' && __APPLE__) {
			NSCCanvasJolt.install();
		} else if ((typeof __WINDOWS__ !== 'undefined' && __WINDOWS__) || (typeof __LINUX__ !== 'undefined' && __LINUX__) || (typeof __HARMONYOS__ !== 'undefined' && __HARMONYOS__)) {
			__non_webpack_require__('system_lib://canvasjolt.node');
		}
	}
	if (typeof CanvasJoltModule === 'undefined') {
		throw new Error('@nativescript/canvas-jolt is not supported on this platform');
	}
	loaded = CanvasJoltModule;
	return loaded;
}
