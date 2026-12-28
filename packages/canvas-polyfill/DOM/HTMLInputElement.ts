import { keyCodeOf } from '@nativescript/canvas/Canvas/keyCodes';
import { masonkit } from '../masonkit';
import { pageCanvas } from '../pageBody';
import { PlacedElement } from './PlacedElement';

/** Attributes by what they're called on the element. */
const PROPERTY: Record<string, string> = {
	readonly: 'readOnly',
	maxlength: 'maxLength',
	minlength: 'minLength',
	tabindex: 'tabIndex',
	class: 'className',
	value: 'defaultValue',
	checked: 'defaultChecked',
	formnovalidate: 'formNoValidate',
	novalidate: 'noValidate',
};
const FLAGS = new Set(['disabled', 'readOnly', 'required', 'autofocus', 'multiple', 'defaultChecked', 'formNoValidate', 'noValidate']);

let active: TextFieldElement | null = null;

/** The field with the keyboard, if any. */
export function activeField(): TextFieldElement | null {
	return active;
}

export abstract class TextFieldElement extends PlacedElement {
	private _attributes = new Map<string, string>();
	private _handlers = new Map<string, Map<any, (event: any) => void>>();
	private _leave: (() => void) | null = null;

	constructor(tagName: string, view: any) {
		super(tagName, view);
		view.addEventListener('focus', () => this._focused());
		view.addEventListener('blur', () => this._blurred());
	}

	_isField() {
		return true;
	}

	private _focused() {
		active = this;
		const canvas = pageCanvas();
		if (!canvas || this._leave) {
			return;
		}
		// Pressing anything that takes no focus leaves the field, unless a listener prevents it.
		const press = (event: any) => {
			if (!event.defaultPrevented) {
				(this as any).blur();
			}
		};
		canvas.addEventListener('mousedown', press);
		this._leave = () => canvas.removeEventListener('mousedown', press);
	}

	private _blurred() {
		if (active === this) {
			active = null;
		}
		this._leave?.();
		this._leave = null;
	}

	remove() {
		if (active === this) {
			(this as any).blur();
			this._blurred();
		}
		super.remove();
	}

	addEventListener(type: string, handler: any, options: any = {}) {
		if (handler == null) {
			return;
		}
		type = String(type);
		let handlers = this._handlers.get(type);
		if (!handlers) {
			this._handlers.set(type, (handlers = new Map()));
		}
		if (handlers.has(handler)) {
			return;
		}
		const listener = (event: any) => {
			if (options?.once) {
				this.removeEventListener(type, handler);
			}
			const own = this._event(event);
			typeof handler === 'function' ? handler.call(this, own) : handler.handleEvent(own);
		};
		handlers.set(handler, listener);
		this.nativeElement.addEventListener(type, listener);
	}

	removeEventListener(type: string, handler?: any) {
		type = String(type);
		const handlers = this._handlers.get(type);
		for (const [key, listener] of Array.from(handlers ?? [])) {
			if (handler === undefined || key === handler) {
				handlers.delete(key);
				this.nativeElement.removeEventListener(type, listener);
			}
		}
	}

	/** Mason's event with this element as the target, where it has the view. */
	private _event(event: any) {
		const own: PropertyDescriptorMap = {};
		for (const name of ['target', 'currentTarget', 'srcElement']) {
			own[name] = { value: this };
		}
		if (typeof event.key === 'string' && event.keyCode === undefined) {
			own.keyCode = own.which = { value: keyCodeOf(event.key, event.code || event.key) };
		}
		return Object.create(event, own);
	}

	setAttribute(name: string, value: unknown) {
		name = String(name).toLowerCase();
		const text = String(value);
		this._attributes.set(name, text);
		if (name === 'id') {
			this.id = text;
		} else if (name === 'style') {
			this.style.cssText = text;
		} else {
			const property = PROPERTY[name] ?? name;
			(this.nativeElement as any)[property] = FLAGS.has(property) ? true : text;
		}
	}

