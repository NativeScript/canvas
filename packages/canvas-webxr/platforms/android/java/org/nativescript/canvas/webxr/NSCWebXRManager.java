package org.nativescript.canvas.webxr;

import android.app.Activity;
import android.content.Context;
import android.hardware.Sensor;
import android.hardware.SensorEvent;
import android.hardware.SensorEventListener;
import android.hardware.SensorManager;
import android.os.SystemClock;
import android.util.Log;

import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

import java.lang.ref.WeakReference;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.HashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;

/**
 * Android native bridge for @nativescript/canvas-webxr.
 *
 * Loads libcanvaswebxr.so (OpenXR + inline + opt-in emulated Rust runtime) when present,
 * and falls back cleanly to a spec-compliant inline-only Java implementation if the native
 * library is absent. Lazily registers Android's TYPE_ROTATION_VECTOR sensor only while at
 * least one inline XR session is active.
 */
public final class NSCWebXRManager {
	private static final String TAG = "NSCWebXRManager";
	private static final int DEFAULT_INLINE_WIDTH = 1280;
	private static final int DEFAULT_INLINE_HEIGHT = 720;
	private static final double DEFAULT_DEPTH_NEAR = 0.1;
	private static final double DEFAULT_DEPTH_FAR = 1000.0;
	private static final double DEFAULT_INLINE_FOV = Math.PI / 2.0;

	private static final boolean NATIVE_LOADED;

	static {
		boolean loaded = false;
		try {
			System.loadLibrary("canvaswebxr");
			loaded = true;
		} catch (UnsatisfiedLinkError | SecurityException e) {
			Log.i(TAG, "libcanvaswebxr.so unavailable; using inline Java fallback: " + e.getMessage());
		}
		NATIVE_LOADED = loaded;
	}

	private static final class Holder {
		static final NSCWebXRManager INSTANCE = new NSCWebXRManager();
	}

	private static final class FallbackSession {
		final long sessionId;
		final String mode;
		final List<String> enabledFeatures;
		double depthNear = DEFAULT_DEPTH_NEAR;
		double depthFar = DEFAULT_DEPTH_FAR;
		double inlineVerticalFov = DEFAULT_INLINE_FOV;
		String visibilityState = "visible";
		final double[] orientation = new double[] { 0.0, 0.0, 0.0, 1.0 };
		final List<JSONObject> pendingEvents = new ArrayList<>();

		FallbackSession(long sessionId, String mode, List<String> enabledFeatures) {
			this.sessionId = sessionId;
			this.mode = mode;
			this.enabledFeatures = enabledFeatures;
		}
	}

	private final Object lock = new Object();
	private final Set<Long> activeInlineSessions = new HashSet<>();
	private final Map<Long, FallbackSession> fallbackSessions = new HashMap<>();
	private final double[] deviceOrientationQuaternion = new double[] { 0.0, 0.0, 0.0, 1.0 };

	private WeakReference<Activity> activityRef;
	private SensorManager sensorManager;
	private Sensor rotationVectorSensor;
	private boolean sensorRegistered = false;
	private boolean loaderInitialized = false;
	private boolean fallbackEmulated = false;
	private long nextFallbackSessionId = 1L;
	private long nextFallbackSwapchainId = 1L;

