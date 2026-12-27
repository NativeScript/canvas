import { knownFolders, path, File, Utils, Image, Screen } from '@nativescript/core';
// @ts-ignore
import { ImageAsset, TextDecoder } from '@nativescript/canvas';
import { HTMLElement } from './HTMLElement';
import { Svg } from '@nativescript/canvas-svg';

declare const NSSCanvasHelpers;
// declare var NSUUID, java, NSData, android;
const b64Extensions = {
	'/': 'jpg',
	i: 'png',
	R: 'gif',
	U: 'webp',
};

function b64WithoutPrefix(b64) {
	return b64.split(',')[1];
}

function getMIMEforBase64String(b64) {
	let input = b64;
	if (b64.includes(',')) {
		input = b64WithoutPrefix(b64);
	}
	const first = input.charAt(0);
	const mime = b64Extensions[first];
	// todo support webp on ios
	if (__APPLE__ && mime === 'webp') {
		throw new Error('Unknown Base64 MIME type: ' + b64);
	}
	if (!mime) {
		throw new Error('Unknown Base64 MIME type: ' + b64);
	}
	return mime;
}

function base64Bytes(base64: string): Uint8Array {
	const fromBase64 = (Uint8Array as any).fromBase64;
	if (typeof fromBase64 === 'function') {
		return fromBase64(base64);
	}
	const binary = atob(base64);
	const bytes = new Uint8Array(binary.length);
	for (let i = 0; i < binary.length; i++) {
		bytes[i] = binary.charCodeAt(i);
	}
	return bytes;
}

function getUUID() {
	if (__APPLE__) {
		return NSUUID.UUID().UUIDString;
	}
	if (__ANDROID__) {
		return java.util.UUID.randomUUID().toString();
	}

	if (typeof crypto !== 'undefined') {
		if (typeof crypto.randomUUID === 'function') {
			return crypto.randomUUID();
		}
		if (typeof crypto.getRandomValues === 'function') {
			//@ts-ignore
			return ([1e7] + -1e3 + -4e3 + -8e3 + -1e11).replace(/[018]/g, (c) => (c ^ (crypto.getRandomValues(new Uint8Array(1))[0] & (15 >> (c / 4)))).toString(16));
		}
	}

	return 'xxxxxxxx-xxxx-4xxx-yxxx-xxxxxxxxxxxx'.replace(/[xy]/g, (c) => {
		const r = (Math.random() * 16) | 0;
		return (c === 'x' ? r : (r & 0x3) | 0x8).toString(16);
	});
}

export class HTMLImageElement extends HTMLElement {
	private localUri: any;
	private _onload: any;
	private _onerror: any;
	private _complete: any;
	private _base64: string;
	width: number = 0;
	height: number = 0;
	_asset: ImageAsset;
	_svg;
	__id: any;

	decoding = 'auto';

	private _loading = false;
	private _decodingQueue: { resolve: () => void; reject: (reason?: any) => void }[] = [];

	get src() {
		return this.localUri;
	}

	get naturalWidth() {
		return this.width;
	}

	get naturalHeight() {
		return this.height;
	}

	set src(value) {
		this.localUri = value;
		this._load();
	}

	get onload() {
		return this._onload;
	}

	set onload(value) {
		this._onload = value;
	}

	get onerror() {
		return this._onerror;
	}

	set onerror(value) {
		this._onerror = value;
	}

	get complete() {
		return this._complete;
	}

	set complete(value) {
		this._complete = value;
		if (value) {
			this.dispatchEvent({ type: 'load', target: this });
			this.onload();
		}
	}

	/** A decode finished: `load`, or `error` when the bytes were not an image. */
	private _settle(done: boolean) {
		this._loading = false;
		if (done) {
			this.complete = true;
		} else {
			this.dispatchEvent({ type: 'error', target: this });
			this._onerror?.();
		}
		this._dispatchDecode(done);
	}

	private _dispatchDecode(success = false) {
		for (const promise of this._decodingQueue) {
			if (success) {
				promise.resolve();
			} else {
				promise.reject();
			}
		}
		this._decodingQueue = [];
	}

	decode() {
		if (!this.src) {
			return Promise.reject(new Error('Invalid image request.'));
		}
		if (!this._loading && !this.complete) {
			return new Promise<void>((resolve, reject) => {
				this._decodingQueue.push({ resolve, reject });
				this._load();
			});
		} else if (this._loading) {
			return new Promise<void>((resolve, reject) => {
				this._decodingQueue.push({ resolve, reject });
			});
		}
		return Promise.resolve();
	}

