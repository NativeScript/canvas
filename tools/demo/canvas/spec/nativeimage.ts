/**
 * Native images (an Android Bitmap, an iOS UIImage, an ImageSource wrapping one) as 2d sources.
 * Each is converted once and reused, so these check the cache never serves stale or freed pixels.
 */
import { ImageSource } from '@nativescript/core';
import { suite, test, ok, equal, make2D, pixelAt } from './harness';

declare const android: any;
declare const UIGraphicsImageRenderer: any;
declare const UIGraphicsImageRendererFormat: any;
declare const UIColor: any;
declare const CGSizeMake: any;
declare const CGRectMake: any;

type RGB = [number, number, number];

function nativeImage(size: number, color: RGB): any {
	if (__ANDROID__) {
		const bitmap = android.graphics.Bitmap.createBitmap(size, size, android.graphics.Bitmap.Config.ARGB_8888);
		bitmap.eraseColor(android.graphics.Color.rgb(color[0], color[1], color[2]));
		return bitmap;
	}
	const format = UIGraphicsImageRendererFormat.defaultFormat();
	format.scale = 1;
	const renderer = UIGraphicsImageRenderer.alloc().initWithSizeFormat(CGSizeMake(size, size), format);
	return renderer.imageWithActions((context) => {
		UIColor.colorWithRedGreenBlueAlpha(color[0] / 255, color[1] / 255, color[2] / 255, 1).setFill();
		context.fillRect(CGRectMake(0, 0, size, size));
	});
}

function expectColor(ctx: any, x: number, y: number, color: RGB, label: string) {
	const pixel = pixelAt(ctx, x, y);
	const close = pixel.every((value, i) => Math.abs(value - (i < 3 ? color[i] : 255)) <= 2);
	ok(close, `${label}: expected [${color.join(', ')}, 255], got [${pixel.join(', ')}]`);
}

const RED: RGB = [255, 0, 0];
const BLUE: RGB = [0, 0, 255];

export function registerNativeImageSpec() {
	if (!__ANDROID__ && !__APPLE__) {
		return;
	}

	suite('nativeimage', () => {
		test('drawImage draws a native image', () => {
			const { ctx } = make2D(16, 16);
			ctx.drawImage(nativeImage(8, RED), 0, 0);
			expectColor(ctx, 4, 4, RED, 'inside');
			equal(pixelAt(ctx, 12, 12)[3], 0, 'outside stays clear');
		});

		test('drawImage scales a native image', () => {
			const { ctx } = make2D(32, 32);
			ctx.drawImage(nativeImage(8, RED), 0, 0, 32, 32);
			expectColor(ctx, 28, 28, RED, 'scaled corner');
		});

		test('drawImage draws an ImageSource', () => {
			const { ctx } = make2D(16, 16);
			ctx.drawImage(new ImageSource(nativeImage(8, BLUE)), 0, 0);
			expectColor(ctx, 4, 4, BLUE, 'inside');
		});

		test('drawing the same native image twice draws it both times', () => {
			const image = nativeImage(8, RED);
			const first = make2D(16, 16).ctx;
			first.drawImage(image, 0, 0);
			const second = make2D(16, 16).ctx;
			second.drawImage(image, 8, 8);
			expectColor(first, 4, 4, RED, 'first canvas');
			expectColor(second, 12, 12, RED, 'second canvas');
		});

		test('drawAtlas draws a native image', () => {
			const { ctx } = make2D(16, 16);
			ctx.drawAtlas(nativeImage(8, RED), [{ scos: 1, ssin: 0, tx: 4, ty: 4 }], [{ x: 0, y: 0, width: 8, height: 8 }]);
			expectColor(ctx, 8, 8, RED, 'sprite');
			equal(pixelAt(ctx, 1, 1)[3], 0, 'outside the sprite stays clear');
		});

		if (__ANDROID__) {
			test('drawImage sees new pixels in a Bitmap it drew before', () => {
				const bitmap = nativeImage(8, RED);
				make2D(16, 16).ctx.drawImage(bitmap, 0, 0);
				bitmap.eraseColor(android.graphics.Color.BLUE);
				const { ctx } = make2D(16, 16);
				ctx.drawImage(bitmap, 0, 0);
				expectColor(ctx, 4, 4, BLUE, 'after eraseColor');
			});

			test('drawing a Bitmap again reuses its first conversion', () => {
				const bitmap = nativeImage(8, RED);
				const { ctx } = make2D(16, 16);
				ctx.drawImage(bitmap, 0, 0);
				const generation = bitmap.getGenerationId();
				ctx.drawImage(bitmap, 8, 8);
				equal(bitmap.getGenerationId(), generation, 'reading the pixels again would have bumped the generation id');
				expectColor(ctx, 12, 12, RED, 'second draw');
			});

			test('drawImage draws a HARDWARE Bitmap', () => {
				if (android.os.Build.VERSION.SDK_INT < 26) {
					return;
				}
				const hardware = nativeImage(8, RED).copy(android.graphics.Bitmap.Config.HARDWARE, false);
				ok(hardware, 'could not make a HARDWARE bitmap');
				const { ctx } = make2D(16, 16);
				ctx.drawImage(hardware, 0, 0);
				expectColor(ctx, 4, 4, RED, 'inside');
			});

			test('drawImage draws nothing for a recycled Bitmap', () => {
				const bitmap = nativeImage(8, RED);
				make2D(16, 16).ctx.drawImage(bitmap, 0, 0);
				bitmap.recycle();
				const { ctx } = make2D(16, 16);
				ctx.drawImage(bitmap, 0, 0);
				equal(pixelAt(ctx, 4, 4)[3], 0, 'nothing drawn');
			});
		}
	});
}