	private final SensorEventListener sensorListener = new SensorEventListener() {
		private final float[] quatWxyz = new float[4];

		@Override
		public void onSensorChanged(SensorEvent event) {
			if (event == null || event.sensor == null || event.sensor.getType() != Sensor.TYPE_ROTATION_VECTOR) {
				return;
			}
			SensorManager.getQuaternionFromVector(quatWxyz, event.values);
			// Android returns [w, x, y, z]; WebXR uses [x, y, z, w].
			double x = quatWxyz[1];
			double y = quatWxyz[2];
			double z = quatWxyz[3];
			double w = quatWxyz[0];
			double norm = Math.sqrt(x * x + y * y + z * z + w * w);
			if (norm > 1e-12 && Double.isFinite(norm)) {
				x /= norm;
				y /= norm;
				z /= norm;
				w /= norm;
			} else {
				x = 0.0;
				y = 0.0;
				z = 0.0;
				w = 1.0;
			}

			long[] inlineIds;
			synchronized (lock) {
				deviceOrientationQuaternion[0] = x;
				deviceOrientationQuaternion[1] = y;
				deviceOrientationQuaternion[2] = z;
				deviceOrientationQuaternion[3] = w;
				if (activeInlineSessions.isEmpty()) {
					return;
				}
				inlineIds = new long[activeInlineSessions.size()];
				int idx = 0;
				for (Long id : activeInlineSessions) {
					inlineIds[idx++] = id;
				}
				if (!NATIVE_LOADED) {
					for (long sid : inlineIds) {
						FallbackSession session = fallbackSessions.get(sid);
						if (session != null) {
							session.orientation[0] = x;
							session.orientation[1] = y;
							session.orientation[2] = z;
							session.orientation[3] = w;
						}
					}
				}
			}

			if (NATIVE_LOADED) {
				for (long sid : inlineIds) {
					nativeSetInlineOrientation(sid, x, y, z, w);
				}
			}
		}

		@Override
		public void onAccuracyChanged(Sensor sensor, int accuracy) {
			// No-op.
		}
	};

	private NSCWebXRManager() {
	}

	public static NSCWebXRManager getInstance() {
		return Holder.INSTANCE;
	}

	public boolean isNativeLoaded() {
		return NATIVE_LOADED;
	}

	public double[] getDeviceOrientationQuaternion() {
		synchronized (lock) {
			return new double[] {
				deviceOrientationQuaternion[0],
				deviceOrientationQuaternion[1],
				deviceOrientationQuaternion[2],
				deviceOrientationQuaternion[3]
			};
		}
	}

	/**
	 * Binds the current Android Activity for OpenXR Android loader initialization and
	 * lazily enables SensorManager rotation vector tracking while inline sessions are active.
	 */
	public void initActivity(Activity activity) {
		if (activity == null) {
			return;
		}
		boolean shouldInitNative = false;
		synchronized (lock) {
			Activity prev = activityRef != null ? activityRef.get() : null;
			if (prev != activity) {
				activityRef = new WeakReference<>(activity);
				shouldInitNative = NATIVE_LOADED;
			} else if (NATIVE_LOADED && !loaderInitialized) {
				shouldInitNative = true;
			}

			if (sensorManager == null) {
				Context appContext = activity.getApplicationContext();
				if (appContext != null) {
					Object svc = appContext.getSystemService(Context.SENSOR_SERVICE);
					if (svc instanceof SensorManager) {
						sensorManager = (SensorManager) svc;
						rotationVectorSensor = sensorManager.getDefaultSensor(Sensor.TYPE_ROTATION_VECTOR);
					}
				}
			}

			updateSensorRegistrationLocked();
			if (shouldInitNative) {
				loaderInitialized = true;
			}
		}

		if (shouldInitNative) {
			nativeInitAndroidLoader(activity);
		}
	}

	private void updateSensorRegistrationLocked() {
		if (sensorManager == null || rotationVectorSensor == null) {
			return;
		}
		if (!activeInlineSessions.isEmpty() && !sensorRegistered) {
			sensorRegistered = sensorManager.registerListener(
				sensorListener,
				rotationVectorSensor,
				SensorManager.SENSOR_DELAY_GAME
			);
		} else if (activeInlineSessions.isEmpty() && sensorRegistered) {
			sensorManager.unregisterListener(sensorListener);
			sensorRegistered = false;
		}
	}

	public String runtimeInfoJson() {
		if (NATIVE_LOADED) {
			return nativeRuntimeInfoJson();
		}
		try {
			JSONObject obj = new JSONObject();
			obj.put("backend", "android-java-inline");
			obj.put("openxrAvailable", false);
			obj.put("openxrRuntimeName", JSONObject.NULL);
			obj.put("emulated", fallbackEmulated);
			return obj.toString();
		} catch (JSONException e) {
			return "{\"backend\":\"android-java-inline\",\"openxrAvailable\":false,\"openxrRuntimeName\":null,\"emulated\":false}";
		}
	}

