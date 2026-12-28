package org.nativescript.canvas

import android.content.Context
import android.graphics.Bitmap
import android.graphics.Color
import android.graphics.Matrix
import android.os.Build
import android.os.Handler
import android.os.Looper
import android.util.AttributeSet
import android.view.MotionEvent
import android.view.Surface
import android.view.View
import android.widget.FrameLayout
import androidx.core.graphics.createBitmap
import androidx.core.text.TextUtilsCompat
import androidx.core.view.ViewCompat
import androidx.core.view.drawToBitmap
import dalvik.annotation.optimization.CriticalNative
import dalvik.annotation.optimization.FastNative
import org.json.JSONObject
import java.io.ByteArrayOutputStream
import java.nio.ByteBuffer
import java.nio.FloatBuffer
import java.util.Locale
import java.util.concurrent.ConcurrentHashMap
import kotlin.math.min


/**
 * Created by triniwiz on 3/29/20
 */
class NSCCanvas : FrameLayout {

	enum class Engine(val value: Int) {
		None(0), CPU(1), GL(2), GPU(3)
	}

	var fit = CanvasFit.FitX
		set(value) {
			if (field == value) return
			field = value
			scaleSurface()
			invalidate()
		}


	override fun onSizeChanged(w: Int, h: Int, oldw: Int, oldh: Int) {
		super.onSizeChanged(w, h, oldw, oldh)
		resize()
	}

	/** The CSS `auto` axis, sized from the other by the bitmap's aspect ratio: 1 height, 2 width. */
	var aspectAxis = 0
		set(value) {
			if (field == value) return
			field = value
			requestLayout()
		}

	override fun onMeasure(widthMeasureSpec: Int, heightMeasureSpec: Int) {
		super.onMeasure(widthMeasureSpec, heightMeasureSpec)
		if (surfaceWidth <= 0 || surfaceHeight <= 0) {
			return
		}
		if (aspectAxis == 1 && measuredWidth > 0 && MeasureSpec.getMode(heightMeasureSpec) != MeasureSpec.EXACTLY) {
			val height = Math.round(measuredWidth.toFloat() * surfaceHeight / surfaceWidth)
			setMeasuredDimension(measuredWidth, resolveSize(height, heightMeasureSpec))
		} else if (aspectAxis == 2 && measuredHeight > 0 && MeasureSpec.getMode(widthMeasureSpec) != MeasureSpec.EXACTLY) {
			val width = Math.round(measuredHeight.toFloat() * surfaceWidth / surfaceHeight)
			setMeasuredDimension(resolveSize(width, widthMeasureSpec), measuredHeight)
		}
	}

	var engine = Engine.None
		private set
	private var batchingSizeChange = false

	var surfaceWidth: Int = 300
		set(value) {
			if (field == value) return
			field = value
			if (!batchingSizeChange) {
				layoutSurface(surfaceWidth, surfaceHeight, this)
				if (aspectAxis != 0) requestLayout()
			}
		}

	var surfaceHeight: Int = 150
		set(value) {
			if (field == value) return
			field = value
			if (!batchingSizeChange) {
				layoutSurface(surfaceWidth, surfaceHeight, this)
				if (aspectAxis != 0) requestLayout()
			}
		}

	fun setSurfaceSize(width: Int, height: Int) {
		if (width == surfaceWidth && height == surfaceHeight) {
			return
		}
		batchingSizeChange = true
		surfaceWidth = width
		surfaceHeight = height
		batchingSizeChange = false
		layoutSurface(width, height, this)
		if (aspectAxis != 0) requestLayout()
		resize()
	}


	var nativeContext: Long = 0
		private set

	val nativeContextString: String
		get() {
			return nativeContext.toString()
		}

	val surface: Surface?
		get() {
			return when (surfaceType) {
				SurfaceType.Texture -> _textureView?.surface
				SurfaceType.Surface -> {
					val view = _surfaceView ?: return null
					if (!view.isCreated && !view.isCreatedWithZeroSized) {
						return null
					}
					return view.holder.surface
				}
			}
		}

	enum class SurfaceType {
		Texture, Surface
	}

	private val handler = NSCTouchHandler(this)

	interface TouchEvents {
		fun onEvent(event: String, motionEvent: MotionEvent)
	}

	var ignoreTouchEvents = false

	override fun onTouchEvent(event: MotionEvent): Boolean {
		if (ignoreTouchEvents) {
			return false
		}
		handler.handle(event)
		return true
	}

	var handlesWheel = false

	override fun onHoverEvent(event: MotionEvent): Boolean {
		return (!ignoreTouchEvents && handler.handleHover(event)) || super.onHoverEvent(event)
	}

	override fun onGenericMotionEvent(event: MotionEvent): Boolean {
		return (!ignoreTouchEvents && handler.handleGeneric(event)) || super.onGenericMotionEvent(event)
	}

	private val keyListener = ViewCompat.OnUnhandledKeyEventListenerCompat { _, event -> NSCKeyboard.dispatch(event) }

	var touchEventListener: TouchEvents? = null

	var boundsBuffer: FloatBuffer? = null

	private var surfaceType = SurfaceType.Texture
	private var viewAttrs: AttributeSet? = null

	private var _textureView: GLView? = null
	private var _surfaceView: GLViewSV? = null
	private var _cpuView: CPUView? = null

	val textureView: GLView
		get() = _textureView ?: GLView(context, viewAttrs).also {
			it.canvas = this
			it.isOpaque = !isAlpha
			_textureView = it
		}

