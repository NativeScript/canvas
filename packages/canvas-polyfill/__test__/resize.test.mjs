import { test } from 'node:test';
import assert from 'node:assert/strict';
import { load } from './fake-core.mjs';

test('desktop: innerWidth and innerHeight follow the window after a resize', async () => {
	const { Screen, Application } = await load('resize', { __WINDOWS__: 'true' });
	let resizes = 0;
	window.addEventListener('resize', () => resizes++);
	Screen.mainScreen.widthDIPs = 1536;
	Screen.mainScreen.heightDIPs = 864;
	Application.raise('orientationChanged', { newValue: 'landscape' });
	assert.equal(window.innerWidth, 1536);
	assert.equal(window.innerHeight, 864);
	assert.equal(window.clientWidth, 1536);
	assert.equal(window.clientHeight, 864);
	assert.equal(resizes, 1);
});

test('desktop: a size the page assigned stays through a resize', async () => {
	const { Screen, Application } = await load('resize', { __LINUX__: 'true' });
	window.innerWidth = 1136.8;
	window.innerHeight = 554.4;
	Screen.mainScreen.widthDIPs = 1000;
	Application.raise('orientationChanged', { newValue: 'landscape' });
	assert.equal(window.innerWidth, 1136.8);
	assert.equal(window.innerHeight, 554.4);
});

test('mobile: the metrics are the window, and the screen before there is one', async () => {
	const { nativeWindow } = await load('resize');
	assert.equal(window.innerWidth, 1920);
	nativeWindow.bounds.size = { width: 507, height: 1366 };
	assert.equal(window.innerWidth, 507);
	assert.equal(window.innerHeight, 1366);
});

test('mobile: a rotation fires resize once the window is laid out, then orientationchange stays single', async () => {
	const { nativeWindow, Application, View } = await load('resize');
	nativeWindow.bounds.size = { width: 400, height: 800 };
	const root = new View();
	Application.raise('initRootView', { rootView: root });
	root.place(0, 0, 400, 800);
	const seen = [];
	window.addEventListener('resize', () => seen.push(`resize ${window.innerWidth}x${window.innerHeight}`));
	window.addEventListener('orientationchange', () => seen.push(`orientationchange ${window.orientation}`));
	Application.raise('orientationChanged', { newValue: 'landscape' });
	nativeWindow.bounds.size = { width: 800, height: 400 };
	root.place(0, 0, 800, 400);
	root.place(0, 0, 800, 400);
	assert.deepEqual(seen, ['orientationchange 90', 'resize 800x400']);
});

test('mobile: split screen fires resize, on window.onresize too', async () => {
	const { nativeWindow, Application, View } = await load('resize');
	nativeWindow.bounds.size = { width: 1024, height: 768 };
	const root = new View();
	Application.raise('initRootView', { rootView: root });
	root.place(0, 0, 1024, 768);
	let handled = 0;
	window.onresize = () => handled++;
	nativeWindow.bounds.size = { width: 512, height: 768 };
	root.place(0, 0, 512, 768);
	assert.equal(handled, 1);
	assert.equal(window.innerWidth, 512);
});

test('mobile: only the current root view is watched', async () => {
	const { Application, View } = await load('resize');
	const first = new View();
	const second = new View();
	Application.raise('initRootView', { rootView: first });
	Application.raise('initRootView', { rootView: second });
	assert.equal(first.count('layoutChanged'), 0);
	assert.equal(second.count('layoutChanged'), 1);
});
