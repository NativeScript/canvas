/** Images from @nativescript/core are paths of image files (`ImageSource.tizen`), which NUI decodes when it shows them. */
import { ImageAsset } from '../ImageAsset';

const assets = new WeakMap<object, ImageAsset>();

export function nativeImageOf(_asset: any): any {
	return null;
}

export async function nativeImageOfAsync(_asset: any): Promise<any> {
	return null;
}

export function loadNativeImage(asset: any, image: any): boolean {
	if (image instanceof Uint8Array) {
		return !!asset.fromEncodedBytesSync(image);
	}
	const path = image?.tizen ?? image;
	return typeof path === 'string' && !!asset.fromFileSync(path);
}

export function imageAssetFor(image: any): ImageAsset | null {
	if (!image || typeof image !== 'object') {
		return null;
	}
	const cached = assets.get(image);
	if (cached) {
		return cached;
	}
	const asset = new ImageAsset();
	if (!loadNativeImage(asset.native, image)) {
		return null;
	}
	assets.set(image, asset);
	return asset;
}

export function onFontLoaded(_registered: (path: string, family: string, useAlias?: boolean) => void): void {}

export function createContainerView(): any {
	return null;
}

export function addNativeChild(_container: any, _child: any): boolean {
	return false;
}
