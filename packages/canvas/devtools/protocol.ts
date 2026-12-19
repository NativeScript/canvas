export const PROTOCOL_VERSION = 1;
export const DEFAULT_PORT = 9329;

export type ContextKind = '2d' | 'webgl' | 'webgl2' | 'webgpu' | 'bitmaprenderer';

export interface TargetInfo {
	protocol: number;
	canvasVersion: string;
	appId: string;
	platform: 'ios' | 'android' | 'linux' | 'windows' | 'visionos' | 'macos' | string;
	osVersion: string;
	model: string;
	screen: { width: number; height: number; scale: number };
	// ms since the agent started; every `t` uses this clock.
	now: number;
}

export interface ContextInfo {
	id: number;
	kind: ContextKind;
	width: number;
	height: number;
	// DIPs; 0 for offscreen canvases.
	clientWidth: number;
	clientHeight: number;
	attributes: Record<string, unknown>;
	offscreen: boolean;
	lost: boolean;
	createdAt: number;
	renderer?: string;
}

export interface FrameSample {
	t: number;
	intervalMs: number;
	scriptMs: number;
	calls?: Record<number, number>;
}

export type ResourceKind = 'texture' | 'buffer' | 'renderbuffer' | 'framebuffer' | 'program' | 'shader' | 'vertexarray' | 'gpu-buffer' | 'gpu-texture' | 'gpu-pipeline' | 'gpu-shader' | 'gpu-bindgroup' | 'image' | 'imagebitmap' | 'pattern' | 'path';

export interface ResourceInfo {
	id: number;
	// -1: not owned by a context (images).
	contextId: number;
	kind: ResourceKind;
	label?: string;
	bytes: number;
	width?: number;
	height?: number;
	format?: string;
	createdAt: number;
}

export interface MemoryInfo {
	// Keyed by context id, -1 for images.
	byContext: Record<number, number>;
	totalBytes: number;
	resourceCount: number;
	jsHeapBytes?: number;
}

export interface CapturedCall {
	name: string;
	args: string[];

	t: number;
	durUs: number;
	error?: string;
}

export interface FrameCapture {
	contextId: number;
	kind: ContextKind;
	frameStart: number;
	durationMs: number;
	calls: CapturedCall[];
	truncated: boolean;
	image?: string;
}

export type LogLevel = 'info' | 'warn' | 'error';
export type LogSource = 'agent' | '2d' | 'webgl' | 'webgpu' | 'script';

export interface LogEntry {
	t: number;
	level: LogLevel;
	source: LogSource;
	message: string;
	contextId?: number;
}

export interface Methods {
	'target.info': [void, TargetInfo];
	'contexts.list': [void, ContextInfo[]];
	'contexts.snapshot': [{ id: number; maxSize?: number }, { image: string; width: number; height: number }];
	'frames.start': [{ calls?: boolean }, void];
	'frames.stop': [void, void];
	'resources.list': [{ contextId?: number }, ResourceInfo[]];
	'memory.get': [void, MemoryInfo];
	'capture.frame': [{ contextId: number; maxCalls?: number; checkErrors?: boolean }, FrameCapture];
	'logs.list': [void, LogEntry[]];
}

export interface Events {
	'target.hello': TargetInfo;
	'context.created': ContextInfo;
	'context.updated': ContextInfo;
	'context.destroyed': { id: number };
	frames: { samples: FrameSample[] };
	resources: { created: ResourceInfo[]; updated: ResourceInfo[]; destroyed: number[] };
	log: LogEntry;
}

export type MethodName = keyof Methods;
export type EventName = keyof Events;

export interface Request<M extends MethodName = MethodName> {
	id: number;
	method: M;
	params?: Methods[M][0];
}

export interface Response<M extends MethodName = MethodName> {
	id: number;
	result?: Methods[M][1];
	error?: string;
}

export interface EventMessage<E extends EventName = EventName> {
	event: E;
	data: Events[E];
}

export type ServerMessage = Response | EventMessage;
