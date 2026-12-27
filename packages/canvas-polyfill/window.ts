import { Document } from './DOM/Document';
import './performance';
import { Node } from './DOM/Node';
import { Element } from './DOM/Element';
import { HTMLElement } from './DOM/HTMLElement';
import { HTMLDivElement } from './DOM/HTMLDivElement';
import { HTMLImageElement } from './DOM/HTMLImageElement';
import { HTMLCanvasElement } from './DOM/HTMLCanvasElement';
import { HTMLVideoElement } from './DOM/HTMLVideoElement';
import { HTMLAudioElement } from './DOM/HTMLAudioElement';
import { XMLDocument } from './DOM/XMLDocument';
import { DOMPointReadOnly, DOMPoint } from './DOM/DOMPointReadOnly';
import { Device, fromObject, View } from '@nativescript/core';
import { AbortController, AbortSignal } from '@nativescript/core/abortcontroller';
import { CanvasRenderingContext2D, WebGLRenderingContext, WebGL2RenderingContext, ImageData, ImageBitmap, OffscreenCanvas, OffscreenCanvasRenderingContext2D } from '@nativescript/canvas';
import { HTMLCollection } from './DOM/HTMLCollection';
import { HTMLUnknownElement } from './DOM/HTMLUnknownElement';
import { Navigator } from './navigator';
import { hookGamepadListeners } from './gamepad';
import { eventData } from './DOM/EventTarget';
(global as any).CANVAS_RENDERER = 'true';
(global as any).WEBGL_RENDERER = 'true';
(global as any).window = (global as any).window || {
	console: console,
	WEBGL_RENDERER: 'true',
	CANVAS_RENDERER: 'true',
};
(global as any).window.self = (global as any).self = (global as any).self || window;
for (const name of ['performance', 'Blob', 'atob', 'btoa', 'fetch']) {
	if ((global as any).window[name] === undefined && (global as any)[name] !== undefined) (global as any).window[name] = (global as any)[name];
}
(global as any).window.Node = (global as any).Node = (global as any).Node || Node;
(global as any).window.Element = (global as any).Element = (global as any).Element || Element;
(global as any).window.HTMLElement = (global as any).HTMLElement = (global as any).HTMLElement || HTMLElement;
(global as any).window.HTMLDivElement = (global as any).HTMLDivElement = (global as any).HTMLDivElement || HTMLDivElement;
(global as any).window.HTMLImageElement = (global as any).HTMLImageElement = (global as any).HTMLImageElement || HTMLImageElement;
(global as any).window.Image = (global as any).Image = (global as any).Image || HTMLImageElement;
(global as any).window.ImageBitmap = (global as any).ImageBitmap = (global as any).ImageBitmap || ImageBitmap;
(global as any).window.OffscreenCanvas = (global as any).OffscreenCanvas = (global as any).OffscreenCanvas || OffscreenCanvas;
(global as any).window.OffscreenCanvasRenderingContext2D = (global as any).OffscreenCanvasRenderingContext2D = (global as any).OffscreenCanvasRenderingContext2D || OffscreenCanvasRenderingContext2D;
(global as any).window.HTMLVideoElement = (global as any).HTMLVideoElement = (global as any).HTMLVideoElement || HTMLVideoElement;
(global as any).window.Video = (global as any).Video = (global as any).Video || HTMLVideoElement;
(global as any).window.HTMLAudioElement = (global as any).HTMLAudioElement = (global as any).HTMLAudioElement || HTMLAudioElement;
(global as any).window.Audio = (global as any).Audio = (global as any).Audio || HTMLAudioElement;
(global as any).window.HTMLCanvasElement = (global as any).HTMLCanvasElement = (global as any).HTMLCanvasElement || HTMLCanvasElement;
(global as any).window.Canvas = (global as any).Canvas = (global as any).Canvas || HTMLCanvasElement;
(global as any).window.CanvasRenderingContext2D = (global as any).CanvasRenderingContext2D = (global as any).CanvasRenderingContext2D || CanvasRenderingContext2D;
(global as any).window.WebGLRenderingContext = (global as any).WebGLRenderingContext = (global as any).WebGLRenderingContext || WebGLRenderingContext;
(global as any).window.WebGL2RenderingContext = (global as any).WebGL2RenderingContext = (global as any).WebGL2RenderingContext || WebGL2RenderingContext;
(global as any).window.ImageData = (global as any).ImageData = (global as any).ImageData || ImageData;
(global as any).window.DOMPoint = (global as any).DOMPoint = (global as any).DOMPoint || DOMPoint;
(global as any).window.DOMPointReadOnly = (global as any).DOMPointReadOnly = (global as any).DOMPointReadOnly || DOMPointReadOnly;
(global as any).window.HTMLCollection = (global as any).HTMLCollection = (global as any).HTMLCollection || HTMLCollection;
(global as any).window.HTMLUnknownElement = (global as any).HTMLUnknownElement = (global as any).HTMLUnknownElement || HTMLUnknownElement;

