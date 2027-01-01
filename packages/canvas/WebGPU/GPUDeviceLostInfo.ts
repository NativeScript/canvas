import { GPUDeviceLostReason, native_ } from './Constants';

export class GPUDeviceLostInfo {
	[native_]: { reason: GPUDeviceLostReason; message: string | null };

	static fromNative(info: { reason: GPUDeviceLostReason; message: string | null }): GPUDeviceLostInfo {
		const ret = new GPUDeviceLostInfo();
		ret[native_] = info;
		return ret;
	}

	get message(): string {
		return this[native_].message ?? '';
	}

	get reason(): 'unknown' | 'destroyed' {
		return this[native_].reason === GPUDeviceLostReason.destroyed ? 'destroyed' : 'unknown';
	}
}
