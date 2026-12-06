// Xbox runs UWP's system XAML (Windows.UI.Xaml), the same API as WinUI's Microsoft.UI.Xaml.
declare const Windows: any;
export const Xaml = Windows.UI.Xaml;
export const XAML_NS = 'Windows.UI.Xaml';
export const isXbox = true;
