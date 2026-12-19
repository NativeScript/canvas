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
	BLAS_INPUT = 0x10000000,
}

export enum GPUAccelerationStructureFlags {
	ALLOW_UPDATE = 0x01,
	ALLOW_COMPACTION = 0x02,
	PREFER_FAST_TRACE = 0x04,
	PREFER_FAST_BUILD = 0x08,
	LOW_MEMORY = 0x10,
	USE_TRANSFORM = 0x20,
	ALLOW_RAY_HIT_VERTEX_RETURN = 0x40,
}

export enum GPUAccelerationStructureGeometryFlags {
	OPAQUE = 0x1,
	NO_DUPLICATE_ANY_HIT_INVOCATION = 0x2,
}

export enum GPUAccelerationStructureInstanceFlags {
	FRONT_FACE_CCW = 0x1,
	FORCE_OPAQUE = 0x2,
	FORCE_NO_OPAQUE = 0x4,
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
