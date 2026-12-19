<script lang="ts" setup>
import { cn } from '@/lib/utils';

defineProps<{ title: string; note?: string; class?: string }>();
</script>

<template>
  <section :class="cn('flex flex-col gap-2', $props.class)">
    <div class="flex flex-row items-end gap-3">
      <div class="flex flex-1 flex-col">
        <h2 class="text-sm font-semibold text-foreground">{{ title }}</h2>
        <p v-if="note" class="text-xs text-muted-foreground">{{ note }}</p>
      </div>
      <slot name="actions" />
    </div>
    <slot />
  </section>
</template>
