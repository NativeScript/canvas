import { HTMLElement } from './HTMLElement';
import { HTMLVideoElement } from './HTMLVideoElement';
import { HTMLImageElement } from './HTMLImageElement';
import { HTMLCanvasElement } from './HTMLCanvasElement';
import { HTMLDivElement } from './HTMLDivElement';
import { Text } from './Text';
import { Canvas, FontFaceSet } from '@nativescript/canvas';
import { ContentView, Frame, Observable, StackLayout, knownFolders } from '@nativescript/core';
import { Node } from './Node';
import { Element, parseChildren } from './Element';
import { SVGSVGElement } from './svg/SVGSVGElement';
import { SVGElement } from './svg/SVGElement';
import { HTMLUnknownElement } from './HTMLUnknownElement';
import { HTMLCollection } from './HTMLCollection';
import { HTMLHtmlElement } from './HTMLHtmlElement';
import { HTMLHeadElement } from './HTMLHeadElement';
import { HTMLBodyElement } from './HTMLBodyElement';
import { domGetElementsByClassName, domGetElementsByTagName } from './domUtils';
import { HTMLAudioElement } from './HTMLAudioElement';
import { HTMLInputElement, HTMLTextAreaElement, activeField, fieldFor } from './HTMLInputElement';
import { masonkit } from '../masonkit';
import { findInPageBody, noteCanvas } from '../pageBody';

export class Document extends Node {
	readonly body: Element = null;
	_documentElement: Element;
	readonly readyState: string;
	readonly head: Element = null;
	__instance: Document;
	get defaultView() {
		return global.window;
	}

	// set as app root
	baseURI: string;
	readonly fonts: FontFaceSet;
	private _listeners = new Observable();
	constructor() {
		super('#document');
		this._emitter = new WeakRef(this._listeners);
		this.body = new HTMLBodyElement('BODY');
		this.body._ownerDocument = this as never;
		this._documentElement = new HTMLHtmlElement('HTML');
		this._documentElement._ownerDocument = this as never;
		this.readyState = 'complete';
		this.head = new HTMLHeadElement('HEAD');
		this.head._ownerDocument = this as never;
		this.baseURI = knownFolders.currentApp().path;
		this.fonts = new FontFaceSet();
	}
	get children() {
		const children = new HTMLCollection();
		children.push(this._documentElement);
		if (this.body) {
			children.push(this.head);
			children.push(this.body);
		}
		if (this.__instance) {
			parseChildren(this.__instance, children);
		}
		return children;
	}

	_createElement(namespaceURI: string | null, tagName: string, options?: {}) {
		if (namespaceURI === 'http://www.w3.org/2000/svg') {
			switch ((tagName || '').toLowerCase()) {
				case 'svg':
					return new SVGSVGElement();
				case 'rect':
					return new SVGRectElement();
				case 'circle':
					return new SVGCircleElement();
				case 'g':
					return new SVGGElement();
				case 'path':
					return new SVGPathElement();
				case 'image':
					return new SVGImageElement();
				case 'polyline':
					return new SVGPolylineElement();
				case 'polygon':
					return new SVGPolygonElement();
				case 'ellipse':
					return new SVGEllipseElement();
				case 'line':
					return new SVGLineElement();
				case 'text':
					return new SVGTextElement();
				case 'tspan':
					return new SVGTSpanElement();
				case 'radialgradient':
					return new SVGRadialGradientElement();
				case 'lineargradient':
					return new SVGLinearGradientElement();
				case 'use':
					return new SVGUseElement();
				case 'stop':
					return new SVGStopElement();
				default:
					return new SVGElement(tagName ?? `${tagName}`);
			}
		}
		switch ((tagName || '').toLowerCase()) {
			case 'audio':
				return new HTMLAudioElement();
			case 'div': {
				const mason = masonkit();
				return new HTMLDivElement(mason ? new mason.Div() : undefined);
			}
			case 'input':
				return masonkit() ? new HTMLInputElement() : new HTMLUnknownElement(tagName);
			case 'textarea':
				return masonkit() ? new HTMLTextAreaElement() : new HTMLUnknownElement(tagName);
			case 'video':
				return new HTMLVideoElement();
			case 'img':
				return new HTMLImageElement();
			case 'canvas':
				return new HTMLCanvasElement();
			case 'iframe':
				// Return nothing to keep firebase working.
				return null;
			default:
				return new HTMLUnknownElement(tagName ?? 'null');
		}
	}

