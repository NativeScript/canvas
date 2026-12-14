export class WebGLVertexArrayObject {
	[Symbol.toStringTag] = 'WebGLVertexArrayObject';
	private readonly nativeInstance: any;
	/** @internal What recorded calls refer to it by; its own name per type, so another type reads undefined. */
	readonly _vertexArrayId: number | undefined;

	constructor(nativeInstance: any) {
		this.nativeInstance = nativeInstance;
		this._vertexArrayId = nativeInstance?.__id;
	}

	public get native() {
		return this.nativeInstance;
	}

	public toString() {
		return '[object WebGLVertexArrayObject]';
	}
}
