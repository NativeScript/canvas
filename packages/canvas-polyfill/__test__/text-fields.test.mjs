import { test } from 'node:test';
import assert from 'node:assert/strict';
import { fileURLToPath } from 'node:url';
import { build } from 'esbuild';

const core = `
export const unsetValue = Symbol('unset');
export class Observable {
	_l = {};
	addEventListener(type, fn) { (this._l[type] ??= []).push(fn); }
	removeEventListener(type, fn) { this._l[type] = (this._l[type] ?? []).filter((f) => f !== fn); }
	on(type, fn) { this.addEventListener(type, fn); }
	notify(data) { for (const fn of (this._l[data.eventName] ?? []).slice()) fn(data); }
}
export class View extends Observable {
	static layoutChangedEvent = 'layoutChanged';
	static loadedEvent = 'loaded';
	static unloadedEvent = 'unloaded';
	static measureChild() {}
	static layoutChild(parent, child) { child.laidOut = (child.laidOut ?? 0) + 1; }
	isLoaded = false;
	nativeViewProtected = {};
	children = [];
	style = {};
	origin = { x: 0, y: 0 };
	get page() { let view = this; while (view && !(view instanceof Page)) view = view.parent; return view; }
	getLocationRelativeTo(other) { return { x: this.origin.x - other.origin.x, y: this.origin.y - other.origin.y }; }
	getActualSize() { return { width: 300, height: 200 }; }
	setInlineStyle(css) {
		if (/nonsense/.test(css)) throw new Error('bad css');
		for (const part of css.split(/; ?(?!base64)/).filter(Boolean)) { const [name, value] = part.split(/: ?(.*)/); this.style[name.replace(/-(.)/g, (_, c) => c.toUpperCase())] = value; }
	}
	_addView(view) { this.addChild(view); }
	addChild(view) { this.insertChild(view, this.children.length); }
	insertChild(view, at) {
		if (view.parent) throw new Error('already has a parent');
		view.parent = this; this.children.splice(at, 0, view); view._load(this.isLoaded);
	}
	getChildIndex(view) { return this.children.indexOf(view); }
	removeChild(view) { this.children.splice(this.children.indexOf(view), 1); view.parent = undefined; view._load(false); }
	_load(value) { this.isLoaded = value; for (const child of this.children) child._load(value); }
	loadView(view) { view._load(true); }
	unloadView(view) { view._load(false); }
	onLayout() {}
	requestLayout() { this.onLayout(0, 0, 300, 200); }
	getViewById(id) { let found; eachDescendant(this, (view) => { if (view.id === id) found ??= view; return !found; }); return found; }
}
export class ContentView extends View {}
export class StackLayout extends View {}
export class Page extends View {
	isLoaded = true;
	// Only the content, as core's does.
	eachChild(fn) { if (this.children[0]) fn(this.children[0]); }
}
export const eachDescendant = (view, fn) => {
	const visit = (child) => { if (fn(child)) eachDescendant(child, fn); };
	view.eachChild ? view.eachChild(visit) : view.children.forEach(visit);
};
export const frame = { getViewById: () => undefined };
export const Frame = { topmost: () => frame };
export const Utils = { layout: { EXACTLY: 1, makeMeasureSpec: (size) => size } };
export const knownFolders = { currentApp: () => ({ path: '' }) };
export const Device = {};
export class ViewBase {}
`;

const canvas = `
import { View } from '@nativescript/core';
export class Canvas extends View {
	static createCustomView() { return new Canvas(); }
	// From the container, or from the window on desktop.
	getBoundingClientRect() { const from = this.window ?? this.parent.origin; return { left: this.origin.x - from.x, top: this.origin.y - from.y }; }
}
export class FontFaceSet {}
export class DOMMatrix {}
`;

const mason = `
import { View as NSView, eachDescendant } from '@nativescript/core';
class View extends NSView {
	insertBefore(view, next) { this.insertChild(view, next ? this.children.indexOf(next) : this.children.length); }
	getBoundingClientRect() { return { left: this.origin.x, top: this.origin.y, width: 10, height: 5 }; }
}
class Field extends View {
	value = ''; selectionStart = 0; calls = [];
	focus() { this.notify({ eventName: 'focus' }); }
	blur() { this.notify({ eventName: 'blur' }); }
	setSelectionRange(...range) { this.calls.push(range); }
}
module.exports = { View, Div: class extends View {}, Input: class extends Field {}, TextArea: class extends Field {} };
`;

