import { Utils } from '@nativescript/core';
import { suite, test, ok, equal, getPageCanvas } from './harness';

const g = global as any;

const wait = (ms: number) => new Promise<void>((resolve) => setTimeout(resolve, ms));

async function until(condition: () => boolean, what: string) {
	for (let i = 0; i < 40 && !condition(); i++) {
		await wait(50);
	}
	ok(condition(), what);
}

const near = (actual: number, expected: number, what: string) => ok(Math.abs(actual - expected) <= 1, `${what}: ${actual}, not ${expected}`);

/** The native text widget in `view`. */
function nativeField(view: any): any {
	if (!view) {
		return null;
	}
	if (__ANDROID__) {
		if (view instanceof android.widget.EditText) {
			return view;
		}
		for (let i = 0; i < (view.getChildCount?.() ?? 0); i++) {
			const found = nativeField(view.getChildAt(i));
			if (found) {
				return found;
			}
		}
		return null;
	}
	if (view instanceof UITextView || view instanceof UITextField) {
		return view;
	}
	for (let i = 0; i < view.subviews.count; i++) {
		const found = nativeField(view.subviews.objectAtIndex(i));
		if (found) {
			return found;
		}
	}
	return null;
}

/** Enters text as the on-screen keyboard does. */
function type(element: any, text: string) {
	const field = nativeField(element.nativeElement.nativeViewProtected);
	if (__ANDROID__) {
		field.onCreateInputConnection(new android.view.inputmethod.EditorInfo()).commitText(text, 1);
	} else if (!field.delegate || field.delegate.textViewShouldChangeTextInRangeReplacementText(field, field.selectedRange, text)) {
		field.insertText(text);
	}
}

/** Whether a touch at x, y in the canvas's container goes to `element`. */
function hits(element: any, x: number, y: number): boolean {
	const container: any = getPageCanvas().parent;
	const layer = element.nativeElement.parent.parent;
	const origin = container.getLocationRelativeTo(layer);
	x += origin.x;
	y += origin.y;
	if (__ANDROID__) {
		const now = android.os.SystemClock.uptimeMillis();
		const send = (action: number) => {
			const event = android.view.MotionEvent.obtain(now, now, action, Utils.layout.toDevicePixels(x), Utils.layout.toDevicePixels(y), 0);
			const taken = layer.nativeViewProtected.dispatchTouchEvent(event);
			event.recycle();
			return taken;
		};
		const taken = send(android.view.MotionEvent.ACTION_DOWN);
		send(android.view.MotionEvent.ACTION_CANCEL);
		return taken;
	}
	return !!layer.nativeViewProtected.hitTestWithEvent(CGPointMake(x, y), null);
}

function place(tag: string, css = 'position:absolute;left:30px;top:40px;width:120px;height:32px') {
	const element = g.document.createElement(tag);
	element.style.cssText = css;
	return element;
}