	public void setEmulated(boolean enabled) {
		if (NATIVE_LOADED) {
			nativeSetEmulated(enabled);
			return;
		}
		synchronized (lock) {
			fallbackEmulated = enabled;
		}
	}

	public boolean isSessionSupported(String mode) {
		if (mode == null) {
			return false;
		}
		if (NATIVE_LOADED) {
			return nativeIsSessionSupported(mode);
		}
		return "inline".equals(mode);
	}

	public String requestSessionJson(
		String mode,
		String requiredJson,
		String optionalJson,
		String graphicsBindingJson
	) {
		if (NATIVE_LOADED) {
			String result = nativeRequestSessionJson(
				mode != null ? mode : "",
				requiredJson != null ? requiredJson : "[]",
				optionalJson != null ? optionalJson : "[]",
				graphicsBindingJson
			);
			if ("inline".equals(mode) && result != null) {
				try {
					JSONObject obj = new JSONObject(result);
					if (!obj.has("error") && obj.has("sessionId")) {
						long sid = obj.getLong("sessionId");
						double[] q;
						synchronized (lock) {
							activeInlineSessions.add(sid);
							updateSensorRegistrationLocked();
							q = new double[] {
								deviceOrientationQuaternion[0],
								deviceOrientationQuaternion[1],
								deviceOrientationQuaternion[2],
								deviceOrientationQuaternion[3]
							};
						}
						nativeSetInlineOrientation(sid, q[0], q[1], q[2], q[3]);
					}
				} catch (JSONException ignored) {
					// Return raw native payload to caller.
				}
			}
			return result;
		}

		// Java inline-only fallback.
		if (!"inline".equals(mode)) {
			return errorJson(
				"NotSupportedError",
				"Session mode '" + mode + "' is not supported without libcanvaswebxr.so and an OpenXR runtime"
			);
		}

		Set<String> enabled = new HashSet<>();
		enabled.add("viewer");

		List<String> required = parseStringArray(requiredJson);
		for (String feature : required) {
			if ("viewer".equals(feature) || "local".equals(feature)) {
				enabled.add(feature);
			} else {
				return errorJson(
					"NotSupportedError",
					"Required feature '" + feature + "' is not supported for inline session"
				);
			}
		}

		List<String> optional = parseStringArray(optionalJson);
		for (String feature : optional) {
			if ("viewer".equals(feature) || "local".equals(feature)) {
				enabled.add(feature);
			}
		}

		List<String> enabledList = new ArrayList<>(enabled);
		long sid;
		synchronized (lock) {
			sid = nextFallbackSessionId++;
			FallbackSession session = new FallbackSession(sid, "inline", enabledList);
			System.arraycopy(deviceOrientationQuaternion, 0, session.orientation, 0, 4);
			fallbackSessions.put(sid, session);
			activeInlineSessions.add(sid);
			updateSensorRegistrationLocked();
		}

		try {
			JSONObject obj = new JSONObject();
			obj.put("sessionId", sid);
			obj.put("mode", "inline");
			obj.put("environmentBlendMode", "opaque");
			obj.put("interactionMode", "screen-space");
			obj.put("visibilityState", "visible");
			obj.put("enabledFeatures", new JSONArray(enabledList));
			obj.put("recommendedWidth", DEFAULT_INLINE_WIDTH);
			obj.put("recommendedHeight", DEFAULT_INLINE_HEIGHT);
			obj.put("frameRate", JSONObject.NULL);
			obj.put("supportedFrameRates", JSONObject.NULL);
			return obj.toString();
		} catch (JSONException e) {
			return errorJson("InvalidStateError", e.getMessage());
		}
	}

	public void endSession(long sessionId) {
		synchronized (lock) {
			activeInlineSessions.remove(sessionId);
			fallbackSessions.remove(sessionId);
			updateSensorRegistrationLocked();
		}
		if (NATIVE_LOADED) {
			nativeEndSession(sessionId);
		}
	}

