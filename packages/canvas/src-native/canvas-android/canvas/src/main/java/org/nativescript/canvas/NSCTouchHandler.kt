package org.nativescript.canvas

import android.os.Build
import android.view.InputDevice
import android.view.KeyEvent
import android.view.MotionEvent
import android.view.ScaleGestureDetector
import kotlin.math.atan
import kotlin.math.cos
import kotlin.math.sin
import kotlin.math.tan


class NSCTouchHandler(val canvas: NSCCanvas) {
	private var mScaleFactor = 1f
	private var previousSpanX: Float = 0F
	private var previousSpanY: Float = 0F
	private var currentEvent: MotionEvent? = null
	private var isScaling = false

	private val scaleListener: ScaleGestureDetector.SimpleOnScaleGestureListener =
		object : ScaleGestureDetector.SimpleOnScaleGestureListener() {

			override fun onScaleBegin(detector: ScaleGestureDetector): Boolean {
				previousSpanX = detector.currentSpanX
				previousSpanY = detector.currentSpanY
				isScaling = true
				return true
			}

			override fun onScale(detector: ScaleGestureDetector): Boolean {
				mScaleFactor *= detector.scaleFactor

				val scale = canvas.context.resources.displayMetrics.density

				val isInProgress = detector.isInProgress

				val deltaX = (detector.currentSpanX - previousSpanX) / scale
				val deltaY = (detector.currentSpanY - previousSpanY) / scale
				val span = (detector.currentSpan - detector.previousSpan) / scale


				val sb = StringBuilder()
				sb.append("{")
				append("event", "scale", sb)
				append("deltaX", deltaX, sb)
				append("deltaY", deltaY, sb)
				// todo
				append("deltaZ", 0, sb)
				append("deltaMode", 0, sb, true)



				sb.append(",\"pointers\": [")

				currentEvent?.let { currentEvent ->
					val pointerCount = currentEvent.pointerCount
					val last = pointerCount - 1
					for (p in 0 until pointerCount) {
						try {
							val pid: Int = currentEvent.getPointerId(p)
							sb.append("{")
							append("ptrId", pid, sb)
							append("x", currentEvent.getX(p) / scale, sb)
							append("y", currentEvent.getY(p) / scale, sb, true)

							if (p != last) {
								sb.append("},")
							} else {
								sb.append("}")
							}
						} catch (_: IllegalArgumentException) {
						}
					}
				}
				sb.append("],")


				// legacy
				//	append("wheelDelta", span, sb)
				//append("wheelDeltaX", deltaX, sb)
				append("isInProgress", isInProgress, sb, true)
				//append("wheelDeltaY", deltaY, sb, true)

				sb.append("}")

				val ev = currentEvent
				ev?.let { canvas.touchEventListener?.onEvent(sb.toString(), it) }

				return true
			}

			override fun onScaleEnd(detector: ScaleGestureDetector) {
				isScaling = false
			}
		}

	private val mScaleDetector = ScaleGestureDetector(canvas.context, scaleListener)

	fun handle(me: MotionEvent) {

		val scale = canvas.context.resources.displayMetrics.density
		if (isMouse(me)) {
			handleMouse(me, scale)
			return
		}
		currentEvent = MotionEvent.obtain(me)
		try {
			mScaleDetector.onTouchEvent(me)
			val action = me.actionMasked

			val move = action == MotionEvent.ACTION_MOVE

			if (isScaling) {
				return
			}

			val ptridx = me.actionIndex
			val x = me.getX(ptridx)
			val y = me.getY(ptridx)
			val down = (action == MotionEvent.ACTION_DOWN
				|| action == MotionEvent.ACTION_POINTER_DOWN)
			val up = (action == MotionEvent.ACTION_UP
				|| action == MotionEvent.ACTION_POINTER_UP)

			val cancel = action == MotionEvent.ACTION_CANCEL
			val ptrId: Int = try {
				me.getPointerId(ptridx)
			} catch (e: IllegalArgumentException) {
				return
			}

			if (down) {
				onPress(ptrId, x, y, me, scale)
			}

			if (move) {
				onMove(me, scale)
			}

			if (up) {
				onRelease(ptrId, x, y, me, scale)
			}

			if (cancel) {
				onCancel(ptrId, x, y, me, scale)
			}
		} finally {
			currentEvent?.recycle()
			currentEvent = null
		}

	}

