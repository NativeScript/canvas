import type { CapturedCall, ContextInfo, FrameCapture, LogEntry, Request, ResourceInfo, ResourceKind, TargetInfo } from '../protocol';
import { PROTOCOL_VERSION } from '../protocol';
import type { Transport } from './client';

export function demoTransport(): Transport {
  const start = Date.now();
  const time = () => Date.now() - start;
  const contexts: ContextInfo[] = [
    { id: 1, kind: 'webgl2', width: 2340, height: 1080, clientWidth: 780, clientHeight: 360, attributes: { alpha: true, antialias: true, depth: true, preserveDrawingBuffer: false }, offscreen: false, lost: false, createdAt: 120, renderer: 'Apple M2 (ANGLE Metal)' },
    { id: 2, kind: '2d', width: 780, height: 120, clientWidth: 390, clientHeight: 60, attributes: { alpha: true, desynchronized: false }, offscreen: false, lost: false, createdAt: 180 },
    { id: 3, kind: 'webgpu', width: 1024, height: 1024, clientWidth: 512, clientHeight: 512, attributes: {}, offscreen: false, lost: false, createdAt: 260 },
  ];
  let nextResource = 1;
  const resources = new Map<number, ResourceInfo>();
  const add = (contextId: number, kind: ResourceKind, bytes: number, extra: Partial<ResourceInfo> = {}) => {
    const r: ResourceInfo = { id: nextResource++, contextId, kind, bytes, createdAt: 200 + nextResource * 3, ...extra };
    resources.set(r.id, r);
    return r;
  };
  for (const [w, h] of [[2048, 2048], [1024, 1024], [1024, 1024], [512, 512], [512, 512], [256, 256]]) add(1, 'texture', Math.round(w * h * 4 * 4 / 3), { width: w, height: h, format: 'RGBA8' });
  for (let i = 0; i < 24; i++) add(1, 'buffer', 4096 * (1 + (i % 7)) * 12);
  for (let i = 0; i < 6; i++) add(1, 'program', 0);
  for (let i = 0; i < 12; i++) add(1, 'shader', 0);
  add(1, 'framebuffer', 0);
  add(1, 'renderbuffer', 2340 * 1080 * 4 * 4, { width: 2340, height: 1080, format: 'DEPTH24_STENCIL8 x4' });
  for (let i = 0; i < 8; i++) add(3, 'gpu-buffer', 65536 * (i + 1), { label: `instances-${i}` });
  add(3, 'gpu-texture', 1024 * 1024 * 4, { width: 1024, height: 1024, format: 'bgra8unorm', label: 'scene' });
  add(3, 'gpu-texture', 1024 * 1024 * 4, { width: 1024, height: 1024, format: 'depth24plus', label: 'depth' });
  add(3, 'gpu-pipeline', 0, { label: 'particles' });
  add(3, 'gpu-shader', 0, { label: 'particles.wgsl' });
  add(-1, 'imagebitmap', 1920 * 1080 * 4, { width: 1920, height: 1080 });

  const logs: LogEntry[] = [
    { t: 90, level: 'info', source: 'agent', message: 'Listening on port 9329' },
    { t: 4200, level: 'warn', source: 'webgl', message: 'texImage2D: non power of two texture with mipmaps', contextId: 1 },
  ];

  let recording = false;
  let calls = false;
  let lastFrame = 0;
  let open = true;
  const t: Transport = {
    send(text) {
      const req = JSON.parse(text) as Request;
      setTimeout(() => respond(req), 5);
    },
    close() {
      open = false;
      clearInterval(timer);
    },
  };
  const emit = (event: string, data: unknown) => open && t.onmessage?.(JSON.stringify({ event, data }));

  const info = (): TargetInfo => ({ protocol: PROTOCOL_VERSION, canvasVersion: '3.0.32', appId: 'org.example.game', platform: 'ios', osVersion: '26.2', model: 'iPhone Simulator', screen: { width: 1170, height: 2532, scale: 3 }, now: time() });

  const respond = (req: Request) => {
    let result: unknown;
    switch (req.method) {
      case 'target.info':
        result = info();
        break;
      case 'contexts.list':
        result = contexts;
        break;
      case 'contexts.snapshot': {
        const c = contexts.find((x) => x.id === (req.params as any).id)!;
        result = { image: `demo:${c.kind}`, width: c.width, height: c.height };
        break;
      }
      case 'frames.start':
        recording = true;
        calls = !!(req.params as any)?.calls;
        break;
      case 'frames.stop':
        recording = false;
        break;
      case 'resources.list':
        result = [...resources.values()];
        break;
      case 'memory.get':
        result = undefined;
        break;
      case 'logs.list':
        result = logs;
        break;
      case 'capture.frame':
        result = capture((req.params as any).contextId);
        break;
    }
    if (open) t.onmessage?.(JSON.stringify({ id: req.id, result }));
  };

  const capture = (contextId: number): FrameCapture => {
    const c = contexts.find((x) => x.id === contextId)!;
    const list: CapturedCall[] = [];
    let at = 0;
    const call = (name: string, args: string[], durUs = 1 + Math.round(Math.random() * 3), error?: string) => {
      list.push({ name, args, t: at / 1000, durUs, error });
      at += durUs + 1;
    };
    if (c.kind === '2d') {
      call('clearRect', ['0', '0', '780', '120']);
      call('fillStyle =', ['"#111827"']);
      call('fillRect', ['0', '0', '780', '120']);
      call('font =', ['"600 28px Inter"']);
      for (let i = 0; i < 4; i++) {
        call('fillStyle =', [`"${['#f59e0b', '#10b981', '#3b82f6', '#ef4444'][i]}"`]);
        call('fillText', [`"${['Score 1280', 'HP 92', 'Ammo 31', 'x3'][i]}"`, String(24 + i * 190), '72'], 9 + Math.round(Math.random() * 6));
      }
      call('drawImage', ['ImageBitmap#40', '700', '20', '64', '64'], 14);
    } else if (c.kind === 'webgpu') {
      call('createCommandEncoder', ['{label}']);
      call('beginComputePass', ['{}']);
      call('setPipeline', ['GPUComputePipeline#41']);
      call('setBindGroup', ['0', 'GPUBindGroup']);
      call('dispatchWorkgroups', ['256']);
      call('end', []);
      call('beginRenderPass', ['{colorAttachments, depthStencilAttachment}'], 6);
      call('setPipeline', ['GPURenderPipeline#40']);
      call('setVertexBuffer', ['0', 'GPUBuffer#33']);
      call('draw', ['6', '65536'], 4);
      call('end', []);
      call('finish', []);
      call('submit', ['[GPUCommandBuffer]'], 22);
    } else {
      call('bindFramebuffer', ['FRAMEBUFFER', 'null']);
      call('viewport', ['0', '0', '2340', '1080']);
      call('clearColor', ['0.05', '0.06', '0.09', '1']);
      call('clear', ['COLOR_BUFFER_BIT | DEPTH_BUFFER_BIT'], 6);
      call('enable', ['DEPTH_TEST']);
      for (let m = 0; m < 18; m++) {
        call('useProgram', [`WebGLProgram#${31 + (m % 6)}`]);
        call('bindVertexArray', [`WebGLVertexArrayObject#${50 + m}`]);
        call('uniformMatrix4fv', ['WebGLUniformLocation', 'false', 'Float32Array(16)']);
        call('uniformMatrix4fv', ['WebGLUniformLocation', 'false', 'Float32Array(16)']);
        call('activeTexture', ['TEXTURE0']);
        call('bindTexture', ['TEXTURE_2D', `WebGLTexture#${1 + (m % 6)}`]);
        call('uniform1i', ['WebGLUniformLocation', '0']);
        call('drawElements', ['TRIANGLES', String(36 * (m + 1) * 12), 'UNSIGNED_SHORT', '0'], 3 + Math.round(Math.random() * 10), m === 11 ? 'INVALID_OPERATION' : undefined);
      }
      call('disable', ['DEPTH_TEST']);
      call('enable', ['BLEND']);
      call('blendFunc', ['SRC_ALPHA', 'ONE_MINUS_SRC_ALPHA']);
      call('drawArrays', ['TRIANGLE_STRIP', '0', '4'], 4);
    }
    return { contextId, kind: c.kind, frameStart: time(), durationMs: at / 1000, calls: list, truncated: false, image: `demo:${c.kind}` };
  };

  const timer = setInterval(() => {
    if (!recording) return;
    const samples = [];
    const now = time();
    for (let i = 0; i < 15; i++) {
      const spike = Math.random() < 0.03;
      const intervalMs = spike ? 33.4 + Math.random() * 20 : 16.67 + (Math.random() - 0.5) * 1.2;
      lastFrame += intervalMs;
      samples.push({
        t: now - (15 - i) * 16.67,
        intervalMs,
        scriptMs: spike ? 18 + Math.random() * 14 : 3 + Math.random() * 4,
        calls: calls ? { 1: 140 + Math.round(Math.random() * 10), 2: 16, 3: 13 } : undefined,
      });
    }
    emit('frames', { samples });
    if (Math.random() < 0.04) {
      const entry: LogEntry = { t: now, level: 'error', source: 'webgpu', message: "Validation error: Buffer 'instances-3' used in submit while mapped", contextId: 3 };
      logs.push(entry);
      emit('log', entry);
    }
    if (Math.random() < 0.1) {
      const r = add(1, 'buffer', 4096 * 12);
      emit('resources', { created: [r], updated: [], destroyed: [] });
    }
  }, 250);

  setTimeout(() => {
    t.onopen?.();
    emit('target.hello', info());
  }, 150);
  return t;
}
