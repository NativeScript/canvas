/** Levels of the depth image, for one of up to 2048 by 2048. */
export const MAX_DEPTH_LEVELS = 12;
/** Six planes, the eye, the matrix to clip space, the counts and the levels of the depth image. */
export const VIEW_FLOATS = 48 + MAX_DEPTH_LEVELS * 4;
/** vec4s per geometry: sphere, distances of the levels, center and half size of the box. */
export const GEOMETRY_STRIDE = 4;
/** The object isn't visible. */
export const HIDDEN = 0x80000000;

const VIEW = /* wgsl */ `
struct View {
	planes: array<vec4f, 6>,
	eye: vec4f,
	toClip: mat4x4f,
	// Objects, and whether to test them against the depth image.
	counts: vec4u,
	// Offset, width and height.
	levels: array<vec4u, ${MAX_DEPTH_LEVELS}>,
};
@group(0) @binding(0) var<uniform> view: View;
`;

const IS_BEHIND = /* wgsl */ `
@group(0) @binding(7) var<storage, read> depths: array<f32>;

// Whether a box is behind what the depth image shows.
fn isBehind(toClip: mat4x4f, center: vec3f, half: vec3f) -> bool {
	let middle = toClip * vec4f(center, 1.0);
	let x = toClip[0] * half.x;
	let y = toClip[1] * half.y;
	let z = toClip[2] * half.z;
	var lowest = vec3f(1e30);
	var highest = vec3f(-1e30);
	var nearest = 1e30;
	for (var corner = 0u; corner < 8u; corner++) {
		let side = vec3f(vec3u(corner & 1u, (corner >> 1u) & 1u, corner >> 2u)) * 2.0 - 1.0;
		let at = middle + x * side.x + y * side.y + z * side.z;
		nearest = min(nearest, at.w);
		lowest = min(lowest, at.xyz / at.w);
		highest = max(highest, at.xyz / at.w);
	}
	// A box that reaches behind the camera has no place in the image.
	if (nearest <= 1e-4) { return false; }
	let size = vec2f(view.levels[0].yz);
	let start = clamp(floor(vec2f(lowest.x + 1.0, 1.0 - highest.y) * 0.5 * size), vec2f(0.0), size - 1.0);
	let end = clamp(floor(vec2f(highest.x + 1.0, 1.0 - lowest.y) * 0.5 * size), vec2f(0.0), size - 1.0);
	// The level where the box covers at most 2 by 2.
	let span = max(max(end.x - start.x, end.y - start.y), 1.0);
	let index = min(u32(ceil(log2(span))), view.counts.z - 1u);
	let level = view.levels[index].xyz;
	let a = min(vec2u(start) >> vec2u(index), level.yz - 1u);
	let b = min(vec2u(end) >> vec2u(index), level.yz - 1u);
	let top = level.x + a.y * level.y;
	let bottom = level.x + b.y * level.y;
	let farthest = max(max(depths[top + a.x], depths[top + b.x]), max(depths[bottom + a.x], depths[bottom + b.x]));
	return lowest.z > farthest + 1e-6;
}
`;

