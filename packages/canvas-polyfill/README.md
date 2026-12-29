# @nativescript/canvas-polyfill

Browser polyfill for NativeScript

### Installation

```bash
npm i @nativescript/canvas-polyfill
```

### Usage

Import the library into your JavaScript file:

```js
import '@nativescript/canvas-polyfill';
```

## Implements

## DOM

DOM is provided with very low support, these are used for libs like pixi.js that validate type.

```js
class Node
class Element
class Document
class HTMLImageElement
class Image
class ImageBitmap
class HTMLVideoElement
class Video
class HTMLCanvasElement
class Canvas
```

### Image, HTMLImageElement, ImageBitmap

Image has support for loading callbacks, however the loaded uri must be passed to the src already.

```js
const image = new Image();
image.src = '';
image.onload = () => {
  const { src, width, height } = image;
};
image.addEventListener('loading', () => {});
image.addEventListener('error', () => {});
```

### Document

```js
const element = document.createElement('div');
const fakeContext = element.getContext('');
```

### Window and document

```js
window.addEventListener('resize', () => {}); // rotation, split view, desktop windows
window.addEventListener('orientationchange', () => {});
window.addEventListener('blur', () => {}); // and 'focus'
document.addEventListener('visibilitychange', () => {
  if (document.hidden) pause();
});

matchMedia('(pointer: coarse)').matches;
requestIdleCallback((deadline) => {}, { timeout: 500 });
```

`innerWidth`, `innerHeight` and `devicePixelRatio` are read from the app's window each time.

### ResizeObserver, IntersectionObserver

Both take polyfill elements or NativeScript views.

```js
const observer = new ResizeObserver(([entry]) => {
  const { width, height } = entry.contentRect;
});
observer.observe(canvas);
```

### Element

#### All sizes return the window size:

```js
element.clientWidth;
element.clientHeight;
element.innerWidth;
element.innerHeight;
element.offsetWidth;
element.offsetHeight;
```

#### Empty attributes that prevent libraries from crashing

```js
element.tagName;
element.addEventListener;
element.removeEventListener;
element.setAttributeNS;
element.createElementNS;
```

### Node

```js
node.ownerDocument;
node.className;
node.appendChild;
node.insertBefore;
node.removeChild;
node.setAttributeNS;
node.getBoundingClientRect;
```

# Debug flags

For debugging base64 image transformations toggle:

```js
global.__debug_browser_polyfill_image = true;
```

By default `global.__debug_browser_polyfill_image` is false.


## Text fields

`<input>` and `<textarea>` are native text fields from [MasonKit](https://github.com/triniwiz/nativescript-mason). It's an optional dependency:

```bash
npm i @triniwiz/nativescript-masonkit
```

```js
const input = document.createElement('input');
input.placeholder = 'Name';
const { left, top } = canvas.getBoundingClientRect();
input.style.cssText = `position: absolute; left: ${left + 20}px; top: ${top + 40}px; width: 200px; font-size: 18px`;
input.addEventListener('input', () => console.log(input.value));
input.addEventListener('keydown', (event) => event.key === 'Enter' && input.blur());
document.body.appendChild(input);
input.focus();
```

- `document.body` is laid over the page, with the origin of `canvas.getBoundingClientRect()`. Add its `left` and `top` as above, since the canvas is not always at 0, 0: on iOS it starts below the status bar, on desktop below the title bar. Touches beside the fields go to the canvas.
- A `<div>` is shown when a field is in it. Other elements added to the body are not.
- `value`, `selectionStart`, `setSelectionRange()`, `setRangeText()`, validation, `beforeinput`, `input`, `change`, `keydown` and the composition events work as on the web, as do the other `type`s of `<input>`, such as `checkbox` and `range`.
- `document.activeElement` is the field with the keyboard. A press on the canvas takes the focus from it, unless a listener calls `preventDefault()`.
- `document.getElementById()` also finds MasonKit fields in the page's own markup.

Without MasonKit, `createElement('input')` gives an element that does nothing.

## WebSocket

On iOS and Android, add the plugin that provides the connection:

```bash
npm i @valor/nativescript-websockets
```

`WebSocket` is then global, and behaves as it does on the web: `binaryType` starts as `'blob'`, `send` takes strings, buffers, views and `Blob`s, and a connection that fails ends with `error` and a `close` of code 1006, with the reason in the console. The Windows, Linux and HarmonyOS runtimes have their own connection, so no plugin is needed there.

```js
const socket = new WebSocket('wss://example.com/socket', 'chat');
socket.binaryType = 'arraybuffer';
socket.onmessage = ({ data }) => {};
```

A third argument takes the plugin's [options](https://www.npmjs.com/package/@valor/nativescript-websockets), such as `headers` and certificate pins in `ssl`.

In a worker, import it on its own:

```js
import '@nativescript/canvas-polyfill/websocket';
```

- iOS and Android block unencrypted `ws:` connections unless the app allows them, with `NSAppTransportSecurity` and `android:usesCleartextTraffic`.
- `bufferedAmount` is 0 for an open socket on iOS and Linux.

## License

Apache License Version 2.0, January 2004
