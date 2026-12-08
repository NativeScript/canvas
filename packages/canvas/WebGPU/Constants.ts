export enum GPUBufferUsage {
	MAP_READ = 0x0001,
	MAP_WRITE = 0x0002,
	COPY_SRC = 0x0004,
	COPY_DST = 0x0008,
	INDEX = 0x0010,
	VERTEX = 0x0020,
	UNIFORM = 0x0040,
	STORAGE = 0x0080,
	INDIRECT = 0x0100,
	QUERY_RESOLVE = 0x0200,
}

export enum GPUMapMode {
	READ = 0x0001,
	WRITE = 0x0002,
}

export enum GPUTextureUsage {
	COPY_SRC = 0x01,
	COPY_DST = 0x02,
	RENDER_ATTACHMENT = 0x10,
	STORAGE_BINDING = 0x08,
	TEXTURE_BINDING = 0x04,
	TRANSIENT_ATTACHMENT = 0x20,
}

export enum GPUShaderStage {
	VERTEX = 0x1,
	FRAGMENT = 0x2,
	COMPUTE = 0x4,
}

export enum GPUColorWrite {
	RED = 0x1,
	GREEN = 0x2,
	BLUE = 0x4,
	ALPHA = 0x8,
	ALL = 0xf,
}

export enum GPUDeviceLostReason {
	unknown,
	destroyed,
}

export const native_ = Symbol('[[native]]');
export const mapState_ = Symbol('[[mapState]]');
export const contextPtr_ = Symbol('[[contextPtr]]');
export const adapter_ = Symbol('[[adapter]]');
// owning GPUCanvasContext stamped on the getCurrentTexture() texture (for release at present)
export const swapchainContext_ = Symbol('[[swapchainContext]]');
