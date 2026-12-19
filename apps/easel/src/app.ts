import { createApp, registerElement } from 'nativescript-vue';
import { Application } from '@nativescript/core';
import { View } from '@triniwiz/nativescript-masonkit';
import { installMasonKit } from '@triniwiz/nativescript-masonkit/vue';
import { Canvas } from '@nativescript/canvas';
import './lib/websocket';
import { initTheme } from './lib/theme';
import App from './App.vue';

// Must run before any view exists.
View.preflight = true;
installMasonKit();
registerElement('Canvas', () => Canvas);

Application.on(Application.launchEvent, initTheme);
createApp(App).start();
