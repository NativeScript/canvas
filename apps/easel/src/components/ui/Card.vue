<script lang="ts" setup>
import { cn } from '@/lib/utils';

defineProps<{ class?: string; title?: string; description?: string }>();
</script>

<template>
  <div :class="cn('flex flex-col gap-3 rounded-lg border border-border bg-card py-4 text-card-foreground', $props.class)">
    <div v-if="title || $slots.actions" class="flex flex-row items-start gap-2 px-4">
      <div class="flex flex-1 flex-col gap-1">
        <h3 v-if="title" class="text-base font-semibold text-card-foreground">{{ title }}</h3>
        <p v-if="description" class="text-sm text-muted-foreground">{{ description }}</p>
      </div>
      <slot name="actions" />
    </div>
    <div class="flex flex-col px-4"><slot /></div>
  </div>
</template>
