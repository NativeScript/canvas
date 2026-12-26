declare namespace org {
	export namespace nativescript {
		export namespace canvas {
			export namespace webxr {
				export class NSCWebXRManager {
					static getInstance(): NSCWebXRManager;
					initActivity(activity: android.app.Activity | null): void;
					isNativeLoaded(): boolean;
					getDeviceOrientationQuaternion(): number[];
					runtimeInfoJson(): string;
					setEmulated(enabled: boolean): void;
					isSessionSupported(mode: string): boolean;
					requestSessionJson(mode: string, requiredJson: string, optionalJson: string, graphicsBindingJson: string | null): string;
					endSession(sessionId: number): void;
					updateRenderState(sessionId: number, depthNear: number, depthFar: number, inlineVerticalFov: number): void;
					updateTargetFrameRate(sessionId: number, rate: number): number;
					getBoundsGeometry(sessionId: number): number[] | string | null;
					createSwapchainJson(sessionId: number, width: number, height: number, sampleCount: number, depth: boolean, stencil: boolean, alpha: boolean): string;
					destroySwapchain(sessionId: number, swapchainId: number): void;
					beginFrameJson(sessionId: number): string | null;
					endFrame(sessionId: number, swapchainId: number): void;
					pollEventsJson(sessionId: number): string | null;
					setInlineOrientation(sessionId: number, x: number, y: number, z: number, w: number): void;
					emulatedSetViewerPose(sessionId: number, pos: number[], ori: number[]): void;
					emulatedAddInputSource(sessionId: number, handedness: string, targetRayMode: string, profilesJson: string): number;
					emulatedRemoveInputSource(sessionId: number, sourceId: number): void;
					emulatedTriggerSelect(sessionId: number, sourceId: number, cancelled: boolean): void;
					emulatedTriggerSqueeze(sessionId: number, sourceId: number, cancelled: boolean): void;
					emulatedSetVisibility(sessionId: number, state: string): void;
					emulatedTriggerReset(sessionId: number): void;
				}
			}
		}
	}
}
