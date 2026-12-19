# NativeScript Easel

<img src="scripts/icon/easel.svg" width="96" align="right" alt="">

Easel is a desktop app for inspecting [@nativescript/canvas](https://github.com/NativeScript/canvas) in a
running NativeScript app. Built with NativeScript, Vue, MasonKit and Tailwind, styled with the
shadcn/ui theme.

| Panel | What it shows |
| --- | --- |
| Contexts | Every 2D, WebGL, WebGL 2 and WebGPU context: backing and layout size, attributes, renderer, lost state, a live snapshot. |
| Timeline | Frame rate, frame interval and script time per `requestAnimationFrame`, dropped frames, optional calls per frame per context. |
| Resources | Live textures, buffers, renderbuffers, programs, WebGPU objects and image bitmaps, with estimated GPU memory by context and kind. |
| Capture | Every call one context makes in its next frame, with arguments, timings, optional WebGL errors, and the canvas before presentation. |
| Console | Lost and restored contexts, WebGPU validation, out-of-memory and device-lost errors, exceptions thrown in animation frames. |

## How it connects

The inspected app runs a small WebSocket server inside the canvas native library, and this app
connects to it. Nothing runs until the app turns it on:

```ts
import { CanvasDevtools } from '@nativescript/canvas';

// Before any canvas is created: only contexts and resources made afterwards are tracked.
CanvasDevtools.enable(); // 127.0.0.1:9329
```

| App runs on | Connect to |
| --- | --- |
| iOS simulator, Linux, Windows (same machine) | `127.0.0.1:9329` |
| Android emulator or device over USB | `adb forward tcp:9329 tcp:9329`, then `127.0.0.1:9329` |
| A device on the network | `CanvasDevtools.enable({ bindAll: true })`, then the device's IP |

`enable({ port: 0 })` picks a free port and returns it.

While devtools is enabled the agent wraps context creation, resource creation and
`requestAnimationFrame`. Call counting and frame capture wrap every context method, and only
while they are running. Leave it disabled in release builds.

**Open demo** on the connect screen loads a built-in pretend app, so every panel can be tried
without a device.

## Running

```bash
npm install --force
npm run linux    # or: npm run windows / npm run ios / npm run android
```

See the [Vue desktop starter](https://github.com/triniwiz/nativescript-desktop-starter-template-vue)
for platform prerequisites.

## Download

Every canvas [release](https://github.com/NativeScript/canvas/releases) attaches builds made
against that version:

| File | Platform |
| --- | --- |
| `nativescript-easel-<version>-windows-x64.msi` | Windows 10 1809+, x64. Installs per user without administrator rights. |
| `nativescript-easel-<version>-macos-arm64.zip` | macOS on Apple silicon (Mac Catalyst). |
| `nativescript-easel-<version>-linux-x64.tar.gz`, `-linux-arm64.tar.gz` | Linux with GTK 4. Run `easel/easel`, or `easel/install.sh` to add it to the app menu. |

None are signed. Windows shows an unknown publisher prompt. On macOS, remove the quarantine
flag before the first launch:

```bash
xattr -dr com.apple.quarantine "NativeScript Easel.app"
```

To build them locally: `ns build windows --release --msi`, `ns build linux --release`, and the
Mac Catalyst steps in the `easel` job of `.github/workflows/npm_release.yml`.

## Layout

| Path | What it's for |
| --- | --- |
| `src/protocol.ts` | Re-exports the wire protocol from `packages/canvas/devtools/protocol.ts`. |
| `src/lib/client.ts` | Connection, requests, and the store the views read. |
| `src/lib/demo.ts` | The demo target. |
| `src/components/ui/` | shadcn/ui components as Vue SFCs. |
| `src/components/CanvasSurface.vue` | A DPI-aware 2D canvas used by the frame chart and snapshots. |
| `src/views/` | One view per panel. |
| `scripts/icon/` | The icon source (`easel.svg`) and `make-icons.py`, which writes every platform's icons from it (macOS). |
| `scripts/repair-catalyst-frameworks.sh` | Restores the framework symlinks npm drops, needed before a Mac Catalyst build. |
