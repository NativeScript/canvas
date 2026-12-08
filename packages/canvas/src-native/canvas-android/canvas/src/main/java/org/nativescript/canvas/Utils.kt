package org.nativescript.canvas

import android.graphics.Bitmap
import android.graphics.SurfaceTexture
import android.opengl.EGL14
import android.opengl.EGLContext
import android.opengl.GLES20
import android.os.Build
import android.os.Environment
import java.io.File
import java.nio.ByteBuffer


object Utils {
    private const val TAG = "Utils"

    @JvmStatic
    private external fun nativeHardwareBufferPointer(buffer: android.hardware.HardwareBuffer?): Long

    /**
     * The native `AHardwareBuffer *` behind a [android.hardware.HardwareBuffer], or 0.
     * Only valid while [buffer] is alive and un-closed.
     */
    @JvmStatic
    fun hardwareBufferPointer(buffer: android.hardware.HardwareBuffer?): Long {
        if (buffer == null || Build.VERSION.SDK_INT < Build.VERSION_CODES.O) {
            return 0
        }
        return try {
            nativeHardwareBufferPointer(buffer)
        } catch (e: Throwable) {
            0
        }
    }

    @JvmStatic
    private external fun nativeGetBytesFromBitmap(bitmap: Bitmap?): ByteArray

    @JvmStatic
    private external fun nativeGetByteBufferFromBitmap(bitmap: Bitmap?): ByteBuffer

    @JvmStatic
    private external fun nativeMakeStateContextCurrent(state: Long): Boolean

    @JvmStatic
    private external fun nativeRunWithWebGL(state: Long, block: Runnable)

    /**
     * Runs [block] with the WebGL context [state] current, on the thread that owns it, and returns
     * its result: a threaded context can only be current on the WebGL thread, so GLES and
     * SurfaceTexture calls against it have to run there.
     */
    private fun <T> withWebGL(state: Long, block: () -> T): T {
        var result: Any? = null
        nativeRunWithWebGL(state) { result = block() }
        @Suppress("UNCHECKED_CAST")
        return result as T
    }

    @JvmStatic
    private external fun nativeMake2DContextCurrent(context: Long): Boolean

    @JvmStatic
    private external fun nativeContext2DDrawOESTexture(
        context: Long,
        textureId: Int,
        videoWidth: Int,
        videoHeight: Int,
        sx: Float,
        sy: Float,
        sw: Float,
        sh: Float,
        dx: Float,
        dy: Float,
        dw: Float,
        dh: Float,
    ): Boolean

    @JvmStatic
    private external fun nativeContext2DDrawHardwareBuffer(
        context: Long,
        buffer: android.hardware.HardwareBuffer,
        owner: Any?,
        width: Int,
        height: Int,
        sx: Float,
        sy: Float,
        sw: Float,
        sh: Float,
        dx: Float,
        dy: Float,
        dw: Float,
        dh: Float,
    ): Boolean

