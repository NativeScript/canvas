<script lang="ts" setup>
import { computed, onMounted, ref } from 'nativescript-vue';
import { contextLabel, store } from '@/lib/client';
import { cn, formatTime } from '@/lib/utils';
import Button from '@/components/ui/Button.vue';
import Empty from '@/components/ui/Empty.vue';
import Segmented from '@/components/ui/Segmented.vue';

const level = ref<'all' | 'warn' | 'error'>('all');
const entries = computed(() => {
  const list = level.value === 'all' ? store.logs : store.logs.filter((l) => l.level === 'error' || (level.value === 'warn' && l.level === 'warn'));
  return list.slice().reverse();
});
onMounted(() => (store.unreadErrors = 0));
const tone = { info: 'text-muted-foreground', warn: 'text-chart-4', error: 'text-destructive' };
</script>

<template>
  <div class="flex flex-col gap-4">
    <div class="flex flex-row items-center gap-2">
      <Segmented
        v-model="level"
        :options="[
          { label: 'All', value: 'all' },
          { label: 'Warnings', value: 'warn' },
          { label: 'Errors', value: 'error' },
        ]"
      />
      <span class="flex-1" />
      <Button variant="outline" size="sm" @tap="store.logs = []">Clear</Button>
    </div>
    <Empty v-if="!entries.length" title="No messages" description="Lost contexts, WebGPU validation and device errors, and exceptions thrown in animation frames show up here." />
    <div v-else class="flex flex-col border-t border-border">
      <div v-for="(l, i) in entries" :key="i" :class="cn('flex flex-row items-start gap-3 border-b border-border py-1.5', l.level === 'error' && 'bg-destructive/10')">
        <span class="w-20 font-mono text-xs text-muted-foreground">{{ formatTime(l.t) }}</span>
        <span :class="cn('w-14 text-xs font-semibold', tone[l.level])">{{ l.level }}</span>
        <span class="w-16 text-xs text-muted-foreground">{{ l.source }}</span>
        <span class="flex-1 font-mono text-xs text-foreground">{{ l.message }}</span>
        <span v-if="l.contextId !== undefined" class="text-xs text-muted-foreground">{{ contextLabel(l.contextId) }}</span>
      </div>
    </div>
  </div>
</template>
