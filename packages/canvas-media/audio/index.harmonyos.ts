import { createNode } from '@nativescript/core/utils/arkui.harmonyos';
import { Audio as LinuxAudio } from './index.linux';

declare const ArkUI_NodeType: any;

export class Audio extends LinuxAudio {
	static createCustomView() {
		const audio = new Audio();
		audio._isCustom = true;
		audio.width = 300;
		audio.height = 40;
		return audio;
	}

	createNativeView() {
		return createNode(ArkUI_NodeType.STACK) as any;
	}
}