	val surfaceView: GLViewSV
		get() = _surfaceView ?: GLViewSV(context, viewAttrs).also {
			it.canvas = this
			it.setZOrderOnTop(surfaceZOrderOnTop)
			_surfaceView = it
		}

	val cpuView: CPUView
		get() = _cpuView ?: CPUView(context, viewAttrs).also {
			it.canvas = this
			_cpuView = it
		}

	var surfaceZOrderOnTop: Boolean = false
		set(value) {
			field = value
			_surfaceView?.setZOrderOnTop(value)
		}

	private var isAlpha = true

	constructor(context: Context) : super(context, null) {
		init(context, null, surfaceType)
	}

	constructor(context: Context, type: SurfaceType) : super(context, null) {
		init(context, null, type)
	}

	constructor(context: Context, attrs: AttributeSet?) : super(context, attrs) {
		init(context, attrs, surfaceType)
	}

	private fun init(context: Context, attrs: AttributeSet?, type: SurfaceType) {
		clipChildren = false
		viewAttrs = attrs
		surfaceType = type
		setBackgroundColor(Color.TRANSPARENT)
	}

	private fun mountSurfaceView() {
		val view: View = if (engine == Engine.CPU) {
			if (_cpuView?.parent != null) return
			val view = cpuView
			view.bitmap = createBitmap(surfaceWidth.coerceAtLeast(1), surfaceHeight.coerceAtLeast(1))
			nativeContext2DSetRenderFunc(nativeContext, view)
			view
		} else {
			when (surfaceType) {
				SurfaceType.Texture -> textureView
				SurfaceType.Surface -> surfaceView
			}
		}
		if (view.parent != null) {
			return
		}
		addView(view, surfaceWidth.coerceAtLeast(1), surfaceHeight.coerceAtLeast(1))
		scaleSurface()
		if (engine == Engine.CPU) {
			_cpuView?.render()
		}
	}

	val drawingBufferWidth: Int
		get() {
			return surfaceWidth
		}

	val drawingBufferHeight: Int
		get() {
			return surfaceHeight
		}

	internal fun surfaceDestroyed() {
		listener?.surfaceDestroyed()
		if (offscreenSurface != 0L) {
			nativeOffscreenSurfaceWindowDestroyed(offscreenSurface)
		}
		// CPU contexts draw into their own view.
		if (engine != Engine.CPU) {
			detachSurface(nativeContext, engine, is2D)
		}
		isSurfaceDestroyed = true
	}

	private fun detachSurface(ctx: Long, engine: Engine, is2D: Boolean) {
		if (ctx == 0L) {
			return
		}
		when (engine) {
			Engine.GL -> {
				if (is2D) {
					nativeDetach2DSurface(ctx)
				} else {
					nativeUpdateWebGLNoSurface(surfaceWidth, surfaceHeight, ctx)
				}
			}

			Engine.GPU -> {
				if (is2D) {
					nativeDetach2DSurface(ctx)
				} else {
					nativeDetachWebGPUSurface(ctx)
				}
			}

			Engine.CPU -> nativeContext2DClearRenderFunc(ctx)
			Engine.None -> {}
		}
	}

	// GL/EGL and Skia-GPU teardown is thread-affine: the native context is
	// created and rendered on the thread that owns it (the main/UI thread that
	// drives WebGL/canvas). Whatever thread calls this, hand the release back to
	// the owning (main) thread — releasing off-thread tears down EGL/GL and
	// non-Send (Rc) state on the wrong thread, which double-frees shared handles
	// and SIGSEGVs inside libcanvasnative (drop glue deref'ing an already-freed
	// inner ptr). Capture the handle + mode into locals and zero the field now
	// so a concurrent/duplicate call can't double-post; the posted release frees
	// the native memory on the right thread (a leak if the looper never drains
	// is preferable to a crash).
	//
	// Exposed so JS can call this deterministically from disposeNativeView()
	// instead of relying solely on finalize(), which only runs whenever ART's
	// GC gets around to it — an arbitrary, batched, unpredictable time that can
	// be many create/destroy cycles later. Until then the view's nativeContext
	// handle stays non-zero (initContext()/getContext() see it as already
	// initialized and no-op), so a canvas whose view was torn down keeps
	// holding onto live EGL/GL state it no longer needs.
	@Synchronized
	fun releaseNativeContext() {
		val ctx = nativeContext
		val texture = _textureView?.surfaceTexture
		val offscreen = offscreenSurface
		if (offscreen != 0L) {
			offscreenSurface = 0
			mainHandler.post {
				nativeOffscreenSurfaceDetachView(offscreen)
				nativeOffscreenSurfaceRelease(offscreen)
				texture?.release()
			}
			return
		}
		if (ctx == 0L) {
			texture?.release()
			return
		}
		nativeContext = 0
		val engine = this.engine
		val is2D = this.is2D
		mainHandler.post {
			detachSurface(ctx, engine, is2D)
			when (engine) {
				Engine.None -> {}
				Engine.CPU -> {
					nativeRelease2DContext(ctx)
				}
				Engine.GL -> {
					if (is2D) {
						nativeRelease2DContext(ctx)
					} else {
						nativeReleaseWebGL(ctx)
					}
				}
				Engine.GPU -> {
					if (is2D) {
						nativeRelease2DContext(ctx)
					} else {
						nativeReleaseWebGPU(ctx)
					}
				}
			}
			texture?.release()
		}
	}

