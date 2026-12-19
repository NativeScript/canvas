<script lang="ts" setup>
import { cn } from '@/lib/utils';

defineProps<{ label: string; value: string; hint?: string; tone?: 'bad'; class?: string }>();
</script>

<template>
  <div :class="cn('flex flex-col gap-0.5', $props.class)">
    <span class="text-xs text-muted-foreground">{{ label }}</span>
    <span :class="cn('font-mono text-xl font-semibold text-foreground', tone === 'bad' && 'text-destructive')">{{ value }}</span>
    <span v-if="hint" class="text-xs text-muted-foreground">{{ hint }}</span>
  </div>
</template>
