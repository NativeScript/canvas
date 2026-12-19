<script lang="ts" setup>
import { ref } from 'nativescript-vue';
import { connect, store } from '@/lib/client';
import { DEFAULT_PORT } from '@/protocol';
import Button from '@/components/ui/Button.vue';
import Section from '@/components/ui/Section.vue';

const address = ref(store.address || `127.0.0.1:${DEFAULT_PORT}`);
</script>

<template>
  <scroll class="min-h-0 flex-1">
    <div class="flex w-full max-w-xl flex-col gap-8 px-8 py-10">
      <div class="flex flex-col gap-3">
        <h1 class="text-xl font-semibold text-foreground">Connect to an app</h1>
        <label class="text-sm text-muted-foreground">Address of the app's devtools server</label>
        <div class="flex flex-row gap-2">
          <input
            :value="address"
            accessibilityLabel="Address"
            hint="host:port"
            class="h-9 flex-1 rounded-md border border-input bg-transparent px-3 font-mono text-sm text-foreground"
            @textChange="address = $event.value"
            @returnPress="connect(address)"
          />
          <Button :disabled="store.status === 'connecting'" @tap="connect(address)">
            {{ store.status === 'connecting' ? 'Connecting…' : 'Connect' }}
          </Button>
        </div>
        <p v-if="store.error" class="text-sm text-destructive">{{ store.error }}</p>
        <Button variant="outline" size="sm" class="self-start" @tap="connect('demo', true)">Open a demo with sample data</Button>
      </div>

      <Section title="Setting up the app" note="The server only runs while devtools are enabled, and listens on loopback unless told otherwise.">
        <div class="flex flex-col gap-2">
          <p class="text-sm text-foreground">Enable devtools before the app creates its first canvas:</p>
          <span class="bg-muted p-3 font-mono text-xs text-foreground">import { CanvasDevtools } from '@nativescript/canvas';{{ '\n' }}CanvasDevtools.enable();</span>
          <p class="text-sm text-foreground">iOS simulator, Linux and Windows apps on this machine: <span class="font-mono">127.0.0.1:{{ DEFAULT_PORT }}</span></p>
          <p class="text-sm text-foreground">Android: run <span class="font-mono">adb forward tcp:{{ DEFAULT_PORT }} tcp:{{ DEFAULT_PORT }}</span>, then use 127.0.0.1.</p>
          <p class="text-sm text-foreground">A device on the network: <span class="font-mono">enable({ bindAll: true })</span> and use its IP address.</p>
        </div>
      </Section>
    </div>
  </scroll>
</template>
