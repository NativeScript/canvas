export class WebGLRenderbuffer {
	[Symbol.toStringTag] = 'WebGLRenderbuffer';
	private readonly nativeInstance: any;
	/** @internal What recorded calls refer to it by; its own name per type, so another type reads undefined. */
	readonly _renderbufferId: number | undefined;

	constructor(nativeInstance: any) {
		this.nativeInstance = nativeInstance;
		this._renderbufferId = nativeInstance?.__id;
	}

	public get native() {
		return this.nativeInstance;
	}

	public toString() {
		return '[object WebGLRenderbuffer]';
	}
}
