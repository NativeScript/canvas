<script lang="ts" setup>
import { cn } from '@/lib/utils';

defineProps<{ options: { label: string; value: string | number }[]; class?: string }>();
const model = defineModel<string | number>();
</script>

<template>
  <div :class="cn('flex h-9 flex-row items-center self-start rounded-lg bg-muted p-[3]', $props.class)">
    <button
      v-for="o in options"
      :key="o.value"
      :class="
        cn(
          'flex flex-row items-center justify-center self-stretch rounded-md border border-transparent px-3 text-sm font-medium',
          model === o.value ? 'bg-background text-foreground dark:border-input dark:bg-input/30' : 'bg-transparent text-muted-foreground',
        )
      "
      @tap="model = o.value"
    >
      {{ o.label }}
    </button>
  </div>
</template>
