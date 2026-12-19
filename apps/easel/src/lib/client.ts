import { reactive, shallowRef, triggerRef } from 'nativescript-vue';
import type { ContextInfo, EventMessage, Events, FrameCapture, FrameSample, LogEntry, MemoryInfo, MethodName, Methods, ResourceInfo, ServerMessage, TargetInfo } from '../protocol';
import { PROTOCOL_VERSION } from '../protocol';

export interface Transport {
  send(text: string): void;
  close(): void;
  onopen?: () => void;
  onmessage?: (text: string) => void;
  onclose?: (reason?: string) => void;
}

export type Status = 'idle' | 'connecting' | 'connected' | 'closed';

// Kept by time, not count, so a 144 Hz display gets the same window as a 60 Hz one.
const FRAME_WINDOW_MS = 10_000;

export const store = reactive({
  status: 'idle' as Status,
  error: '',
  address: '',
  demo: false,
  target: null as TargetInfo | null,
  contexts: [] as ContextInfo[],
  logs: [] as LogEntry[],
  unreadErrors: 0,
  recordingFrames: false,
  countCalls: false,
});

export const frames = shallowRef<FrameSample[]>([]);
export const resources = shallowRef(new Map<number, ResourceInfo>());

export type Snapshot = { state: 'loading' } | { state: 'ok'; image: string } | { state: 'failed'; reason: string };
export const snapshots = reactive<Record<number, Snapshot>>({});
export const lastCapture = shallowRef<FrameCapture | null>(null);

let transport: Transport | null = null;
let nextId = 1;
const pending = new Map<number, { resolve: (v: any) => void; reject: (e: Error) => void }>();

function websocketTransport(url: string): Transport {
  const ws = new (globalThis as any).WebSocket(url);
  const t: Transport = {
    send: (text) => ws.send(text),
    close: () => ws.close(),
  };
  ws.onopen = () => t.onopen?.();
  ws.onmessage = (e: any) => t.onmessage?.(typeof e.data === 'string' ? e.data : String(e.data));
  ws.onerror = () => t.onclose?.('Could not reach the app');
  ws.onclose = (e: any) => t.onclose?.(e?.reason || undefined);
  return t;
}

export async function connect(address: string, demo = false) {
  disconnect();
  store.status = 'connecting';
  store.error = '';
  store.address = address;
  store.demo = demo;
  if (demo) {
    const { demoTransport } = await import('./demo');
    attach(demoTransport());
  } else {
    if (typeof (globalThis as any).WebSocket !== 'function') {
      store.status = 'closed';
      store.error = 'This platform has no WebSocket.';
      return;
    }
    attach(websocketTransport(`ws://${address}`));
  }
}

function attach(t: Transport) {
  transport = t;
  t.onmessage = (text) => {
    if (transport === t) onMessage(text);
  };
  t.onclose = (reason) => {
    if (transport !== t) return;
    transport = null;
    store.status = 'closed';
    store.error = reason ?? 'The app closed the connection.';
    for (const p of pending.values()) p.reject(new Error('Disconnected'));
    pending.clear();
  };
}

export function disconnect() {
  const t = transport;
  transport = null;
  t?.close();
  for (const p of pending.values()) p.reject(new Error('Disconnected'));
  pending.clear();
  Object.assign(store, { status: 'idle', target: null, contexts: [], logs: [], unreadErrors: 0, recordingFrames: false, countCalls: false });
  frames.value = [];
  resources.value = new Map();
  for (const id of Object.keys(snapshots)) delete snapshots[Number(id)];
  lastCapture.value = null;
}

export function request<M extends MethodName>(method: M, ...params: Methods[M][0] extends void ? [] : [Methods[M][0]]): Promise<Methods[M][1]> {
  const t = transport;
  if (!t) return Promise.reject(new Error('Not connected'));
  const id = nextId++;
  return new Promise((resolve, reject) => {
    pending.set(id, { resolve, reject });
    t.send(JSON.stringify({ id, method, params: params[0] }));
  });
}

function onMessage(text: string) {
  let msg: ServerMessage;
  try {
    msg = JSON.parse(text);
  } catch {
    return;
  }
  if ('id' in msg) {
    const p = pending.get(msg.id);
    if (!p) return;
    pending.delete(msg.id);
    if (msg.error) p.reject(new Error(msg.error));
    else p.resolve(msg.result);
    return;
  }
  onEvent(msg as EventMessage);
}

function onEvent<E extends keyof Events>({ event, data }: EventMessage<E>) {
  switch (event) {
    case 'target.hello':
      store.target = data as TargetInfo;
      store.status = 'connected';
      if ((data as TargetInfo).protocol !== PROTOCOL_VERSION) {
        store.error = `The app speaks protocol ${(data as TargetInfo).protocol}; this devtools speaks ${PROTOCOL_VERSION}.`;
      }
      void sync();
      break;
    case 'context.created':
    case 'context.updated': {
      const info = data as ContextInfo;
      const i = store.contexts.findIndex((c) => c.id === info.id);
      if (i === -1) store.contexts.push(info);
      else store.contexts[i] = info;
      break;
    }
    case 'context.destroyed': {
      const id = (data as Events['context.destroyed']).id;
      store.contexts = store.contexts.filter((c) => c.id !== id);
      break;
    }
    case 'frames': {
      const list = frames.value;
      list.push(...(data as Events['frames']).samples);
      const cutoff = (list.at(-1)?.t ?? 0) - FRAME_WINDOW_MS;
      let stale = 0;
      while (stale < list.length && list[stale].t < cutoff) stale++;
      if (stale) list.splice(0, stale);
      triggerRef(frames);
      break;
    }
    case 'resources': {
      const { created, updated, destroyed } = data as Events['resources'];
      const map = resources.value;
      for (const r of created) map.set(r.id, r);
      for (const r of updated) map.set(r.id, r);
      for (const id of destroyed) map.delete(id);
      triggerRef(resources);
      break;
    }
    case 'log': {
      const entry = data as LogEntry;
      store.logs.push(entry);
      if (store.logs.length > 1000) store.logs.shift();
      if (entry.level === 'error') store.unreadErrors++;
      break;
    }
  }
}

async function sync() {
  try {
    const [contexts, list, logs] = await Promise.all([request('contexts.list'), request('resources.list', {}), request('logs.list')]);
    store.contexts = contexts;
    resources.value = new Map(list.map((r) => [r.id, r]));
    store.logs = logs;
    store.unreadErrors = logs.filter((l) => l.level === 'error').length;
  } catch (e) {
    store.error = String((e as Error).message ?? e);
  }
}

export async function setFrameRecording(on: boolean, calls = store.countCalls) {
  if (on) {
    frames.value = [];
    await request('frames.start', { calls });
  } else {
    await request('frames.stop');
  }
  store.recordingFrames = on;
  store.countCalls = calls;
}

export function memoryFromResources(): MemoryInfo {
  const byContext: Record<number, number> = {};
  let totalBytes = 0;
  for (const r of resources.value.values()) {
    byContext[r.contextId] = (byContext[r.contextId] ?? 0) + r.bytes;
    totalBytes += r.bytes;
  }
  return { byContext, totalBytes, resourceCount: resources.value.size };
}

export function contextLabel(id: number): string {
  if (id === -1) return 'Unattached';
  const c = store.contexts.find((x) => x.id === id);
  return c ? `#${id} ${c.kind}` : `#${id}`;
}
