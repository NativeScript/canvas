<script lang="ts" setup>
import { computed, ref } from 'nativescript-vue';
import { contextLabel, memoryFromResources, resources, store } from '@/lib/client';
import { cn, formatBytes, formatNumber, formatTime } from '@/lib/utils';
import Empty from '@/components/ui/Empty.vue';
import Segmented from '@/components/ui/Segmented.vue';
import Metric from '@/components/ui/Metric.vue';
import Section from '@/components/ui/Section.vue';

const LIMIT = 300;
const group = ref<string>('all');
const groups = [
  { label: 'All', value: 'all' },
  { label: 'Textures', value: 'tex' },
  { label: 'Buffers', value: 'buf' },
  { label: 'Pipelines', value: 'prog' },
  { label: 'Images', value: 'img' },
];
const inGroup: Record<string, (k: string) => boolean> = {
  all: () => true,
  tex: (k) => k === 'texture' || k === 'gpu-texture' || k === 'renderbuffer',
  buf: (k) => k === 'buffer' || k === 'gpu-buffer',
  prog: (k) => ['program', 'shader', 'gpu-pipeline', 'gpu-shader', 'gpu-bindgroup', 'vertexarray', 'framebuffer'].includes(k),
  img: (k) => k === 'image' || k === 'imagebitmap',
};

const memory = computed(() => (resources.value, memoryFromResources()));
const byKind = computed(() => {
  const out: Record<string, { count: number; bytes: number }> = {};
  for (const r of resources.value.values()) {
    const k = (out[r.kind] ??= { count: 0, bytes: 0 });
    k.count++;
    k.bytes += r.bytes;
  }
  return Object.entries(out).sort((a, b) => b[1].bytes - a[1].bytes || b[1].count - a[1].count);
});
const rows = computed(() => {
  const list = [...resources.value.values()].filter((r) => inGroup[group.value](r.kind));
  list.sort((a, b) => b.bytes - a.bytes || b.createdAt - a.createdAt);
  return { total: list.length, shown: list.slice(0, LIMIT) };
});
const contextIds = computed(() => Object.keys(memory.value.byContext).map(Number).sort((a, b) => a - b));
</script>

<template>
  <div class="flex flex-col gap-6">
    <div class="flex flex-row flex-wrap gap-x-10 gap-y-4">
      <Metric label="GPU memory (estimated)" :value="formatBytes(memory.totalBytes)" hint="from the sizes the app uploaded" />
      <Metric label="Live resources" :value="formatNumber(memory.resourceCount)" />
    </div>

    <Empty v-if="!resources.size" title="No resources" description="Textures, buffers, programs, WebGPU objects and image bitmaps appear here as the app creates them." />
    <template v-else>
      <div class="flex flex-row flex-wrap gap-x-10 gap-y-6">
        <Section title="By context" class="min-w-[260] flex-1">
          <div class="flex flex-col">
            <div v-for="id in contextIds" :key="id" class="flex flex-row items-center border-b border-border py-1.5">
              <span class="flex-1 text-sm text-foreground">{{ contextLabel(id) }}</span>
              <span class="font-mono text-sm text-foreground">{{ formatBytes(memory.byContext[id]) }}</span>
            </div>
          </div>
        </Section>
        <Section title="By kind" class="min-w-[260] flex-1">
          <div class="flex flex-col">
            <div v-for="[kind, k] in byKind" :key="kind" class="flex flex-row items-center border-b border-border py-1.5">
              <span class="flex-1 text-sm text-foreground">{{ kind }}</span>
              <span class="w-16 text-right font-mono text-sm text-muted-foreground">{{ formatNumber(k.count) }}</span>
              <span class="w-24 text-right font-mono text-sm text-foreground">{{ formatBytes(k.bytes) }}</span>
            </div>
          </div>
        </Section>
      </div>

      <Section title="Resources" :note="rows.total > LIMIT ? `The ${LIMIT} largest of ${formatNumber(rows.total)}` : `${formatNumber(rows.total)} live`">
        <template #actions><Segmented v-model="group" :options="groups" /></template>
        <div class="flex flex-col">
          <div class="flex flex-row border-b border-border">
            <span class="w-16 py-1.5 text-xs font-medium text-muted-foreground">Id</span>
            <span class="w-28 py-1.5 text-xs font-medium text-muted-foreground">Kind</span>
            <span class="w-28 py-1.5 text-xs font-medium text-muted-foreground">Context</span>
            <span class="flex-1 py-1.5 text-xs font-medium text-muted-foreground">Size and format</span>
            <span class="w-24 py-1.5 text-right text-xs font-medium text-muted-foreground">Bytes</span>
            <span class="w-24 py-1.5 text-right text-xs font-medium text-muted-foreground">Created</span>
          </div>
          <div v-for="r in rows.shown" :key="r.id" class="flex flex-row items-center border-b border-border">
            <span class="w-16 py-1.5 font-mono text-sm text-muted-foreground">{{ r.id }}</span>
            <span class="w-28 py-1.5 text-sm text-foreground">{{ r.kind }}</span>
            <span class="w-28 py-1.5 text-sm text-foreground">{{ contextLabel(r.contextId) }}</span>
            <span class="flex-1 py-1.5 font-mono text-sm text-muted-foreground">{{ [r.label, r.width ? `${r.width}×${r.height}` : '', r.format].filter(Boolean).join(', ') }}</span>
            <span :class="cn('w-24 py-1.5 text-right font-mono text-sm', r.bytes ? 'text-foreground' : 'text-muted-foreground')">{{ r.bytes ? formatBytes(r.bytes) : 'n/a' }}</span>
            <span class="w-24 py-1.5 text-right font-mono text-xs text-muted-foreground">{{ formatTime(r.createdAt) }}</span>
          </div>
        </div>
      </Section>
    </template>
  </div>
</template>
