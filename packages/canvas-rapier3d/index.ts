import * as api from './src/exports';
import { setStepThreads } from './src/raw';

export * from './src/exports';
// Not in rapier.js, whose wasm build steps on one thread: call it as RAPIER.setStepThreads?.(1) in
// code shared with the web.
export { setStepThreads };

const RAPIER = { ...api, setStepThreads };
export default RAPIER;
