import { Application } from '@nativescript/core';
import { dispatchDocumentEvent, dispatchWindowEvent } from './windowEvent';

export function installVisibility() {
	const g = global as any;
	if (g.__TNS_BROWSER_POLYFILL_VISIBILITY) {
		return;
	}
	g.__TNS_BROWSER_POLYFILL_VISIBILITY = true;

	let hidden = false;
	let focused = true;

	Object.defineProperty(g.document, 'hidden', { get: () => hidden, configurable: true });
	Object.defineProperty(g.document, 'visibilityState', { get: () => (hidden ? 'hidden' : 'visible'), configurable: true });
	g.document.hasFocus = () => focused;

	const setHidden = (value: boolean) => {
		if (hidden !== value) {
			hidden = value;
			dispatchDocumentEvent('visibilitychange', true);
		}
	};
	const setFocused = (value: boolean) => {
		if (focused !== value) {
			focused = value;
			dispatchWindowEvent(value ? 'focus' : 'blur');
		}
	};

	Application.on(Application.suspendEvent, () => setFocused(false));
	Application.on(Application.resumeEvent, () => setFocused(true));
	if (__ANDROID__) {
		// The app's background event isn't raised on every start path; the activities' own are.
		let started = Application.android.foregroundActivity ? 1 : 0;
		Application.android.on('activityStarted', () => {
			started++;
			setHidden(false);
		});
		Application.android.on('activityStopped', (args: any) => {
			started = Math.max(started - 1, 0);
			// A rotation that recreates the activity doesn't hide the page.
			if (started === 0 && !args.activity?.isChangingConfigurations()) {
				setHidden(true);
			}
		});
	} else {
		Application.on(Application.backgroundEvent, () => setHidden(true));
		Application.on(Application.foregroundEvent, () => setHidden(false));
	}
}
