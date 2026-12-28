import { Canvas } from '@nativescript/canvas';
import { GridLayout } from '@nativescript/core';
import { suite, test, ok, equal, rejects, makeCanvas, getPageCanvas } from './harness';

const wait = (ms: number) => new Promise<void>((resolve) => setTimeout(resolve, ms));

type Pointer = { ptrId?: number; pointerType?: string; button?: number; buttons?: number; [key: string]: unknown };

function send(canvas: Canvas, event: string, x: number, y = 1, pointer: Pointer = {}) {
	const data = { ptrId: 7, x, y, isPrimary: true, ...pointer };
	(canvas as any)._handleEvents(event === 'move' ? { event, pointers: [data] } : { event, ...data });
}

function tap(canvas: Canvas, x: number, y = 1, pointer: Pointer = {}) {
	send(canvas, 'down', x, y, pointer);
	send(canvas, 'up', x, y, pointer);
}

function record(canvas: Canvas, types: string[], describe: (event: any) => string) {
	const seen: string[] = [];
	for (const type of types) {
		canvas.addEventListener(type, (event: any) => seen.push(describe(event)));
	}
	return seen;
}

const CLICKS = ['click', 'dblclick', 'auxclick', 'contextmenu'];
const TOUCHES = ['pointerdown', 'pointermove', 'pointerup', 'pointercancel', 'pointerenter', 'pointerleave', 'mousedown', 'mousemove', 'mouseup', 'touchstart', 'touchend'];

/** The live canvas covers the page while `body` runs. */
async function withLiveCanvas(body: (canvas: Canvas) => Promise<void>) {
	const canvas = new Canvas();
	GridLayout.setRowSpan(canvas, 9);
	const layout = getPageCanvas().parent as GridLayout;
	layout.addChild(canvas);
	try {
		canvas.getContext('2d').fillRect(0, 0, 10, 10);
		await wait(500);
		await body(canvas);
	} finally {
		layout.removeChild(canvas);
	}
}