	public void updateRenderState(long sessionId, double depthNear, double depthFar, double inlineVerticalFov) {
		if (NATIVE_LOADED) {
			nativeUpdateRenderState(sessionId, depthNear, depthFar, inlineVerticalFov);
			return;
		}
		synchronized (lock) {
			FallbackSession session = fallbackSessions.get(sessionId);
			if (session == null) {
				return;
			}
			if (Double.isFinite(depthNear) && depthNear > 0.0) {
				session.depthNear = depthNear;
			}
			if (depthFar > 0.0 && !Double.isNaN(depthFar)) {
				session.depthFar = depthFar;
			}
			if (Double.isFinite(inlineVerticalFov) && inlineVerticalFov > 0.0 && inlineVerticalFov < Math.PI) {
				session.inlineVerticalFov = inlineVerticalFov;
			}
		}
	}

	public double updateTargetFrameRate(long sessionId, double rate) {
		if (NATIVE_LOADED) {
			return nativeUpdateTargetFrameRate(sessionId, rate);
		}
		return Double.NaN;
	}

	public double[] getBoundsGeometry(long sessionId) {
		if (NATIVE_LOADED) {
			return nativeGetBoundsGeometry(sessionId);
		}
		return null;
	}

	public String createSwapchainJson(
		long sessionId,
		int width,
		int height,
		int sampleCount,
		boolean depth,
		boolean stencil,
		boolean alpha
	) {
		if (NATIVE_LOADED) {
			return nativeCreateSwapchainJson(sessionId, width, height, sampleCount, depth, stencil, alpha);
		}
		long swapchainId;
		synchronized (lock) {
			swapchainId = nextFallbackSwapchainId++;
		}
		try {
			JSONObject obj = new JSONObject();
			obj.put("swapchainId", swapchainId);
			obj.put("width", Math.max(1, width));
			obj.put("height", Math.max(1, height));
			obj.put("sampleCount", Math.max(1, sampleCount));
			obj.put("colorTexture", 0);
			obj.put("depthTexture", 0);
			obj.put("nativeHandle", 0);
			return obj.toString();
		} catch (JSONException e) {
			return errorJson("InvalidStateError", e.getMessage());
		}
	}

	public void destroySwapchain(long sessionId, long swapchainId) {
		if (NATIVE_LOADED) {
			nativeDestroySwapchain(sessionId, swapchainId);
		}
	}

	public String beginFrameJson(long sessionId) {
		if (NATIVE_LOADED) {
			return nativeBeginFrameJson(sessionId);
		}
		double depthNear;
		double depthFar;
		double fov;
		String visibility;
		double[] ori = new double[4];
		synchronized (lock) {
			FallbackSession session = fallbackSessions.get(sessionId);
			if (session == null) {
				return null;
			}
			depthNear = session.depthNear;
			depthFar = session.depthFar;
			fov = session.inlineVerticalFov;
			visibility = session.visibilityState;
			System.arraycopy(session.orientation, 0, ori, 0, 4);
		}

		double[] proj = buildPerspectiveMatrix(fov, (double) DEFAULT_INLINE_WIDTH / (double) DEFAULT_INLINE_HEIGHT, depthNear, depthFar);
		try {
			JSONArray posArr = toJsonDoubleArray(new double[] { 0.0, 0.0, 0.0 });
			JSONArray oriArr = toJsonDoubleArray(ori);

			JSONObject viewerPose = new JSONObject();
			viewerPose.put("position", posArr);
			viewerPose.put("orientation", oriArr);
			viewerPose.put("emulatedPosition", true);
			viewerPose.put("linearVelocity", JSONObject.NULL);
			viewerPose.put("angularVelocity", JSONObject.NULL);

			JSONObject viewport = new JSONObject();
			viewport.put("x", 0);
			viewport.put("y", 0);
			viewport.put("width", DEFAULT_INLINE_WIDTH);
			viewport.put("height", DEFAULT_INLINE_HEIGHT);

			JSONObject view = new JSONObject();
			view.put("eye", "none");
			view.put("position", toJsonDoubleArray(new double[] { 0.0, 0.0, 0.0 }));
			view.put("orientation", toJsonDoubleArray(ori));
			view.put("projectionMatrix", toJsonDoubleArray(proj));
			view.put("viewport", viewport);
			view.put("recommendedViewportScale", JSONObject.NULL);

			JSONArray views = new JSONArray();
			views.put(view);

			JSONObject frame = new JSONObject();
			frame.put("predictedDisplayTime", (double) SystemClock.elapsedRealtimeNanos() / 1_000_000.0);
			frame.put("shouldRender", true);
			frame.put("visibilityState", visibility);
			frame.put("viewerPose", viewerPose);
			frame.put("floorOffsetY", 0.0);
			frame.put("views", views);
			frame.put("inputSources", new JSONArray());
			frame.put("swapchainImageIndex", JSONObject.NULL);
			frame.put("colorTexture", 0);
			return frame.toString();
		} catch (JSONException e) {
			return null;
		}
	}

