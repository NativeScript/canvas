import * as api from './src/exports';
import { writeBodyMatrices } from './src/poses';
import { setStepThreads } from './src/raw';

export * from './src/exports';
// Not in rapier.js: call them as RAPIER.setStepThreads?.(1) in code shared with the web.
export { setStepThreads, writeBodyMatrices };

const RAPIER = { ...api, setStepThreads, writeBodyMatrices };
export default RAPIER;