	@Throws(Throwable::class)
	protected fun finalize() {
		releaseNativeContext()
	}

	private var offscreenSurface: Long = 0

	/** A string: a tagged pointer does not fit a JS number. */
	fun transferToOffscreenSurface(): String {
		if (nativeContext != 0L || offscreenSurface != 0L) {
			return "0"
		}
		val metrics = resources.displayMetrics
		val ptr = nativeOffscreenSurfaceCreate(surfaceWidth, surfaceHeight, metrics.density, metrics.densityDpi.toFloat(), direction, 0)
		if (ptr == 0L) {
			return "0"
		}
		offscreenSurface = ptr
		nativeOffscreenSurfaceSetSink(ptr, OffscreenSink(this))
		surface?.let { nativeOffscreenSurfaceSetWindow(ptr, it) }
		return nativeOffscreenSurfaceReference(ptr).toString()
	}

	class OffscreenSink internal constructor(canvas: NSCCanvas) {
		private val canvas = java.lang.ref.WeakReference(canvas)

		fun onEvent(event: Int, a: Int, b: Int) {
			val run = Runnable {
				val view = canvas.get() ?: return@Runnable
				when (event) {
					1 -> view.setSurfaceSize(a, b)
					2 -> {
						view.isAlpha = b != 0
						view._textureView?.isOpaque = b == 0
					}
				}
			}
			if (Looper.myLooper() == Looper.getMainLooper()) {
				run.run()
			} else {
				mainHandler.post(run)
			}
		}
	}

	fun initWebGPUContext(instance: Long) {
		if (engine != Engine.None) {
			return
		}
		nativeContext = nativeInitWebGPU(instance, surface, surfaceWidth, surfaceHeight)
		if (nativeContext != 0L) {
			engine = Engine.GPU
		}

	}

	@JvmOverloads
	fun initContext(
		type: String,
		alpha: Boolean = true,
		antialias: Boolean = true,
		depth: Boolean = true,
		failIfMajorPerformanceCaveat: Boolean = false,
		powerPreference: Int = 0,
		premultipliedAlpha: Boolean = true,
		preserveDrawingBuffer: Boolean = false,
		stencil: Boolean = false,
		desynchronized: Boolean = false,
		xrCompatible: Boolean = false,
		willReadFrequently: Boolean = false,
		colorSpace: Int = 0
	) {
		initContextWithContextAttributes(
			type,
			alpha,
			antialias,
			depth,
			failIfMajorPerformanceCaveat,
			powerPreference,
			premultipliedAlpha,
			preserveDrawingBuffer,
			stencil,
			desynchronized,
			xrCompatible,
			willReadFrequently,
			colorSpace
		)
	}

	fun initContextWithJsonString(type: String, contextAttributes: String?) {
		if (nativeContext != 0L) {
			return
		}
		var alpha = true

		var antialias = true

		var depth = true

		var failIfMajorPerformanceCaveat = false

		var powerPreference = 0

		var premultipliedAlpha = true

		var preserveDrawingBuffer = false

		var stencil = false

		var desynchronized = false

		var xrCompatible = false

		var willReadFrequently = false

		var colorSpace = 0

		contextAttributes?.let {
			try {
				val attr = JSONObject(it)
				attr.keys().forEach { key ->
					val value = attr[key]
					when (key) {
						"alpha" -> {
							alpha = (value as? Boolean) ?: true
						}

						"antialias" -> {
							antialias = value as? Boolean ?: true
						}

						"depth" -> {
							depth = value as? Boolean ?: true
						}

						"failIfMajorPerformanceCaveat" -> {
							failIfMajorPerformanceCaveat = value as? Boolean ?: false
						}

						"premultipliedAlpha" -> {
							premultipliedAlpha = value as? Boolean ?: true
						}

						"preserveDrawingBuffer" -> {
							preserveDrawingBuffer = value as? Boolean ?: false
						}

						"stencil" -> {
							stencil = value as? Boolean ?: false
						}

						"xrCompatible" -> {
							xrCompatible = value as? Boolean ?: false
						}

						"desynchronized" -> {
							desynchronized = value as? Boolean ?: false
						}

						"powerPreference" -> {
							powerPreference = when (value as? String ?: "default") {
								"default" -> 0
								"high-performance" -> 1
								"low-power" -> 2
								else -> -1
							}
						}

						"willReadFrequently" -> {
							willReadFrequently = value as? Boolean ?: false
						}

						"colorSpace" -> {
							colorSpace = when (value as? String ?: "srgb") {
								"display-p3" -> 1
								else -> 0
							}
						}

						else -> {}
					}
				}
			} catch (_: Exception) {
			}
		}

		initContext(
			type,
			alpha,
			antialias,
			depth,
			failIfMajorPerformanceCaveat,
			powerPreference,
			premultipliedAlpha,
			preserveDrawingBuffer,
			stencil,
			desynchronized,
			xrCompatible,
			willReadFrequently,
			colorSpace
		)

		this.isAlpha = alpha
	}

