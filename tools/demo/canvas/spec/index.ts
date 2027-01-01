/**
 * Web-spec conformance for the drawing contexts. One command:
 *
 *   adb shell am start -n org.nativescript.plugindemo/com.tns.NativeScriptActivity \
 *     --es demo canvas-spec
 *   adb logcat -d | grep 'SPEC|'
 *
 * `--es suite <prefix>` narrows the run: a group (`2d`, `webgl`, `webgpu`,
 * `imagebitmap`, `bitmaprenderer`, `lifecycle`, `host`, `offscreen` (with `offscreen.worker`), `htmlincanvas`, `svg`, `textfields` (with Mason installed), `audio` and `media` on Windows, Linux and HarmonyOS) or a single suite (`2d.path2d`).
 * `contextlost` (Windows) runs on its own: it removes the GPU device.
 */

import { runAll, results, setPageCanvas } from './harness';
import { registerContext2DSpec } from './context2d';
import { registerImageBitmapSpec } from './imagebitmap';
import { registerWebGLSpec } from './webgl';
import { registerWebGPUSpec } from './webgpu';
import { registerWebGPUBindlessSpec } from './webgpu-bindless';
import { registerWebGPUShareSpec } from './webgpu-share';
import { registerWebGPURayQuerySpec } from './webgpu-rayquery';
import { registerCanvasSourceSpec } from './canvassource';
import { registerNativeImageSpec } from './nativeimage';
import { registerScalingSpec } from './scaling';
import { registerContextLossSpec } from './contextloss';
import { registerAudioSpec } from './audio';
import { registerAudioSchedulingSpec } from './audio-scheduling';
import { registerAudioDecodeSpec } from './audio-decode';
import { registerAudioOfflineSuspendSpec } from './audio-offline-suspend';
import { registerAudioWorkletSpec } from './audio-worklet';
import { registerAudioOfflineRenderSpec } from './audio-offline-render';
import { registerAudioGraphSpec } from './audio-graph';
import { registerAudioApiSpec } from './audio-api';
import { registerAudioDspSpec } from './audio-dsp';
import { registerAudioNodesSpec } from './audio-nodes';
import { registerAudioInterruptionSpec } from './audio-interruption';
import { registerMediaSpec } from './media';
import { registerHostSpec } from './host';
import { registerInputSpec } from './input';
import { registerLifecycleSpec } from './lifecycle';
import { registerOffscreenCanvasSpec } from './offscreen';
import { registerOffscreenWorkerSpec } from './offscreen-worker';
import { registerHtmlInCanvasSpec } from './htmlincanvas';
import { registerSvgSpec } from './svg';
import { registerDracoSpec } from './draco';
import { registerGltfSpec } from './gltf';
import { registerWebSocketSpec } from './websocket';
import { registerTextFieldSpec } from './textfields';
import { registerJoltSpec } from './jolt';
import { registerRapier2DSpec } from './rapier2d';
import { registerRapier3DSpec } from './rapier3d';
import { registerThreeGPUBatchSpec } from './three-gpubatch';
import { registerPixiGPUBatchSpec } from './pixi-gpubatch';

declare const __WINDOWS__: boolean, __LINUX__: boolean, __HARMONYOS__: boolean;

export type SpecGroup = string;

export async function runSpecTests(group: SpecGroup = 'all') {
	console.log(`SPEC|run|${group}`);
	const started = Date.now();

	// Registration only pushes closures; the filter decides what runs.
	registerContext2DSpec();
	registerImageBitmapSpec();
	registerWebGLSpec();
	registerWebGPUSpec();
	registerWebGPUBindlessSpec();
	registerWebGPUShareSpec();
	registerWebGPURayQuerySpec();
	registerCanvasSourceSpec();
	registerNativeImageSpec();
	registerScalingSpec();
	registerLifecycleSpec();
	registerHostSpec();
	registerInputSpec();
	registerOffscreenCanvasSpec();
	registerOffscreenWorkerSpec();
	registerHtmlInCanvasSpec();
	registerSvgSpec();
	registerRapier3DSpec();
	registerThreeGPUBatchSpec();
	registerPixiGPUBatchSpec();
	registerRapier2DSpec();
	registerJoltSpec();
	registerDracoSpec();
	registerGltfSpec();
	registerWebSocketSpec();
	registerTextFieldSpec();
	registerAudioSchedulingSpec();
	registerAudioDecodeSpec();
	registerAudioOfflineSuspendSpec();
	registerAudioOfflineRenderSpec();
	registerAudioGraphSpec();
	registerAudioApiSpec();
	registerAudioDspSpec();
	registerAudioNodesSpec();
	registerAudioWorkletSpec();
	registerAudioInterruptionSpec(group === 'audio.interruption.call');
	if ((typeof __WINDOWS__ !== 'undefined' && __WINDOWS__) || (typeof __LINUX__ !== 'undefined' && __LINUX__) || (typeof __HARMONYOS__ !== 'undefined' && __HARMONYOS__)) {
		registerAudioSpec();
		registerMediaSpec();
	}
	// Only when asked for: removing the GPU device takes every other GPU suite in the process with it.
	if (group === 'contextlost') {
		registerContextLossSpec();
	}

	const summary = await runAll(group);
	console.log(`SPEC|done|${group}|${Date.now() - started}ms`);
	return summary;
}

export { results as specResults };
export { setPageCanvas as setSpecPageCanvas };
