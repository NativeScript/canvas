import { createDOMException } from './errors';
import { IDENTITY_TRANSFORM, multiplyTransforms, perspectiveFromVerticalFov, XRRigidTransform } from './math';
import { XRPose, XRView, XRViewerPose } from './pose';
import { XRReferenceSpace, XRSpace } from './space';
import type { XREye, XRNativeFrame, XRNativePose } from './types';

function poseToTransform(pose: XRNativePose): XRRigidTransform {
	return new XRRigidTransform({ x: pose.position[0], y: pose.position[1], z: pose.position[2], w: 1 }, { x: pose.orientation[0], y: pose.orientation[1], z: pose.orientation[2], w: pose.orientation[3] });
}

interface ResolvedSpace {
	transform: XRRigidTransform;
	emulatedPosition: boolean;
	linearVelocity: readonly [number, number, number] | null;
	angularVelocity: readonly [number, number, number] | null;
}

function resolveSpaceInLocal(space: XRSpace, frame: XRNativeFrame): ResolvedSpace | null {
	if (space.__kind === 'reference' && space instanceof XRReferenceSpace) {
		let baseTransform: XRRigidTransform;
		let emulatedPosition = false;
		let linearVelocity: readonly [number, number, number] | null = null;
		let angularVelocity: readonly [number, number, number] | null = null;

		switch (space.__referenceSpaceType) {
			case 'viewer': {
				if (!frame.viewerPose) {
					return null;
				}
				baseTransform = poseToTransform(frame.viewerPose);
				emulatedPosition = Boolean(frame.viewerPose.emulatedPosition);
				linearVelocity = frame.viewerPose.linearVelocity ?? null;
				angularVelocity = frame.viewerPose.angularVelocity ?? null;
				break;
			}
			case 'local':
			case 'unbounded': {
				baseTransform = IDENTITY_TRANSFORM;
				break;
			}
			case 'local-floor':
			case 'bounded-floor': {
				const floorY = Number.isFinite(frame.floorOffsetY) ? frame.floorOffsetY : 1.6;
				baseTransform = new XRRigidTransform({ x: 0, y: -floorY, z: 0, w: 1 });
				break;
			}
			default:
				baseTransform = IDENTITY_TRANSFORM;
		}

		const transform = space.__originOffset === IDENTITY_TRANSFORM ? baseTransform : multiplyTransforms(baseTransform, space.__originOffset);
		return { transform, emulatedPosition, linearVelocity, angularVelocity };
	}

	if (space.__kind === 'target-ray' || space.__kind === 'grip') {
		const id = space.__inputSourceId;
		if (id === null || id === undefined) {
			return null;
		}
		const nativeSrc = frame.inputSources?.find((s) => s.id === id);
		if (!nativeSrc) {
			return null;
		}
		const nativePose = space.__kind === 'target-ray' ? nativeSrc.targetRayPose : nativeSrc.gripPose;
		if (!nativePose) {
			return null;
		}
		return {
			transform: poseToTransform(nativePose),
			emulatedPosition: Boolean(nativePose.emulatedPosition),
			linearVelocity: nativePose.linearVelocity ?? null,
			angularVelocity: nativePose.angularVelocity ?? null,
		};
	}

	return null;
}

export class XRFrame {
	readonly session: any;
	readonly predictedDisplayTime: number;
	/** @internal */
	__active = false;
	/** @internal */
	__animationFrame = false;
	/** @internal */
	private readonly _nativeFrame: XRNativeFrame | null;
	/** @internal */
	private readonly _viewportScales: Map<XREye, number>;

	constructor(session: any, predictedDisplayTime: number, nativeFrame: XRNativeFrame | null, viewportScales?: Map<XREye, number>) {
		this.session = session;
		this.predictedDisplayTime = predictedDisplayTime;
		this._nativeFrame = nativeFrame;
		this._viewportScales = viewportScales ? new Map(viewportScales) : new Map();
	}

