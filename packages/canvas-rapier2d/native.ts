declare const __non_webpack_require__: any, CanvasRapier2DModule: any, NSCCanvasRapier2D: any;
declare const __ANDROID__: boolean, __APPLE__: boolean, __WINDOWS__: boolean, __LINUX__: boolean, __HARMONYOS__: boolean;

let loaded: any;

// Each platform's binding installs global.CanvasRapier2DModule.
export function rapierModule(): any {
	if (loaded) {
		return loaded;
	}
	if (typeof CanvasRapier2DModule === 'undefined') {
		if (typeof __ANDROID__ !== 'undefined' && __ANDROID__) {
			__non_webpack_require__('system_lib://libcanvasrapier2dnativev8.so');
		} else if (typeof __APPLE__ !== 'undefined' && __APPLE__) {
			NSCCanvasRapier2D.install();
		} else if ((typeof __WINDOWS__ !== 'undefined' && __WINDOWS__) || (typeof __LINUX__ !== 'undefined' && __LINUX__) || (typeof __HARMONYOS__ !== 'undefined' && __HARMONYOS__)) {
			__non_webpack_require__('system_lib://canvasrapier2d.node');
		}
	}
	if (typeof CanvasRapier2DModule === 'undefined') {
		throw new Error('@nativescript/canvas-rapier2d is not supported on this platform');
	}
	loaded = CanvasRapier2DModule;
	return loaded;
}