export const cullShader = (occlusion: boolean) => /* wgsl */ `${VIEW}
struct Draw {
	indexCount: u32,
	instanceCount: atomic<u32>,
	firstIndex: u32,
	baseVertex: u32,
	firstInstance: u32,
};
@group(0) @binding(1) var<storage, read> objects: array<u32>;
@group(0) @binding(2) var<storage, read> firstDraws: array<u32>;
@group(0) @binding(3) var<storage, read> matrices: array<mat4x4f>;
@group(0) @binding(4) var<storage, read> geometries: array<vec4f>;
@group(0) @binding(5) var<storage, read_write> draws: array<Draw>;
@group(0) @binding(6) var<storage, read_write> visible: array<u32>;
${occlusion ? IS_BEHIND : ''}
@compute @workgroup_size(64)
fn main(@builtin(global_invocation_id) id: vec3u) {
	let object = id.x;
	if (object >= view.counts.x || objects[object] >= ${HIDDEN}u) { return; }
	let geometry = objects[object] * ${GEOMETRY_STRIDE}u;
	let matrix = matrices[object];
	let sphere = geometries[geometry];
	let center = (matrix * vec4f(sphere.xyz, 1.0)).xyz;
	let scale = max(dot(matrix[0].xyz, matrix[0].xyz), max(dot(matrix[1].xyz, matrix[1].xyz), dot(matrix[2].xyz, matrix[2].xyz)));
	let radius = sphere.w * sqrt(scale);
	for (var i = 0u; i < 6u; i++) {
		if (dot(view.planes[i].xyz, center) + view.planes[i].w < -radius) { return; }
	}
	let boxCenter = geometries[geometry + 2u];
	let away = distance(center, view.eye.xyz);
	if (away > boxCenter.w) { return; }
	${occlusion ? 'if (view.counts.y != 0u && isBehind(view.toClip * matrix, boxCenter.xyz, geometries[geometry + 3u].xyz)) { return; }' : ''}
	let level = u32(dot(step(geometries[geometry + 1u], vec4f(away)), vec4f(1.0)));
	let draw = firstDraws[object] + level;
	visible[draws[draw].firstInstance + atomicAdd(&draws[draw].instanceCount, 1u)] = object;
}
`;

/** Draws what was visible last frame where it is now. */
export const DEPTH_SHADER = /* wgsl */ `${VIEW}
@group(0) @binding(1) var<storage, read> objects: array<u32>;
@group(0) @binding(2) var<storage, read> matrices: array<mat4x4f>;
@group(0) @binding(3) var<storage, read> visible: array<u32>;

@vertex
fn main(@location(0) position: vec3f, @builtin(instance_index) instance: u32) -> @builtin(position) vec4f {
	let object = visible[instance];
	if (objects[object] >= ${HIDDEN}u) { return vec4f(0.0, 0.0, 0.0, 1.0); }
	return view.toClip * (matrices[object] * vec4f(position, 1.0));
}
`;

/** The farthest of a texel and those around it, as an object can cover part of a texel. */
export const FIRST_LEVEL_SHADER = /* wgsl */ `
@group(0) @binding(0) var image: texture_depth_2d;
@group(0) @binding(1) var<storage, read_write> depths: array<f32>;

@compute @workgroup_size(8, 8)
fn main(@builtin(global_invocation_id) id: vec3u) {
	let size = vec2i(textureDimensions(image));
	let at = vec2i(id.xy);
	if (any(at >= size)) { return; }
	var farthest = 0.0;
	for (var y = -1; y <= 1; y++) {
		for (var x = -1; x <= 1; x++) {
			farthest = max(farthest, textureLoad(image, clamp(at + vec2i(x, y), vec2i(0), size - 1), 0));
		}
	}
	depths[at.y * size.x + at.x] = farthest;
}
`;

export const NEXT_LEVEL_SHADER = /* wgsl */ `
struct Levels { source: vec4u, next: vec4u };
@group(0) @binding(0) var<uniform> levels: Levels;
@group(0) @binding(1) var<storage, read_write> depths: array<f32>;

fn read(at: vec2u) -> f32 {
	let inside = min(at, levels.source.yz - 1u);
	return depths[levels.source.x + inside.y * levels.source.y + inside.x];
}

@compute @workgroup_size(8, 8)
fn main(@builtin(global_invocation_id) id: vec3u) {
	if (any(id.xy >= levels.next.yz)) { return; }
	let at = id.xy * 2u;
	depths[levels.next.x + id.y * levels.next.y + id.x] = max(max(read(at), read(at + vec2u(1u, 0u))), max(read(at + vec2u(0u, 1u)), read(at + 1u)));
}
`;
