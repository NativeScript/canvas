import { fileURLToPath } from 'node:url';
import { build } from 'esbuild';

const fakeCore = `
export class Observable {
	constructor() { this._l = new Map(); }
	on(name, fn) { this._l.set(name, [...(this._l.get(name) ?? []), fn]); }
	off(name, fn) { this._l.set(name, (this._l.get(name) ?? []).filter((f) => f !== fn)); }
	addEventListener(name, fn) { this.on(name, fn); }
	removeEventListener(name, fn) { this.off(name, fn); }
	notify(data) { for (const fn of this._l.get(data.eventName) ?? []) fn(data); }
	count(name) { return (this._l.get(name) ?? []).length; }
}
export class View extends Observable {
	constructor(x = 0, y = 0, width = 0, height = 0) { super(); this.isLoaded = true; this.place(x, y, width, height); }
	place(x, y, width, height) { this.frame = { x, y, width, height }; this.notify({ eventName: 'layoutChanged' }); }
	getLocationInWindow() { return { x: this.frame.x, y: this.frame.y }; }
	getActualSize() { return { width: this.frame.width, height: this.frame.height }; }
}
View.layoutChangedEvent = 'layoutChanged';
View.loadedEvent = 'loaded';
View.unloadedEvent = 'unloaded';
export class ScrollView extends View {}
ScrollView.scrollEvent = 'scroll';
export const Screen = { mainScreen: { widthDIPs: 1920, heightDIPs: 1080, scale: 1 } };
export const nativeWindow = { bounds: { size: { width: 0, height: 0 } } };
export const Utils = { ios: { getWindow: () => nativeWindow }, android: { getApplicationContext: () => ({}) } };
class App extends Observable {
	getRootView() { return this.root; }
	raise(eventName, data) { this.notify({ eventName, ...data }); }
}
export const Application = Object.assign(new App(), {
	orientationChangedEvent: 'orientationChanged',
	initRootViewEvent: 'initRootView',
	suspendEvent: 'suspend',
	resumeEvent: 'resume',
	backgroundEvent: 'background',
	foregroundEvent: 'foreground',
	android: new Observable(),
});
`;

/** Loads a polyfill module against a fake core, with a fresh window EventTarget. */
export async function load(module, define = { __APPLE__: 'true', __ANDROID__: 'false' }) {
	for (const name of ['__TNS_BROWSER_POLYFILL_RESIZE', '__TNS_BROWSER_POLYFILL_VISIBILITY', 'screen', 'orientation', 'matchMedia', 'onresize']) {
		delete globalThis[name];
	}
	const target = new EventTarget();
	for (const method of ['addEventListener', 'removeEventListener', 'dispatchEvent']) {
		globalThis[method] = target[method].bind(target);
	}
	globalThis.window = globalThis;
	const entry = fileURLToPath(new URL(`../${module}.ts`, import.meta.url));
	const { outputFiles } = await build({
		stdin: {
			contents: `export * from ${JSON.stringify(entry)}; export * from '@nativescript/core';`,
			resolveDir: fileURLToPath(new URL('.', import.meta.url)),
			loader: 'ts',
		},
		bundle: true,
		format: 'esm',
		write: false,
		platform: 'neutral',
		define: { __APPLE__: 'false', __ANDROID__: 'false', ...define },
		plugins: [
			{
				name: 'fake-core',
				setup(b) {
					b.onResolve({ filter: /^@nativescript\/core$/ }, () => ({ path: 'core', namespace: 'fake' }));
					b.onLoad({ filter: /.*/, namespace: 'fake' }, () => ({ contents: fakeCore, loader: 'js' }));
				},
			},
		],
	});
	return import('data:text/javascript;base64,' + Buffer.from(outputFiles[0].text).toString('base64') + '#' + Math.random());
}