// svg
import { SVGMarkerElement, SVGAnimatedTransformList, SVGUseElement, SVGStopElement, SVGRadialGradientElement, SVGLinearGradientElement, SVGGradientElement, SVGTextElement, SVGTSpanElement, SVGPolygonElement, SVGEllipseElement, SVGImageElement, SVGAnimatedRect, SVGPointList, SVGTransformList, SVGTransform, SVGRect, SVGNumber, SVGMatrix, SVGPoint, SVGAngle, SVGCircleElement, SVGElement, SVGSVGElement, SVGGraphicsElement, SVGMaskElement, SVGLineElement, SVGLength, SVGAnimatedLength, SVGPolylineElement, SVGGElement, SVGPathElement, SVGRectElement, SVGAnimatedString } from './DOM/svg';

(global as any).window.SVGCircleElement = (global as any).SVGCircleElement = (global as any).SVGCircleElement || SVGCircleElement;
(global as any).window.SVGSVGElement = (global as any).SVGSVGElement = (global as any).SVGSVGElement || SVGSVGElement;
(global as any).window.SVGElement = (global as any).SVGElement = (global as any).SVGElement || SVGElement;
(global as any).window.SVGGraphicsElement = (global as any).SVGGraphicsElement = (global as any).SVGGraphicsElement || SVGGraphicsElement;
(global as any).window.SVGMaskElement = (global as any).SVGMaskElement = (global as any).SVGMaskElement || SVGMaskElement;
(global as any).window.SVGLineElement = (global as any).SVGLineElement = (global as any).SVGLineElement || SVGLineElement;
(global as any).window.SVGLength = (global as any).SVGLength = (global as any).SVGLength || SVGLength;
(global as any).window.SVGAnimatedLength = (global as any).SVGAnimatedLength = (global as any).SVGAnimatedLength || SVGAnimatedLength;
(global as any).window.SVGPolylineElement = (global as any).SVGPolylineElement = (global as any).SVGPolylineElement || SVGPolylineElement;
(global as any).window.SVGPolygonElement = (global as any).SVGPolygonElement = (global as any).SVGPolygonElement || SVGPolygonElement;
(global as any).window.SVGGElement = (global as any).SVGGElement = (global as any).SVGGElement || SVGGElement;
(global as any).window.SVGPathElement = (global as any).SVGPathElement = (global as any).SVGPathElement || SVGPathElement;
(global as any).window.SVGRectElement = (global as any).SVGRectElement = (global as any).SVGRectElement || SVGRectElement;
(global as any).window.SVGAnimatedString = (global as any).SVGAnimatedString = (global as any).SVGAnimatedString || SVGAnimatedString;

(global as any).window.SVGPoint = (global as any).SVGPoint = (global as any).SVGPoint || SVGPoint;
(global as any).window.SVGAngle = (global as any).SVGAngle = (global as any).SVGAngle || SVGAngle;
(global as any).window.SVGMatrix = (global as any).SVGMatrix = (global as any).SVGMatrix || SVGMatrix;
(global as any).window.SVGNumber = (global as any).SVGNumber = (global as any).SVGNumber || SVGNumber;
(global as any).window.SVGRect = (global as any).SVGRect = (global as any).SVGRect || SVGRect;
(global as any).window.SVGTransform = (global as any).SVGTransform = (global as any).SVGTransform || SVGTransform;
(global as any).window.SVGPointList = (global as any).SVGPointList = (global as any).SVGPointList || SVGPointList;
(global as any).window.SVGTransformList = (global as any).SVGTransformList = (global as any).SVGTransformList || SVGTransformList;
(global as any).window.SVGAnimatedRect = (global as any).SVGAnimatedRect = (global as any).SVGAnimatedRect || SVGAnimatedRect;

(global as any).window.SVGImageElement = (global as any).SVGImageElement = (global as any).SVGImageElement || SVGImageElement;
(global as any).window.SVGEllipseElement = (global as any).SVGEllipseElement = (global as any).SVGEllipseElement || SVGEllipseElement;
(global as any).window.SVGTextElement = (global as any).SVGTextElement = (global as any).SVGTextElement || SVGTextElement;
(global as any).window.SVGTSpanElement = (global as any).SVGTSpanElement = (global as any).SVGTSpanElement || SVGTSpanElement;