	createElement(tagName: string, options?: {}) {
		const element = this._createElement(null, tagName, options) as Element;
		if (element) {
			if (!element.nativeElement) {
				// set dummy nativeElement
				element.nativeElement = new ContentView();
				element.nativeElement.__domElement = new DOMParser().parseFromString(`<${element.nodeName.toLowerCase()}/>`, 'text/html').documentElement as never;
			}

			element._ownerDocument = this as never;
		}
		return element;
	}

	createElementNS(namespaceURI: string | null, qualifiedName?: string, options?: {}) {
		const element = this._createElement(namespaceURI, qualifiedName, options) as Element;
		element._namespaceURI = namespaceURI;
		if (element) {
			if (!element.nativeElement) {
				// set dummy nativeElement
				element.nativeElement = new ContentView();
				element.nativeElement.__domElement = new DOMParser().parseFromString(`<${element.nodeName.toLowerCase()}/>`, 'image/svg+xml').documentElement as never;
			}
			element._ownerDocument = this as never;
		}
		return element;
	}

	createTextNode(data) {
		const text = new Text(data);
		text._ownerDocument = this as never;
		return text;
	}

	getElementById(id: string) {
		if (this.__instance) {
			return this.__instance.getElementById(id);
		}
		const topmost = Frame.topmost();
		if (topmost) {
			let nativeElement;
			if (topmost.currentPage?.modal) {
				nativeElement = topmost.currentPage.modal.getViewById(id);
			} else {
				nativeElement = topmost.currentPage?.getViewById(id) ?? topmost.getViewById(id);
			}

			nativeElement ??= findInPageBody((view) => view.id === id);
			if (nativeElement) {
				const field = fieldFor(nativeElement);
				if (field) {
					return field;
				}
				if (nativeElement instanceof Canvas) {
					noteCanvas(nativeElement);
					const canvas = new HTMLCanvasElement();
					canvas.nativeElement = nativeElement;
					return canvas;
				} else if (nativeElement instanceof StackLayout) {
					const div = new HTMLDivElement();
					div.nativeElement = nativeElement;
					return div;
				}
				const element = new HTMLElement();
				element.nativeElement = nativeElement;
				return element;
			}
		}
		return null;
	}

	getElementsByTagName(tagname: string) {
		if (this.__instance) {
			return this.__instance.getElementsByTagName(tagname);
		}
		const topmost = Frame.topmost();
		if (topmost) {
			const view = topmost.currentPage?.modal ?? topmost.currentPage ?? topmost;
			return domGetElementsByTagName(view, tagname);
		}
		return [];
	}

	getElementsByClassName(className: string) {
		if (this.__instance) {
			return this.__instance.getElementsByClassName(className);
		}
		const topmost = Frame.topmost();
		if (topmost) {
			const view = topmost.currentPage?.modal ?? topmost.currentPage ?? topmost;
			return domGetElementsByClassName(view, className);
		}
		return [];
	}

	/** The text field with the keyboard, else the body. */
	get activeElement() {
		return activeField() ?? this.body;
	}

	get documentElement() {
		return this._documentElement;
	}

	get fullscreenElement() {
		return Canvas.fullscreenElement;
	}

	get fullscreenEnabled() {
		return Canvas.fullscreenEnabled;
	}

	exitFullscreen() {
		return Canvas.exitFullscreen();
	}

	get pointerLockElement() {
		return Canvas.pointerLockElement;
	}

	exitPointerLock() {
		Canvas.exitPointerLock();
	}

	//@ts-ignore
	set documentElement(value) {}

	querySelectorAll(selector) {
		if (this.__instance) {
			return this.__instance.querySelectorAll?.(selector) ?? [];
		}
		return [];
	}

	querySelector(selector) {
		const ret = this.__instance?.querySelectorAll?.(selector);
		// let element = ret?.[0] ?? null;
		// if (ret === undefined) {
		// 	const items = (this as any)._instance.getElementsByTagName(selector);
		// 	element = items[0];
		// }
		//
		// if (element) {
		// 	return new (Element as any)(element);
		// }
		return null;
	}
}
