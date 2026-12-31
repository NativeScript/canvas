// Only @nativescript/core builds with HarmonyOS support have these. Remove once the core this repo installs does.
declare module '@nativescript/core/utils/arkui.harmonyos' {
	export function createNode(type: number): any;
	export function createWidget(node: any, layoutKind: number, host?: any, owned?: boolean): any;
	export function destroyWidget(widget: any): void;
	export function onNodeEvent(widget: any, type: number, handler: (event: any) => void): void;
	export function offNodeEvent(widget: any, type: number, handler?: (event: any) => void): void;
	export class Int {
		constructor(value: number);
		value: number;
	}
	export function setValues(widget: any, attribute: number, values: (number | Int)[], string?: string | null, object?: any): void;
	export function setColor(widget: any, attribute: number, color: import('@nativescript/core').Color | null | undefined): void;
}

declare module '@nativescript/core/utils/arkts.harmonyos' {
	export function systemModule(name: string): any;
}

declare module 'ns:arkts' {
	export function withHandle(value: any, callback: (env: any, value: any) => number): number;
}