	public void endFrame(long sessionId, long swapchainId) {
		if (NATIVE_LOADED) {
			nativeEndFrame(sessionId, swapchainId);
		}
	}

	public String pollEventsJson(long sessionId) {
		if (NATIVE_LOADED) {
			return nativePollEventsJson(sessionId);
		}
		synchronized (lock) {
			FallbackSession session = fallbackSessions.get(sessionId);
			if (session == null || session.pendingEvents.isEmpty()) {
				return "[]";
			}
			JSONArray arr = new JSONArray();
			for (JSONObject ev : session.pendingEvents) {
				arr.put(ev);
			}
			session.pendingEvents.clear();
			return arr.toString();
		}
	}

	public void setInlineOrientation(long sessionId, double x, double y, double z, double w) {
		double norm = Math.sqrt(x * x + y * y + z * z + w * w);
		if (norm > 1e-12 && Double.isFinite(norm)) {
			x /= norm;
			y /= norm;
			z /= norm;
			w /= norm;
		} else {
			x = 0.0;
			y = 0.0;
			z = 0.0;
			w = 1.0;
		}
		if (NATIVE_LOADED) {
			nativeSetInlineOrientation(sessionId, x, y, z, w);
			return;
		}
		synchronized (lock) {
			FallbackSession session = fallbackSessions.get(sessionId);
			if (session != null) {
				session.orientation[0] = x;
				session.orientation[1] = y;
				session.orientation[2] = z;
				session.orientation[3] = w;
			}
		}
	}

	public void emulatedSetViewerPose(long sessionId, double[] pos, double[] ori) {
		if (NATIVE_LOADED) {
			nativeEmulatedSetViewerPose(sessionId, pos, ori);
		}
	}

	public int emulatedAddInputSource(long sessionId, String handedness, String targetRayMode, String profilesJson) {
		if (NATIVE_LOADED) {
			return nativeEmulatedAddInputSource(sessionId, handedness, targetRayMode, profilesJson);
		}
		return -1;
	}

	public void emulatedRemoveInputSource(long sessionId, int sourceId) {
		if (NATIVE_LOADED) {
			nativeEmulatedRemoveInputSource(sessionId, sourceId);
		}
	}

	public void emulatedTriggerSelect(long sessionId, int sourceId, boolean cancelled) {
		if (NATIVE_LOADED) {
			nativeEmulatedTriggerSelect(sessionId, sourceId, cancelled);
		}
	}

	public void emulatedTriggerSqueeze(long sessionId, int sourceId, boolean cancelled) {
		if (NATIVE_LOADED) {
			nativeEmulatedTriggerSqueeze(sessionId, sourceId, cancelled);
		}
	}

	public void emulatedSetVisibility(long sessionId, String state) {
		if (NATIVE_LOADED) {
			nativeEmulatedSetVisibility(sessionId, state);
			return;
		}
		if (state == null) {
			return;
		}
		synchronized (lock) {
			FallbackSession session = fallbackSessions.get(sessionId);
			if (session != null) {
				session.visibilityState = state;
				try {
					JSONObject ev = new JSONObject();
					ev.put("kind", "visibilitychange");
					ev.put("visibilityState", state);
					session.pendingEvents.add(ev);
				} catch (JSONException ignored) {
				}
			}
		}
	}

	public void emulatedTriggerReset(long sessionId) {
		if (NATIVE_LOADED) {
			nativeEmulatedTriggerReset(sessionId);
		}
	}