(global as any).window.SVGGradientElement = (global as any).SVGGradientElement = (global as any).SVGGradientElement || SVGGradientElement;
(global as any).window.SVGRadialGradientElement = (global as any).SVGRadialGradientElement = (global as any).SVGRadialGradientElement || SVGRadialGradientElement;
(global as any).window.SVGLinearGradientElement = (global as any).SVGLinearGradientElement = (global as any).SVGLinearGradientElement || SVGLinearGradientElement;
(global as any).window.SVGStopElement = (global as any).SVGStopElement = (global as any).SVGStopElement || SVGStopElement;
(global as any).window.SVGUseElement = (global as any).SVGUseElement = (global as any).SVGUseElement || SVGUseElement;
(global as any).window.SVGAnimatedTransformList = (global as any).SVGAnimatedTransformList = (global as any).SVGAnimatedTransformList || SVGAnimatedTransformList;
(global as any).window.SVGMarkerElement = (global as any).SVGMarkerElement = (global as any).SVGMarkerElement || SVGMarkerElement;

global.window.URL = global.URL;
global.parent = window.parent = window;
global.window.CustomEvent = global.CustomEvent;

if (!(global as any).emitter || !((global as any).emitter.on || (global as any).emitter.addEventListener || (global as any).emitter.addListener)) {
	(global as any).window.emitter = (global as any).emitter = fromObject({});
}

let _loadFired = false;

function _emitOn(eventName: string, listener: Function) {
	const emitter = (global as any).emitter;
	if (emitter.on) {
		emitter.on(eventName, listener);
	} else if (emitter.addEventListener) {
		emitter.addEventListener(eventName, listener);
	} else if (emitter.addListener) {
		emitter.addListener(eventName, listener);
	}
}

function _emitOff(eventName: string, listener: Function) {
	const emitter = (global as any).emitter;
	if (emitter.off) {
		emitter.off(eventName, listener);
	} else if (emitter.removeEventListener) {
		emitter.removeEventListener(eventName, listener);
	} else if (emitter.removeListener) {
		emitter.removeListener(eventName, listener);
	}
}

(global as any).window.scrollTo = (global as any).scrollTo = (global as any).scrollTo || (() => ({}));

if (typeof (global as any).addEventListener !== 'function' && typeof (global as any).window?.addEventListener !== 'function') {
	(global as any).window.addEventListener = (global as any).addEventListener = (eventName: string, listener) => {
		if (typeof listener !== 'function') {
			return;
		}
		_emitOn(eventName, listener);
		// Fire 'load' once for any late registrants
		if (eventName.toLowerCase() === 'load' && !_loadFired) {
			_loadFired = true;
			const emitter = (global as any).emitter;
			if (emitter?.emit) {
				setTimeout(() => {
					emitter.emit('load');
				}, 1);
			}
		}
	};
}

if (typeof (global as any).removeEventListener !== 'function' && typeof (global as any).window?.removeEventListener !== 'function') {
	(global as any).window.removeEventListener = (global as any).removeEventListener = (eventName: string, listener) => {
		_emitOff(eventName, listener);
	};
}

// NativeScript can install global listeners before a separate window exists.
// Fill each missing alias independently; preserve existing implementations.
for (const method of ['addEventListener', 'removeEventListener']) {
	const host = global as any;
	if (typeof host.window[method] !== 'function') host.window[method] = host[method].bind(host);
	if (typeof host[method] !== 'function') host[method] = host.window[method].bind(host.window);
}
hookGamepadListeners();

// Window keys from the canvas (dispatchWindowKey) reach window listeners through this.
if (typeof (global as any).window.dispatchEvent !== 'function') {
	const host = global as any;
	host.window.dispatchEvent =
		typeof host.dispatchEvent === 'function'
			? host.dispatchEvent.bind(host)
			: (event: any) => {
					const emitter = host.emitter;
					if (typeof emitter?.notify === 'function') emitter.notify(eventData(event, emitter));
					else emitter?.emit?.(event?.type, event);
					return !event?.defaultPrevented;
				};
}

import { DOMParser as Parser } from '@xmldom/xmldom';

type DOMParserSupportedType = 'application/xhtml+xml' | 'application/xml' | 'image/svg+xml' | 'text/html' | 'text/xml';

export class DOMParser {
	parseFromString(xmlsource: string, mimeType?: DOMParserSupportedType) {
		const instance = new Parser().parseFromString(xmlsource, mimeType);
		if (mimeType === 'image/svg+xml' || mimeType === 'application/xhtml+xml' || mimeType === 'text/xml' || mimeType === 'application/xml') {
			return XMLDocument.fromParser(instance);
		} else {
			if (instance) {
				const doc = new Document();
				doc.__instance = instance as never;
				return doc;
			}
		}

		return null;
	}
}