	private fun isMouse(me: MotionEvent) = me.getToolType(0) == MotionEvent.TOOL_TYPE_MOUSE

	private var hovering = false
	private var mouseDown = false
	private var mouseButton = 0
	private val leave = Runnable { endHover() }
	private var hoverX = 0f
	private var hoverY = 0f
	private var hoverType = "mouse"

	/** Web bits: 1 left, 2 right, 4 middle, 8 back, 16 forward. */
	private fun buttonsOf(state: Int): Int {
		var buttons = state and (MotionEvent.BUTTON_PRIMARY or MotionEvent.BUTTON_SECONDARY or MotionEvent.BUTTON_TERTIARY or MotionEvent.BUTTON_BACK or MotionEvent.BUTTON_FORWARD)
		if (state and MotionEvent.BUTTON_STYLUS_PRIMARY != 0) buttons = buttons or 2
		return buttons
	}

	private fun buttonOf(bits: Int): Int = when {
		bits and 1 != 0 -> 0
		bits and 4 != 0 -> 1
		bits and 2 != 0 -> 2
		bits and 8 != 0 -> 3
		bits and 16 != 0 -> 4
		else -> 0
	}

	private fun send(me: MotionEvent, json: String) {
		canvas.touchEventListener?.onEvent(json, me)
	}

	private fun modifiers(me: MotionEvent, sb: StringBuilder) {
		val state = me.metaState
		if (state and KeyEvent.META_SHIFT_ON != 0) append("shiftKey", true, sb)
		if (state and KeyEvent.META_CTRL_ON != 0) append("ctrlKey", true, sb)
		if (state and KeyEvent.META_ALT_ON != 0) append("altKey", true, sb)
		if (state and KeyEvent.META_META_ON != 0) append("metaKey", true, sb)
	}

	private fun mouseJson(event: String, me: MotionEvent, scale: Float, button: Int, buttons: Int): String {
		val sb = StringBuilder("{")
		append("event", event, sb)
		if (event == "move") sb.append("\"pointers\": [{")
		append("ptrId", if (hoverType == "mouse") MOUSE_ID else me.getPointerId(0), sb)
		append("pointerType", hoverType, sb)
		append("isPrimary", true, sb)
		modifiers(me, sb)
		append("button", button, sb)
		append("buttons", buttons, sb)
		append("x", me.x / scale, sb)
		append("y", me.y / scale, sb, true)
		sb.append(if (event == "move") "}]}" else "}")
		return sb.toString()
	}

	private fun handleMouse(me: MotionEvent, scale: Float) {
		canvas.removeCallbacks(leave)
		hoverType = "mouse"
		hoverX = me.x / scale
		hoverY = me.y / scale
		val buttons = buttonsOf(me.buttonState)
		when (me.actionMasked) {
			MotionEvent.ACTION_DOWN -> {
				mouseDown = true
				hovering = true
				mouseButton = buttonOf(buttons)
				send(me, mouseJson("down", me, scale, mouseButton, if (buttons == 0) 1 else buttons))
			}
			MotionEvent.ACTION_MOVE -> send(me, mouseJson("move", me, scale, -1, if (buttons == 0) 1 else buttons))
			MotionEvent.ACTION_UP -> {
				mouseDown = false
				send(me, mouseJson("up", me, scale, mouseButton, 0))
				if (me.x < 0 || me.y < 0 || me.x >= canvas.width || me.y >= canvas.height) endHover()
			}
			MotionEvent.ACTION_CANCEL -> {
				mouseDown = false
				send(me, mouseJson("cancel", me, scale, 0, 0))
			}
		}
	}

