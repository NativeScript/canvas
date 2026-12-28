import { Frame, Utils, View, eachDescendant } from '@nativescript/core';
import { Canvas } from '@nativescript/canvas';
import { masonkit } from './masonkit';

/** What `document.body` holds on a page: a layer over it, and in that a box with the origin of `canvas.getBoundingClientRect()`. */
interface Layer {
	root: any;
	body: any;
	place(): void;
}

const layers = new WeakMap<View, Layer>();
let lastCanvas: WeakRef<any> | undefined;

/** `canvas` got an element: the page it's on is the one the document shows, also while that is still being navigated to. */
export function noteCanvas(canvas: any) {
	lastCanvas = new WeakRef(canvas);
}

/** The page or modal on screen, or on its way there: `currentPage` is the previous one until the transition ends. */
function shownPage(): any {
	const frame: any = Frame.topmost();
	const page = frame?._executingContext?.entry?.resolvedPage ?? frame?.currentPage;
	return page?.modal ?? page;
}

export function pageCanvas(): any {
	const canvas = __ANDROID__ ? (lastCanvas as any)?.get() : lastCanvas?.deref();
	if (canvas?.isLoaded && canvas.parent) {
		return canvas;
	}
	const page = shownPage();
	let found: any = null;
	if (page) {
		eachDescendant(page, (view) => {
			if (!found && view instanceof Canvas && (view as any).isLoaded) {
				found = view;
			}
			return !found;
		});
	}
	return found;
}

function hostOf(canvas: any): any {
	if (canvas?.page) {
		return canvas.page;
	}
	let view = canvas;
	while (view?.parent) {
		view = view.parent;
	}
	return view ?? shownPage();
}

function createLayer(host: any, canvas: any): Layer {
	const { View: Box } = masonkit();
	const root = new Box();
	const body = new Box();
	root.setInlineStyle('width:100%;height:100%;pointer-events:none');
	body.setInlineStyle('position:absolute;left:0;top:0;width:100%;height:100%');
	body.__pageBody = true;
	root.addChild(body);

	const container = canvas?.parent;
	let bounds = '';
	const place = () => {
		const at = canvas?.getLocationRelativeTo(root);
		const box = container?.getLocationRelativeTo(root);
		if (!at || !box) {
			return;
		}
		// The canvas's rect is from its container on mobile and from the window on desktop.
		const rect = canvas.getBoundingClientRect();
		const px = (value: number) => `${Math.round(value * 100) / 100}px`;
		const left = at.x - rect.left;
		const top = at.y - rect.top;
		const { width, height } = container.getActualSize();
		const next = `position:absolute;left:${px(left)};top:${px(top)};width:${px(box.x - left + width)};height:${px(box.y - top + height)}`;
		if (width && height && next !== bounds) {
			bounds = next;
			body.setInlineStyle(next);
		}
	};
	container?.on(View.layoutChangedEvent, place);
	root.on(View.layoutChangedEvent, place);

	// Pages only look after their content.
	if (!__ANDROID__ && typeof host.onLayout === 'function') {
		const { onLayout } = host;
		host.onLayout = function (left: number, top: number, right: number, bottom: number) {
			onLayout.call(this, left, top, right, bottom);
			const { makeMeasureSpec, EXACTLY } = Utils.layout;
			View.measureChild(host, root, makeMeasureSpec(right - left, EXACTLY), makeMeasureSpec(bottom - top, EXACTLY));
			View.layoutChild(host, root, 0, 0, right - left, bottom - top);
			place();
		};
	}
	host.on(View.loadedEvent, () => {
		if (!root.nativeViewProtected) {
			root._setupUI(host._context);
		}
		host.loadView(root);
	});
	host.on(View.unloadedEvent, () => host.unloadView(root));
	host.on('disposeNativeView', () => root._tearDownUI());
	host._addView(root);
	host.requestLayout();
	return { root, body, place };
}

/** The view `document.body` stands for, or null before there is a page. */
export function pageBody(): any {
	const canvas = pageCanvas();
	const host = hostOf(canvas);
	if (!host) {
		return null;
	}
	let layer = layers.get(host);
	if (!layer) {
		layers.set(host, (layer = createLayer(host, canvas)));
	}
	layer.place();
	return layer.body;
}

/** Looks in the current page's layer, which the page's own lookups don't reach. */
export function findInPageBody(predicate: (view: any) => boolean): any {
	const layer = layers.get(hostOf(pageCanvas()));
	let found: any = null;
	if (layer) {
		eachDescendant(layer.body, (view) => {
			if (!found && predicate(view)) {
				found = view;
			}
			return !found;
		});
	}
	return found;
}
