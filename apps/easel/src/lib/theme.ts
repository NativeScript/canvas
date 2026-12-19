import { ref } from 'nativescript-vue';
import { Application } from '@nativescript/core';

type Appearance = 'light' | 'dark';

const appearance = ref<Appearance>('dark');
let followSystem = true;
let initialized = false;

// Android has no system appearance before the app starts.
export function initTheme() {
  if (initialized) return;
  initialized = true;
  appearance.value = Application.systemAppearance() === 'light' ? 'light' : 'dark';
  Application.on(Application.systemAppearanceChangedEvent, (args: any) => {
    if (followSystem) appearance.value = args.newValue;
  });
}

function setAppearance(value: Appearance) {
  followSystem = false;
  // systemAppearanceChanged() is a no-op while auto is off: switch it on for this call only.
  Application.setAutoSystemAppearanceChanged(true);
  Application.systemAppearanceChanged(Application.getRootView(), value);
  Application.setAutoSystemAppearanceChanged(false);
  appearance.value = value;
}

export function useTheme() {
  return {
    appearance,
    setAppearance,
    toggle: () => setAppearance(appearance.value === 'dark' ? 'light' : 'dark'),
  };
}

// Canvas drawing can't read CSS variables: keep in sync with src/app.css.
export function chartInk(dark: boolean) {
  return dark
    ? { series: ['#3987e5', '#d95926', '#199e70', '#c98500', '#d55181'], grid: 'rgba(255,255,255,0.1)', text: '#a1a1a1', surface: '#171717', bad: '#ff6467' }
    : { series: ['#2a78d6', '#eb6834', '#1baf7a', '#eda100', '#e87ba4'], grid: '#e5e5e5', text: '#737373', surface: '#ffffff', bad: '#e7000b' };
}
