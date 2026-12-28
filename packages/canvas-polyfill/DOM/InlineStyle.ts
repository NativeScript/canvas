import { unsetValue } from '@nativescript/core';

const kebab = (name: string) => (name.startsWith('--') ? name : name.replace(/[A-Z]/g, (letter) => `-${letter.toLowerCase()}`));
const camel = (name: string) => (name.startsWith('--') ? name : name.replace(/-([a-z])/g, (_, letter) => letter.toUpperCase()));

class Declarations {
	private _values = new Map<string, string>();

	constructor(private _view: any) {}

	setProperty(name: string, value: unknown) {
		const next = new Map(this._values);
		const text = value == null ? '' : String(value).trim();
		text ? next.set(kebab(name), text) : next.delete(kebab(name));
		this._apply(next);
	}

	private _apply(next: Map<string, string>) {
		const previous = this._values;
		if (next.size === previous.size && Array.from(next).every(([name, value]) => previous.get(name) === value)) {
			return;
		}
		this._values = next;
		try {
			// Older versions of core only add to what's there.
			previous.forEach((_, name) => next.has(name) || (this._view.style[camel(name)] = unsetValue));
			this._view.setInlineStyle(this.cssText);
		} catch (e) {
			// CSS that doesn't parse leaves the style as it was.
			this._values = previous;
			this._view.setInlineStyle(this.cssText);
		}
	}

	getPropertyValue(name: string): string {
		return this._values.get(kebab(name)) ?? '';
	}

	removeProperty(name: string): string {
		const value = this.getPropertyValue(name);
		this.setProperty(name, '');
		return value;
	}

	getPropertyPriority(): string {
		return '';
	}

	item(index: number): string {
		return Array.from(this._values.keys())[index] ?? '';
	}

	get length(): number {
		return this._values.size;
	}

	get cssText(): string {
		return Array.from(this._values, ([name, value]) => `${name}: ${value};`).join(' ');
	}

	set cssText(text: string) {
		const next = new Map<string, string>();
		for (const declaration of String(text ?? '').split(/;(?![^(]*\))/)) {
			const at = declaration.indexOf(':');
			if (at > 0) {
				next.set(
					kebab(declaration.slice(0, at).trim()),
					declaration
						.slice(at + 1)
						.replace(/\s*!important\s*$/, '')
						.trim(),
				);
			}
		}
		this._apply(next);
	}
}

/** `element.style` over a Mason view, which takes CSS text. */
export function inlineStyle(view: any): any {
	return new Proxy(new Declarations(view), {
		get(style: any, key) {
			if (typeof key === 'symbol' || key in style) {
				const value = style[key];
				return typeof value === 'function' ? value.bind(style) : value;
			}
			return style.getPropertyValue(key);
		},
		set(style: any, key, value) {
			if (key === 'cssText') {
				style.cssText = value;
			} else if (typeof key === 'string') {
				style.setProperty(key, value);
			}
			return true;
		},
	});
}
