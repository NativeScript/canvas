import { Application, OrientationChangedEventData, Screen, View } from '@nativescript/core';
import { dispatchWindowEvent } from './windowEvent';
import { windowSize } from './windowSize';

declare const __LINUX__: boolean;

const g = global as any;

/** A window metric read when asked. A page may still assign it (libraries pin devicePixelRatio); the assigned value sticks. */
function liveMetric(name: string, read: () => number) {
	let assigned: number | undefined;
	const descriptor: PropertyDescriptor = {
		configurable: true,
		enumerable: true,
		get: () => assigned ?? read(),
		set: (value: number) => {
			assigned = value;
		},
	};
	Object.defineProperty(g, name, descriptor);
	if (g.window !== g) {
		Object.defineProperty(g.window, name, descriptor);
	}
}

// Linux lays out in DIPs (scale is 1); its device pixels per DIP are nativeScale, fractional too.
const pixelRatio = () => (typeof __LINUX__ !== 'undefined' && __LINUX__ && (Screen.mainScreen as any).nativeScale) || Screen.mainScreen.scale || 1;

liveMetric('devicePixelRatio', pixelRatio);
for (const name of ['innerWidth', 'clientWidth']) {
	liveMetric(name, () => windowSize().width);
}
for (const name of ['innerHeight', 'clientHeight']) {
	liveMetric(name, () => windowSize().height);
}

g.window.screen = g.screen = g.screen || {};
{
	const { width, height } = windowSize();
	g.window.screen.orientation = g.screen.orientation = g.screen.orientation || width < height ? 0 : 90;
}

if (!g.__TNS_BROWSER_POLYFILL_RESIZE) {
	g.__TNS_BROWSER_POLYFILL_RESIZE = true;

	let last = { ...windowSize(), ratio: pixelRatio() };
	const checkSize = () => {
		const next = { ...windowSize(), ratio: pixelRatio() };
		if (next.width === last.width && next.height === last.height && next.ratio === last.ratio) {
			return;
		}
		last = next;
		dispatchWindowEvent('resize');
	};

	let root: WeakRef<View> | null = null;
	const watch = (view: View | null | undefined) => {
		const previous = root?.deref();
		if (!view || view === previous) {
			return;
		}
		previous?.off(View.layoutChangedEvent, checkSize);
		root = new WeakRef(view);
		view.on(View.layoutChangedEvent, checkSize);
	};

	if (__ANDROID__) {
		const listener = new android.view.View.OnLayoutChangeListener({
			onLayoutChange(_view, left, top, right, bottom, oldLeft, oldTop, oldRight, oldBottom) {
				if (right - left !== oldRight - oldLeft || bottom - top !== oldBottom - oldTop) {
					checkSize();
				}
			},
		});
		// A listener that is already there isn't added twice.
		const watchActivity = (activity?: androidx.appcompat.app.AppCompatActivity) => activity?.getWindow()?.getDecorView()?.addOnLayoutChangeListener(listener);
		Application.android.on('activityStarted', (args: any) => watchActivity(args.activity));
		watchActivity(Application.android.foregroundActivity);
	} else {
		Application.on(Application.initRootViewEvent, (args: any) => watch(args.rootView));
		watch(Application.getRootView());
	}

	Application.on(Application.orientationChangedEvent, (args: OrientationChangedEventData) => {
		const angle = args.newValue === 'portrait' ? 0 : 90;
		const turned = g.orientation !== angle;
		g.window.orientation = g.orientation = angle;
		g.window.screen.orientation = g.screen.orientation = angle;
		// The window may be laid out after this; that is reported on its own.
		checkSize();
		if (turned) {
			dispatchWindowEvent('orientationchange');
		}
	});
}
