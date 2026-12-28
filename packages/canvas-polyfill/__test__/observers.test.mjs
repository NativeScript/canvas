import { test } from 'node:test';
import assert from 'node:assert/strict';
import { load } from './fake-core.mjs';

const tick = () => new Promise((resolve) => setImmediate(resolve));
globalThis.requestAnimationFrame = (fn) => setImmediate(fn);
globalThis.cancelAnimationFrame = (id) => clearImmediate(id);

test('ResizeObserver reports the first size, then changes only', async () => {
	globalThis.devicePixelRatio = 3;
	const { ResizeObserver, View } = await load('ResizeObserver');
	const view = new View(0, 0, 100.5, 50);
	const element = { nativeElement: view };
	const seen = [];
	const observer = new ResizeObserver((entries) => entries.forEach((e) => seen.push([e.target === element, e.contentRect.width, e.contentRect.height, e.devicePixelContentBoxSize[0].inlineSize])));
	observer.observe(element);
	await tick();
	view.place(10, 0, 100.5, 50);
	await tick();
	view.place(0, 0, 120, 60);
	view.place(0, 0, 200, 60);
	await tick();
	assert.deepEqual(seen, [
		[true, 100.5, 50, 302],
		[true, 200, 60, 600],
	]);
	observer.disconnect();
	assert.equal(view.count('layoutChanged'), 0);
	delete globalThis.devicePixelRatio;
});

test('ResizeObserver says nothing about an element without a size', async () => {
	const { ResizeObserver, View } = await load('ResizeObserver');
	let calls = 0;
	new ResizeObserver(() => calls++).observe(new View());
	await tick();
	assert.equal(calls, 0);
});

test('IntersectionObserver follows scrolling, thresholds and unloading', async () => {
	const { IntersectionObserver, View, ScrollView, nativeWindow } = await load('IntersectionObserver');
	nativeWindow.bounds.size = { width: 400, height: 800 };
	const scroller = new ScrollView(0, 100, 400, 300);
	const view = new View(0, 500, 100, 100);
	view.parent = scroller;
	const seen = [];
	const observer = new IntersectionObserver((entries) => entries.forEach((e) => seen.push([e.isIntersecting, e.intersectionRatio])), { threshold: [0, 0.5, 1] });
	const scrollTo = async (y) => {
		view.frame.y = y;
		scroller.notify({ eventName: 'scroll' });
		await tick();
	};
	observer.observe(view);
	await tick();
	await scrollTo(375);
	await scrollTo(360);
	await scrollTo(340);
	await scrollTo(200);
	view.isLoaded = false;
	view.notify({ eventName: 'unloaded' });
	await tick();
	assert.deepEqual(seen, [
		[false, 0],
		[true, 0.25],
		[true, 0.6],
		[true, 1],
		[false, 0],
	]);
	observer.unobserve(view);
	assert.equal(scroller.count('scroll'), 0);
	assert.equal(view.count('layoutChanged') + view.count('loaded') + view.count('unloaded'), 0);
});

test('IntersectionObserver rootMargin grows the root', async () => {
	const { IntersectionObserver, View, nativeWindow } = await load('IntersectionObserver');
	nativeWindow.bounds.size = { width: 400, height: 800 };
	const results = [];
	for (const rootMargin of ['0px', '0px 0px 10%', '50px']) {
		const observer = new IntersectionObserver((entries) => results.push(entries[0].isIntersecting), { rootMargin });
		observer.observe(new View(0, 840, 100, 100));
		await tick();
	}
	assert.deepEqual(results, [false, true, true]);
	assert.throws(() => new IntersectionObserver(() => {}, { rootMargin: '1em' }), { name: 'SyntaxError' });
	assert.throws(() => new IntersectionObserver(() => {}, { threshold: 2 }), RangeError);
});
