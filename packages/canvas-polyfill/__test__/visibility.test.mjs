import { test } from 'node:test';
import assert from 'node:assert/strict';
import { load } from './fake-core.mjs';

function fakeDocument() {
	globalThis.document = new EventTarget();
	const dispatch = document.dispatchEvent;
	document.dispatchEvent = (event) => dispatch.call(document, new Event(event.type));
}

test('the page is hidden in the background, and blurred while suspended', async () => {
	fakeDocument();
	const { installVisibility, Application } = await load('visibility');
	installVisibility();
	const seen = [];
	document.addEventListener('visibilitychange', () => seen.push(`document ${document.visibilityState} ${document.hidden}`));
	window.addEventListener('visibilitychange', () => seen.push('window'));
	window.addEventListener('blur', () => seen.push(`blur ${document.hasFocus()}`));
	window.addEventListener('focus', () => seen.push(`focus ${document.hasFocus()}`));

	assert.equal(document.visibilityState, 'visible');
	Application.raise('suspend');
	Application.raise('background');
	Application.raise('background');
	Application.raise('foreground');
	Application.raise('resume');
	assert.deepEqual(seen, ['blur false', 'document hidden true', 'window', 'document visible false', 'window', 'focus true']);
	delete globalThis.document;
});

test('on Android the page follows its activities', async () => {
	fakeDocument();
	const { Application, installVisibility } = await load('visibility', { __APPLE__: 'false', __ANDROID__: 'true' });
	installVisibility();
	const seen = [];
	document.addEventListener('visibilitychange', () => seen.push(document.visibilityState));
	const activity = (changing = false) => ({ isChangingConfigurations: () => changing });
	const raise = (eventName, value) => Application.android.notify({ eventName, activity: value });

	raise('activityStarted', activity());
	raise('activityStopped', activity());
	assert.deepEqual(seen, ['hidden']);
	raise('activityStarted', activity());
	assert.deepEqual(seen, ['hidden', 'visible']);

	// A second activity on top, then a recreation.
	raise('activityStarted', activity());
	raise('activityStopped', activity());
	raise('activityStopped', activity(true));
	raise('activityStarted', activity());
	assert.deepEqual(seen, ['hidden', 'visible']);
	delete globalThis.document;
});
