<script lang="ts" setup>
import { ref, watch, onBeforeUnmount } from 'nativescript-vue';
import { Screen } from '@nativescript/core';

const props = defineProps<{ draw: (ctx: any, width: number, height: number) => void; deps?: unknown }>();
// Taken from the loaded event: the template ref isn't bound yet when the view loads.
let view: any = null;
let size = { width: 0, height: 0 };
// A canvas inside MasonKit isn't laid out by it, so the box is measured and the canvas sized to match.
const box = ref({ width: 0, height: 0 });
let queued = false;

function redraw() {
  if (!view || !size.width || !size.height) return;
  const ctx = view.getContext('2d');
  if (!ctx) return;
  const scale = Screen.mainScreen.scale || 1;
  const w = Math.round(size.width * scale);
  const h = Math.round(size.height * scale);
  if (view.width !== w || view.height !== h) {
    view.width = w;
    view.height = h;
  }
  ctx.setTransform(scale, 0, 0, scale, 0, 0);
  ctx.clearRect(0, 0, size.width, size.height);
  props.draw(ctx, size.width, size.height);
}

function schedule() {
  if (queued) return;
  queued = true;
  requestAnimationFrame(() => {
    queued = false;
    redraw();
  });
}

function onBoxLayout(e: { object: any }) {
  const { width, height } = e.object.getActualSize();
  if (width !== size.width || height !== size.height) {
    size = { width, height };
    box.value = { width, height };
    schedule();
  }
}

function onLoaded(e: { object: any }) {
  view = e.object;
  schedule();
}

watch(() => [props.deps, props.draw], schedule);
onBeforeUnmount(() => (view = null));
</script>

<template>
  <div class="relative size-full" @layoutChanged="onBoxLayout">
    <Canvas v-if="box.width > 0" class="absolute left-0 top-0" :style="{ width: box.width, height: box.height }" @loaded="onLoaded" />
  </div>
</template>
