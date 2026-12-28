import { PlacedElement } from './PlacedElement';
import { StackLayout, View } from '@nativescript/core';

export class HTMLDivElement extends PlacedElement {
	constructor(view?: View) {
		super('div', view instanceof View ? view : new StackLayout());

		if (!this.nativeElement.__domElement) {
			this.nativeElement.__domElement = new DOMParser().parseFromString('<div></div>', 'text/html').documentElement as never;
		}
	}

	get innerHTML() {
		return (<any>this.nativeElement)?.__domElement?.children[1]?.children[0]?.innerHTML;
	}

	set innerHTML(value) {
		if (typeof value === 'string') {
			this.nativeElement.__domElement = new DOMParser().parseFromString(`<div>${value}</div>`, 'text/html').documentElement as never;
		}
	}
}
