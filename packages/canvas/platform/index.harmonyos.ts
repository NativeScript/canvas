import { ImageAsset } from '../ImageAsset';

export { onFontLoaded } from './loaded-fonts';

declare const interop: any, OH_PixelmapNative_Release: any;

const assets = new WeakMap<object, ImageAsset>();

function pixelmap(address: number): any {
	return address ? interop.adopt(new interop.Pointer(address), OH_PixelmapNative_Release) : null;
}

export function nativeImageOf(asset: any): any {
	return pixelmap(asset.toPixelmapSync());
}

export async function nativeImageOfAsync(asset: any): Promise<any> {
	return pixelmap(await asset.toPixelmap());
}

export function loadNativeImage(asset: any, image: any): boolean {
	if (image instanceof Uint8Array) {
		return !!asset.fromEncodedBytesSync(image);
	}
	const source = image?.harmonyos ?? image;
	return typeof source?.toNumber === 'function' ? !!asset.fromPixelmapSync(source.toNumber()) : false;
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

export function createContainerView(): any {
	return null;
}

export function addNativeChild(container: any, child: any): boolean {
	return false;
}