	// we're {N} :D
	static _fromSvg(svg) {
		const img = new HTMLImageElement();
		if (svg) {
			const nativeSvg = svg?._svg;
			if (nativeSvg) {
				img._svg = svg;
				img.width = svg.width;
				img.height = svg.height;
				img.complete = true;
				return img;
			}
		}

		return null;
	}

	constructor(props?) {
		super('img');
		this.nativeElement = new Image();

		if (!this.nativeElement.__domElement) {
			this.nativeElement.__domElement = new DOMParser().parseFromString('<img></img>', 'text/html').documentElement as never;
		}

		this._asset = new ImageAsset();
		this.__id = getUUID();
		this._onload = () => {};
		if (props !== null && typeof props === 'object') {
			this.src = props.localUri;
			this.width = props.width;
			this.height = props.height;
			this._load();
		}
	}

	_load() {
		this._loading = true;
		const async = this.decoding !== 'sync';
		if (this.src && typeof this.src === 'string') {
			if (this.src.startsWith('blob:nativescript/')) {
				const data = (<any>URL).InternalAccessor.getData(this.src);
				const buffer = (<any>Blob).InternalAccessor.getBuffer(data.blob);

				let isSvg = data?.type?.indexOf('svg') > -1;
				const d = new TextDecoder();

				if (async) {
					d.decodeAsync(buffer)
						.then((res) => {
							if (typeof res === 'string') {
								isSvg = res.indexOf('<svg') > -1;
							}
							return isSvg ? res : null;
						})
						.then((res) => {
							if (typeof res === 'string') {
								return this._asset.loadSvg(res).then((done: boolean) => {
									this.width = this._asset.width;
									this.height = this._asset.height;
									this._settle(done);
								});
							}
						})
						.catch((e) => {
							this._asset
								.loadFromEncodedBytes(buffer)
								.then((done: boolean) => {
									this.width = this._asset.width;
									this.height = this._asset.height;
									this._settle(done);
								})
								.catch((e) => {
									this.dispatchEvent({ type: 'error', target: this, error: e, e });
									this._onerror?.();
									this._loading = false;
									this._dispatchDecode();
								});
						});
				} else {
					try {
						const src = d.decode(buffer);
						if (typeof src === 'string') {
							isSvg = src.indexOf('<svg') > -1;
						}

						if (isSvg) {
							if (this._asset.loadSvgSync(src)) {
								this.width = this._asset.width;
								this.height = this._asset.height;
								this.complete = true;
								this._loading = false;
								this._dispatchDecode(true);
							} else {
								this.dispatchEvent({ type: 'error', target: this });
								this._onerror?.();
								this._loading = false;
								this._dispatchDecode();
							}
						} else {
							const loaded = this._asset.fromFileSync(src);
							if (loaded) {
								this.width = this._asset.width;
								this.height = this._asset.height;
								this.complete = true;
								this._loading = false;
								this._dispatchDecode(true);
							} else {
								this.dispatchEvent({ type: 'error', target: this });
								this._onerror?.();
								this._loading = false;
								this._dispatchDecode();
							}
						}
					} catch (e) {
						this.dispatchEvent({ type: 'error', target: this, error: e, e });
						this._onerror?.();
						this._loading = false;
						this._dispatchDecode();
					}
				}

				return;
			}

			if (this.src.startsWith && this.src.startsWith('data:')) {
				// is base64 - convert and try again;
				this._base64 = this.src;
				const base64result = this.src.split(',')[1];

				if (!base64result) {
					this.dispatchEvent({ type: 'error', target: this, error: new Error('Invalid image request.') });
					this._onerror?.();
					this._loading = false;
					this._dispatchDecode();
					return;
				}

				try {
					const MIME = getMIMEforBase64String(base64result);
					const dir = knownFolders.temp().path;
					if (!__APPLE__ && !__ANDROID__) {
						// No native base64-to-file helper: decode in memory.
						this._asset
							.loadFromEncodedBytes(base64Bytes(base64result))
							.then((done: boolean) => {
								this.width = this._asset.width;
								this.height = this._asset.height;
								this._settle(done);
							})
							.catch((error) => {
								this.dispatchEvent({ type: 'error', target: this, error });
								this._onerror?.();
								this._loading = false;
								this._dispatchDecode();
							});
					}
					if (__APPLE__) {
						NSSCanvasHelpers.handleBase64Image(MIME, dir, base64result, (error, localUri) => {
							if (error) {
								if ((global as any).__debug_browser_polyfill_image) {
									console.log(`nativescript-browser-polyfill: Error:`, error.message);
								}
								this.dispatchEvent({ type: 'error', target: this, error });
								this._onerror?.();
								this._loading = false;
								this._dispatchDecode();
							} else {
								this.localUri = localUri;
								this._load();
							}
						});
					}
					if (__ANDROID__) {
						const ref = new WeakRef(this);
						(com as any).github.triniwiz.async.Async2.Base64.base64ToFile(
							base64result,
							dir + '/',
							new (com as any).github.triniwiz.async.Async2.Base64.Callback({
								success(response) {
									const owner = ref.get();
									if (owner) {
										owner.localUri = response.toString();
										owner._load();
									}
								},
								error(error, message) {
									if ((global as any).__debug_browser_polyfill_image) {
										console.log(`nativescript-browser-polyfill: Error:`, message);
									}
									const owner = ref.get();
									if (owner) {
										owner.dispatchEvent({ type: 'error', target: ref.get(), message });
										owner._onerror?.();
										owner._loading = false;
										owner._dispatchDecode?.();
									}
								},
							}),
						);
					}
				} catch (error) {
					//	this.dispatchEvent({type: 'loading', target: this });
					if ((global as any).__debug_browser_polyfill_image) {
						console.log(`nativescript-browser-polyfill: Error:`, error.message);
					}
					this.dispatchEvent({ type: 'error', target: this, error });
					this._onerror?.();
					this._loading = false;
					this._dispatchDecode?.();
				}

				return;
			}

			this.dispatchEvent({ type: 'loading', target: this });
			if (this.src.startsWith('http')) {
				if (!async) {
					const loaded = this._asset.fromUrlSync(this.src);
					let success = false;
					if (loaded) {
						this.width = this._asset.width;
						this.height = this._asset.height;
						this.complete = true;
						success = true;
					} else {
						// try svg ?
						const svg = Svg.fromSrcSync(this.src);

						if (svg) {
							// Only the old rasterizer fetches URLs synchronously; its pixels are premultiplied.
							if (this._asset.loadFromBytesSync(svg.width, svg.height, new Uint8Array(svg.data), true)) {
								this.width = this._asset.width;
								this.height = this._asset.height;
								this.complete = true;
								this._loading = false;
								this._dispatchDecode(true);
							} else {
								this.dispatchEvent({ type: 'error', target: this });
								this._onerror?.();
								this._loading = false;
								this._dispatchDecode(success);
							}
						} else {
							this.dispatchEvent({ type: 'error', target: this });
							this._onerror?.();
							this._loading = false;
							this._dispatchDecode(success);
						}
					}
				} else {
					this._asset
						.fromUrl(this.src)
						.then((done) => {
							if (done === false) {
								throw new Error(`Could not load ${this.src}`);
							}
							this.width = this._asset.width;
							this.height = this._asset.height;
							this.complete = true;
							this._loading = false;
							this._dispatchDecode(true);
						})
						.catch((e) => {
							this._asset
								.loadSvg(this.src)
								.then((done: boolean) => {
									this.width = this._asset.width;
									this.height = this._asset.height;
									this._settle(done);
								})
								.catch((_) => {
									this.dispatchEvent({ type: 'error', target: this, error: e });
									this._onerror?.();
									this._loading = false;
									this._dispatchDecode();
								});
						});
				}
			} else {
				this.complete = false;
				let src = this.src;
				if (src.startsWith('~')) {
					src = knownFolders.currentApp().path + src.replace('~', '');
				}
				if (!async) {
					const loaded = this._asset.fromFileSync(src);
					if (loaded) {
						this.width = this._asset.width;
						this.height = this._asset.height;
						this.complete = true;
						this._loading = false;
						this._dispatchDecode(true);
					} else {
						// try svg ?
						let isSvg = false;
						try {
							isSvg = this._asset.loadSvgSync(this.src);
						} catch (e) {}

						if (isSvg) {
							this.width = this._asset.width;
							this.height = this._asset.height;
							this.complete = true;
							this._loading = false;
							this._dispatchDecode(true);
						} else {
							this.dispatchEvent({ type: 'error', target: this });
							this._onerror?.();
							this._loading = false;
							this._dispatchDecode();
						}
					}
				} else {
					this._asset
						.fromFile(src)
						.then((done) => {
							if (done === false) {
								throw new Error(`Could not load ${this.src}`);
							}
							this.width = this._asset.width;
							this.height = this._asset.height;
							this.complete = true;
							this._loading = false;
							this._dispatchDecode(true);
						})
						.catch((e) => {
							this._asset
								.loadSvg(this.src)
								.then((done: boolean) => {
									this.width = this._asset.width;
									this.height = this._asset.height;
									this._settle(done);
								})
								.catch((_) => {
									this.dispatchEvent({ type: 'error', target: this, e });
									this._onerror?.();
									this._loading = false;
									this._dispatchDecode();
								});
						});
				}
			}
		} else {
			this._loading = false;
			this._dispatchDecode();
		}
	}
}