(global as any).window.DOMParser = (global as any).DOMParser = (global as any).DOMParser || DOMParser;

(global as any).window.XMLDocument = (global as any).XMLDocument = XMLDocument;

(global as any).window.navigator = (global as any).navigator = (global as any).navigator || new Navigator();

(global as any).window['chrome'] = (global as any)['chrome'] = (global as any)['chrome'] || {
	extension: {},
};
/// https://www.w3schools.com/js/js_window_location.asp
(global as any).window.location = (global as any).location = (global as any).location || {
	href: '', //  window.location.href returns the href (URL) of the current page
	hostname: '', // window.location.hostname returns the domain name of the web host
	pathname: '', // window.location.pathname returns the path and filename of the current page
	protocol: 'https', // window.location.protocol returns the web protocol used (http: or https:)
	search: '',
	assign: null, // window.location.assign loads a new document
};
if (typeof (global as any).window.location.search !== 'string') {
	try {
		(global as any).window.location.search = '';
	} catch {
		/* native location may be sealed */
	}
}

if ((global as any).document) {
	(global as any).document.readyState = 'complete';
}

(global as any).window.ontouchstart = global.ontouchstart = () => {};
(global as any).window.onpointerdown = global.onpointerdown = () => {};

(global as any).window.setTimeout = setTimeout;
(global as any).window.clearTimeout = clearTimeout;
(global as any).window.setInterval = setInterval;
(global as any).window.clearInterval = clearInterval;
(global as any).window.requestAnimationFrame = requestAnimationFrame;
(global as any).window.cancelAnimationFrame = cancelAnimationFrame;
const matchMediaStub = (query?: string) => ({
	matches: false,
	media: query ?? '',
	onchange: null,
	addListener() {},
	removeListener() {},
	addEventListener() {},
	removeEventListener() {},
	dispatchEvent() {
		return false;
	},
});
if (typeof (global as any).window.matchMedia !== 'function') (global as any).window.matchMedia = matchMediaStub;
if (typeof (global as any).matchMedia !== 'function') (global as any).matchMedia = matchMediaStub;
// devicePixelRatio: resize.ts (read live).
if ((global as any).window.parent == null) (global as any).window.parent = (global as any).window;
if ((global as any).document) {
	const docEl = (global as any).document.documentElement;
	if (docEl && !docEl.dataset) docEl.dataset = {};
	if (typeof (global as any).document.hidden === 'undefined') {
		Object.defineProperty((global as any).document, 'hidden', { get: () => false, configurable: true });
	}
	if (typeof (global as any).document.visibilityState === 'undefined') {
		Object.defineProperty((global as any).document, 'visibilityState', { get: () => 'visible', configurable: true });
	}
}
(global as any).window.getComputedStyle = function (element, pseudoEltOptional) {
	const obj: any = {};
	obj.getPropertyValue = function (prop) {
		if (element instanceof View) {
			let val = element.style.get(prop);
			if (val !== undefined && typeof val.value && typeof val.unit) {
				if (typeof val.value && typeof val.unit) {
					return `${val.value}${val.unit}`;
				}
			}
			return val;
		}
		return '';
	};
	return obj;
};
if (typeof (global as any).postMessage === 'undefined' && typeof (global as any).window?.postMessage === 'undefined') {
	(global as any).postMessage = global.window.postMessage = (message, targetOrigin) => {
		(global as any).window.emitter.notify({
			eventName: 'message',
			data: message,
		});
	};
}

global.chrome = (<any>global.window).chrome = (<any>global.window).chrome || {};

global.chrome.runtime = (<any>global.window).chrome.runtime = (<any>global.window).chrome.runtime || {};

declare const __inspectorSendEvent;
if (typeof (global as any).chrome?.runtime?.sendMessage === 'undefined') {
	global.chrome.runtime.sendMessage = (
		extensionId?: string,
		message?: Record<any, any>, // any
		options?,
	) => {
		try {
			if (typeof extensionId === 'string') {
				__inspectorSendEvent(
					JSON.stringify({
						extensionId,
						message,
					}),
				);
			} else if (typeof extensionId === 'object') {
				__inspectorSendEvent(JSON.stringify(message));
			}
		} catch (err) {
			console.error(err);
		}
	};
}

if (typeof global.AbortController === 'undefined') {
	//@ts-ignore
	global.AbortController = global.window.AbortController = AbortController;
}

if (typeof global.AbortSignal === 'undefined') {
	//@ts-ignore
	global.AbortSignal = global.window.AbortSignal = AbortSignal;
}

// window.name, which some libraries read as a bare global (babylon's WaterMaterial).
if (typeof (global as any).name === 'undefined') {
	(global as any).name = '';
}