export function registerInputSpec() {
	suite('input.click', () => {
		test('a tap clicks, two make a double click', () => {
			const canvas = makeCanvas();
			const seen = record(canvas, CLICKS, (event) => `${event.type} ${event.detail} ${event.clientX},${event.clientY}`);
			tap(canvas, 5, 6);
			tap(canvas, 6, 6);
			equal(seen.join('|'), 'click 1 5,6|click 2 6,6|dblclick 2 6,6');
		});

		test('a drag, a cancelled touch and a second finger do not click', () => {
			const canvas = makeCanvas();
			const seen = record(canvas, CLICKS, (event) => event.type);
			send(canvas, 'down', 0);
			send(canvas, 'move', 40);
			send(canvas, 'up', 40);
			send(canvas, 'down', 0);
			send(canvas, 'cancel', 0);
			send(canvas, 'down', 0);
			send(canvas, 'down', 30, 1, { ptrId: 8 });
			send(canvas, 'up', 30, 1, { ptrId: 8 });
			send(canvas, 'up', 0);
			equal(seen.join(), '');
		});

		test('a finger may wander a little, a mouse may drag', () => {
			const canvas = makeCanvas();
			const seen = record(canvas, ['click'], (event) => event.pointerType);
			send(canvas, 'down', 0);
			send(canvas, 'move', 6);
			send(canvas, 'up', 6);
			const mouse = { pointerType: 'mouse', button: 0, buttons: 1 };
			send(canvas, 'down', 50, 1, mouse);
			send(canvas, 'move', 90, 1, mouse);
			send(canvas, 'up', 90, 1, { ...mouse, buttons: 0 });
			equal(seen.join(), 'touch,mouse');
		});

		test('other mouse buttons raise auxclick and contextmenu', () => {
			const canvas = makeCanvas();
			const seen = record(canvas, ['pointerdown', ...CLICKS], (event) => `${event.type} ${event.button}`);
			tap(canvas, 1, 1, { pointerType: 'mouse', button: 2, buttons: 2 });
			tap(canvas, 1, 1, { pointerType: 'mouse', button: 1, buttons: 4 });
			equal(seen.join(), 'pointerdown 2,contextmenu 2,auxclick 2,pointerdown 1,auxclick 1');
		});
	});

	suite('input.events', () => {
		test('a mouse raises no touch events, a finger does', () => {
			const canvas = makeCanvas();
			const seen = record(canvas, ['touchstart', 'touchmove', 'touchend', 'mousedown'], (event) => event.type);
			for (const pointerType of ['mouse', 'touch']) {
				send(canvas, 'down', 1, 1, { pointerType, buttons: 1 });
				send(canvas, 'move', 2, 1, { pointerType, buttons: 1 });
				send(canvas, 'up', 2, 1, { pointerType, buttons: 0 });
			}
			equal(seen.join(), 'mousedown,touchstart,mousedown,touchmove,touchend');
		});

		test('a wheel event has its position, deltas and modifiers', () => {
			const canvas = makeCanvas();
			const seen = record(canvas, ['wheel'], (event) => [event.clientX, event.clientY, event.deltaX, event.deltaY, event.deltaMode, event.ctrlKey, event.DOM_DELTA_PIXEL].join());
			send(canvas, 'wheel', 3, 4, { deltaX: 0, deltaY: 64, deltaMode: 0, ctrlKey: true });
			equal(seen.join('|'), '3,4,0,64,0,true,0');
		});

		test('a pen reports pressure and tilt, a finger half pressure', () => {
			const canvas = makeCanvas();
			const seen = record(canvas, ['pointerdown', 'pointerup'], (event) => [event.pointerType, event.pressure, event.tiltX, event.tiltY].join());
			tap(canvas, 1, 1, { pointerType: 'pen', pressure: 0.25, tiltX: 10, tiltY: -20 });
			tap(canvas, 1);
			equal(seen.join('|'), 'pen,0.25,10,-20|pen,0,10,-20|touch,0.5,0,0|touch,0,0,0');
		});

		test('keys have keyCode, which, location and modifiers', () => {
			const canvas = makeCanvas();
			const seen = record(canvas, ['keydown'], (event) => [event.key, event.keyCode, event.which, event.location, event.getModifierState('Shift')].join());
			const press = (key: string, code: string, shiftKey = false) => (canvas as any)._handleEvents({ event: 'key', phase: 'down', key, code, shiftKey });
			press('a', 'KeyA');
			press('A', 'KeyA', true);
			press('ArrowLeft', 'ArrowLeft');
			press(' ', 'Space');
			press('Enter', 'NumpadEnter');
			press('Shift', 'ShiftRight');
			press('F5', 'F5');
			equal(seen.join('|'), 'a,65,65,0,false|A,65,65,0,true|ArrowLeft,37,37,0,false| ,32,32,0,false|Enter,13,13,3,false|Shift,16,16,2,true|F5,116,116,0,false');
		});
	});

	suite('input.fullscreen', () => {
		test('the page fills the screen and comes back', async () => {
			const page = getPageCanvas().page;
			const hidden = page.actionBarHidden;
			const canvas = document.createElement('canvas') as any;
			canvas.nativeElement = getPageCanvas();
			const events: any[] = [];
			const changed = (event) => events.push(document.fullscreenElement);
			document.addEventListener('fullscreenchange', changed);
			const height = getPageCanvas().getBoundingClientRect().height;
			try {
				ok(document.fullscreenEnabled);
				equal(document.fullscreenElement, null);
				await canvas.requestFullscreen();
				ok(document.fullscreenElement === canvas);
				equal(page.actionBarHidden, true);
				await wait(600);
				console.log(`SPEC|fullscreen|${height} -> ${getPageCanvas().getBoundingClientRect().height}`);
				await wait(1500);
				await document.exitFullscreen();
				equal(document.fullscreenElement, null);
				equal(page.actionBarHidden, hidden);
				equal(events.length, 2);
				ok(events[0] === canvas && events[1] === null);
				await rejects(document.exitFullscreen());
			} finally {
				document.removeEventListener('fullscreenchange', changed);
			}
		});

		test('a canvas that is not on the page is refused', async () => {
			let error = 0;
			const failed = () => error++;
			document.addEventListener('fullscreenerror', failed);
			await rejects(makeCanvas().requestFullscreen());
			document.removeEventListener('fullscreenerror', failed);
			equal(error, 1);
		});
	});

	// Driven from outside: a keyboard, a mouse and touches.
	suite('input.live', () => {
		test('logs input for 20 seconds', () =>
			withLiveCanvas(async (canvas) => {
				let last = '';
				const log = (event: any) => {
					const parts = [event.type, event.pointerType, event.pointerId, event.button, event.buttons, event.key, event.code, event.keyCode, event.deltaX, event.deltaY];
					const line = [...parts.map((part) => part ?? ''), ['shift', 'ctrl', 'alt', 'meta'].filter((name) => event[`${name}Key`]).join('+')].join(' ');
					if (line !== last) {
						console.log(`SPEC|live|${line} @${Math.round(event.clientX ?? -1)},${Math.round(event.clientY ?? -1)}`);
					}
					last = line;
				};
				for (const type of [...TOUCHES, ...CLICKS, 'wheel']) {
					canvas.addEventListener(type, log);
				}
				document.addEventListener('keydown', log);
				document.addEventListener('keyup', log);
				console.log('SPEC|live|ready');
				await wait(20000);
				document.removeEventListener('keydown', log);
				document.removeEventListener('keyup', log);
			}));
	});

	suite('input.leave', () => {
		test('Escape or Back leaves full screen', async () => {
			const canvas = getPageCanvas();
			await canvas.requestFullscreen();
			console.log('SPEC|live|ready');
			for (let i = 0; i < 100 && document.fullscreenElement; i++) {
				await wait(100);
			}
			equal(document.fullscreenElement, null);
			ok(canvas.page.isLoaded, 'the page stays');
		});
	});
}
