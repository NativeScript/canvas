<script lang="ts" setup>
import { computed } from 'nativescript-vue';
import type { FrameSample } from '@/protocol';
import { chartInk, useTheme } from '@/lib/theme';
import CanvasSurface from './CanvasSurface.vue';

const props = defineProps<{ samples: FrameSample[]; budgetMs: number }>();
const { appearance } = useTheme();
const deps = computed(() => [props.samples, props.samples.length, appearance.value]);

function draw(ctx: any, w: number, h: number) {
  const ink = chartInk(appearance.value === 'dark');
  const budget = props.budgetMs;
  const pad = { left: 36, right: 8, top: 8, bottom: 16 };
  const plotW = w - pad.left - pad.right;
  const plotH = h - pad.top - pad.bottom;
  const bar = 4;
  const count = Math.max(1, Math.floor(plotW / bar));
  const samples = props.samples.slice(-count);
  const maxMs = Math.max(budget * 3, ...samples.map((s) => s.intervalMs)) * 1.1;
  const y = (ms: number) => pad.top + plotH - (ms / maxMs) * plotH;

  ctx.font = '10px sans-serif';
  ctx.textAlign = 'right';
  ctx.textBaseline = 'middle';
  for (const [ms, label] of [
    [budget, (Math.round(budget * 10) / 10).toFixed(1)],
    [budget * 2, (Math.round(budget * 20) / 10).toFixed(1)],
  ] as const) {
    ctx.strokeStyle = ink.grid;
    ctx.lineWidth = 1;
    ctx.beginPath();
    ctx.moveTo(pad.left, Math.round(y(ms)) + 0.5);
    ctx.lineTo(w - pad.right, Math.round(y(ms)) + 0.5);
    ctx.stroke();
    ctx.fillStyle = ink.text;
    ctx.fillText(label, pad.left - 6, y(ms));
  }

  samples.forEach((s, i) => {
    const x = pad.left + plotW - (samples.length - i) * bar;
    const interval = s.intervalMs || budget;
    // Color only where a frame was late or dropped; on-time frames stay neutral.
    const late = interval > budget * 1.2;
    ctx.fillStyle = interval > budget * 1.5 ? ink.bad : late ? ink.series[3] : ink.text;
    // Problem bars stay opaque: thin translucent red turns muddy on dark backgrounds.
    ctx.globalAlpha = late ? 1 : 0.45;
    ctx.fillRect(x, y(interval), bar - 1, pad.top + plotH - y(interval));
    ctx.globalAlpha = 1;
    ctx.fillStyle = ink.text;
    ctx.fillRect(x, y(Math.min(s.scriptMs, interval)), bar - 1, pad.top + plotH - y(Math.min(s.scriptMs, interval)));
  });

  ctx.textAlign = 'left';
  ctx.fillStyle = ink.text;
  ctx.fillText('ms', 4, pad.top + 4);
}
</script>

<template>
  <CanvasSurface :draw="draw" :deps="deps" />
</template>
