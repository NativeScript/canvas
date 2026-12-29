import { Screen, View } from '@nativescript/core';
import { createNode, createWidget, destroyWidget, setValues, Int } from '@nativescript/core/utils/arkui.harmonyos';
import { systemModule } from '@nativescript/core/utils/arkts.harmonyos';
import { withHandle } from 'ns:arkts';
import { ImageAsset } from '../../ImageAsset';
import { DrawableController, ElementGeometry, Mat4, mat4, Rect, SnapshotRecord } from './common';

export * from './common';

declare const interop: any;
declare const ArkUI_NodeType: any, ArkUI_NodeAttributeType: any, ArkUI_HitTestMode: any, NSLayoutKind: any;
declare const ns_widget_insert: any, ns_widget_remove: any, ns_widget_float: any, ns_widget_layout: any, ns_widget_set_int: any, ns_widget_set_string: any;
declare const OH_PixelmapNative_ConvertPixelmapNativeFromNapi: any, OH_PixelmapNative_Release: any;

const HIDDEN = -100000;
const MAX_INTERVAL = 16;
/** A new view's first captures can be blank. */
const BLANK_CAPTURES = 5;

const enum Loaded {
	Same = 0,
	Blank = 2,
}

const px = (dips: number) => dips * (Screen.mainScreen.scale || 1);

interface Slot {
	frame: any;
	box: any;
	id: string;
	width: number;
	height: number;
}

interface Watch {
	/** Frames until the next capture; doubles while nothing changes. */
	wait: number;
	interval: number;
	pending: boolean;
	pixelMap: any;
	blanks: number;
}

let snapshots: any;
let nextId = 1;

function createLayer() {
	const widget = createWidget(createNode(ArkUI_NodeType.STACK), NSLayoutKind.NONE);
	ns_widget_set_int(widget, ArkUI_NodeAttributeType.HIT_TEST_BEHAVIOR, ArkUI_HitTestMode.NONE);
	return widget;
}

function load(asset: ImageAsset, pixelMap: any, width: number, height: number, source?: Rect): number {
	const result = new interop.Reference(interop.types.pointer, null);
	try {
		const { size } = pixelMap.getImageInfoSync();
		if (withHandle(pixelMap, (env: any, value: any) => OH_PixelmapNative_ConvertPixelmapNativeFromNapi(env, value, result)) !== 0) {
			return Loaded.Same;
		}
		const rect = source ?? { x: 0, y: 0, width: size.width, height: size.height };
		return asset.native.loadSnapshotSync(result.value.toNumber(), width, height, [rect.x, rect.y, rect.width, rect.height]);
	} finally {
		if (result.value) {
			OH_PixelmapNative_Release(result.value);
		}
		pixelMap.release();
	}
}

class HarmonyDrawableController extends DrawableController {
	private layer = createLayer();
	private slots = new Map<View, Slot>();
	private watches = new Map<View, Watch>();
	private raised = 0;
	private scaleX = 0;
	private scaleY = 0;

	constructor(canvas: any) {
		super(canvas);
		ns_widget_insert(canvas._widget, this.layer, -1);
		setValues(this.layer, ArkUI_NodeAttributeType.OPACITY, [0]);
		this.layoutHost();
	}

	attachChild(child: any): boolean {
		if (!child._widget) {
			return false;
		}
		const slot: Slot = { frame: createLayer(), box: createLayer(), id: `nscanvas-${nextId++}`, width: 0, height: 0 };
		ns_widget_set_int(slot.frame, ArkUI_NodeAttributeType.CLIP, 1);
		setValues(slot.frame, ArkUI_NodeAttributeType.TRANSFORM_CENTER, [0, 0, 0, 0, 0]);
		ns_widget_set_string(slot.box, ArkUI_NodeAttributeType.ID, slot.id);
		ns_widget_insert(this.layer, slot.frame, -1);
		ns_widget_insert(slot.frame, slot.box, -1);
		ns_widget_insert(this.canvas._widget, child._widget, -1);
		this.slots.set(child, slot);
		this.place(child, slot);
		return true;
	}

	detachChild(child: any) {
		const slot = this.slots.get(child);
		if (slot) {
			this.slots.delete(child);
			ns_widget_remove(this.canvas._widget, child._widget);
			destroyWidget(slot.box);
			destroyWidget(slot.frame);
		}
	}

	layoutHost() {
		const canvas = this.canvas;
		ns_widget_layout(this.layer, 0, 0, canvas.getMeasuredWidth(), canvas.getMeasuredHeight());
		for (const [child, slot] of this.slots) {
			if (slot.width !== child.getMeasuredWidth() || slot.height !== child.getMeasuredHeight()) {
				this.place(child, slot);
			}
		}
	}

	private place(child: any, slot: Slot) {
		slot.width = child.getMeasuredWidth();
		slot.height = child.getMeasuredHeight();
		ns_widget_float(child._widget, slot.box, 0, 0, slot.width, slot.height);
		this.aim(child, slot, this.geometry.get(child) ?? null);
	}

	private aim(child: View, slot: Slot, geometry: ElementGeometry | null) {
		const drawn = geometry ? this.viewTransform(geometry) : null;
		const clip = (drawn && geometry.clip) || null;
		const left = px(clip?.x ?? 0);
		const top = px(clip?.y ?? 0);
		const width = clip ? px(clip.width) : slot.width;
		const height = clip ? px(clip.height) : slot.height;
		ns_widget_layout(slot.frame, 0, 0, width, height);
		ns_widget_layout(slot.box, -left, -top, slot.width - left, slot.height - top);
		const density = px(1);
		const m: Mat4 = drawn ? mat4.chain(mat4.scale(density, density), drawn, mat4.scale(1 / density, 1 / density), mat4.translate(left, top)) : mat4.translate(HIDDEN, 0);
		setValues(slot.frame, ArkUI_NodeAttributeType.TRANSFORM, Array.from(m));
	}