	private static List<String> parseStringArray(String json) {
		List<String> list = new ArrayList<>();
		if (json == null || json.isEmpty()) {
			return list;
		}
		try {
			JSONArray arr = new JSONArray(json);
			for (int i = 0; i < arr.length(); i++) {
				String s = arr.optString(i, null);
				if (s != null) {
					list.add(s);
				}
			}
		} catch (JSONException ignored) {
		}
		return list;
	}

	private static JSONArray toJsonDoubleArray(double[] values) throws JSONException {
		JSONArray arr = new JSONArray();
		for (double v : values) {
			arr.put(Double.isFinite(v) ? v : 0.0);
		}
		return arr;
	}

	private static double[] buildPerspectiveMatrix(double fovY, double aspect, double near, double far) {
		double clampedFov = (Double.isFinite(fovY) && fovY > 0.0 && fovY < Math.PI) ? fovY : DEFAULT_INLINE_FOV;
		double clampedAspect = (Double.isFinite(aspect) && aspect > 0.0) ? aspect : (16.0 / 9.0);
		double n = (Double.isFinite(near) && near > 0.0) ? near : DEFAULT_DEPTH_NEAR;
		double f = 1.0 / Math.tan(clampedFov * 0.5);
		double[] m = new double[16];
		m[0] = f / clampedAspect;
		m[5] = f;
		m[11] = -1.0;
		if (Double.isInfinite(far) || Double.isNaN(far) || far <= n) {
			m[10] = -1.0;
			m[14] = -2.0 * n;
		} else {
			double nf = 1.0 / (n - far);
			m[10] = (far + n) * nf;
			m[14] = 2.0 * far * n * nf;
		}
		return m;
	}

	private static String errorJson(String name, String message) {
		try {
			JSONObject err = new JSONObject();
			err.put("name", name != null ? name : "InvalidStateError");
			err.put("message", message != null ? message : "");
			JSONObject root = new JSONObject();
			root.put("error", err);
			return root.toString();
		} catch (JSONException e) {
			return "{\"error\":{\"name\":\"InvalidStateError\",\"message\":\"JSON serialization error\"}}";
		}
	}

	// JNI declarations matching crates/canvas-webxr-android.
	private static native void nativeInitAndroidLoader(Activity activity);
	private static native String nativeRuntimeInfoJson();
	private static native void nativeSetEmulated(boolean enabled);
	private static native boolean nativeIsSessionSupported(String mode);
	private static native String nativeRequestSessionJson(String mode, String requiredJson, String optionalJson, String graphicsBindingJson);
	private static native void nativeEndSession(long sessionId);
	private static native void nativeUpdateRenderState(long sessionId, double depthNear, double depthFar, double inlineVerticalFov);
	private static native double nativeUpdateTargetFrameRate(long sessionId, double rate);
	private static native double[] nativeGetBoundsGeometry(long sessionId);
	private static native String nativeCreateSwapchainJson(long sessionId, int width, int height, int sampleCount, boolean depth, boolean stencil, boolean alpha);
	private static native void nativeDestroySwapchain(long sessionId, long swapchainId);
	private static native String nativeBeginFrameJson(long sessionId);
	private static native void nativeEndFrame(long sessionId, long swapchainId);
	private static native String nativePollEventsJson(long sessionId);
	private static native void nativeSetInlineOrientation(long sessionId, double x, double y, double z, double w);
	private static native void nativeEmulatedSetViewerPose(long sessionId, double[] pos, double[] ori);
	private static native int nativeEmulatedAddInputSource(long sessionId, String handedness, String targetRayMode, String profilesJson);
	private static native void nativeEmulatedRemoveInputSource(long sessionId, int sourceId);
	private static native void nativeEmulatedTriggerSelect(long sessionId, int sourceId, boolean cancelled);
	private static native void nativeEmulatedTriggerSqueeze(long sessionId, int sourceId, boolean cancelled);
	private static native void nativeEmulatedSetVisibility(long sessionId, String state);
	private static native void nativeEmulatedTriggerReset(long sessionId);
}
