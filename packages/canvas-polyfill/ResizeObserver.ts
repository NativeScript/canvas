import { View } from '@nativescript/core';
import { isDocumentElement, viewOf } from './observedView';
import { windowSize } from './windowSize';

type ResizeObserverBox = 'content-box' | 'border-box' | 'device-pixel-content-box';

export class ResizeObserverSize {
	constructor(
		readonly inlineSize: number,
		readonly blockSize: number,
	) {}
}

export class ResizeObserverEntry {
	readonly contentRect: { x: number; y: number; width: number; height: number; top: number; left: number; right: number; bottom: number };
	readonly contentBoxSize: ResizeObserverSize[];
	readonly borderBoxSize: ResizeObserverSize[];
	readonly devicePixelContentBoxSize: ResizeObserverSize[];

	constructor(
		readonly target: any,
		width: number,
		height: number,
	) {
		const ratio = (global as any).devicePixelRatio || 1;
		this.contentRect = { x: 0, y: 0, width, height, top: 0, left: 0, right: width, bottom: height };
		this.contentBoxSize = [new ResizeObserverSize(width, height)];
		this.borderBoxSize = [new ResizeObserverSize(width, height)];
		this.devicePixelContentBoxSize = [new ResizeObserverSize(Math.round(width * ratio), Math.round(height * ratio))];
	}
}

interface Observation {
	width: number;
	height: number;
	stop(): void;
}

function sizeOf(target: any) {
	if (isDocumentElement(target)) {
		return windowSize();
	}
	const size = viewOf(target)?.getActualSize?.();
	return { width: size?.width ?? 0, height: size?.height ?? 0 };
}

export class ResizeObserver {
	private _observations = new Map<any, Observation>();
	private _scheduled = false;

	constructor(private _callback: (entries: ResizeObserverEntry[], observer: ResizeObserver) => void) {
		if (typeof _callback !== 'function') {
			throw new TypeError("Failed to construct 'ResizeObserver': parameter 1 is not of type 'Function'.");
		}
	}

	observe(target: any, _options?: { box?: ResizeObserverBox }) {
		if (target === null || typeof target !== 'object') {
			throw new TypeError("Failed to execute 'observe' on 'ResizeObserver': parameter 1 is not of type 'Element'.");
		}
		this.unobserve(target);
		const changed = () => this._schedule();
		let stop: () => void;
		const view = isDocumentElement(target) ? null : viewOf(target);
		if (view) {
			view.on(View.layoutChangedEvent, changed);
			stop = () => view.off(View.layoutChangedEvent, changed);
		} else {
			const window = (global as any).window;
			window.addEventListener('resize', changed);
			stop = () => window.removeEventListener('resize', changed);
		}
		this._observations.set(target, { width: 0, height: 0, stop });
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
	}

	private _schedule() {
		if (this._scheduled) {
			return;
		}
		this._scheduled = true;
		Promise.resolve().then(() => {
			this._scheduled = false;
			this._deliver();
		});
	}

	private _deliver() {
		const entries: ResizeObserverEntry[] = [];
		for (const [target, observation] of this._observations) {
			const { width, height } = sizeOf(target);
			if (width !== observation.width || height !== observation.height) {
				observation.width = width;
				observation.height = height;
				entries.push(new ResizeObserverEntry(target, width, height));
			}
		}
		if (entries.length > 0) {
			this._callback.call(this, entries, this);
		}
	}
}
