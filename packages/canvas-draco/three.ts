import { DRACOLoader } from 'three/examples/jsm/loaders/DRACOLoader.js';
import { decodeGeometry } from './decode';

class NativeDecoder {
	_callbacks: Record<number, { resolve(message: any): void; reject(message: any): void }> = {};
	_taskCosts: Record<number, number> = {};
	_taskLoad = 0;

	postMessage({ id, buffer, taskConfig }: any) {
		decodeGeometry(buffer, taskConfig).then(
			(geometry: any) => {
				for (const attribute of geometry.attributes) {
					if (attribute.name === 'color') {
						attribute.vertexColorSpace = taskConfig.vertexColorSpace;
					}
				}
				this._callbacks[id].resolve({ type: 'decode', id, geometry });
			},
			(error) => {
				console.error(error);
				this._callbacks[id].reject({ type: 'error', id, error: error.message });
			},
		);
	}

	terminate() {}
}

const loader = DRACOLoader.prototype as any;

loader._initDecoder = function () {
	return this.decoderPending || (this.decoderPending = Promise.resolve());
};

loader._getWorker = function (taskID: number, taskCost: number) {
	return this._initDecoder().then(() => {
		if (this.workerPool.length === 0) {
			this.workerPool.push(new NativeDecoder());
		}
		const worker = this.workerPool[0];
		worker._taskCosts[taskID] = taskCost;
		worker._taskLoad += taskCost;
		return worker;
	});
};

export * from 'three/examples/jsm/loaders/DRACOLoader.js';
