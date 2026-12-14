export class WebGLUniformLocation {
	[Symbol.toStringTag] = 'WebGLUniformLocation';
	private readonly nativeInstance: any;
	/** @internal What recorded calls refer to it by; its own name per type, so another type reads undefined. */
	readonly _locationId: number | undefined;

	constructor(nativeInstance: any) {
		this.nativeInstance = nativeInstance;
		this._locationId = nativeInstance?.__id;
	}

	public get native() {
		return this.nativeInstance;
	}

	public toString() {
		return '[object WebGLUniformLocation]';
	}
}