	fun initContextWithContextAttributes(
		type: String,
		alpha: Boolean,
		antialias: Boolean,
		depth: Boolean,
		failIfMajorPerformanceCaveat: Boolean,
		powerPreference: Int,
		premultipliedAlpha: Boolean,
		preserveDrawingBuffer: Boolean,
		stencil: Boolean,
		desynchronized: Boolean,
		xrCompatible: Boolean,
		willReadFrequently: Boolean,
		colorSpace: Int
	) {
		if (nativeContext != 0L) {
			return
		}

		var version = -1
		when (type) {
			"2d" -> {
				version = 0
				is2D = true
			}

			"webgl" -> {
				version = 1
			}

			"experimental-webgl", "webgl2" -> {
				version = 2
			}
		}

		if (version == -1) {
			return
		}

		val isWideColorGamut = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
			resources.configuration.isScreenWideColorGamut
		} else {
			false
		}

		var cs = colorSpace
		if (cs != 0 && !isWideColorGamut) {
			cs = 0
		}

		val density = resources.displayMetrics.density
		if (is2D && willReadFrequently) {
			nativeContext = nativeInitContextWithCustomSurface(
				surfaceWidth,
				surfaceHeight,
				density,
				alpha,
				Color.BLACK,
				resources.displayMetrics.densityDpi.toFloat(),
				direction,
				cs
			)
			engine = Engine.CPU
			this.isAlpha = alpha
			this.willReadFrequently = true
			if (isAttachedToWindow) {
				mountSurfaceView()
			}
			return
		}

		this.isAlpha = alpha

		val surface = if (surfaceType == SurfaceType.Surface) {
			_surfaceView?.takeIf { it.isCreated }?.holder?.surface
		} else {
			_textureView?.isOpaque = !alpha
			_textureView?.surface
		}

		surface?.let {
			if (is2D) {
				if (!forceGL && Build.VERSION.SDK_INT >= Build.VERSION_CODES.N && vulkanVersion[0] > 1 && vulkanVersion[2] > 0) {
					nativeContext = nativeCreate2dContextVulkan(
						surfaceWidth,
						surfaceHeight,
						it,
						alpha,
						density,
						Color.BLACK,
						resources.displayMetrics.densityDpi.toFloat(),
						direction,
						cs
					)
					engine = Engine.GPU
				} else {
					nativeContext = create2DNative(
						surfaceWidth,
						surfaceHeight,
						it,
						alpha,
						density,
						Color.BLACK,
						resources.displayMetrics.densityDpi.toFloat(),
						direction,
						cs
					)
					engine = Engine.GL
				}

			} else {
				nativeContext = nativeInitWebGL(
					it,
					alpha,
					antialias,
					depth,
					failIfMajorPerformanceCaveat,
					powerPreference,
					premultipliedAlpha,
					preserveDrawingBuffer,
					stencil,
					desynchronized,
					xrCompatible,
					version,
					threadedWebGL
				)
				engine = Engine.GL
			}

		} ?: run {
			if (surfaceWidth == 0 || surfaceHeight == 0) {
				var width = surfaceWidth
				var height = surfaceHeight

				if (width == 0) {
					width = 1
				}

				if (height == 0) {
					height = 1
				}
				if (is2D) {

					if (!forceGL && Build.VERSION.SDK_INT >= Build.VERSION_CODES.N && vulkanVersion[0] > 1 && vulkanVersion[2] > 0) {
						nativeContext = nativeCreate2dContextVulkan(
							width,
							height,
							null,
							alpha,
							density,
							Color.BLACK,
							resources.displayMetrics.densityDpi.toFloat(),
							direction,
							colorSpace
						)
						engine = Engine.GPU
					} else {
						nativeContext = create2DNative(
							surfaceWidth,
							surfaceHeight,
							null,
							alpha,
							density,
							Color.BLACK,
							resources.displayMetrics.densityDpi.toFloat(),
							direction,
							colorSpace
						)
						engine = Engine.GL
					}
				} else {
					nativeContext = nativeInitWebGLNoSurface(
						width,
						height,
						alpha,
						antialias,
						depth,
						failIfMajorPerformanceCaveat,
						powerPreference,
						premultipliedAlpha,
						preserveDrawingBuffer,
						stencil,
						desynchronized,
						xrCompatible,
						version,
						threadedWebGL
					)
					engine = Engine.GL
				}

			} else {
				if (is2D) {
					if (!forceGL && Build.VERSION.SDK_INT >= Build.VERSION_CODES.N && vulkanVersion[0] > 1 && vulkanVersion[2] > 0) {
						nativeContext = nativeCreate2dContextVulkan(
							surfaceWidth,
							surfaceHeight,
							null,
							alpha,
							density,
							Color.BLACK,
							resources.displayMetrics.densityDpi.toFloat(),
							direction,
							cs
						)
						engine = Engine.GPU
					} else {
						nativeContext = create2DNative(
							surfaceWidth,
							surfaceHeight,
							null,
							alpha,
							density,
							Color.BLACK,
							resources.displayMetrics.densityDpi.toFloat(),
							direction,
							cs
						)
						engine = Engine.GL
					}
				} else {
					nativeContext = nativeInitWebGLNoSurface(
						surfaceWidth,
						surfaceHeight,
						alpha,
						antialias,
						depth,
						failIfMajorPerformanceCaveat,
						powerPreference,
						premultipliedAlpha,
						preserveDrawingBuffer,
						stencil,
						desynchronized,
						xrCompatible,
						version,
						threadedWebGL
					)
					engine = Engine.GL
				}
			}
		}