	private fun endHover() {
		if (!hovering || mouseDown) return
		hovering = false
		val me = MotionEvent.obtain(0L, 0L, MotionEvent.ACTION_HOVER_EXIT, hoverX, hoverY, 0)
		send(me, mouseJson("leave", me, 1f, -1, 0))
		me.recycle()
	}

	fun handleHover(me: MotionEvent): Boolean {
		val tool = me.getToolType(0)
		if (tool != MotionEvent.TOOL_TYPE_MOUSE && tool != MotionEvent.TOOL_TYPE_STYLUS && tool != MotionEvent.TOOL_TYPE_ERASER) return false
		val scale = canvas.context.resources.displayMetrics.density
		canvas.removeCallbacks(leave)
		hoverType = if (tool == MotionEvent.TOOL_TYPE_MOUSE) "mouse" else "pen"
		hoverX = me.x / scale
		hoverY = me.y / scale
		when (me.actionMasked) {
			MotionEvent.ACTION_HOVER_ENTER -> {
				if (!hovering) {
					hovering = true
					send(me, mouseJson("enter", me, scale, -1, 0))
				}
			}
			MotionEvent.ACTION_HOVER_MOVE -> send(me, mouseJson("move", me, scale, -1, 0))
			// A press also ends the hover, just before its ACTION_DOWN.
			MotionEvent.ACTION_HOVER_EXIT -> canvas.postDelayed(leave, HOVER_EXIT_DELAY)
		}
		return true
	}

	fun handleGeneric(me: MotionEvent): Boolean {
		if (me.source and InputDevice.SOURCE_CLASS_POINTER == 0) return false
		val scale = canvas.context.resources.displayMetrics.density
		when (me.actionMasked) {
			MotionEvent.ACTION_SCROLL -> {
				if (!canvas.handlesWheel) return false
				val sb = StringBuilder("{")
				append("event", "wheel", sb)
				append("ptrId", MOUSE_ID, sb)
				modifiers(me, sb)
				append("deltaX", me.getAxisValue(MotionEvent.AXIS_HSCROLL) * SCROLL_PIXELS, sb)
				append("deltaY", -me.getAxisValue(MotionEvent.AXIS_VSCROLL) * SCROLL_PIXELS, sb)
				append("deltaMode", 0, sb)
				append("x", me.x / scale, sb)
				append("y", me.y / scale, sb, true)
				sb.append("}")
				send(me, sb.toString())
				return true
			}
			// Further buttons while one is held are moves, as on the web.
			MotionEvent.ACTION_BUTTON_PRESS, MotionEvent.ACTION_BUTTON_RELEASE -> {
				if (Build.VERSION.SDK_INT < Build.VERSION_CODES.M || !mouseDown || !isMouse(me)) return false
				val changed = buttonOf(buttonsOf(me.actionButton))
				val buttons = buttonsOf(me.buttonState)
				if (changed != mouseButton && buttons != 0) send(me, mouseJson("move", me, scale, changed, buttons))
				return true
			}
		}
		return false
	}

	private fun pointerDetails(me: MotionEvent, index: Int, sb: StringBuilder) {
		val tool = me.getToolType(index)
		val pen = tool == MotionEvent.TOOL_TYPE_STYLUS || tool == MotionEvent.TOOL_TYPE_ERASER
		if (!pen) return
		append("pointerType", "pen", sb)
		append("pressure", me.getPressure(index).coerceIn(0f, 1f), sb)
		val tilt = me.getAxisValue(MotionEvent.AXIS_TILT, index).toDouble()
		val orientation = me.getOrientation(index).toDouble()
		append("tiltX", Math.toDegrees(atan(sin(orientation) * tan(tilt))).toFloat(), sb)
		append("tiltY", Math.toDegrees(atan(-cos(orientation) * tan(tilt))).toFloat(), sb)
	}

