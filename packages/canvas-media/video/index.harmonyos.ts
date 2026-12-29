import { Video as LinuxVideo } from './index.linux';

declare const interop: any;

export class Video extends LinuxVideo {
	static createCustomView() {
		const video = new Video();
		video._isCustom = true;
		video.width = 300;
		video.height = 150;
		return video;
	}

	createNativeView() {
		return new interop.Pointer(this._bridge.widget);
	}
}
