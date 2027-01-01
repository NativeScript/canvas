import { FIRST_LEVEL_SHADER, MAX_DEPTH_LEVELS, NEXT_LEVEL_SHADER } from './shaders';

const powerOfTwo = (value: number) => 2 ** Math.min(MAX_DEPTH_LEVELS - 1, Math.max(0, Math.round(Math.log2(value))));

/** A small depth image of one camera, with levels that each keep the farthest depth of the one before. */
export class DepthPyramid {
	readonly width: number;
	readonly height: number;
	/** Offset, width and height of each level. */
	readonly levels: [number, number, number][] = [];
	readonly target: GPUTextureView;
	readonly depths: GPUBuffer;
	private _texture: GPUTexture;
	private _sizes: GPUBuffer;
	private _steps: { pipeline: GPUComputePipeline; group: GPUBindGroup; width: number; height: number }[] = [];

	constructor(device: GPUDevice, size: { width?: number; height?: number }) {
		this.width = powerOfTwo(size.width ?? 1024);
		this.height = powerOfTwo(size.height ?? 512);
		let total = 0;
		for (let w = this.width, h = this.height; ; w = Math.max(1, w >> 1), h = Math.max(1, h >> 1)) {
			this.levels.push([total, w, h]);
			total += w * h;
			if (w === 1 && h === 1) break;
		}
		this._texture = device.createTexture({ label: 'gpu batch depth', size: [this.width, this.height], format: 'depth32float', usage: GPUTextureUsage.RENDER_ATTACHMENT | GPUTextureUsage.TEXTURE_BINDING });
		this.target = this._texture.createView();
		this.depths = device.createBuffer({ label: 'gpu batch depth levels', size: total * 4, usage: GPUBufferUsage.STORAGE });

		const stride = Math.max(32, device.limits.minUniformBufferOffsetAlignment);
		const sizes = new Uint32Array((this.levels.length * stride) / 4);
		const pipeline = (code: string) => device.createComputePipeline({ layout: 'auto', compute: { module: device.createShaderModule({ code }), entryPoint: 'main' } });
		const first = pipeline(FIRST_LEVEL_SHADER);
		const next = pipeline(NEXT_LEVEL_SHADER);
		this._sizes = device.createBuffer({ label: 'gpu batch depth sizes', size: sizes.byteLength, usage: GPUBufferUsage.UNIFORM | GPUBufferUsage.COPY_DST });
		this.levels.forEach((level, i) => {
			const [, width, height] = level;
			let group: GPUBindGroup;
			if (i === 0) {
				group = device.createBindGroup({
					layout: first.getBindGroupLayout(0),
					entries: [
						{ binding: 0, resource: this.target },
						{ binding: 1, resource: { buffer: this.depths } },
					],
				});
			} else {
				sizes.set(this.levels[i - 1], (i * stride) / 4);
				sizes.set(level, (i * stride) / 4 + 4);
				group = device.createBindGroup({
					layout: next.getBindGroupLayout(0),
					entries: [
						{ binding: 0, resource: { buffer: this._sizes, offset: i * stride, size: 32 } },
						{ binding: 1, resource: { buffer: this.depths } },
					],
				});
			}
			this._steps.push({ pipeline: i === 0 ? first : next, group, width, height });
		});
		device.queue.writeBuffer(this._sizes, 0, sizes);
	}

	/** Makes the levels from the image in `target`. */
	build(pass: GPUComputePassEncoder) {
		for (const { pipeline, group, width, height } of this._steps) {
			pass.setPipeline(pipeline);
			pass.setBindGroup(0, group);
			pass.dispatchWorkgroups(Math.ceil(width / 8), Math.ceil(height / 8));
		}
	}

	destroy() {
		this._texture.destroy();
		this.depths.destroy();
		this._sizes.destroy();
	}
}
