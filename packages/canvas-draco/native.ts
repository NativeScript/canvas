declare const __non_webpack_require__: any, CanvasDracoModule: any, NSCCanvasDraco: any;
declare const __ANDROID__: boolean, __APPLE__: boolean, __WINDOWS__: boolean, __LINUX__: boolean, __HARMONYOS__: boolean;

let loaded: any;

export function dracoNative(): any {
	if (loaded) {
		return loaded;
	}
	if (typeof CanvasDracoModule === 'undefined') {
		if (typeof __ANDROID__ !== 'undefined' && __ANDROID__) {
			__non_webpack_require__('system_lib://libcanvasdraconativev8.so');
		} else if (typeof __APPLE__ !== 'undefined' && __APPLE__) {
			NSCCanvasDraco.install();
		} else if ((typeof __WINDOWS__ !== 'undefined' && __WINDOWS__) || (typeof __LINUX__ !== 'undefined' && __LINUX__) || (typeof __HARMONYOS__ !== 'undefined' && __HARMONYOS__)) {
			__non_webpack_require__('system_lib://canvasdraco.node');
		}
	}
	if (typeof CanvasDracoModule === 'undefined') {
		throw new Error('@nativescript/canvas-draco is not supported on this platform');
	}
	loaded = CanvasDracoModule;
	return loaded;
}