	getAttribute(name: string): string {
		return this._attributes.get(String(name).toLowerCase()) ?? null;
	}

	hasAttribute(name: string): boolean {
		return this._attributes.has(String(name).toLowerCase());
	}

	removeAttribute(name: string) {
		name = String(name).toLowerCase();
		if (!this._attributes.delete(name)) {
			return;
		}
		if (name === 'style') {
			this.style.cssText = '';
		} else {
			const property = PROPERTY[name] ?? name;
			(this.nativeElement as any)[property] = FLAGS.has(property) ? false : '';
		}
	}
}

export class HTMLInputElement extends TextFieldElement {
	constructor(view?: any) {
		super('input', view ?? new (masonkit().Input)());
	}

	click() {
		(this.nativeElement as any).click();
	}
}

export class HTMLTextAreaElement extends TextFieldElement {
	constructor(view?: any) {
		super('textarea', view ?? new (masonkit().TextArea)());
	}

	get type() {
		return 'textarea';
	}
}

const EVENTS = ['input', 'beforeinput', 'change', 'invalid', 'focus', 'blur', 'keydown', 'keyup', 'click', 'compositionstart', 'compositionupdate', 'compositionend'];

const SHARED = ['value', 'defaultValue', 'placeholder', 'name', 'disabled', 'readOnly', 'required', 'autofocus', 'minLength', 'maxLength', 'tabIndex', 'title', 'selectionStart', 'selectionEnd', 'selectionDirection', 'willValidate', 'validity', 'validationMessage'];
const METHODS = ['focus', 'blur', 'select', 'setSelectionRange', 'setRangeText', 'checkValidity', 'reportValidity', 'setCustomValidity'];

function forward(prototype: any, properties: string[], methods: string[]) {
	for (const name of properties) {
		Object.defineProperty(prototype, name, {
			get(this: any) {
				return this.nativeElement[name];
			},
			set(this: any, value) {
				this.nativeElement[name] = value;
			},
			configurable: true,
			enumerable: true,
		});
	}
	for (const name of methods) {
		prototype[name] = function (this: any, ...args: any[]) {
			return this.nativeElement[name](...args);
		};
	}
}

forward(TextFieldElement.prototype, SHARED, METHODS);
forward(HTMLInputElement.prototype, ['type', 'checked', 'defaultChecked', 'min', 'max', 'step', 'pattern', 'size', 'accept', 'multiple', 'valueAsNumber', 'valueAsDate'], ['showPicker']);
forward(HTMLTextAreaElement.prototype, ['rows', 'cols'], []);

Object.defineProperty(TextFieldElement.prototype, 'className', {
	get(this: any) {
		return this.nativeElement?.className ?? '';
	},
	set(this: any, value) {
		// Node's constructor sets one for SVG before there's a view.
		if (this.nativeElement) {
			this.nativeElement.className = String(value);
		}
	},
	configurable: true,
});

for (const type of EVENTS) {
	const key = Symbol(type);
	Object.defineProperty(TextFieldElement.prototype, `on${type}`, {
		get(this: any) {
			return this[key]?.callback ?? null;
		},
		set(this: any, callback) {
			if (this[key]) {
				this.removeEventListener(type, this[key]);
			}
			this[key] = typeof callback === 'function' ? { callback, handleEvent: (event: any) => callback.call(this, event) } : null;
			this.addEventListener(type, this[key]);
		},
		configurable: true,
	});
}

/** The element for a Mason field, the same one each time. */
export function fieldFor(view: any): TextFieldElement | null {
	if (view?.__domWrapper) {
		return view.__domWrapper;
	}
	const mason = masonkit();
	if (mason?.Input && view instanceof mason.Input) {
		return new HTMLInputElement(view);
	}
	return mason?.TextArea && view instanceof mason.TextArea ? new HTMLTextAreaElement(view) : null;
}