	getViewerPose(referenceSpace: XRReferenceSpace): XRViewerPose | null {
		if (!(referenceSpace instanceof XRReferenceSpace)) {
			throw new TypeError('getViewerPose requires an XRReferenceSpace');
		}
		if (!this.__active) {
			throw createDOMException('XRFrame.getViewerPose() can only be called inside an active XRFrame callback', 'InvalidStateError');
		}
		if (!this.__animationFrame) {
			throw createDOMException('XRFrame.getViewerPose() can only be called during an animation frame callback', 'InvalidStateError');
		}
		if (referenceSpace.__session !== this.session) {
			throw createDOMException('XRReferenceSpace belongs to a different XRSession', 'InvalidStateError');
		}
		if (this.session.visibilityState === 'hidden') {
			return null;
		}
		if (!this._nativeFrame || !this._nativeFrame.viewerPose) {
			return null;
		}

		const refResolved = resolveSpaceInLocal(referenceSpace, this._nativeFrame);
		if (!refResolved) {
			return null;
		}
		const invRef = refResolved.transform.inverse;
		const viewerInLocal = poseToTransform(this._nativeFrame.viewerPose);
		const viewerInRef = multiplyTransforms(invRef, viewerInLocal);

		const renderState = this.session.renderState;
		const isInline = this.session.__mode === 'inline';

		const views: XRView[] = (this._nativeFrame.views ?? []).map((nativeView) => {
			const viewInLocal = new XRRigidTransform(
				{ x: nativeView.position[0], y: nativeView.position[1], z: nativeView.position[2], w: 1 },
				{
					x: nativeView.orientation[0],
					y: nativeView.orientation[1],
					z: nativeView.orientation[2],
					w: nativeView.orientation[3],
				},
			);
			const viewInRef = multiplyTransforms(invRef, viewInLocal);

			let projectionMatrix: Float32Array;
			if (isInline && renderState && typeof renderState.inlineVerticalFieldOfView === 'number') {
				const layer = renderState.baseLayer;
				const width = layer?.framebufferWidth || nativeView.viewport?.width || 1280;
				const height = layer?.framebufferHeight || nativeView.viewport?.height || 720;
				const aspect = height > 0 ? width / height : 1;
				projectionMatrix = perspectiveFromVerticalFov(renderState.inlineVerticalFieldOfView, aspect, renderState.depthNear, renderState.depthFar);
			} else if (nativeView.projectionMatrix && nativeView.projectionMatrix.length === 16) {
				projectionMatrix = new Float32Array(nativeView.projectionMatrix);
			} else {
				projectionMatrix = perspectiveFromVerticalFov(Math.PI / 2, 1, renderState?.depthNear ?? 0.1, renderState?.depthFar ?? 1000);
			}

			const appliedScale = this._viewportScales.get(nativeView.eye) ?? 1.0;

			return new XRView({
				eye: nativeView.eye,
				projectionMatrix,
				transform: viewInRef,
				recommendedViewportScale: nativeView.recommendedViewportScale ?? null,
				session: this.session,
				frame: this,
				viewport: nativeView.viewport,
				appliedViewportScale: appliedScale,
			});
		});

		return new XRViewerPose(viewerInRef, views, Boolean(this._nativeFrame.viewerPose.emulatedPosition), this._nativeFrame.viewerPose.linearVelocity ?? null, this._nativeFrame.viewerPose.angularVelocity ?? null);
	}

	getPose(space: XRSpace, baseSpace: XRSpace): XRPose | null {
		if (!(space instanceof XRSpace) || !(baseSpace instanceof XRSpace)) {
			throw new TypeError('getPose requires XRSpace arguments');
		}
		if (!this.__active) {
			throw createDOMException('XRFrame.getPose() can only be called inside an active XRFrame callback', 'InvalidStateError');
		}
		if (space.__session !== this.session || baseSpace.__session !== this.session) {
			throw createDOMException('XRSpace belongs to a different XRSession', 'InvalidStateError');
		}
		if (this.session.visibilityState === 'hidden') {
			return null;
		}
		if (!this._nativeFrame) {
			return null;
		}

		const targetResolved = resolveSpaceInLocal(space, this._nativeFrame);
		const baseResolved = resolveSpaceInLocal(baseSpace, this._nativeFrame);
		if (!targetResolved || !baseResolved) {
			return null;
		}

		const relativeTransform = multiplyTransforms(baseResolved.transform.inverse, targetResolved.transform);
		return new XRPose(relativeTransform, targetResolved.emulatedPosition || baseResolved.emulatedPosition, targetResolved.linearVelocity, targetResolved.angularVelocity);
	}
}
