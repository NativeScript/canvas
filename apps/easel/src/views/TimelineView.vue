<script lang="ts" setup>
import { computed } from 'nativescript-vue';
import { contextLabel, frames, setFrameRecording, store } from '@/lib/client';
import { formatMs, formatNumber, quantile } from '@/lib/utils';
import Button from '@/components/ui/Button.vue';
import Empty from '@/components/ui/Empty.vue';
import Metric from '@/components/ui/Metric.vue';
import Section from '@/components/ui/Section.vue';
import FrameChart from '@/components/FrameChart.vue';

const RATES = [30, 60, 90, 120, 144];

const stats = computed(() => {
  const list = frames.value.filter((s) => s.intervalMs > 0);
  const intervals = list.map((s) => s.intervalMs);
  // The display's frame budget: the median interval, snapped to the nearest common refresh rate.
  const median = quantile(intervals, 0.5) || 1000 / 60;
  const hz = RATES.reduce((best, r) => (Math.abs(1000 / r - median) < Math.abs(1000 / best - median) ? r : best), 60);
  const budget = 1000 / hz;
  const avg = intervals.reduce((a, b) => a + b, 0) / (intervals.length || 1);
  let dropped = 0;
  let late = 0;
  for (const i of intervals) {
    if (i > budget * 1.5) {
      late++;
      dropped += Math.round(i / budget) - 1;
    }
  }
  return {
    hz,
    budget,
    fps: intervals.length ? 1000 / avg : 0,
    p95: quantile(intervals, 0.95),
    scriptP95: quantile(list.map((s) => s.scriptMs), 0.95),
    dropped,
    late,
    count: intervals.length,
  };
});

const calls = computed(() => {
  const totals: Record<number, { sum: number; max: number; n: number }> = {};
  for (const s of frames.value) {
    if (!s.calls) continue;
    for (const [id, n] of Object.entries(s.calls)) {
      const t = (totals[+id] ??= { sum: 0, max: 0, n: 0 });
      t.sum += n;
      t.max = Math.max(t.max, n);
      t.n++;
    }
  }
  return Object.entries(totals).map(([id, t]) => ({ id: +id, avg: t.sum / t.n, max: t.max }));
});
</script>

<template>
  <div class="flex flex-col gap-6">
    <div class="flex flex-row flex-wrap items-center gap-2">
      <template v-if="!store.recordingFrames">
        <Button @tap="setFrameRecording(true, false)">Record</Button>
        <Button variant="outline" @tap="setFrameRecording(true, true)">Record with call counts</Button>
      </template>
      <Button v-else variant="outline" @tap="setFrameRecording(false)">Stop</Button>
      <span class="text-sm text-muted-foreground">
        {{ store.recordingFrames ? 'Recording' : 'Stopped' }}, {{ formatNumber(stats.count) }} frames kept
      </span>
    </div>

    <Empty
      v-if="!frames.length"
      title="No frames recorded"
      description="Recording times every requestAnimationFrame in the app: the interval since the previous frame, and the time its callbacks take. Counting calls adds a small cost to every canvas call while it records."
    />
    <template v-else>
      <div class="flex flex-row flex-wrap gap-x-10 gap-y-4">
        <Metric label="Dropped frames" :value="formatNumber(stats.dropped)" :hint="`in ${formatNumber(stats.late)} late frames`" :tone="stats.dropped ? 'bad' : undefined" />
        <Metric label="Interval p95" :value="formatMs(stats.p95)" :hint="`budget ${formatMs(stats.budget)} at ${stats.hz} Hz`" :tone="stats.p95 > stats.budget * 1.5 ? 'bad' : undefined" />
        <Metric label="Script time p95" :value="formatMs(stats.scriptP95)" :tone="stats.scriptP95 > stats.budget * 0.8 ? 'bad' : undefined" />
        <Metric label="Average rate" :value="`${formatNumber(stats.fps, 1)} fps`" />
      </div>

      <Section title="Frames" :note="`Bar: time since the previous frame. Solid gray base: script time. Lines: 1× and 2× the ${formatMs(stats.budget)} budget. Amber is late, red is a dropped frame.`">
        <div class="flex h-64 flex-col">
          <FrameChart :samples="frames" :budget-ms="stats.budget" />
        </div>
      </Section>

      <Section v-if="calls.length" title="Calls per frame">
        <div class="flex flex-col">
          <div class="flex flex-row border-b border-border">
            <span class="flex-1 py-1.5 text-xs font-medium text-muted-foreground">Context</span>
            <span class="w-24 py-1.5 text-right text-xs font-medium text-muted-foreground">Average</span>
            <span class="w-24 py-1.5 text-right text-xs font-medium text-muted-foreground">Max</span>
          </div>
          <div v-for="c in calls" :key="c.id" class="flex flex-row border-b border-border">
            <span class="flex-1 py-1.5 text-sm text-foreground">{{ contextLabel(c.id) }}</span>
            <span class="w-24 py-1.5 text-right font-mono text-sm text-foreground">{{ formatNumber(c.avg, 1) }}</span>
            <span class="w-24 py-1.5 text-right font-mono text-sm text-foreground">{{ formatNumber(c.max) }}</span>
          </div>
        </div>
      </Section>
    </template>
  </div>
</template>
