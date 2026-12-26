import { createDOMException, mapNativeError } from './errors';
import type { XREnvironmentBlendMode, XREye, XRHandedness, XRInteractionMode, XRNativeEvent, XRNativeFrame, XRNativeGamepad, XRNativeInputSource, XRNativePose, XRNativeView, XRRuntimeInfo, XRSessionInfo, XRSessionMode, XRSwapchainInfo, XRTargetRayMode, XRVisibilityState } from './types';

export function parseJsonChecked<T = any>(json: string | null | undefined): T | null {
	if (json === null || json === undefined || json === '') {
		return null;
	}
	const parsed = typeof json === 'string' ? JSON.parse(json) : json;
	if (parsed && typeof parsed === 'object' && parsed.error && typeof parsed.error === 'object') {
		const name = typeof parsed.error.name === 'string' ? parsed.error.name : 'OperationError';
		const message = typeof parsed.error.message === 'string' ? parsed.error.message : name;
		throw createDOMException(message, name);
	}
	return parsed as T;
}

export function normalizeRuntimeInfo(raw: any): XRRuntimeInfo {
	if (!raw || typeof raw !== 'object') {
		return { backend: 'unknown', openxrAvailable: false, openxrRuntimeName: null, emulated: false };
	}
	return {
		backend: String(raw.backend ?? 'unknown'),
		openxrAvailable: Boolean(raw.openxrAvailable ?? raw.openxr_available ?? false),
		openxrRuntimeName: raw.openxrRuntimeName ?? raw.openxr_runtime_name ?? null,
		emulated: Boolean(raw.emulated ?? false),
	};
}

export function normalizeSessionInfo(raw: any): XRSessionInfo {
	if (!raw || typeof raw !== 'object') {
		throw createDOMException('Native backend returned invalid session info', 'OperationError');
	}
	if (raw.error) {
		throw mapNativeError(raw, 'NotSupportedError');
	}
	return {
		sessionId: Number(raw.sessionId ?? raw.session_id),
		mode: (raw.mode ?? 'inline') as XRSessionMode,
		environmentBlendMode: (raw.environmentBlendMode ?? raw.environment_blend_mode ?? 'opaque') as XREnvironmentBlendMode,
		interactionMode: (raw.interactionMode ?? raw.interaction_mode ?? 'screen-space') as XRInteractionMode,
		visibilityState: (raw.visibilityState ?? raw.visibility_state ?? 'visible') as XRVisibilityState,
		enabledFeatures: Array.isArray(raw.enabledFeatures ?? raw.enabled_features) ? (raw.enabledFeatures ?? raw.enabled_features).map(String) : ['viewer'],
		recommendedWidth: Number(raw.recommendedWidth ?? raw.recommended_width ?? 1280),
		recommendedHeight: Number(raw.recommendedHeight ?? raw.recommended_height ?? 720),
		frameRate: raw.frameRate ?? raw.frame_rate ?? null,
		supportedFrameRates: Array.isArray(raw.supportedFrameRates ?? raw.supported_frame_rates) ? (raw.supportedFrameRates ?? raw.supported_frame_rates).map(Number) : null,
	};
}

export function normalizeSwapchainInfo(raw: any): XRSwapchainInfo {
	if (!raw || typeof raw !== 'object') {
		throw createDOMException('Native backend returned invalid swapchain info', 'OperationError');
	}
	if (raw.error) {
		throw mapNativeError(raw, 'OperationError');
	}
	return {
		swapchainId: Number(raw.swapchainId ?? raw.swapchain_id ?? 0),
		width: Number(raw.width ?? 1280),
		height: Number(raw.height ?? 720),
		sampleCount: Number(raw.sampleCount ?? raw.sample_count ?? 1),
		colorTexture: Number(raw.colorTexture ?? raw.color_texture ?? 0),
		depthTexture: Number(raw.depthTexture ?? raw.depth_texture ?? 0),
		nativeHandle: Number(raw.nativeHandle ?? raw.native_handle ?? 0),
	};
}

function toVec3(v: any): [number, number, number] {
	return [Number(v?.[0] ?? 0), Number(v?.[1] ?? 0), Number(v?.[2] ?? 0)];
}

function toQuat(v: any): [number, number, number, number] {
	return [Number(v?.[0] ?? 0), Number(v?.[1] ?? 0), Number(v?.[2] ?? 0), Number(v?.[3] ?? 1)];
}

function normalizePose(raw: any): XRNativePose | null {
	if (!raw || typeof raw !== 'object') return null;
	const lin = raw.linearVelocity ?? raw.linear_velocity ?? null;
	const ang = raw.angularVelocity ?? raw.angular_velocity ?? null;
	return {
		position: toVec3(raw.position),
		orientation: toQuat(raw.orientation),
		emulatedPosition: Boolean(raw.emulatedPosition ?? raw.emulated_position ?? false),
		linearVelocity: lin ? toVec3(lin) : null,
		angularVelocity: ang ? toVec3(ang) : null,
	};
}

