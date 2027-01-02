// Only @nativescript/core builds with Tizen support have these. Remove once the core this repo installs does.
declare module '@nativescript/core/utils/nui.tizen' {
	export const enum EventKind {
		Focus = 1,
		Blur,
		Touch,
	}
	export const enum Kind {
		View,
		Label,
		Image,
	}
	export const enum Op {
		Image = 60,
		Fitting,
	}
	export class NUINode {
		constructor(kind: Kind | null, view?: any);
		readonly view: any;
		call(operation: Op, ...args: (number | string | boolean)[]): number;
	}
	export function createView(): NUINode;
}