    private var rating = -1
    val isEmulator: Boolean
        get() {
            var newRating = 0
            if (rating < 0) {
                if (Build.PRODUCT.contains("sdk") ||
                    Build.PRODUCT.contains("Andy") ||
                    Build.PRODUCT.contains("ttVM_Hdragon") ||
                    Build.PRODUCT.contains("google_sdk") ||
                    Build.PRODUCT.contains("Droid4X") ||
                    Build.PRODUCT.contains("nox") ||
                    Build.PRODUCT.contains("sdk_x86") ||
                    Build.PRODUCT.contains("sdk_gphone_x86_arm") ||
                    Build.PRODUCT.contains("sdk_google") ||
                    Build.PRODUCT.contains("vbox86p")
                ) {
                    newRating++
                }
                if (Build.MANUFACTURER == "unknown" || Build.MANUFACTURER == "Genymotion" ||
                    Build.MANUFACTURER.contains("Andy") ||
                    Build.MANUFACTURER.contains("MIT") ||
                    Build.MANUFACTURER.contains("nox") ||
                    Build.MANUFACTURER.contains("TiantianVM") ||
                    Build.MANUFACTURER.contains("vmos")
                ) {
                    newRating++
                }
                if (Build.BRAND == "generic" || Build.BRAND == "generic_x86" || Build.BRAND == "generic_x86_arm" || Build.BRAND == "TTVM" ||
                    Build.BRAND.contains("Andy")
                ) {
                    newRating++
                }
                if (Build.DEVICE.contains("generic") ||
                    Build.DEVICE.contains("generic_x86") || Build.DEVICE == "generic_x86_arm" ||
                    Build.DEVICE.contains("Andy") ||
                    Build.DEVICE.contains("ttVM_Hdragon") ||
                    Build.DEVICE.contains("Droid4X") ||
                    Build.DEVICE.contains("nox") ||
                    Build.DEVICE.contains("generic_x86_64") ||
                    Build.DEVICE.contains("sdk_gphone_x86_arm") ||
                    Build.DEVICE.contains("vbox86p")
                ) {
                    newRating++
                }
                if (Build.MODEL == "sdk" || Build.MODEL == "google_sdk" || Build.MODEL == "sdk_gphone_x86_arm" ||
                    Build.MODEL.contains("Droid4X") ||
                    Build.MODEL.contains("TiantianVM") ||
                    Build.MODEL.contains("Andy") || Build.MODEL == "Android SDK built for x86_64" || Build.MODEL == "Android SDK built for x86" || Build.MODEL == "vmos"
                ) {
                    newRating++
                }
                if (Build.HARDWARE == "goldfish" || Build.HARDWARE == "vbox86" ||
                    Build.HARDWARE.contains("nox") ||
                    Build.HARDWARE.contains("ttVM_x86")
                ) {
                    newRating++
                }
                if (Build.FINGERPRINT.contains("generic/sdk/generic") ||
                    Build.FINGERPRINT.contains("generic_x86/sdk_x86/generic_x86") ||
                    Build.FINGERPRINT.contains("sdk_gphone_x86_arm") ||
                    Build.FINGERPRINT.contains("Andy") ||
                    Build.FINGERPRINT.contains("ttVM_Hdragon") ||
                    Build.FINGERPRINT.contains("generic_x86_64") ||
                    Build.FINGERPRINT.contains("generic/google_sdk/generic") ||
                    Build.FINGERPRINT.contains("vbox86p") ||
                    Build.FINGERPRINT.contains("generic/vbox86p/vbox86p") ||
                    Build.FINGERPRINT.contains("test-keys")
                ) {
                    newRating++
                }
                try {
                    val opengl = GLES20.glGetString(GLES20.GL_RENDERER)
                    if (opengl != null) {
                        if (opengl.contains("Bluestacks") ||
                            opengl.contains("Translator")
                        ) newRating += 10
                    }
                } catch (e: Exception) {
                    e.printStackTrace()
                }
                try {
                    val sharedFolder = File(
                        Environment
                            .getExternalStorageDirectory().toString()
                                + File.separatorChar
                                + "windows"
                                + File.separatorChar
                                + "BstSharedFolder"
                    )
                    if (sharedFolder.exists()) {
                        newRating += 10
                    }
                } catch (e: Exception) {
                    e.printStackTrace()
                }
                rating = newRating
            }
            return rating > 3
        }

    fun getBytesFromBitmap(bitmap: Bitmap?): ByteArray {
        return nativeGetBytesFromBitmap(bitmap)
    }

    fun getByteBufferFromBitmap(bitmap: Bitmap?): ByteBuffer {
        return nativeGetByteBufferFromBitmap(bitmap)
    }


    @JvmStatic
    fun createSurfaceTexture(state: Long): Array<Any> = withWebGL(state) {
        val render = TextureRender()
        render.surfaceCreated()
        arrayOf(SurfaceTexture(render.textureId), render)
    }