function normalizeView(raw: any): XRNativeView {
	const vp = raw.viewport ?? {};
	const mat = raw.projectionMatrix ?? raw.projection_matrix ?? [];
	return {
		eye: (raw.eye ?? 'none') as XREye,
		position: toVec3(raw.position),
		orientation: toQuat(raw.orientation),
		projectionMatrix: Array.from(mat, Number),
		viewport: {
			x: Number(vp.x ?? 0),
			y: Number(vp.y ?? 0),
			width: Number(vp.width ?? 1280),
			height: Number(vp.height ?? 720),
		},
		recommendedViewportScale: raw.recommendedViewportScale ?? raw.recommended_viewport_scale ?? null,
	};
}

function normalizeGamepad(raw: any): XRNativeGamepad | null {
	if (!raw || typeof raw !== 'object') return null;
	return {
		connected: Boolean(raw.connected ?? true),
		buttons: Array.isArray(raw.buttons)
			? raw.buttons.map((b: any) => ({
					pressed: Boolean(b?.pressed ?? false),
					touched: Boolean(b?.touched ?? false),
					value: Number(b?.value ?? 0),
				}))
			: [],
		axes: Array.isArray(raw.axes) ? raw.axes.map(Number) : [],
	};
}

function normalizeInputSource(raw: any): XRNativeInputSource {
	return {
		id: Number(raw.id ?? 0),
		handedness: (raw.handedness ?? 'none') as XRHandedness,
		targetRayMode: (raw.targetRayMode ?? raw.target_ray_mode ?? 'tracked-pointer') as XRTargetRayMode,
		profiles: Array.isArray(raw.profiles) ? raw.profiles.map(String) : [],
		targetRayPose: normalizePose(raw.targetRayPose ?? raw.target_ray_pose),
		gripPose: normalizePose(raw.gripPose ?? raw.grip_pose),
		gamepad: normalizeGamepad(raw.gamepad),
	};
}

export function normalizeFrame(raw: any): XRNativeFrame | null {
	if (!raw || typeof raw !== 'object') return null;
	const viewsRaw = Array.isArray(raw.views) ? raw.views : [];
	const inputsRaw = Array.isArray(raw.inputSources ?? raw.input_sources) ? (raw.inputSources ?? raw.input_sources) : [];
	return {
		predictedDisplayTime: Number(raw.predictedDisplayTime ?? raw.predicted_display_time ?? 0),
		shouldRender: Boolean(raw.shouldRender ?? raw.should_render ?? true),
		visibilityState: (raw.visibilityState ?? raw.visibility_state ?? 'visible') as XRVisibilityState,
		viewerPose: normalizePose(raw.viewerPose ?? raw.viewer_pose),
		floorOffsetY: Number(raw.floorOffsetY ?? raw.floor_offset_y ?? 1.6),
		views: viewsRaw.map(normalizeView),
		inputSources: inputsRaw.map(normalizeInputSource),
		swapchainImageIndex: raw.swapchainImageIndex ?? raw.swapchain_image_index ?? null,
		colorTexture: Number(raw.colorTexture ?? raw.color_texture ?? 0),
		colorTextureNativeHandle: Number(raw.colorTextureNativeHandle ?? raw.color_texture_native_handle ?? 0),
	};
}

export function normalizeEvents(raw: any): XRNativeEvent[] {
	if (!Array.isArray(raw)) return [];
	return raw.map((ev: any) => ({
		kind: ev.kind,
		visibilityState: ev.visibilityState ?? ev.visibility_state ?? null,
		referenceSpaceType: ev.referenceSpaceType ?? ev.reference_space_type ?? null,
		frameRate: ev.frameRate ?? ev.frame_rate ?? null,
		inputSourceId: ev.inputSourceId ?? ev.input_source_id ?? null,
		added: Array.isArray(ev.added) ? ev.added.map(Number) : null,
		removed: Array.isArray(ev.removed) ? ev.removed.map(Number) : null,
	}));
}

export function normalizeNumberArray(raw: any): number[] | null {
	if (raw === null || raw === undefined) return null;
	if (typeof raw === 'string') {
		const parsed = parseJsonChecked(raw);
		return normalizeNumberArray(parsed);
	}
	if (typeof raw.length === 'number') {
		const out: number[] = [];
		for (let i = 0; i < raw.length; i++) {
			out.push(Number(raw[i]));
		}
		return out;
	}
	return null;
}