export function registerTextFieldSpec() {
	// Mason is optional.
	if (g.document?.createElement('input')?.constructor?.name === 'HTMLUnknownElement') {
		return;
	}
	const body = () => g.document.body;
	const mobile = !!__ANDROID__ || !!__IOS__;

	suite('textfields', () => {
		test('a field is where its CSS says, in CSS pixels from the origin of the canvas rect', async () => {
			const input = place('input');
			equal(body().appendChild(input), input);
			await until(() => input.getBoundingClientRect().width > 0, 'laid out');
			const { left, top, width, height } = input.getBoundingClientRect();
			near(left, 30, 'left');
			near(top, 40, 'top');
			near(width, 120, 'width');
			near(height, 32, 'height');
			input.style.left = '60px';
			await until(() => Math.abs(input.getBoundingClientRect().left - 60) <= 1, 'moved');
			const canvas = getPageCanvas() as any;
			const rect = canvas.getBoundingClientRect();
			input.style.left = `${rect.left}px`;
			input.style.top = `${rect.top}px`;
			await until(() => Math.abs(input.getBoundingClientRect().top - rect.top) <= 1, 'moved to the canvas');
			near(input.nativeElement.getLocationInWindow().x, canvas.getLocationInWindow().x, 'x of the canvas');
			near(input.nativeElement.getLocationInWindow().y, canvas.getLocationInWindow().y, 'y of the canvas');
			input.remove();
			equal(input.isConnected, false);
			ok(!input.nativeElement.isLoaded, 'unloaded');
		});

		test('focus, activeElement and leaving by a press on the canvas', async () => {
			const input = place('input');
			const log: string[] = [];
			input.addEventListener('focus', (event) => log.push(`focus ${event.target === input}`));
			input.onblur = () => log.push('blur');
			body().appendChild(input);
			await until(() => input.nativeElement.isLoaded, 'loaded');
			input.focus();
			await until(() => g.document.activeElement === input, 'focused');
			const canvas = getPageCanvas() as any;
			for (const event of ['down', 'up']) {
				canvas._handleEvents({ event, ptrId: 5, x: 1, y: 1, isPrimary: true, pointerType: 'touch' });
			}
			await until(() => g.document.activeElement === body(), 'left');
			equal(log.join(), 'focus true,blur');
			input.remove();
		});

		test('the selection', async () => {
			for (const tag of ['input', 'textarea']) {
				const field = place(tag);
				field.value = 'hello';
				field.setSelectionRange(1, 3);
				body().appendChild(field);
				await until(() => field.nativeElement.isLoaded, 'loaded');
				equal(`${field.selectionStart},${field.selectionEnd}`, '1,3', `${tag}, set before it is shown`);
				field.setRangeText('EL');
				equal(field.value, 'hELlo');
				field.selectionStart = field.selectionEnd = 5;
				equal(`${field.selectionStart},${field.selectionEnd}`, '5,5');
				field.focus();
				await wait(100);
				field.select();
				equal(`${field.selectionStart},${field.selectionEnd}`, '0,5', `${tag}, with the focus`);
				field.blur();
				field.remove();
			}
		});

		test('a field in a div, with styles', async () => {
			const div = place('div', 'position:absolute;left:10px;top:120px;width:200px;height:100px;background-color:#222');
			body().appendChild(div);
			ok(!div.nativeElement.isLoaded, 'not shown while it is empty');
			const area = place('textarea', 'width:100%;height:60px;border:none;font-size:18px;color:white;background:transparent;outline:none;resize:none');
			div.appendChild(area);
			area.value = 'one\ntwo';
			await until(() => area.getBoundingClientRect().width > 0, 'laid out');
			near(area.getBoundingClientRect().width, 200, 'width');
			near(area.getBoundingClientRect().top, 120, 'top');
			equal(area.style.fontSize, '18px');
			equal(area.value, 'one\ntwo');
			equal(area.parentNode, div);
			div.remove();
			equal(area.isConnected, false);
		});

		if (mobile) {
			test('typing raises beforeinput and input, with what was typed', async () => {
				for (const tag of ['input', 'textarea']) {
					const field = place(tag);
					const log: string[] = [];
					for (const name of ['beforeinput', 'input']) {
						field.addEventListener(name, (event) => log.push([name, event.data, event.inputType, event.target.value, event.isComposing].join(' ')));
					}
					field.addEventListener('beforeinput', (event) => event.data === '!' && event.preventDefault());
					body().appendChild(field);
					await until(() => field.nativeElement.isLoaded, 'loaded');
					field.focus();
					await wait(200);
					type(field, 'a');
					type(field, '!');
					type(field, 'b');
					equal(field.value, 'ab', tag);
					equal(log.join(), 'beforeinput a insertText  false,input a insertText a false,beforeinput ! insertText a false,beforeinput b insertText a false,input b insertText ab false', tag);
					field.blur();
					field.remove();
				}
			});

			test('touches beside the field go to the canvas', async () => {
				const input = place('input');
				body().appendChild(input);
				await until(() => input.getBoundingClientRect().width > 0, 'laid out');
				await wait(100);
				equal(hits(input, 60, 55), true, 'on the field');
				equal(hits(input, 200, 55), false, 'beside it');
				equal(hits(input, 60, 90), false, 'below it');
				input.remove();
			});
		}
	});
}
