import { Video as LinuxVideo } from './index.linux';

declare const NativeScript: any;

export class Video extends LinuxVideo {
	static createCustomView() {
		const video = new Video();
		video._isCustom = true;
		video.width = 300;
		video.height = 150;
		return video;
	}

	createNativeView() {
		const { NativeGLView } = NativeScript;
		const player = this._player as any;
		const view = new NativeGLView(...player.viewArguments());
		player.setView(NativeGLView.RequestRender, view.Address);
		return view;
	}

	disposeNativeView() {
		(this._player as any).setView(0, 0);
		super.disposeNativeView();
	}

	_onFrame() {
		(this._player as any).redraw();
		super._onFrame();
	}
}
