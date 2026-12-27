import { EventData, Page } from '@nativescript/core';
import { DemoSharedCanvasWebXR } from '@demo/shared/canvas-webxr';

export function navigatingTo(args: EventData) {
	const page = <Page>args.object;
	page.bindingContext = new DemoModel();
}

export class DemoModel extends DemoSharedCanvasWebXR {}
