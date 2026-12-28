import { ScrollView, View } from '@nativescript/core';
import { isDocumentElement, viewOf } from './observedView';
import { windowSize } from './windowSize';

interface Rect {
	x: number;
	y: number;
	width: number;
	height: number;
	top: number;
	left: number;
	right: number;
	bottom: number;
}

function rect(left: number, top: number, right: number, bottom: number): Rect {
	return { x: left, y: top, width: right - left, height: bottom - top, top, left, right, bottom };
}

const EMPTY = () => rect(0, 0, 0, 0);

/** Null when the two do not touch; edges that only meet give an empty rectangle. */
function intersect(a: Rect, b: Rect): Rect | null {
	const left = Math.max(a.left, b.left);
	const top = Math.max(a.top, b.top);
	const right = Math.min(a.right, b.right);
	const bottom = Math.min(a.bottom, b.bottom);
	return right >= left && bottom >= top ? rect(left, top, right, bottom) : null;
}

function viewRect(view: View): Rect | null {
	if (!view.isLoaded) {
		return null;
	}
	const origin = view.getLocationInWindow();
	const size = view.getActualSize();
	return origin && size ? rect(origin.x, origin.y, origin.x + size.width, origin.y + size.height) : null;
}

function windowRect(): Rect {
	const { width, height } = windowSize();
	return rect(0, 0, width, height);
}

function parseMargin(margin: string): { value: number; percent: boolean }[] {
	const parts = margin
		.trim()
		.split(/\s+/)
		.filter(Boolean)
		.map((part) => {
			const match = /^(-?(?:\d+(?:\.\d+)?|\.\d+))(px|%)$/.exec(part);
			if (!match) {
				const error = new Error("Failed to construct 'IntersectionObserver': rootMargin must be specified in pixels or percent.");
				error.name = 'SyntaxError';
				throw error;
			}
			return { value: parseFloat(match[1]), percent: match[2] === '%' };
		});
	const [top = { value: 0, percent: false }, right = top, bottom = top, left = right] = parts;
	return [top, right, bottom, left];
}

export class IntersectionObserverEntry {
	constructor(
		readonly target: any,
		readonly time: number,
		readonly boundingClientRect: Rect,
		readonly rootBounds: Rect,
		readonly intersectionRect: Rect,
		readonly isIntersecting: boolean,
		readonly intersectionRatio: number,
	) {}
}

interface Observation {
	step: number;
	intersecting: boolean;
	stop(): void;
}

export class IntersectionObserver {
	readonly root: any;
	readonly rootMargin: string;
	readonly thresholds: number[];
	private _margin: { value: number; percent: boolean }[];
	private _observations = new Map<any, Observation>();
	private _records: IntersectionObserverEntry[] = [];
	private _scheduled = false;

	constructor(
		private _callback: (entries: IntersectionObserverEntry[], observer: IntersectionObserver) => void,
		options: { root?: any; rootMargin?: string; threshold?: number | number[] } = {},
	) {
		if (typeof _callback !== 'function') {
			throw new TypeError("Failed to construct 'IntersectionObserver': parameter 1 is not of type 'Function'.");
		}
		this.root = options.root ?? null;
		this._margin = parseMargin(options.rootMargin ?? '0px');
		this.rootMargin = this._margin.map(({ value, percent }) => `${value}${percent ? '%' : 'px'}`).join(' ');
		const thresholds = ([] as number[]).concat(options.threshold ?? 0).map(Number);
		if (thresholds.some((value) => !(value >= 0 && value <= 1))) {
			throw new RangeError("Failed to construct 'IntersectionObserver': Threshold values must be numbers between 0 and 1");
		}
		this.thresholds = thresholds.length > 0 ? thresholds.sort((a, b) => a - b) : [0];
	}

