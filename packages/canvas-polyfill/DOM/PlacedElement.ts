import { DOMRect } from './Element';
import { HTMLElement } from './HTMLElement';
import { inlineStyle } from './InlineStyle';
import { pageBody } from '../pageBody';

const isBody = (node: any) => node === document.body || node === document.documentElement || node?.nodeName === '#document';

/** Puts `view` among the children of `parent`, before `next` if there is one. */
function addView(parent: any, view: any, next: any) {
	if (typeof parent?.insertBefore === 'function') {
		parent.insertBefore(view, next ?? null);
	} else if (next && typeof parent?.insertChild === 'function') {
		parent.insertChild(view, parent.getChildIndex(next));
	} else {
		parent?.addChild?.(view);
	}
}

/**
 * An element that its parent puts on screen. Only text fields and the elements they're in are shown:
 * engines add others to the body that have nothing to draw here.
 */
export class PlacedElement extends HTMLElement {
	_parent: any = null;
	_placed: PlacedElement[] = [];
	private _css: any;

	constructor(tagName: string, view: any) {
		super(tagName);
		this.nativeElement = view;
		view.__domWrapper = this;
	}

	_isField(): boolean {
		return false;
	}

	private _hasField(): boolean {
		return this._isField() || this._placed.some((child) => child._hasField());
	}

	private get _view(): any {
		return this.nativeElement;
	}

	get style() {
		// Mason takes any CSS; other views keep NativeScript's own style.
		return this._view.insertBefore ? (this._css ??= inlineStyle(this._view)) : super.style;
	}

	get parentNode() {
		return this._parent;
	}

	get parentElement() {
		return this._parent;
	}

	get isConnected() {
		let node: any = this;
		while (node._parent) {
			node = node._parent;
		}
		return isBody(node) || !!node.nativeElement?.isLoaded;
	}

	contains(other: any): boolean {
		while (other && other !== this) {
			other = other._parent;
		}
		return !!other;
	}

	_insertInto(parent: any, reference: any) {
		if (this.contains(parent)) {
			throw new Error(`Failed to execute 'insertBefore' on 'Node': The new child element contains the parent.`);
		}
		this.remove();
		this._view.parent?.removeChild(this._view);
		this._parent = parent;
		if (parent instanceof PlacedElement) {
			const at = parent._placed.indexOf(reference);
			parent._placed.splice(at < 0 ? parent._placed.length : at, 0, this);
		}
		this._show();
	}

	private _show() {
		const parent = this._parent;
		const view = this._view;
		if (!parent || !this._hasField()) {
			return;
		}
		if (!view.parent) {
			if (isBody(parent)) {
				// The layer itself lets touches through to the canvas.
				if (!this.style.pointerEvents) {
					view.style.pointerEvents = 'auto';
				}
				pageBody()?.addChild(view);
			} else if (parent.nodeName !== 'CANVAS') {
				const siblings: PlacedElement[] = parent._placed ?? [];
				const next = siblings.slice(siblings.indexOf(this) + 1).find((sibling) => sibling._view.parent);
				addView(parent.nativeElement, view, next?._view);
			}
		}
		parent._show?.();
	}

	remove() {
		const parent = this._parent;
		if (!parent) {
			return;
		}
		this._parent = null;
		if (parent instanceof PlacedElement) {
			parent._placed.splice(parent._placed.indexOf(this), 1);
		}
		this._view.parent?.removeChild(this._view);
	}

	getBoundingClientRect(): any {
		if (!this._view.insertBefore) {
			return super.getBoundingClientRect();
		}
		const rect = this._view.getBoundingClientRect();
		let view = this._view;
		while (view && !view.__pageBody) {
			view = view.parent;
		}
		if (!view) {
			return rect;
		}
		// As the canvas's own: from the corner of what holds it.
		const { left, top } = view.getBoundingClientRect();
		return new DOMRect(rect.left - left, rect.top - top, rect.width, rect.height);
	}

	get offsetWidth() {
		return this._view.offsetWidth ?? super.offsetWidth;
	}

	get offsetHeight() {
		return this._view.offsetHeight ?? super.offsetHeight;
	}

	get offsetLeft() {
		return this._view.offsetLeft ?? 0;
	}

	get offsetTop() {
		return this._view.offsetTop ?? 0;
	}

	get clientWidth() {
		return this._view.clientWidth ?? super.clientWidth;
	}

	get clientHeight() {
		return this._view.clientHeight ?? super.clientHeight;
	}
}
