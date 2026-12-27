import { test } from 'node:test';
import assert from 'node:assert/strict';
import { fileURLToPath } from 'node:url';
import { build } from 'esbuild';

const fakes = {
	'@nativescript/core': `
		export const Utils = { isNullOrUndefined: (v) => v === null || v === undefined, isObject: (v) => typeof v === 'object' };
		export const knownFolders = { currentApp: () => ({ path: '/app' }) }, path = {}, File = {};
		export const unsetValue = Symbol('unset');
		export class Image {}
		export const Screen = {};
		export class Style { get width() { return this._w; } set width(v) { this._w = v === unsetValue ? 'auto' : v; } }
		export class Observable {
			listeners = {};
			addEventListener(name, fn) { if (typeof name !== 'string') throw new TypeError('Event name must be a string.'); (this.listeners[name] ||= []).push(fn); }
			removeEventListener(name, fn) { this.listeners[name] = (this.listeners[name] || []).filter((other) => other !== fn); }
			notify(data) { (this.listeners[data.eventName] || []).forEach((fn) => fn(data)); }
		}`,
	'@nativescript/canvas': `
		export class Canvas {}
		export class TextDecoder {}
		export class ImageAsset {
			async fromFile(path) { return (this.width = path.endsWith('missing.png') ? 0 : 4) > 0; }
			async loadSvg() { return false; }
		}`,
	'@nativescript/canvas-svg': 'export class Svg {}',
	'./HTMLElement': 'export class HTMLElement { dispatchEvent() {} }',
	'@nativescript/canvas/helpers': 'export const Helpers = { initialize() {} };',
	'../http/http': 'export class Http { request(options) { return globalThis.request(options); } }',
	'../file/file': 'export const FileManager = {};',
};

async function load(source, define = {}) {
	const { outputFiles } = await build({
		stdin: { contents: source, resolveDir: fileURLToPath(new URL('..', import.meta.url)), loader: 'ts' },
		bundle: true,
		format: 'esm',
		write: false,
		platform: 'neutral',
		define: { __ANDROID__: 'false', __APPLE__: 'false', ...define },
		plugins: [
			{
				name: 'fakes',
				setup(b) {
					b.onResolve({ filter: /.*/ }, ({ path }) => (path in fakes ? { path, namespace: 'fake' } : undefined));
					b.onLoad({ filter: /.*/, namespace: 'fake' }, ({ path }) => ({ contents: fakes[path], loader: 'js' }));
				},
			},
		],
	});
	return import('data:text/javascript;base64,' + Buffer.from(outputFiles[0].text).toString('base64'));
}

const { TNSXMLHttpRequest } = await load(`export * from './async/xhr/TNSXMLHttpRequest';`);

function run(respond, start = (xhr) => xhr.send()) {
	globalThis.request = (options) => {
		let cancel;
		const promise = new Promise((resolve, reject) => {
			cancel = () => reject({ type: 0 });
			setImmediate(() => respond(options, resolve, reject));
		});
		return Object.assign(promise, { cancel });
	};
	return new Promise((resolve) => {
		const seen = [];
		const xhr = new TNSXMLHttpRequest();
		for (const type of ['readystatechange', 'loadstart', 'load', 'error', 'abort', 'timeout', 'loadend']) {
			const record = (via) => (event) => {
				assert.equal(event.type, type);
				assert.equal(event.target, xhr);
				seen.push(`${via}${type}${type === 'readystatechange' ? xhr.readyState : ''}`);
			};
			xhr[`on${type}`] = record('on');
			xhr.addEventListener(type, record(''));
		}
		xhr.addEventListener('loadend', () => setImmediate(() => resolve({ xhr, seen })));
		xhr.open('GET', 'https://example.com/a.bin');
		xhr.responseType = 'arraybuffer';
		start(xhr);
	});
}
const both = (...types) => types.flatMap((type) => [`on${type}`, type]);

test('a request raises its events in order, to listeners and on* handlers', async () => {
	const body = new Uint8Array([1, 2, 3]).buffer;
	const { xhr, seen } = await run((options, resolve) => {
		options.onLoading();
		options.onHeaders({ status: 200, headers: { a: 'b' } });
		resolve({ statusCode: 200, content: body, url: 'https://example.com/a.bin' });
	});
	assert.deepEqual(seen, both('readystatechange1', 'loadstart', 'readystatechange2', 'readystatechange3', 'readystatechange4', 'load', 'loadend'));
	assert.equal(xhr.status, 200);
	assert.equal(xhr.response, body);
});

