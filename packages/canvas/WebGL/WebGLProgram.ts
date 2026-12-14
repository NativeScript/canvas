export class WebGLProgram {
	[Symbol.toStringTag] = 'WebGLProgram';
	private readonly nativeInstance: any;
	/** @internal What recorded calls refer to it by; its own name per type, so another type reads undefined. */
	readonly _programId: number | undefined;

	constructor(nativeInstance: any) {
		this.nativeInstance = nativeInstance;
		this._programId = nativeInstance?.__id;
	}

	public get native() {
		return this.nativeInstance;
	}
}