async function load({ installed = true } = {}) {
	const files = { core, canvas, mason, keys: `export const keyCodeOf = (key) => (key === 'Enter' ? 13 : 0);` };
	const names = { '@nativescript/core': 'core', '@nativescript/canvas': 'canvas', '@nativescript/canvas/Canvas/keyCodes': 'keys', '@triniwiz/nativescript-masonkit': 'mason' };
	const stub = 'module.exports = new Proxy({}, { get: (_, name) => (name === "__esModule" ? false : class {}) });';
	const { outputFiles } = await build({
		stdin: {
			contents: `export { Document } from './DOM/Document'; export * from '@nativescript/core'; export { Canvas } from '@nativescript/canvas'; export { HTMLCanvasElement } from './DOM/HTMLCanvasElement';`,
			resolveDir: fileURLToPath(new URL('..', import.meta.url)),
			loader: 'ts',
		},
		bundle: true,
		format: 'esm',
		write: false,
		platform: 'neutral',
		mainFields: ['main'],
		define: { __ANDROID__: 'false', __APPLE__: 'false' },
		plugins: [
			{
				name: 'fakes',
				setup(b) {
					b.onResolve({ filter: /^@nativescript\/|^@triniwiz\// }, ({ path }) => {
						if (path.includes('masonkit') && !installed) return { path, external: true };
						return { path: names[path] ?? 'stub', namespace: 'fake' };
					});
					b.onResolve({ filter: /\/svg|Audio|Video|HTMLImage|querySelector/ }, ({ path, namespace }) => (namespace === 'fake' ? undefined : { path: 'stub', namespace: 'fake' }));
					b.onLoad({ filter: /.*/, namespace: 'fake' }, ({ path }) => ({ contents: files[path] ?? stub, loader: 'js', resolveDir: '/' }));
				},
			},
		],
	});
	globalThis.DOMParser = class {
		parseFromString() {
			return {};
		}
	};
	const module = await import('data:text/javascript;base64,' + Buffer.from(outputFiles[0].text).toString('base64') + '#' + Math.random());
	globalThis.document = new module.Document();

	const page = new module.Page();
	const container = new module.StackLayout();
	const canvasView = new module.Canvas();
	container.origin = { x: 20, y: 40 };
	container.addChild(canvasView);
	page.addChild(container);
	module.frame.currentPage = page;
	return { ...module, page, container, canvasView, layer: () => page.children[1], body: () => page.children[1]?.children[0] };
}

test('fields are Mason views when it is installed, and nothing changes without it', async () => {
	await load();
	const input = document.createElement('input');
	assert.equal(input.tagName, 'INPUT');
	assert.equal(document.createElement('textarea').type, 'textarea');
	input.value = 'a';
	assert.equal(input.nativeElement.value, 'a');
	input.setSelectionRange(0, 1);
	assert.deepEqual(input.nativeElement.calls, [[0, 1]]);

	const { page } = await load({ installed: false });
	const unknown = document.createElement('input');
	assert.equal(unknown.constructor.name, 'HTMLUnknownElement');
	assert.equal(document.body.appendChild(unknown), unknown);
	assert.equal(document.body.appendChild(document.createElement('div')).nodeName, 'DIV');
	assert.equal(page.children.length, 1);
});

test('appendChild puts a field over the canvas, where its container is', async () => {
	const { layer, body } = await load();
	const input = document.createElement('input');
	assert.equal(input.isConnected, false);
	assert.equal(document.body.appendChild(input), input);
	assert.equal(input.isConnected, true);
	assert.equal(input.parentNode, document.body);
	assert.equal(body().children[0], input.nativeElement);
	assert.equal(layer().style.pointerEvents, 'none');
	assert.equal(input.nativeElement.style.pointerEvents, 'auto');
	assert.deepEqual([body().style.left, body().style.top, body().style.width, body().style.height], ['20px', '40px', '300px', '200px']);
	assert.ok(layer().laidOut > 0);

	input.nativeElement.origin = { x: 25, y: 47 };
	body().origin = { x: 20, y: 40 };
	const { x, y, width } = input.getBoundingClientRect();
	assert.deepEqual([x, y, width], [5, 7, 10]);

	document.body.removeChild(input);
	assert.equal(input.isConnected, false);
	assert.equal(input.parentNode, null);
	assert.equal(body().children.length, 0);
	input.remove();
});

test('the layer has the origin of the canvas rect', async () => {
	const { container, body } = await load();
	container.children[0].window = { x: 0, y: -37 };
	document.body.appendChild(document.createElement('input'));
	assert.deepEqual([body().style.left, body().style.top, body().style.width, body().style.height], ['0px', '-37px', '320px', '277px']);
});

test('a field goes to the page being navigated to', async () => {
	const { Page, Canvas, Frame, page } = await load();
	const next = new Page();
	const canvas = new Canvas();
	next.addChild(canvas);
	page.children[0].children.length = 0;
	Frame.topmost()._executingContext = { entry: { resolvedPage: next } };
	document.body.appendChild(document.createElement('input'));
	assert.equal(page.children.length, 1);
	assert.equal(next.children.length, 2);
});