	private fun onPress(
		ptrId: Int, x: Float, y: Float,
		me: MotionEvent,
		scale: Float = 1f
	) {
		val sb = StringBuilder()
		sb.append("{")

		append("event", "down", sb)
		append("ptrId", ptrId, sb)
		pointerDetails(me, me.actionIndex, sb)
		modifiers(me, sb)
		append("buttons", 1, sb)
		append("isPrimary", ptrId == 0, sb)
		append("x", x / scale, sb)
		append("y", y / scale, sb, true)

		sb.append("}")

		canvas.touchEventListener?.onEvent(sb.toString(), me)

	}

	private fun onRelease(
		ptrId: Int, x: Float, y: Float,
		me: MotionEvent,
		scale: Float = 1f
	) {
		val sb = StringBuilder()
		sb.append("{")

		append("event", "up", sb)
		append("ptrId", ptrId, sb)
		pointerDetails(me, me.actionIndex, sb)
		modifiers(me, sb)
		append("buttons", 0, sb)
		append("isPrimary", ptrId == 0, sb)
		append("x", x / scale, sb)
		append("y", y / scale, sb, true)

		sb.append("}")

		canvas.touchEventListener?.onEvent(sb.toString(), me)
	}

	private fun onCancel(
		ptrId: Int, x: Float, y: Float,
		me: MotionEvent,
		scale: Float = 1f
	) {
		val sb = StringBuilder()
		sb.append("{")

		append("event", "cancel", sb)
		append("ptrId", ptrId, sb)
		pointerDetails(me, me.actionIndex, sb)
		modifiers(me, sb)
		append("buttons", 0, sb)
		append("isPrimary", ptrId == 0, sb)
		append("x", x / scale, sb)
		append("y", y / scale, sb, true)

		sb.append("}")

		canvas.touchEventListener?.onEvent(sb.toString(), me)
	}

	private fun onMove(
		me: MotionEvent,
		scale: Float = 1f
	) {

		val sb = StringBuilder()
		sb.append("{")

		append("event", "move", sb, true)
		val pointerCount = me.pointerCount
		sb.append(",\"pointers\": [")
		val last = pointerCount - 1
		for (p in 0 until pointerCount) {
			try {
				val pid: Int = me.getPointerId(p)
				sb.append("{")
				append("ptrId", pid, sb)
				append("isPrimary", pid == 0, sb)
				append("buttons", 1, sb)
				pointerDetails(me, p, sb)
				modifiers(me, sb)
				append("x", me.getX(p) / scale, sb)
				append("y", me.getY(p) / scale, sb, true)

				if (p != last) {
					sb.append("},")
				} else {
					sb.append("}")
				}
			} catch (_: IllegalArgumentException) {
			}
		}
		sb.append("]")

		sb.append("}")

		canvas.touchEventListener?.onEvent(sb.toString(), me)
	}

	private fun append(key: String, value: String, sb: StringBuilder, isLast: Boolean = false) {
		sb.append("\"${key}\": \"${value}\"${if (isLast) "" else ","}")
	}

	private fun append(key: String, value: Int, sb: StringBuilder, isLast: Boolean = false) {
		sb.append("\"${key}\": ${value}${if (isLast) "" else ","}")
	}

	private fun append(key: String, value: Float, sb: StringBuilder, isLast: Boolean = false) {
		sb.append("\"${key}\": ${value}${if (isLast) "" else ","}")
	}

	private fun append(key: String, value: Boolean, sb: StringBuilder, isLast: Boolean = false) {
		sb.append("\"${key}\": ${value}${if (isLast) "" else ","}")
	}

	private companion object {
		// Touches are numbered from 0.
		const val MOUSE_ID = 1000
		const val HOVER_EXIT_DELAY = 40L
		// One notch, in CSS pixels.
		const val SCROLL_PIXELS = 64f
	}
}
