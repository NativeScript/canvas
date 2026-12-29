declare const __non_webpack_require__: any, CanvasRapier3DModule: any, NSCCanvasRapier3D: any;
declare const __ANDROID__: boolean, __APPLE__: boolean, __WINDOWS__: boolean, __LINUX__: boolean, __HARMONYOS__: boolean;

let loaded: any;

// Each platform's binding installs global.CanvasRapier3DModule.
export function rapierModule(): any {
	if (loaded) {
		return loaded;
	}
	if (typeof CanvasRapier3DModule === 'undefined') {
		if (typeof __ANDROID__ !== 'undefined' && __ANDROID__) {
			__non_webpack_require__('system_lib://libcanvasrapier3dnativev8.so');
		} else if (typeof __APPLE__ !== 'undefined' && __APPLE__) {
			NSCCanvasRapier3D.install();
		} else if ((typeof __WINDOWS__ !== 'undefined' && __WINDOWS__) || (typeof __LINUX__ !== 'undefined' && __LINUX__) || (typeof __HARMONYOS__ !== 'undefined' && __HARMONYOS__)) {
			__non_webpack_require__('system_lib://canvasrapier3d.node');
		}
	}
	if (typeof CanvasRapier3DModule === 'undefined') {
		throw new Error('@nativescript/canvas-rapier3d is not supported on this platform');
	}
	loaded = CanvasRapier3DModule;
	return loaded;
}