	cssSize(view: View): { width: number; height: number } {
		const slot = this.slots.get(view);
		return slot ? { width: slot.width / px(1), height: slot.height / px(1) } : super.cssSize(view);
	}

	markHot() {
		for (const watch of this.watches.values()) {
			watch.interval = watch.wait = 1;
		}
	}

	private idOf(view: any): string {
		const slot = this.slots.get(view);
		if (slot) {
			return slot.id;
		}
		if (!view.testID) {
			view.testID = `nscanvas-${nextId++}`;
		}
		return view.testID;
	}

	private capture(view: View, watch: Watch, scale: number) {
		watch.pending = true;
		const done = (pixelMap: any) => {
			watch.pending = false;
			if (!pixelMap) {
				watch.wait = watch.interval = Math.min(watch.interval * 2, MAX_INTERVAL);
			}
			if (this.watches.get(view) === watch) {
				watch.pixelMap = pixelMap;
			} else {
				pixelMap?.release();
			}
		};
		snapshots ??= systemModule('@ohos.arkui.componentSnapshot');
		snapshots.get(this.idOf(view), { scale, waitUntilRenderFinished: true }).then(done, () => done(null));
	}

	protected refresh(list: View[]): View[] {
		const scale = this.gridScale();
		const changed: View[] = [];
		for (const view of this.watches.keys()) {
			if (!list.includes(view)) {
				this.watches.delete(view);
			}
		}
		for (const view of list) {
			const css = this.cssSize(view);
			if (!(css.width > 0 && css.height > 0)) {
				continue;
			}
			let watch = this.watches.get(view);
			if (!watch) {
				this.watches.set(view, (watch = { wait: 1, interval: 1, pending: false, pixelMap: null, blanks: 0 }));
			}
			if (watch.pixelMap) {
				const last = this.snapshots.get(view);
				const asset = last?.asset ?? new ImageAsset();
				const pixelMap = watch.pixelMap;
				watch.pixelMap = null;
				const width = Math.max(1, Math.ceil(css.width * scale.x - 1e-3));
				const height = Math.max(1, Math.ceil(css.height * scale.y - 1e-3));
				const loaded = load(asset, pixelMap, width, height);
				if (loaded === Loaded.Blank && !last && ++watch.blanks < BLANK_CAPTURES) {
					watch.interval = 1;
				} else if (loaded !== Loaded.Same) {
					this.recordSnapshot(view, scale, css);
					this.snapshots.get(view).asset = asset;
					changed.push(view);
					watch.interval = 1;
				} else {
					watch.interval = Math.min(watch.interval * 2, MAX_INTERVAL);
				}
				watch.wait = watch.interval;
			}
			if (!watch.pending && --watch.wait <= 0) {
				this.capture(view, watch, Math.max(scale.x, scale.y) / px(1));
			}
		}
		return changed;
	}

	render(view: View, width: number, height: number, source?: Rect): ImageAsset | null {
		const css = this.cssSize(view);
		width = Math.max(1, Math.round(width));
		height = Math.max(1, Math.round(height));
		const rect = source ?? { x: 0, y: 0, width: css.width, height: css.height };
		if (!(rect.width > 0 && rect.height > 0)) {
			return null;
		}
		const scale = Math.max(width / rect.width, height / rect.height);
		const asset = new ImageAsset();
		try {
			snapshots ??= systemModule('@ohos.arkui.componentSnapshot');
			const pixelMap = snapshots.getSync(this.idOf(view), { scale: scale / px(1), waitUntilRenderFinished: true });
			return load(asset, pixelMap, width, height, { x: rect.x * scale, y: rect.y * scale, width: rect.width * scale, height: rect.height * scale }) !== Loaded.Same ? asset : null;
		} catch (e) {
			return null;
		}
	}

	protected applyGeometry(view: View, geometry: ElementGeometry | null, moveToTop = false) {
		const slot = this.slots.get(view);
		if (!slot) {
			return;
		}
		const { send, raise } = this.geometryUpdate(view, slot, geometry ? this.viewTransform(geometry) : null, geometry?.clip ?? null, moveToTop);
		if (send) {
			this.aim(view, slot, geometry);
		}
		if (raise) {
			setValues(slot.frame, ArkUI_NodeAttributeType.Z_INDEX, [new Int(++this.raised)]);
		}
	}

	/** Geometry is in grid units: re-sent only when the grid's scale changes. */
	protected syncGeometry() {
		const scale = this.gridScale();
		if (scale.x === this.scaleX && scale.y === this.scaleY) {
			return;
		}
		this.scaleX = scale.x;
		this.scaleY = scale.y;
		this.markHot();
		for (const [view, geometry] of this.geometry) {
			this.applyGeometry(view, geometry, false);
		}
	}

	protected releaseRecord(rec: SnapshotRecord) {
		super.releaseRecord(rec);
		rec.native = null;
	}

	dispose() {
		super.dispose();
		this.watches.clear();
		for (const child of Array.from(this.slots.keys())) {
			this.detachChild(child);
		}
		destroyWidget(this.layer);
	}
}

export function createDrawableController(canvas: any): DrawableController | null {
	return canvas._widget ? new HarmonyDrawableController(canvas) : null;
}