	observe(target: any) {
		if (target === null || typeof target !== 'object') {
			throw new TypeError("Failed to execute 'observe' on 'IntersectionObserver': parameter 1 is not of type 'Element'.");
		}
		if (this._observations.has(target)) {
			return;
		}
		const changed = () => this._schedule();
		const stops: (() => void)[] = [];
		const listen = (host: any, type: string) => {
			host.on(type, changed);
			stops.push(() => host.off(type, changed));
		};

		const window = (global as any).window;
		window.addEventListener('resize', changed);
		stops.push(() => window.removeEventListener('resize', changed));

		const view = viewOf(target);
		if (view) {
			let scrollers: View[] = [];
			const unwatchScrollers = () => {
				scrollers.forEach((scroller) => scroller.off(ScrollView.scrollEvent, changed));
				scrollers = [];
			};
			const watchScrollers = () => {
				unwatchScrollers();
				for (let parent: any = view.parent; parent; parent = parent.parent) {
					if (parent instanceof ScrollView) {
						parent.on(ScrollView.scrollEvent, changed);
						scrollers.push(parent);
					}
				}
			};
			const loaded = () => {
				watchScrollers();
				changed();
			};
			view.on(View.loadedEvent, loaded);
			stops.push(() => view.off(View.loadedEvent, loaded), unwatchScrollers);
			watchScrollers();
			listen(view, View.unloadedEvent);
			listen(view, View.layoutChangedEvent);
		}
		this._observations.set(target, { step: -1, intersecting: false, stop: () => stops.forEach((stop) => stop()) });
		this._schedule();
	}

	unobserve(target: any) {
		this._observations.get(target)?.stop();
		this._observations.delete(target);
	}

	disconnect() {
		for (const { stop } of this._observations.values()) {
			stop();
		}
		this._observations.clear();
		this._records = [];
	}

	takeRecords(): IntersectionObserverEntry[] {
		const records = this._records;
		this._records = [];
		return records;
	}

	private _schedule() {
		if (this._scheduled) {
			return;
		}
		this._scheduled = true;
		requestAnimationFrame(() => {
			this._scheduled = false;
			this._update();
			const records = this.takeRecords();
			if (records.length > 0) {
				this._callback.call(this, records, this);
			}
		});
	}

	private _rootBounds(): Rect {
		const rootView = this.root && !isDocumentElement(this.root) ? viewOf(this.root) : null;
		const bounds = rootView ? (viewRect(rootView) ?? EMPTY()) : windowRect();
		const [top, right, bottom, left] = this._margin.map(({ value, percent }, i) => (percent ? (value / 100) * (i % 2 === 0 ? bounds.height : bounds.width) : value));
		return rect(bounds.left - left, bounds.top - top, bounds.right + right, bounds.bottom + bottom);
	}

	private _update() {
		const rootBounds = this._rootBounds();
		const rootView = this.root ? viewOf(this.root) : null;
		const time = typeof performance !== 'undefined' ? performance.now() : Date.now();
		for (const [target, observation] of this._observations) {
			const view = viewOf(target);
			const bounds = isDocumentElement(target) ? windowRect() : view ? viewRect(view) : null;
			let visible = bounds;
			for (let parent: any = view?.parent; visible && parent && parent !== rootView; parent = parent.parent) {
				if (parent instanceof ScrollView) {
					const clip = viewRect(parent);
					visible = clip ? intersect(visible, clip) : null;
				}
			}
			visible = visible && intersect(visible, rootBounds);

			const intersecting = visible !== null;
			const area = bounds ? bounds.width * bounds.height : 0;
			const ratio = !intersecting ? 0 : area > 0 ? Math.min(1, (visible.width * visible.height) / area) : 1;
			const passed = this.thresholds.filter((threshold) => ratio >= threshold).length;
			const step = intersecting ? passed : 0;
			if (step === observation.step && intersecting === observation.intersecting) {
				continue;
			}
			observation.step = step;
			observation.intersecting = intersecting;
			this._records.push(new IntersectionObserverEntry(target, time, bounds ?? EMPTY(), rootBounds, visible ?? EMPTY(), intersecting && passed > 0, ratio));
		}
	}
}
