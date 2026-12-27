import { Style, unsetValue } from '@nativescript/core';
import { Canvas } from '@nativescript/canvas';

// Core's Style has no CSSStyleDeclaration methods.
const camelCase = (property: string) => String(property).replace(/-([a-z])/g, (_, letter) => letter.toUpperCase());

const methods = {
	getPropertyValue(property: string): string {
		const value = this[camelCase(property)];
		if (value === undefined || value === null || value === unsetValue) {
			return '';
		}
		return typeof value === 'object' && 'unit' in value ? (value.unit === '%' ? `${value.value * 100}%` : `${value.value}${value.unit}`) : String(value);
	},
	getPropertyPriority(): string {
		return '';
	},
	setProperty(property: string, value: any) {
		const name = camelCase(property);
		this[name] = value === '' || value === null || value === undefined ? (name in Style.prototype ? unsetValue : '') : value;
	},
	removeProperty(property: string): string {
		const value = this.getPropertyValue(property);
		this.setProperty(property, '');
		return value;
	},
};

for (const name of Object.keys(methods)) {
	if (!(name in Style.prototype)) {
		Object.defineProperty(Style.prototype, name, { value: methods[name], configurable: true, writable: true });
	}
}

// CSS pixels, which core reads as device pixels.
const PIXELS = /^\s*(\d*\.?\d+)px\s*$/;

for (const name of ['width', 'height']) {
	const property = Object.getOwnPropertyDescriptor(Style.prototype, name);
	if (property?.set) {
		Object.defineProperty(Style.prototype, name, {
			...property,
			set(value: any) {
				const pixels = typeof value === 'string' && PIXELS.exec(value);
				property.set.call(this, pixels && this.view instanceof Canvas ? Number(pixels[1]) : value);
			},
		});
	}
}