test('a div is shown once a field is in it', async () => {
	const { page, body } = await load();
	const [outer, inner, first, second] = ['div', 'div', 'input', 'textarea'].map((tag) => document.createElement(tag));
	document.body.appendChild(outer);
	outer.appendChild(inner);
	assert.equal(page.children.length, 1);
	inner.appendChild(second);
	inner.insertBefore(first, second);
	assert.equal(body().children[0], outer.nativeElement);
	assert.deepEqual(inner.nativeElement.children, [first.nativeElement, second.nativeElement]);
	assert.equal(outer.contains(first), true);
	assert.throws(() => first.appendChild && inner.appendChild(outer));

	document.body.appendChild(first);
	assert.deepEqual(inner.nativeElement.children, [second.nativeElement]);
	assert.equal(first.parentNode, document.body);
	outer.remove();
	assert.deepEqual(body().children, [first.nativeElement]);
});

test('a field goes to the page of the canvas in use', async () => {
	const { Page, Canvas, HTMLCanvasElement, page } = await load();
	const next = new Page();
	const canvas = new Canvas();
	next.addChild(canvas);
	new HTMLCanvasElement(canvas);
	document.body.appendChild(document.createElement('input'));
	assert.equal(page.children.length, 1);
	assert.equal(next.children.length, 2);
	next.notify({ eventName: 'unloaded' });
	assert.equal(next.children[1].isLoaded, false);
	next.notify({ eventName: 'loaded' });
	assert.equal(next.children[1].isLoaded, true);
});

test('getElementById finds fields made by code and in the page', async () => {
	const { container } = await load();
	const made = document.createElement('input');
	made.id = 'made';
	document.body.appendChild(made);
	assert.equal(document.getElementById('made'), made);
	const existing = document.createElement('textarea').nativeElement;
	delete existing.__domWrapper;
	existing.id = 'existing';
	container.addChild(existing);
	const found = document.getElementById('existing');
	assert.equal(found.tagName, 'TEXTAREA');
	assert.equal(document.getElementById('existing'), found);
	assert.equal(document.getElementById('nothing'), null);
});

test('events have the element as their target', async () => {
	await load();
	const input = document.createElement('input');
	const log = [];
	const listener = (event) => log.push([event.type, event.target === input, event.currentTarget === input, event.keyCode]);
	input.addEventListener('keydown', listener);
	input.addEventListener('keydown', listener);
	const fire = (type, init = {}) => input.nativeElement.notify({ eventName: type, type, target: input.nativeElement, ...init });
	fire('keydown', { key: 'Enter' });
	assert.deepEqual(log.splice(0), [['keydown', true, true, 13]]);
	input.removeEventListener('keydown', listener);
	fire('keydown', { key: 'Enter' });
	assert.equal(log.length, 0);

	input.addEventListener('input', listener, { once: true });
	input.oninput = listener;
	assert.equal(input.oninput, listener);
	fire('input');
	fire('input');
	assert.equal(log.splice(0).length, 3);
	input.oninput = null;
	fire('input');
	assert.equal(log.length, 0);
	input.addEventListener('change', { handleEvent: listener });
	fire('change');
	assert.equal(log.length, 1);
});

test('the focused field is document.activeElement until the canvas is pressed', async () => {
	const { canvasView } = await load();
	const input = document.createElement('input');
	document.body.appendChild(input);
	assert.equal(document.activeElement, document.body);
	input.focus();
	assert.equal(document.activeElement, input);
	canvasView.notify({ eventName: 'mousedown', defaultPrevented: true });
	assert.equal(document.activeElement, input);
	canvasView.notify({ eventName: 'mousedown', defaultPrevented: false });
	assert.equal(document.activeElement, document.body);
	input.focus();
	input.remove();
	assert.equal(document.activeElement, document.body);
});

test('styles are CSS text and read back as written', async () => {
	const { unsetValue } = await load();
	const { style, nativeElement } = document.createElement('input');
	style.fontSize = '20px';
	style.setProperty('background-color', 'red');
	assert.deepEqual([style.fontSize, style.getPropertyValue('font-size'), style.backgroundColor, style.width], ['20px', '20px', 'red', '']);
	assert.equal(nativeElement.style.backgroundColor, 'red');
	style.color = 'nonsense';
	assert.equal(style.color, '');
	style.cssText = 'position: absolute; background: url(data:image/png;base64,AA) !important';
	assert.equal(style.position, 'absolute');
	assert.equal(style.background, 'url(data:image/png;base64,AA)');
	assert.equal(style.fontSize, '');
	assert.equal(nativeElement.style.fontSize, unsetValue);
	style.position = '';
	assert.equal(style.length, 1);
});

test('attributes set the matching property', async () => {
	await load();
	const input = document.createElement('input');
	input.setAttribute('maxlength', 5);
	input.setAttribute('readonly', '');
	input.setAttribute('value', 'start');
	input.setAttribute('id', 'name');
	input.className = 'field';
	assert.deepEqual([input.maxLength, input.readOnly, input.defaultValue, input.id, input.nativeElement.id], ['5', true, 'start', 'name', 'name']);
	assert.equal(input.nativeElement.className, 'field');
	assert.equal(input.getAttribute('maxLength'), '5');
	input.removeAttribute('readonly');
	assert.equal(input.readOnly, false);
	assert.equal(input.hasAttribute('readonly'), false);
	assert.equal(input.getAttribute('readonly'), null);
});
