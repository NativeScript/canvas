<script lang="ts" setup>
defineProps<{ title: string; description?: string }>();
</script>

<template>
  <div class="flex flex-col gap-1 py-6">
    <span class="text-sm font-medium text-foreground">{{ title }}</span>
    <p v-if="description" class="max-w-xl text-sm text-muted-foreground">{{ description }}</p>
    <slot />
  </div>
</template>
