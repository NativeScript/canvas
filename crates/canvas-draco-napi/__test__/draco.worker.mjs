import { parentPort } from 'node:worker_threads';
import { load, read } from './setup.mjs';
import { decode } from './scenarios.mjs';

const { createDecoderModule, decodeGeometry } = await load('index.ts');
const draco = await createDecoderModule();
const data = read('cube_att.drc');
let last;
for (let i = 0; i < 100; i++) last = decode(draco, data);
const decoded = await Promise.all(Array.from({ length: 50 }, () => decodeGeometry(data)));
parentPort.postMessage({ ...last, async: decoded.at(-1).index.array.length });