		this.isAlpha = alpha
	}

	/** Read when the 2D context is created. */
	var threaded2D = false

	/** Read when a WebGL context is created: it then lives on, and is drawn from, the WebGL thread. */
	var threadedWebGL = false

	private fun create2DNative(
		width: Int,
		height: Int,
		surface: Surface?,
		alpha: Boolean,
		density: Float,
		fontColor: Int,
		ppi: Float,
		direction: Int,
		colorSpace: Int
	): Long = if (threaded2D) {
		nativeCreate2DContextThreaded(width, height, surface, alpha, density, fontColor, ppi, direction, colorSpace)
	} else {
		nativeCreate2DContext(width, height, surface, alpha, density, fontColor, ppi, direction, colorSpace)
	}

	private var is2D = false
	private var willReadFrequently = false
	fun create2DContext(
		alpha: Boolean,
		antialias: Boolean,
		depth: Boolean,
		failIfMajorPerformanceCaveat: Boolean,
		powerPreference: Int,
		premultipliedAlpha: Boolean,
		preserveDrawingBuffer: Boolean,
		stencil: Boolean,
		desynchronized: Boolean,
		xrCompatible: Boolean,
		willReadFrequently: Boolean,
		colorSpace: Int
	): Long {

		if (nativeContext != 0L) {
			return nativeContext
		}

		initContext(
			"2d",
			alpha,
			antialias,
			depth,
			failIfMajorPerformanceCaveat,
			powerPreference,
			premultipliedAlpha,
			preserveDrawingBuffer,
			stencil,
			desynchronized,
			xrCompatible,
			willReadFrequently,
			colorSpace
		)

		return nativeContext
	}

	internal var isPaused = false

	internal var isAttachedToWindow = false

	internal var isSurfaceDestroyed = false

	override fun onDetachedFromWindow() {
		super.onDetachedFromWindow()
		ViewCompat.removeOnUnhandledKeyEventListener(this, keyListener)
		isPaused = true
		isAttachedToWindow = false
	}

	override fun onAttachedToWindow() {
		super.onAttachedToWindow()
		ViewCompat.addOnUnhandledKeyEventListener(this, keyListener)
		isPaused = false
		isAttachedToWindow = true
		// ViewGroup defers the new child's attach until this returns.
		mountSurfaceView()
	}

	private fun activeSurfaceView(): View? {
		if (is2D && willReadFrequently) {
			return _cpuView
		}

		return when (surfaceType) {
			SurfaceType.Texture -> _textureView
			SurfaceType.Surface -> _surfaceView
		}
	}

	private fun resetTransform(view: View?) {
		view ?: return
		view.pivotX = 0f
		view.pivotY = 0f
		view.scaleX = 1f
		view.scaleY = 1f
		view.translationX = 0f
		view.translationY = 0f
	}

	private fun resetSurfaceTransforms() {
		_cpuView?.matrix?.reset()
		resetTransform(_cpuView)
		resetTransform(_surfaceView)
		resetTransform(_textureView)
		_textureView?.setTransform(identityTextureTransform)
	}

	private fun applySurfaceTransform(
		view: View,
		scaleX: Float,
		scaleY: Float,
		dx: Float,
		dy: Float
	) {
		view.pivotX = 0f
		view.pivotY = 0f
		view.scaleX = scaleX
		view.scaleY = scaleY
		view.translationX = dx
		view.translationY = dy
	}

	private fun scaleSurface() {
		val frameWidth: Int = width
		val frameHeight: Int = height
		val contentWidth = surfaceWidth
		val contentHeight = surfaceHeight

		if (frameWidth <= 0 || frameHeight <= 0 || contentWidth <= 0 || contentHeight <= 0) {
			resetSurfaceTransforms()
			return
		}

		var scaleX = frameWidth.toFloat() / contentWidth.toFloat()
		var scaleY = frameHeight.toFloat() / contentHeight.toFloat()

		var newWidth = contentWidth.toFloat()
		var newHeight = contentHeight.toFloat()

		var dx = 0f
		var dy = 0f

		when (fit) {
			CanvasFit.None -> {
				scaleX = 1.0f
				scaleY = 1.0f
				newWidth = contentWidth.toFloat()
				newHeight = contentHeight.toFloat()
			}

			CanvasFit.Fill -> {
				newWidth = frameWidth.toFloat()
				newHeight = frameHeight.toFloat()
			}

			CanvasFit.FitX -> {
				newWidth = frameWidth.toFloat()
				newHeight = contentHeight.toFloat() * scaleX
				scaleY = scaleX
			}

			CanvasFit.FitY -> {
				newWidth = contentWidth.toFloat() * scaleY
				newHeight = frameHeight.toFloat()
				scaleX = scaleY
			}

			CanvasFit.ScaleDown -> {
				val scale = min(min(scaleX, scaleY), 1.0f)
				newWidth = contentWidth.toFloat() * scale
				newHeight = contentHeight.toFloat() * scale
				scaleX = scale
				scaleY = scale
			}
		}

		if (fit != CanvasFit.None) {
			dx = (frameWidth - newWidth) / 2f
			dy = (frameHeight - newHeight) / 2f
		}

		resetSurfaceTransforms()
		applySurfaceTransform(activeSurfaceView() ?: return, scaleX, scaleY, dx, dy)
	}

	internal fun resize() {
		scaleSurface()
		if (offscreenSurface != 0L) {
			isSurfaceDestroyed = false
			surface?.let { nativeOffscreenSurfaceSetWindow(offscreenSurface, it) }
			listener?.surfaceResize(surfaceWidth, surfaceHeight)
			return
		}
		if (nativeContext != 0L) {
			isSurfaceDestroyed = false
			when (engine) {
				Engine.GL -> {
					surface?.let {
						if (is2D) {
							nativeUpdate2DSurface(
								it, surfaceWidth, surfaceHeight, nativeContext
							)
						} else {
							nativeUpdateWebGLSurface(it, nativeContext)
						}
					} ?: run {
						if (is2D) {
							//	GLES20.glViewport(0, 0, surfaceWidth, surfaceHeight)
							nativeUpdate2DSurfaceNoSurface(
								surfaceWidth, surfaceHeight, nativeContext
							)
						} else {
							nativeUpdateWebGLNoSurface(surfaceWidth, surfaceHeight, nativeContext)
						}
					}
				}

				Engine.GPU -> {
					surface?.let {
						if (is2D) {
							nativeUpdate2DSurface(
								it, surfaceWidth, surfaceHeight, nativeContext
							)
						} else {
							nativeResizeWebGPU(nativeContext, it, surfaceWidth, surfaceHeight)
						}
					}
				}

				Engine.CPU -> {
					nativeResizeCustomSurface(
						nativeContext,
						surfaceWidth,
						surfaceHeight,
						resources.displayMetrics.density,
						isAlpha,
						resources.displayMetrics.densityDpi,
					)
					_cpuView?.invalidate()
				}

				else -> {}
			}
		}
		listener?.surfaceResize(surfaceWidth, surfaceHeight)
	}

	fun forceResize() {
		resize()
	}

	interface Listener {
		fun contextReady()
		fun surfaceResize(width: Int, height: Int)
		fun surfaceDestroyed()
		fun surfaceCreated()
	}

	var listener: Listener? = null

	private val defaultMatrix = Matrix()
	private val invertMatrix = Matrix()
	private val invertFlipMatrix = Matrix()
	private val identityTextureTransform = Matrix()

	init {
		defaultMatrix.postScale(-1f, 1f)
		invertMatrix.postScale(1f, -1f)
		invertFlipMatrix.postScale(-1f, -1f)
	}

	fun makeContextCurrent() {
		nativeMakeWebGLCurrent(nativeContext)
	}


	@JvmOverloads
	fun snapshot(flip: Boolean = false): Bitmap {
		var bitmap: Bitmap? = null
		var needsToFlip = false
		if (is2D) {
			// The drawing buffer, not the view: a canvas outside the view tree has no size.
			bitmap = createBitmap(surfaceWidth.coerceAtLeast(1), surfaceHeight.coerceAtLeast(1))
			nativeCustomWithBitmapFlush(nativeContext, bitmap)
			return bitmap
		} else {
			if (surfaceType == SurfaceType.Surface) {
				try {
					bitmap = _surfaceView?.drawToBitmap()
				} catch (_: Exception) {
				}
			} else {
				bitmap = _textureView?.getBitmap(width, height)
			}

			if (bitmap == null) {
				needsToFlip = true
				bitmap = createBitmap(width, height)
				nativeWriteCurrentWebGLContextToBitmap(nativeContext, bitmap)
			}
		}

		if (needsToFlip) {
			bitmap = if (flip) {
				Bitmap.createBitmap(bitmap, 0, 0, width, height, invertFlipMatrix, true)
			} else {
				Bitmap.createBitmap(bitmap, 0, 0, width, height, invertMatrix, true)
			}
		} else if (flip) {
			bitmap = Bitmap.createBitmap(bitmap, 0, 0, width, height, defaultMatrix, true)
		}

		return bitmap
	}

	fun toDataURL(type: String, quality: Float): String {
		if (offscreenSurface != 0L) {
			nativeOffscreenSurfaceToDataURL(offscreenSurface, type, (quality * 100).toInt())?.let { return it }
		}
		var bitmap: Bitmap? = null
		var format = Bitmap.CompressFormat.PNG
		var retType = "image/png"
		when (type) {
			"image/jpg", "image/jpeg" -> {
				format = Bitmap.CompressFormat.JPEG
				retType = type
			}

			"image/webp" -> {
				format = Bitmap.CompressFormat.WEBP
				retType = type
			}
		}

		if (surfaceType == SurfaceType.Texture) {
			bitmap = _textureView?.bitmap
		}
		val bm = bitmap ?: createBitmap(surfaceWidth, surfaceHeight)
		val byteArrayOutputStream = ByteArrayOutputStream()
		bm.compress(format, (quality * 100).toInt(), byteArrayOutputStream)
		val byteArray = byteArrayOutputStream.toByteArray()
		val encoded: String = android.util.Base64.encodeToString(byteArray, android.util.Base64.NO_WRAP)
		return "data:${retType};base64,${encoded}"
	}

	companion object {
		// Posts finalizer-driven native teardown back onto the GL-owning (main)
		// thread — see finalize(). Never touch GL/EGL on the FinalizerDaemon thread.
		@JvmStatic
		val mainHandler = Handler(Looper.getMainLooper())

		@JvmStatic
		var forceGL = false

		@JvmStatic
		var views = ConcurrentHashMap<Any?, Any?>()

		@JvmStatic
		var store = ConcurrentHashMap<Any?, Any?>()

		@JvmStatic
		fun getBuffer(key: String): ByteBuffer? {
			return store[key] as? ByteBuffer
		}

		@JvmStatic
		fun storeBuffer(key: String, buffer: ByteBuffer) {
			store[key] = buffer
		}

		@JvmStatic
		fun storeBuffers(key: String, buffer: Array<ByteBuffer>) {
			store[key] = buffer
		}

		@JvmStatic
		fun removeBuffer(key: String) {
			store.remove(key)
		}

		@JvmStatic
		fun getBuffer(key: Int): ByteBuffer? {
			return store[key] as? ByteBuffer
		}

		@JvmStatic
		fun getBuffers(key: Int): Array<*>? {
			return store[key] as? Array<*>
		}

		@JvmStatic
		fun storeBuffer(key: Int, buffer: ByteBuffer) {
			store[key] = buffer
		}

		@JvmStatic
		fun removeBuffer(key: Int) {
			store.remove(key)
		}

		internal var isLibraryLoaded = false
		const val TAG = "CanvasView"

		internal var vulkanVersion: IntArray = intArrayOf(0, 0, 0)

		init {
			loadLib()
		}

		@JvmStatic
		fun loadLib() {
			if (!isLibraryLoaded) {
				try {
					System.loadLibrary("canvasnative")
					System.loadLibrary("canvasnativev8")
					isLibraryLoaded = true
					nativeGetVulkanVersion(vulkanVersion)
				} catch (_: Exception) {
				}
			}
		}

		@JvmStatic
		var enableDebug = false

		@JvmStatic
		fun layoutSurface(width: Float, height: Float, canvas: NSCCanvas) {
			layoutSurface(width.toInt(), height.toInt(), canvas)
		}

		@JvmStatic
		fun layoutSurface(width: Int, height: Int, canvas: NSCCanvas) {
			val view = canvas.activeSurfaceView() ?: return

			var rootParams = view.layoutParams

			if (rootParams == null) {
				rootParams = LayoutParams(0, 0)
			}

			if (width == rootParams.width && height == rootParams.height) {
				return
			}

			rootParams.width = width
			rootParams.height = height

			if (rootParams.width <= 0) {
				rootParams.width = 1
			}

			if (rootParams.height <= 0) {
				rootParams.height = 1
			}

			view.layoutParams = rootParams

			val w = MeasureSpec.makeMeasureSpec(rootParams.width, MeasureSpec.EXACTLY)
			val h = MeasureSpec.makeMeasureSpec(rootParams.height, MeasureSpec.EXACTLY)

			view.measure(w, h)
			view.layout(0, 0, rootParams.width, rootParams.height)

		}

		@JvmStatic
		fun getBoundingClientRect(canvas: NSCCanvas) {
			canvas.boundsBuffer?.let { buffer ->
				val density = canvas.context.resources.displayMetrics.density
				val densityInverse = 1.0f / density
				buffer.put(0, canvas.top * densityInverse)
				buffer.put(1, canvas.right * densityInverse)
				buffer.put(2, canvas.bottom * densityInverse)
				buffer.put(3, canvas.left * densityInverse)
				buffer.put(4, canvas.width * densityInverse)
				buffer.put(5, canvas.height * densityInverse)
				buffer.put(6, canvas.x * densityInverse)
				buffer.put(7, canvas.y * densityInverse)
			}
		}

		@JvmStatic
		fun getBoundingClientRectJSON(canvas: NSCCanvas): String {
			val density = canvas.context.resources.displayMetrics.density

			val sb = StringBuilder()
			sb.append("{")
			val densityInverse = 1.0f / density

			append("top", canvas.top * densityInverse, sb)
			append("right", canvas.right * densityInverse, sb)
			append("bottom", canvas.bottom * densityInverse, sb)
			append("left", canvas.left * densityInverse, sb)
			append("width", canvas.width * densityInverse, sb)
			append("height", canvas.height * densityInverse, sb)
			append("x", canvas.x * densityInverse, sb)
			append("y", canvas.y * densityInverse, sb, true)

			sb.append("}")

			return sb.toString()
		}

		internal fun append(key: String, value: Float, sb: StringBuilder, isLast: Boolean = false) {
			sb.append("\"${key}\": ${value}${if (isLast) "" else ","}")
		}

		@JvmStatic
		external fun nativeContext2DSetRenderFunc(context: Long, cpuView: Any)

		@JvmStatic
		external fun nativeContext2DClearRenderFunc(context: Long)

		@JvmStatic
		external fun nativeGetVulkanVersion(array: IntArray)

		@JvmStatic
		@FastNative
		external fun nativeInitWebGPU(
			instance: Long, surface: Surface?, width: Int, height: Int
		): Long

		@JvmStatic
		@FastNative
		external fun nativeResizeWebGPU(
			context: Long, surface: Surface, width: Int, height: Int
		)

		@JvmStatic
		@FastNative
		external fun nativeReleaseWebGPU(context: Long)

		@JvmStatic
		@FastNative
		external fun nativeDetachWebGPUSurface(context: Long)

		@JvmStatic
		@FastNative
		external fun nativeDetach2DSurface(context: Long)

		/** OpenXR wants the Activity. */
		@JvmStatic
		external fun nativeInitWebXR(activity: android.app.Activity)

		@JvmStatic
		external fun nativeOffscreenSurfaceCreate(width: Int, height: Int, density: Float, ppi: Float, direction: Int, colorSpace: Int): Long

		@JvmStatic
		external fun nativeOffscreenSurfaceSetWindow(surface: Long, window: Surface)

		@JvmStatic
		external fun nativeOffscreenSurfaceWindowDestroyed(surface: Long)

		@JvmStatic
		external fun nativeOffscreenSurfaceDetachView(surface: Long)

		@JvmStatic
		external fun nativeOffscreenSurfaceSetSink(surface: Long, sink: Any)

		@JvmStatic
		external fun nativeOffscreenSurfaceReference(surface: Long): Long

		@JvmStatic
		external fun nativeOffscreenSurfaceRelease(surface: Long)

		@JvmStatic
		external fun nativeOffscreenSurfaceToDataURL(surface: Long, format: String, quality: Int): String?

		// Not @FastNative: a threaded context waits for the WebGL thread to build it.
		@JvmStatic
		external fun nativeInitWebGL(
			surface: Surface?,
			alpha: Boolean,
			antialias: Boolean,
			depth: Boolean,
			failIfMajorPerformanceCaveat: Boolean,
			powerPreference: Int,
			premultipliedAlpha: Boolean,
			preserveDrawingBuffer: Boolean,
			stencil: Boolean,
			desynchronized: Boolean,
			xrCompatible: Boolean,
			version: Int,
			threaded: Boolean
		): Long

		@JvmStatic
		external fun nativeInitWebGLNoSurface(
			width: Int,
			height: Int,
			alpha: Boolean,
			antialias: Boolean,
			depth: Boolean,
			failIfMajorPerformanceCaveat: Boolean,
			powerPreference: Int,
			premultipliedAlpha: Boolean,
			preserveDrawingBuffer: Boolean,
			stencil: Boolean,
			desynchronized: Boolean,
			xrCompatible: Boolean,
			version: Int,
			threaded: Boolean
		): Long

		@JvmStatic
		@FastNative
		external fun nativeCreate2DContext(
			width: Int,
			height: Int,
			surface: Surface?,
			alpha: Boolean,
			density: Float,
			fontColor: Int,
			ppi: Float,
			direction: Int,
			colorSpace: Int
		): Long

		@JvmStatic
		@FastNative
		external fun nativeCreate2DContextThreaded(
			width: Int,
			height: Int,
			surface: Surface?,
			alpha: Boolean,
			density: Float,
			fontColor: Int,
			ppi: Float,
			direction: Int,
			colorSpace: Int
		): Long


		@JvmStatic
		@FastNative
		external fun nativeCreate2dContextVulkan(
			width: Int,
			height: Int,
			surface: Surface?,
			alpha: Boolean,
			density: Float,
			fontColor: Int,
			ppi: Float,
			direction: Int,
			colorSpace: Int
		): Long

		@JvmStatic
		@FastNative
		external fun nativeUpdateWebGLSurface(
			surface: Surface, context: Long
		)

		@JvmStatic
		@FastNative
		external fun nativeUpdate2DSurface(
			surface: Surface, width: Int, height: Int, context: Long
		)

		@JvmStatic
		@CriticalNative
		external fun nativeUpdate2DSurfaceNoSurface(
			width: Int, height: Int, context: Long
		)


		@JvmStatic
		@CriticalNative
		external fun nativeUpdateWebGLNoSurface(
			width: Int, height: Int, context: Long
		)

		@JvmStatic
		@CriticalNative
		external fun nativeReleaseWebGL(
			context: Long
		)

		@JvmStatic
		@CriticalNative
		external fun nativeRelease2DContext(
			context: Long
		)

		@JvmStatic
		@CriticalNative
		external fun nativeMakeWebGLCurrent(
			context: Long
		): Boolean

		@JvmStatic
		@FastNative
		external fun nativeWriteCurrentWebGLContextToBitmap(context: Long, bitmap: Bitmap)

		@JvmStatic
		@CriticalNative
		external fun nativeInitContextWithCustomSurface(
			width: Int,
			height: Int,
			density: Float,
			alpha: Boolean,
			fontColor: Int,
			ppi: Float,
			direction: Int,
			colorSpace: Int
		): Long


		@JvmStatic
		@CriticalNative
		external fun nativeResizeCustomSurface(
			context: Long,
			width: Int,
			height: Int,
			density: Float,
			alpha: Boolean,
			ppi: Int,
		)

		@JvmStatic
		@FastNative
		external fun nativeCustomWithBitmapFlush(context: Long, view: Bitmap)

		@JvmStatic
		@CriticalNative
		external fun nativeContext2DTest(context: Long)

		@JvmStatic
		@CriticalNative
		external fun nativeContext2DPathTest(context: Long)

		@JvmStatic
		external fun nativeContext2DConicTest(context: Long)

		@JvmStatic
		@CriticalNative
		external fun nativeContext2DRender(context: Long)

		@JvmStatic
		fun context2DTest(context: Long) {
			nativeContext2DTest(context)
		}

		@JvmStatic
		fun context2DPathTest(context: Long) {
			nativeContext2DPathTest(context)
		}

		@JvmStatic
		fun context2DRender(context: Long) {
			nativeContext2DRender(context)
		}

		@JvmStatic
		@FastNative
		external fun nativeWebGLC2DRender(context: Long, c2d: Long, internalFormat: Int, format: Int)


		@JvmStatic
		fun WebGLContextRender(gl: Long, context: Long, internalFormat: Int, format: Int) {
			nativeWebGLC2DRender(gl, context, internalFormat, format)
		}

		@JvmStatic
		val direction: Int
			get() {
				var direction = 0
				if (TextUtilsCompat.getLayoutDirectionFromLocale(Locale.getDefault()) == View.LAYOUT_DIRECTION_RTL) {
					direction = 1
				}
				return direction
			}
	}
}
