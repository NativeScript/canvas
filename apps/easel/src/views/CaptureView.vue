<script lang="ts" setup>
import { computed, ref, watch } from 'nativescript-vue';
import { lastCapture as capture, request, store } from '@/lib/client';
import { cn, formatMs, formatNumber } from '@/lib/utils';
import Button from '@/components/ui/Button.vue';
import Empty from '@/components/ui/Empty.vue';
import Section from '@/components/ui/Section.vue';
import Segmented from '@/components/ui/Segmented.vue';
import Thumbnail from '@/components/Thumbnail.vue';

const props = defineProps<{ initialContext?: number }>();
const contextId = ref<number | undefined>(props.initialContext ?? capture.value?.contextId ?? store.contexts[0]?.id);
const checkErrors = ref(false);
const busy = ref(false);
const error = ref('');
const filter = ref<'all' | 'draws' | 'errors'>('all');

watch(
  () => props.initialContext,
  (id) => id !== undefined && (contextId.value = id),
);
watch(
  () => store.contexts.length,
  () => {
    if (contextId.value === undefined || !store.contexts.some((c) => c.id === contextId.value)) contextId.value = store.contexts[0]?.id;
  },
);

const options = computed(() => store.contexts.map((c) => ({ label: `#${c.id} ${c.kind}`, value: c.id })));

async function run() {
  if (contextId.value === undefined) return;
  busy.value = true;
  error.value = '';
  try {
    capture.value = await request('capture.frame', { contextId: contextId.value, checkErrors: checkErrors.value });
  } catch (e) {
    error.value = `Capture failed: ${String((e as Error).message ?? e)}`;
  } finally {
    busy.value = false;
  }
}

const DRAW = /^(draw|fill|stroke|clear|putImageData|dispatch|submit|blitFramebuffer)/;
const summary = computed(() => {
  const c = capture.value;
  if (!c) return null;
  const draws = c.calls.filter((x) => DRAW.test(x.name)).length;
  const errors = c.calls.filter((x) => x.error).length;
  const counts: Record<string, number> = {};
  for (const x of c.calls) counts[x.name] = (counts[x.name] ?? 0) + 1;
  const top = Object.entries(counts)
    .sort((a, b) => b[1] - a[1])
    .slice(0, 6);
  return { draws, errors, top };
});
const visible = computed(() => {
  const calls = capture.value?.calls ?? [];
  const list = calls.map((call, i) => ({ call, i }));
  if (filter.value === 'draws') return list.filter((x) => DRAW.test(x.call.name));
  if (filter.value === 'errors') return list.filter((x) => x.call.error);
  return list;
});
</script>

<template>
  <div class="flex flex-col gap-6">
    <Empty v-if="!store.contexts.length" title="Nothing to capture" description="A capture needs a canvas context. Create one in the app first." />
    <template v-else>
      <div class="flex flex-row flex-wrap items-center gap-x-4 gap-y-2">
        <Segmented v-model="contextId" :options="options" />
        <div class="flex flex-row items-center gap-2">
          <input
            type="checkbox"
            :checked="checkErrors"
            accessibilityLabel="Check for WebGL errors after every call"
            @change="checkErrors = $event.object.checked"
          />
          <label class="text-sm text-foreground">Check WebGL errors after every call</label>
          <span class="text-xs text-muted-foreground">(slower: waits for the GPU each time)</span>
        </div>
        <span class="flex-1" />
        <Button :disabled="busy" @tap="run">{{ busy ? 'Waiting for the next frame…' : 'Capture next frame' }}</Button>
      </div>
      <p v-if="error" class="text-sm text-destructive">{{ error }}</p>

      <Empty v-if="!capture" title="No capture yet" description="A capture records every call the context makes in its next animation frame, then takes a snapshot before the frame is presented." />

      <div v-else-if="summary" class="flex flex-row flex-wrap gap-x-8 gap-y-6">
        <Section
          title="Calls"
          note="Times are measured in JS. WebGL calls are batched, so they show recording cost, not GPU work."
          class="min-w-[420] flex-[2]"
        >
          <template #actions>
            <Segmented
              v-model="filter"
              :options="[
                { label: 'All', value: 'all' },
                { label: 'Draws', value: 'draws' },
                { label: 'Errors', value: 'errors' },
              ]"
            />
          </template>
          <div class="flex flex-col">
            <div
              v-for="{ call, i } in visible.slice(0, 2000)"
              :key="i"
              :class="cn('flex flex-row items-start gap-3 border-b border-border py-1', call.error && 'bg-destructive/10')"
            >
              <span class="w-10 text-right font-mono text-xs text-muted-foreground">{{ i }}</span>
              <span :class="cn('flex-1 font-mono text-xs', DRAW.test(call.name) ? 'font-semibold text-foreground' : 'text-foreground')">
                {{ call.name }}{{ call.name.endsWith(' =') ? ' ' + call.args.join(', ') : `(${call.args.join(', ')})` }}
              </span>
              <span v-if="call.error" class="font-mono text-xs font-semibold text-destructive">{{ call.error }}</span>
              <span class="w-16 text-right font-mono text-xs text-muted-foreground">{{ call.durUs }} µs</span>
            </div>
          </div>
        </Section>

        <div class="flex min-w-[260] flex-1 flex-col gap-6">
          <Section title="Frame">
            <p class="font-mono text-sm text-foreground">
              {{ formatNumber(capture.calls.length) }} calls, {{ summary.draws }} draws,
              <span :class="summary.errors ? 'font-semibold text-destructive' : 'text-foreground'">{{ summary.errors }} errors</span>,
              {{ formatMs(capture.durationMs) }}
            </p>
            <p v-if="capture.truncated" class="text-sm text-destructive">The call limit was reached; later calls are missing.</p>
            <div class="flex h-48 flex-col bg-muted">
              <Thumbnail v-if="capture.image" :image="capture.image" accessibilityLabel="The canvas after the captured frame" />
              <span v-else class="p-3 text-sm text-muted-foreground">No snapshot: this canvas can't be read back.</span>
            </div>
          </Section>
          <Section title="Most frequent">
            <div class="flex flex-col">
              <div v-for="[name, n] in summary.top" :key="name" class="flex flex-row border-b border-border py-1">
                <span class="flex-1 font-mono text-xs text-foreground">{{ name }}</span>
                <span class="font-mono text-xs text-muted-foreground">{{ n }}</span>
              </div>
            </div>
          </Section>
        </div>
      </div>
    </template>
  </div>
</template>
