<script lang="ts" setup>
import { computed, ref } from 'nativescript-vue';
import { disconnect, store } from '@/lib/client';
import { useTheme } from '@/lib/theme';
import { cn } from '@/lib/utils';
import Button from '@/components/ui/Button.vue';
import ConnectView from '@/views/ConnectView.vue';
import ContextsView from '@/views/ContextsView.vue';
import TimelineView from '@/views/TimelineView.vue';
import ResourcesView from '@/views/ResourcesView.vue';
import CaptureView from '@/views/CaptureView.vue';
import ConsoleView from '@/views/ConsoleView.vue';

const pages = [
  { key: 'contexts', title: 'Contexts' },
  { key: 'timeline', title: 'Timeline' },
  { key: 'resources', title: 'Resources' },
  { key: 'capture', title: 'Capture' },
  { key: 'console', title: 'Console' },
] as const;
type PageKey = (typeof pages)[number]['key'];

const page = ref<PageKey>('contexts');
const captureContext = ref<number>();
const { appearance, toggle } = useTheme();
const title = computed(() => pages.find((p) => p.key === page.value)!.title);
const target = computed(() => store.target);

function count(key: PageKey): { text: string; bad: boolean } | null {
  if (key === 'contexts') return { text: String(store.contexts.length), bad: false };
  if (key === 'console' && store.unreadErrors) return { text: String(store.unreadErrors), bad: true };
  return null;
}

function openCapture(id: number) {
  captureContext.value = id;
  page.value = 'capture';
}
</script>

<template>
  <div class="flex size-full flex-col bg-background">
    <ConnectView v-if="store.status !== 'connected'" />
    <div v-else class="flex size-full flex-row">
      <aside class="flex w-52 shrink-0 flex-col border-r border-sidebar-border bg-sidebar">
        <div class="flex flex-col px-4 pb-3 pt-4">
          <span class="text-sm font-semibold text-sidebar-foreground">Easel</span>
          <span class="font-mono text-xs text-sidebar-foreground/70">{{ store.demo ? 'demo target' : store.address }}</span>
        </div>
        <nav class="flex flex-col gap-0.5 px-2">
          <div
            v-for="p in pages"
            :key="p.key"
            :class="cn('flex flex-row items-center rounded-md', p.key === page ? 'bg-sidebar-accent' : 'bg-transparent')"
          >
            <button
              :class="
                cn(
                  'h-8 flex-1 bg-transparent px-2 text-left text-sm',
                  p.key === page ? 'font-medium text-sidebar-accent-foreground' : 'text-sidebar-foreground',
                )
              "
              @tap="page = p.key"
            >
              {{ p.title }}
            </button>
            <span v-if="count(p.key)" :class="cn('px-2 font-mono text-xs', count(p.key)!.bad ? 'text-destructive' : 'text-sidebar-foreground/70')">
              {{ count(p.key)!.text }}
            </span>
          </div>
        </nav>
        <span class="flex-1" />
        <div v-if="target" class="flex flex-col gap-0.5 border-t border-sidebar-border px-4 py-3">
          <span class="text-xs font-medium text-sidebar-foreground">{{ target.appId || 'Connected app' }}</span>
          <span class="text-xs text-sidebar-foreground/70">{{ target.platform }} {{ target.osVersion }}, {{ target.model }}</span>
          <span class="font-mono text-xs text-sidebar-foreground/70">canvas {{ target.canvasVersion }}</span>
        </div>
      </aside>

      <div class="flex min-w-0 flex-1 flex-col">
        <header class="flex flex-row items-center gap-2 border-b border-border px-4 py-2">
          <h1 class="flex-1 text-base font-semibold text-foreground">{{ title }}</h1>
          <Button variant="ghost" size="sm" @tap="toggle">{{ appearance === 'dark' ? 'Light theme' : 'Dark theme' }}</Button>
          <Button variant="outline" size="sm" @tap="disconnect">Disconnect</Button>
        </header>
        <p v-if="store.error" class="border-b border-border px-4 py-2 text-sm text-destructive">{{ store.error }}</p>
        <scroll :key="page" class="min-h-0 flex-1">
          <main class="flex w-full flex-col gap-6 p-4">
            <ContextsView v-if="page === 'contexts'" @capture="openCapture" />
            <TimelineView v-else-if="page === 'timeline'" />
            <ResourcesView v-else-if="page === 'resources'" />
            <CaptureView v-else-if="page === 'capture'" :initial-context="captureContext" />
            <ConsoleView v-else />
          </main>
        </scroll>
      </div>
    </div>
  </div>
</template>
