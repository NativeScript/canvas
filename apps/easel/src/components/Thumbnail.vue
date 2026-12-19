<script lang="ts" setup>
import { shallowRef, watch } from 'nativescript-vue';
import { ImageAsset } from '@nativescript/canvas';
import { dataUrlBytes } from '@/lib/utils';
import CanvasSurface from './CanvasSurface.vue';

const props = defineProps<{ image?: string }>();
const asset = shallowRef<any>(null);

watch(
  () => props.image,
  (image) => {
    if (!image || image.startsWith('demo:')) {
      asset.value = null;
      return;
    }
    const a = new ImageAsset();
    asset.value = a.loadFromEncodedBytesSync(dataUrlBytes(image)) ? a : null;
  },
  { immediate: true },
);

function fit(ctx: any, w: number, h: number, iw: number, ih: number) {
  const s = Math.min(w / iw, h / ih);
  return { x: (w - iw * s) / 2, y: (h - ih * s) / 2, w: iw * s, h: ih * s };
}

// Stand-in scenes for the demo target, which has no real pixels to send.
function drawDemo(ctx: any, w: number, h: number, kind: string) {
  const r = fit(ctx, w, h, 16, 9);
  if (kind === '2d') {
    ctx.fillStyle = '#111827';
    ctx.fillRect(r.x, r.y, r.w, r.h);
    ctx.fillStyle = '#f59e0b';
    ctx.font = `600 ${Math.round(r.h / 6)}px sans-serif`;
    ctx.fillText('Score 1280   HP 92', r.x + r.w * 0.06, r.y + r.h * 0.55);
    return;
  }
  ctx.fillStyle = '#0b1020';
  ctx.fillRect(r.x, r.y, r.w, r.h);
  let seed = 7;
  const rand = () => ((seed = (seed * 16807) % 2147483647) / 2147483647);
  for (let i = 0; i < (kind === 'webgpu' ? 220 : 26); i++) {
    const x = r.x + rand() * r.w;
    const y = r.y + rand() * r.h;
    const size = kind === 'webgpu' ? 1 + rand() * 2 : 6 + rand() * r.h * 0.12;
    ctx.fillStyle = kind === 'webgpu' ? `rgba(226,232,240,${0.4 + rand() * 0.6})` : ['#38bdf8', '#34d399', '#f472b6', '#fbbf24'][i % 4];
    ctx.beginPath();
    if (kind === 'webgpu') ctx.arc(x, y, size, 0, Math.PI * 2);
    else ctx.rect(x, y, size, size);
    ctx.fill();
  }
}

function draw(ctx: any, w: number, h: number) {
  if (props.image?.startsWith('demo:')) return drawDemo(ctx, w, h, props.image.slice(5));
  const a = asset.value;
  if (!a || !a.width) return;
  const r = fit(ctx, w, h, a.width, a.height);
  ctx.drawImage(a, r.x, r.y, r.w, r.h);
}
</script>

<template>
  <CanvasSurface :draw="draw" :deps="asset ?? image" />
</template>