test('a failed request is done before it raises error', async () => {
	const { xhr, seen } = await run((_, _resolve, reject) => reject(new Error('offline')));
	assert.deepEqual(seen, both('readystatechange1', 'readystatechange4', 'error', 'loadend'));
	assert.equal(xhr.readyState, 4);
});

test('Style has the CSSStyleDeclaration methods', async () => {
	const { Style, Canvas } = await load(`import './style'; export { Style } from '@nativescript/core'; export { Canvas } from '@nativescript/canvas';`);
	const style = new Style();
	style.touchAction = 'none';
	assert.equal(style.getPropertyValue('touch-action'), 'none');
	assert.equal(style.getPropertyPriority('touch-action'), '');
	style.setProperty('touch-action', undefined, '');
	assert.equal(style.touchAction, '');
	style.width = { value: 0.5, unit: '%' };
	assert.equal(style.getPropertyValue('width'), '50%');
	assert.equal(style.removeProperty('width'), '50%');
	assert.equal(style.width, 'auto');

	style.width = '402px';
	assert.equal(style.width, '402px');
	const canvas = new Style();
	canvas.view = new Canvas();
	canvas.width = '402px';
	assert.equal(canvas.width, 402);
	canvas.width = '50%';
	assert.equal(canvas.width, '50%');
});

test('listeners take any event name and ignore null', async () => {
	const { EventTarget, Observable } = await load(`export * from './DOM/EventTarget'; export { Observable } from '@nativescript/core';`);
	const target = new EventTarget();
	const emitter = new Observable();
	target._emitter = new WeakRef(emitter);
	let calls = 0;
	const listener = () => calls++;
	target.addEventListener(undefined, listener);
	target.addEventListener('undefined', null);
	target.dispatchEvent({ type: 'undefined' });
	assert.equal(calls, 1);
	target.removeEventListener(undefined, listener);
	target.dispatchEvent({ type: 'undefined' });
	assert.equal(calls, 1);
});

test('fetch serves app files and data: URLs, and leaves the rest alone', async () => {
	const remote = globalThis.fetch;
	const { Request } = globalThis;
	const passed = [];
	globalThis.fetch = async (input) => (passed.push(input), new Response('remote'));
	globalThis.CanvasModule = {
		readFile: (path, done) => (path.endsWith('missing.bin') ? done(new Error('not found')) : done(null, { buffer: new TextEncoder().encode(path).buffer, mime: 'image/png' })),
	};
	try {
		await load(`import './localFetch';`);
		const text = async (input) => (await fetch(input)).text();
		assert.equal(await text('~/a.png'), '/app/a.png');
		assert.equal(await text('/docs/a.png'), '/docs/a.png');
		assert.equal(await text('file:///docs/a%20b.png'), '/docs/a b.png');
		assert.equal(await text(new globalThis.Request('~/a.png')), '/app/a.png');
		assert.equal((await fetch('~/a.png')).headers.get('content-type'), 'image/png');
		assert.equal(await text('data:text/plain,hi%20there'), 'hi there');
		await assert.rejects(fetch('~/missing.bin'), TypeError);
		assert.deepEqual(passed, []);
		assert.equal(await text('https://example.com/a'), 'remote');
		assert.deepEqual(passed, ['https://example.com/a']);
	} finally {
		Object.assign(globalThis, { fetch: remote, Request });
	}
});

test('an image that cannot be loaded raises error, not load', async () => {
	globalThis.DOMParser ??= class {
		parseFromString() {
			return { documentElement: {} };
		}
	};
	const { HTMLImageElement } = await load(`export * from './DOM/HTMLImageElement';`);
	const settle = (src) =>
		new Promise((resolve) => {
			const image = new HTMLImageElement();
			image.onload = () => resolve(['load', image.complete, image.width]);
			image.onerror = () => resolve(['error', image.complete, image.width]);
			image.src = src;
		});
	assert.deepEqual(await settle('~/a.png'), ['load', true, 4]);
	assert.deepEqual(await settle('~/missing.png'), ['error', false, 0]);
});
