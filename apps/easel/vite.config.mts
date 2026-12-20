import { defineConfig, mergeConfig } from 'vite';
import { vueConfig } from '@nativescript/vite/vue';
import { protect, restore } from './postcss-masonkit.mjs';
import { nativeColors } from './postcss-native-colors.mjs';

export default defineConfig(({ mode }) => {
  const config = mergeConfig(vueConfig({ mode }), {
    optimizeDeps: {
      // MasonKit must load as a single instance over the HMR server. If Vite
      // pre-bundles a subpath (e.g. `/vue`), that copy is routed to the vendor
      // bundle, where MasonKit is deliberately absent, and its exports come
      // back undefined ("installMasonKit is not a function").
      exclude: [
        '@triniwiz/nativescript-masonkit',
        '@triniwiz/nativescript-masonkit/vue',
        '@triniwiz/nativescript-masonkit/web',
        '@triniwiz/nativescript-masonkit/elements',
      ],
    },
  });

  // Lets Tailwind layout utilities (flex, grid, gap, max-w, ...) reach MasonKit
  // views, and converts the shadcn theme's oklch() colors. These go first:
  // @nativescript/vite may merge @nativescript/tailwind's PostCSS chain ahead
  // of this file's, and its filter would drop the declarations protect() keeps.
  const postcss = (config.css ??= {}).postcss;
  const plugins = typeof postcss === 'object' && postcss.plugins ? postcss.plugins : [];
  config.css.postcss = { ...(typeof postcss === 'object' ? postcss : {}), plugins: [protect(), restore(), nativeColors(), ...plugins] };

  return config;
});