    /** The last element is the EGL context the texture lives in; compare with [current2DContextEGL]. */
    @JvmStatic
    fun create2DContextSurfaceTexture(context: Long): Array<Any>? {
        if (!nativeMake2DContextCurrent(context)) return null
        val render = TextureRender()
        render.surfaceCreated()
        return arrayOf(
            SurfaceTexture(render.textureId),
            render.textureId,
            render,
            EGL14.eglGetCurrentContext()
        )
    }

    /** A 2D canvas moves to a new EGL context when its view surface arrives. */
    @JvmStatic
    fun current2DContextEGL(context: Long): EGLContext? {
        if (!nativeMake2DContextCurrent(context)) return null
        return EGL14.eglGetCurrentContext()
    }


    @JvmStatic
    fun drawVideoFrameGL(
        context: Long,
        textureId: Int,
        surfaceTexture: SurfaceTexture,
        videoWidth: Int,
        videoHeight: Int,
        sx: Float,
        sy: Float,
        sw: Float,
        sh: Float,
        dx: Float,
        dy: Float,
        dw: Float,
        dh: Float,
    ): Boolean {
        if (!nativeMake2DContextCurrent(context)) return false
        surfaceTexture.updateTexImage()
        return nativeContext2DDrawOESTexture(
            context, textureId,
            videoWidth, videoHeight,
            sx, sy, sw, sh,
            dx, dy, dw, dh,
        )
    }


    /** On true the native side owns `owner` and closes it once the GPU is done with the frame. */
    @JvmStatic
    fun drawVideoFrameHardwareBuffer(
        context: Long,
        buffer: android.hardware.HardwareBuffer,
        owner: Any?,
        width: Int,
        height: Int,
        sx: Float,
        sy: Float,
        sw: Float,
        sh: Float,
        dx: Float,
        dy: Float,
        dw: Float,
        dh: Float,
    ): Boolean {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.O) return false
        return nativeContext2DDrawHardwareBuffer(
            context, buffer, owner, width, height,
            sx, sy, sw, sh, dx, dy, dw, dh,
        )
    }

    @JvmStatic
    fun createRenderAndAttachToGLContext(
        state: Long,
        texture: SurfaceTexture,
    ): TextureRender = withWebGL(state) {
        val render = TextureRender()
        render.surfaceCreated()
        texture.attachToGLContext(render.textureId)
        render
    }


    @JvmStatic
    fun attachToGLContext(
        state: Long,
        texture: SurfaceTexture,
        render: TextureRender
    ) = withWebGL(state) {
        texture.attachToGLContext(render.textureId)
    }

    @JvmStatic
    fun detachFromGLContext(state: Long, texture: SurfaceTexture) = withWebGL(state) {
        texture.detachFromGLContext()
    }

    @JvmStatic
    fun updateTexImage(
        state: Long,
        flipY: Boolean,
        texture: SurfaceTexture,
        render: TextureRender,
        width: Int,
        height: Int,
        internalFormat: Int,
        format: Int
    ) = withWebGL(state) {
        render.drawFrame(texture, width, height, internalFormat, format, flipY)

        if (render.width != width || render.height != width) {
            render.width = width
            render.height = height
        }
    }

    @JvmStatic
    fun updateTexImageFor3D(
        state: Long,
        flipY: Boolean,
        texture: SurfaceTexture,
        render: TextureRender,
        videoWidth: Int,
        videoHeight: Int,
        target: Int,
        level: Int,
        internalformat: Int,
        width: Int,
        height: Int,
        depth: Int,
        border: Int,
        zoffset: Int,
    ) = withWebGL(state) {
        render.drawFrameTexImage3D(
            texture, target, level, internalformat,
            width, height, depth, border, zoffset, flipY
        )
    }

    @JvmStatic
    fun updateTexSubImageFor3D(
        state: Long,
        flipY: Boolean,
        texture: SurfaceTexture,
        render: TextureRender,
        target: Int,
        level: Int,
        xoffset: Int,
        yoffset: Int,
        zoffset: Int,
        width: Int,
        height: Int,
    ) = withWebGL(state) {
        render.drawFrameTexSubImage3D(
            texture, target, level, xoffset, yoffset, zoffset, width, height, flipY
        )
    }

}
