export class WebGLFramebuffer {
	[Symbol.toStringTag] = 'WebGLFramebuffer';
	private readonly nativeInstance: any;
	/** @internal What recorded calls refer to it by; its own name per type, so another type reads undefined. */
	readonly _framebufferId: number | undefined;
	/** @internal Set for an XR layer's framebuffer, which JS can only bind during an XR frame. */
	_xrActive?: boolean;

	constructor(nativeInstance: any) {
		this.nativeInstance = nativeInstance;
		this._framebufferId = nativeInstance?.__id;
	}

	public get native() {
		return this.nativeInstance;
	}

	public toString() {
		return '[object WebGLFramebuffer]';
	}
}
