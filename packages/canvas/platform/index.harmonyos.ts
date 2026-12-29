import { ImageAsset } from '../ImageAsset';

declare const interop: any, OH_PixelmapNative_Release: any;
declare const fm_face_set_add_changed_listener: any, fm_face_path: any, fm_face_family: any;

const FACE_LOADED = 3;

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

export function onFontLoaded(registered: (path: string, family: string, useAlias?: boolean) => void): void {
	// Not the set's events: a face can finish loading before it is added.
	fm_face_set_add_changed_listener((reason: number, face: any) => {
		const path = reason === FACE_LOADED && fm_face_path(face);
		if (path) {
			registered(path, fm_face_family(face), true);
		}
	}, null);
}

export function createContainerView(): any {
	return null;
}

export function addNativeChild(container: any, child: any): boolean {
	return false;
}
