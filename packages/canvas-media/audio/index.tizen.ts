import { createView } from '@nativescript/core/utils/nui.tizen';
import { Audio as LinuxAudio } from './index.linux';

export class Audio extends LinuxAudio {
	static createCustomView() {
		const audio = new Audio();
		audio._isCustom = true;
		audio.width = 300;
		audio.height = 40;
		return audio;
	}

	createNativeView() {
		return createView() as any;
	}
}
