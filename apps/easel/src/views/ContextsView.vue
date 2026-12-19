<script lang="ts" setup>
import { onMounted, watch } from 'nativescript-vue';
import type { ContextInfo } from '@/protocol';
import { memoryFromResources, request, resources, snapshots, store } from '@/lib/client';
import { formatBytes } from '@/lib/utils';
import Badge from '@/components/ui/Badge.vue';
import Button from '@/components/ui/Button.vue';
import Card from '@/components/ui/Card.vue';
import Empty from '@/components/ui/Empty.vue';
import Thumbnail from '@/components/Thumbnail.vue';

const emit = defineEmits<{ capture: [id: number] }>();
async function refresh(id: number) {
  // Keep showing the last image until the new one arrives.
  if (snapshots[id]?.state !== 'ok') snapshots[id] = { state: 'loading' };
  try {
    snapshots[id] = { state: 'ok', image: (await request('contexts.snapshot', { id, maxSize: 480 })).image };
  } catch (e) {
    snapshots[id] = { state: 'failed', reason: String((e as Error).message ?? e) };
  }
}

watch(
  () => store.contexts.map((c) => c.id),
  (ids) => ids.filter((id) => !(id in snapshots)).forEach(refresh),
  { immediate: true },
);
onMounted(() => store.contexts.forEach((c) => snapshots[c.id]?.state === 'ok' && refresh(c.id)));

const KIND: Record<string, string> = { '2d': '2D', webgl: 'WebGL', webgl2: 'WebGL 2', webgpu: 'WebGPU', bitmaprenderer: 'Bitmap renderer' };
const GL_DEFAULTS: Record<string, unknown> = { alpha: true, antialias: true, depth: true, failIfMajorPerformanceCaveat: false, powerPreference: 'default', premultipliedAlpha: true, preserveDrawingBuffer: false, stencil: false, desynchronized: false, xrCompatible: false };
const DEFAULTS: Record<string, Record<string, unknown>> = {
  webgl: GL_DEFAULTS,
  webgl2: GL_DEFAULTS,
  '2d': { alpha: true, colorSpace: 'srgb', desynchronized: false, willReadFrequently: false },
};

function changed(c: ContextInfo) {
  const defaults = DEFAULTS[c.kind] ?? {};
  return Object.entries(c.attributes).filter(([k, v]) => typeof v !== 'object' && defaults[k] !== v);
}

// Snapshot boxes follow the canvas's shape, within reason.
const boxHeight = (c: ContextInfo) => Math.max(72, Math.min(240, Math.round((340 * c.height) / Math.max(1, c.width))));
const gpuBytes = (id: number) => (resources.value, memoryFromResources().byContext[id] ?? 0);
</script>

<template>
  <div class="flex flex-col gap-4">
    <Empty v-if="!store.contexts.length" title="No canvases yet" description="Contexts appear here as the app creates them. Only contexts created after CanvasDevtools.enable() are tracked." />
    <div class="grid grid-cols-[repeat(auto-fill,minmax(340,1fr))] gap-4">
      <Card v-for="c in store.contexts" :key="c.id" class="gap-3 overflow-hidden pt-0">
        <div class="-mx-4 flex flex-col bg-muted" :style="{ height: boxHeight(c) }">
          <Thumbnail v-if="snapshots[c.id]?.state === 'ok'" :image="(snapshots[c.id] as any).image" :accessibilityLabel="`Snapshot of context ${c.id}`" />
          <span v-else-if="snapshots[c.id]?.state === 'failed'" class="p-3 text-sm text-destructive">Snapshot failed: {{ (snapshots[c.id] as any).reason }}</span>
          <span v-else class="p-3 text-sm text-muted-foreground">Loading snapshot…</span>
        </div>
        <div class="flex flex-col gap-2">
          <div class="flex flex-row items-baseline gap-2">
            <span class="font-mono text-base font-semibold text-card-foreground">#{{ c.id }}</span>
            <span class="text-sm font-medium text-card-foreground">{{ KIND[c.kind] ?? c.kind }}</span>
            <span v-if="c.offscreen" class="text-sm text-muted-foreground">offscreen</span>
            <Badge v-if="c.lost" variant="destructive">Lost</Badge>
            <span class="flex-1" />
            <span v-if="gpuBytes(c.id)" class="font-mono text-xs text-muted-foreground">≈{{ formatBytes(gpuBytes(c.id)) }} GPU</span>
          </div>
          <span class="font-mono text-sm text-foreground">
            {{ c.width }}×{{ c.height }}<span v-if="!c.offscreen" class="text-muted-foreground"> drawn into {{ Math.round(c.clientWidth) }}×{{ Math.round(c.clientHeight) }}</span>
          </span>
          <span v-if="c.renderer" class="text-xs text-muted-foreground">{{ c.renderer }}</span>
          <span class="font-mono text-xs text-muted-foreground">
            {{ changed(c).length ? changed(c).map(([k, v]) => `${k}: ${v}`).join(', ') : 'default attributes' }}
          </span>
          <div class="flex flex-row gap-2 pt-1">
            <Button variant="outline" size="sm" @tap="emit('capture', c.id)">Capture frame</Button>
            <Button variant="ghost" size="sm" @tap="refresh(c.id)">Refresh snapshot</Button>
          </div>
        </div>
      </Card>
    </div>
  </div>
</template>
