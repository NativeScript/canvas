# Nativescript canvas-media

```javascript
ns plugin add @nativescript/canvas-media
```

## Usage

```ts
import { Video } from '@nativescript/canvas-media';

const video = new Video();
video.muted = true;
video.src = '~/assets/clip.mp4';
await video.play();

// 2D, WebGL and WebGPU canvases take it as an image source
context.drawImage(video, 0, 0);
```

### Samsung TVs

- The hardware decodes up to two H.264 videos of up to 1080p at a time. Everything else is decoded in software, which is smooth at 1080p but not at 4K.
- Setting `currentTime` on a paused video shows that exact frame, unless the keyframe before it is more than 6 seconds away. While it plays, the video continues from the nearest keyframe, at least 5 seconds before its end.
- AV1 isn't supported.

## License

Apache License Version 2.0
