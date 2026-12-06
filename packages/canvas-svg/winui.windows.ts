// The XAML this platform runs: WinUI 3 (Microsoft.UI.*) on desktop Windows, UWP's system XAML
// (Windows.UI.*) on Xbox (winui.xbox.ts). Same API under either namespace.
declare const Microsoft: any;
export const Xaml = Microsoft.UI.Xaml;
export const XAML_NS = 'Microsoft.UI.Xaml';
export const isXbox = false;
