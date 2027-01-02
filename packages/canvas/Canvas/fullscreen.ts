import { Application, Frame, Page } from '@nativescript/core';

declare const __LINUX__: boolean;
declare const __HARMONYOS__: boolean;
declare const __TIZEN__: boolean;
declare const NSCFullscreen: any;
declare const gtk_window_fullscreen: any, gtk_window_unfullscreen: any;

const linux = typeof __LINUX__ !== 'undefined' && __LINUX__;
const harmonyos = typeof __HARMONYOS__ !== 'undefined' && __HARMONYOS__;
const tizen = typeof __TIZEN__ !== 'undefined' && __TIZEN__;

let current: { element: any; restore: () => void } | null = null;

/** The element shown full screen, or null. */
export function fullscreenElement(): any {
	return current?.element ?? null;
}

export function fullscreenEnabled(): boolean {
	if (__IOS__) {
		const idiom = UIDevice.currentDevice.userInterfaceIdiom;
		return idiom === UIUserInterfaceIdiom.Phone || idiom === UIUserInterfaceIdiom.Pad;
	}
	return !!__ANDROID__ || linux || harmonyos || tizen;
}

function fire(type: 'fullscreenchange' | 'fullscreenerror', element: any) {
	const g = global as any;
	const event = { type, target: element, bubbles: true, cancelable: false, defaultPrevented: false, preventDefault() {}, stopPropagation() {} };
	const view = element?.nativeElement ?? element;
	try {
		view?.notify?.({ ...event, eventName: type, object: view });
		g.document?.dispatchEvent?.(event);
		g.document?.[`on${type}`]?.(event);
	} catch (error) {
		console.error(error);
	}
}

function showBars(visible: boolean) {
	if (__ANDROID__) {
		const window = (Application.android.foregroundActivity ?? Application.android.startActivity)?.getWindow();
		if (!window) {
			return;
		}
		const controller = androidx.core.view.WindowCompat.getInsetsController(window, window.getDecorView());
		const bars = androidx.core.view.WindowInsetsCompat.Type.systemBars();
		if (visible) {
			controller.show(bars);
		} else {
			controller.setSystemBarsBehavior(androidx.core.view.WindowInsetsControllerCompat.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE);
			controller.hide(bars);
		}
	} else if (__IOS__) {
		NSCFullscreen.active = !visible;
	} else if (linux) {
		const window = (Application as any).primaryWindow?.linux?.window;
		visible ? gtk_window_unfullscreen(window) : gtk_window_fullscreen(window);
	} else if (harmonyos) {
		const window = (Application as any).primaryWindow?.harmonyos?.window;
		window?.setWindowSystemBarEnable(visible ? ['status', 'navigation'] : []).catch((error) => console.error(error));
	}
}

function onBack(args: any) {
	if (current) {
		args.cancel = true;
		exitFullscreen();
	}
}

function enter(page: Page | undefined) {
	const actionBarHidden = page?.actionBarHidden;
	const leave = () => exitFullscreen();
	if (page) {
		page.actionBarHidden = true;
		page.on(Page.navigatingFromEvent, leave);
	}
	if (__ANDROID__) {
		Application.android.on('activityBackPressed', onBack);
	} else if (harmonyos || tizen) {
		Application.on('backPressed', onBack);
	}
	showBars(false);
	return () => {
		showBars(true);
		if (__ANDROID__) {
			Application.android.off('activityBackPressed', onBack);
		} else if (harmonyos || tizen) {
			Application.off('backPressed', onBack);
		}
		if (page) {
			page.off(Page.navigatingFromEvent, leave);
			page.actionBarHidden = actionBarHidden as boolean;
		}
	};
}

const changed = (element: any) => Promise.resolve().then(() => fire('fullscreenchange', element));

/**
 * Gives `element`'s page the whole screen: no status, navigation, title or action bar. The element
 * keeps its place in the page's layout. Escape and the back button or gesture leave.
 */
export function requestFullscreen(element: any): Promise<void> {
	const view = element?.nativeElement ?? element;
	if (!fullscreenEnabled() || !view?.isLoaded) {
		return Promise.resolve().then(() => {
			fire('fullscreenerror', element);
			throw new TypeError('Fullscreen request denied');
		});
	}
	if (current?.element === element) {
		return Promise.resolve();
	}
	if (current) {
		current.element = element;
	} else {
		current = { element, restore: enter(view.page ?? Frame.topmost()?.currentPage) };
	}
	return changed(element);
}

export function exitFullscreen(): Promise<void> {
	if (!current) {
		return Promise.reject(new TypeError('Document not active'));
	}
	const { element, restore } = current;
	current = null;
	restore();
	return changed(element);
}
