package org.nativescript.canvas

import android.content.Context
import android.hardware.display.DisplayManager
import android.os.Handler
import android.os.Looper
import android.view.Choreographer
import android.view.Display

/** requestIdleCallback for the thread that creates it. */
class NSCIdleCallbacks(context: Context, private val callback: Callback) {
    interface Callback {
        fun onIdle(id: Int, remaining: Double, didTimeout: Boolean)
    }

    private val display = (context.getSystemService(Context.DISPLAY_SERVICE) as DisplayManager).getDisplay(Display.DEFAULT_DISPLAY)
    private val handler = Handler(Looper.myLooper()!!)
    private val timeouts = LinkedHashMap<Int, Runnable?>()
    private var waiting = false
    private var frameTime = 0L

    fun request(id: Int, timeout: Double) {
        val onTimeout = if (timeout > 0) Runnable { run(id, 0.0, true) } else null
        timeouts[id] = onTimeout
        onTimeout?.let { handler.postDelayed(it, timeout.toLong()) }
        waitForFrame()
    }

    fun cancel(id: Int) {
        timeouts.remove(id)?.let(handler::removeCallbacks)
    }

    private fun waitForFrame() {
        if (waiting || timeouts.isEmpty()) {
            return
        }
        waiting = true
        Choreographer.getInstance().postFrameCallback { frame ->
            frameTime = frame
            Looper.myQueue().addIdleHandler {
                onIdle()
                false
            }
        }
    }

    private fun onIdle() {
        waiting = false
        // A long frame ran past its own end: this one ends at the first vsync still to come.
        val period = (NANOS_PER_SECOND / (display?.refreshRate ?: 60f)).toLong()
        val frameEnd = frameTime + ((System.nanoTime() - frameTime) / period + 1) * period
        // What these request waits for the next frame.
        for (id in timeouts.keys.toIntArray()) {
            val remaining = (frameEnd - System.nanoTime()) / NANOS_PER_MILLI
            if (remaining < MIN_REMAINING) {
                break
            }
            run(id, remaining, false)
        }
        waitForFrame()
    }

    private fun run(id: Int, remaining: Double, didTimeout: Boolean) {
        if (timeouts.containsKey(id)) {
            cancel(id)
            callback.onIdle(id, remaining, didTimeout)
        }
    }

    private companion object {
        const val NANOS_PER_SECOND = 1e9
        const val NANOS_PER_MILLI = 1e6
        const val MIN_REMAINING = 1.0
    }
}
