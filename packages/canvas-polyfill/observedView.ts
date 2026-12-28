import { View } from '@nativescript/core';

/** The native view behind an element, or null for one that has none (the document's own elements). */
export function viewOf(target: any): View | null {
	const view = target instanceof View ? target : target?.nativeElement;
	return view instanceof View ? view : null;
}

export function isDocumentElement(target: any): boolean {
	const document = (global as any).document;
	return !!document && (target === document || target === document.documentElement || target === document.body);
}
