<script lang="ts" setup>
import { computed } from 'nativescript-vue';
import { cn } from '@/lib/utils';
import { buttonVariants, type ButtonVariants } from './variants';

const props = defineProps<{ variant?: ButtonVariants['variant']; size?: ButtonVariants['size']; class?: string; disabled?: boolean }>();
const emit = defineEmits<{ tap: [] }>();
const classes = computed(() => cn(buttonVariants({ variant: props.variant, size: props.size }), props.disabled && 'opacity-50', props.class));
</script>

<template>
  <button :class="classes" @tap="!disabled && emit('tap')"><slot /></button>
</template>
