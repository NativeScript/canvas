import { NativeScriptConfig } from '@nativescript/core';

export default {
  id: 'org.nativescript.easel',
  appPath: 'src',
  appResourcesPath: 'App_Resources',
  android: {
    v8Flags: '--expose_gc',
    markingMode: 'none',
  },
  linux: {
    window: { title: 'NativeScript Easel' },
  },
  windows: {
    window: { title: 'NativeScript Easel' },
  },
  bundler: 'vite',
  bundlerConfigPath: 'vite.config.mts',
} as NativeScriptConfig;
