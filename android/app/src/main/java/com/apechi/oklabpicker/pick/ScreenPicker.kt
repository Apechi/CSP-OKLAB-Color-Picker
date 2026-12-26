package com.apechi.oklabpicker.pick

import android.app.Activity
import android.content.Context
import android.content.Intent
import android.graphics.Bitmap
import android.graphics.PixelFormat
import android.graphics.Rect
import android.hardware.display.DisplayManager
import android.hardware.display.VirtualDisplay
import android.media.Image
import android.media.ImageReader
import android.media.projection.MediaProjection
import android.media.projection.MediaProjectionManager
import android.os.Build
import android.os.Handler
import android.os.Looper
import android.util.DisplayMetrics
import android.view.Gravity
import android.view.WindowManager
import java.nio.ByteBuffer

/**
 * One-shot screen capture + fullscreen loupe picker. The captured frame stays
 * in memory only and is recycled as soon as the pick finishes.
 */
class ScreenPicker(
    private val context: Context,
    private val windowManager: WindowManager,
) {
    interface Listener {
        fun onPicked(rgb: Int)
        fun onCancelled()
        fun onError(message: String)
    }

    private val handler = Handler(Looper.getMainLooper())

    private var projection: MediaProjection? = null
    private var projectionCallback: MediaProjection.Callback? = null
    private var virtualDisplay: VirtualDisplay? = null
    private var imageReader: ImageReader? = null
    private var pickView: PickOverlayView? = null
    private var listener: Listener? = null
    private var timer: Runnable? = null
    private var awaitingImage = false

    fun startCapture(resultCode: Int, data: Intent, listener: Listener) {
        cleanup()
        this.listener = listener
        if (resultCode != Activity.RESULT_OK) {
            fail("Screen capture was not allowed.")
            return
        }

        val manager = context.getSystemService(MediaProjectionManager::class.java)
        val started = try {
            manager.getMediaProjection(resultCode, data)
        } catch (t: Throwable) {
            null
        } ?: run {
            fail("Could not start screen capture.")
            return
        }
        projection = started

        val callback = object : MediaProjection.Callback() {
            override fun onStop() {
                if (projection !== started) return
                if (pickView != null) {
                    finish(null)
                } else {
                    fail("Screen capture stopped.")
                }
            }
        }
        projectionCallback = callback
        started.registerCallback(callback, handler)

        val bounds = screenBounds()
        val width = bounds.width()
        val height = bounds.height()
        if (width <= 0 || height <= 0) {
            fail("Could not measure the screen.")
            return
        }

        val reader = try {
            ImageReader.newInstance(width, height, PixelFormat.RGBA_8888, 2)
        } catch (t: Throwable) {
            fail("Could not prepare screen capture.")
            return
        }
        imageReader = reader
        reader.setOnImageAvailableListener({ r -> onImageAvailable(r) }, handler)

        try {
            virtualDisplay = started.createVirtualDisplay(
                "oklab-picker-capture",
                width,
                height,
                context.resources.displayMetrics.densityDpi,
                DisplayManager.VIRTUAL_DISPLAY_FLAG_AUTO_MIRROR,
                reader.surface,
                null,
                handler,
            )
        } catch (t: Throwable) {
            fail("Could not capture the screen.")
            return
        }

        awaitingImage = true
        val timeout = Runnable {
            if (awaitingImage) {
                fail("Screen capture timed out.")
            }
        }
        timer = timeout
        handler.postDelayed(timeout, 3000)
    }

    fun cancel() {
        cleanup()
        val l = listener
        listener = null
        l?.onCancelled()
    }

    fun dispose() {
        cleanup()
        listener = null
    }

    private fun onImageAvailable(reader: ImageReader) {
        if (!awaitingImage) {
            try {
                reader.acquireLatestImage()?.close()
            } catch (_: Throwable) {
            }
            return
        }
        val image = try {
            reader.acquireLatestImage()
        } catch (_: Throwable) {
            null
        } ?: return

        awaitingImage = false
        timer?.let(handler::removeCallbacks)
        timer = null

        val bitmap = try {
            imageToBitmap(image)
        } catch (_: Throwable) {
            null
        } finally {
            image.close()
        }

        if (bitmap == null) {
            fail("Could not read the captured screen.")
            return
        }
        stopProjection()
        showPickerOverlay(bitmap)
    }

    private fun imageToBitmap(image: Image): Bitmap {
        val plane = image.planes[0]
        val buffer: ByteBuffer = plane.buffer
        val pixelStride = plane.pixelStride
        val rowStride = plane.rowStride
        val width = image.width
        val height = image.height

        if (pixelStride == 4 && rowStride % 4 == 0) {
            val rowPadding = rowStride - width * 4
            val paddedWidth = width + rowPadding / 4
            val neededBytes = rowStride.toLong() * height
            if (rowPadding >= 0 && neededBytes <= Int.MAX_VALUE &&
                buffer.capacity().toLong() >= neededBytes
            ) {
                try {
                    buffer.rewind()
                    val padded = Bitmap.createBitmap(paddedWidth, height, Bitmap.Config.ARGB_8888)
                    padded.copyPixelsFromBuffer(buffer)
                    if (paddedWidth == width) return padded
                    val cropped = Bitmap.createBitmap(padded, 0, 0, width, height)
                    padded.recycle()
                    return cropped
                } catch (_: Throwable) {
                    // Fall through to the manual row copy.
                }
            }
        }

        // Strided or padded buffer: build ARGB pixels manually from RGBA bytes.
        val pixels = IntArray(width * height)
        for (y in 0 until height) {
            val rowStart = y.toLong() * rowStride
            for (x in 0 until width) {
                val offset = rowStart + x.toLong() * pixelStride
                if (offset + 3 >= buffer.limit()) continue
                val o = offset.toInt()
                val r = buffer.get(o).toInt() and 0xFF
                val g = buffer.get(o + 1).toInt() and 0xFF
                val b = buffer.get(o + 2).toInt() and 0xFF
                pixels[y * width + x] = (0xFF shl 24) or (r shl 16) or (g shl 8) or b
            }
        }
        return Bitmap.createBitmap(pixels, width, height, Bitmap.Config.ARGB_8888)
    }

    private fun showPickerOverlay(bitmap: Bitmap) {
        val view = PickOverlayView(context, bitmap) { rgb ->
            if (rgb == null) {
                cancel()
            } else {
                finish(rgb)
            }
        }
        pickView = view
        val params = WindowManager.LayoutParams(
            WindowManager.LayoutParams.MATCH_PARENT,
            WindowManager.LayoutParams.MATCH_PARENT,
            WindowManager.LayoutParams.TYPE_APPLICATION_OVERLAY,
            WindowManager.LayoutParams.FLAG_LAYOUT_IN_SCREEN or
                WindowManager.LayoutParams.FLAG_LAYOUT_NO_LIMITS or
                WindowManager.LayoutParams.FLAG_HARDWARE_ACCELERATED,
            PixelFormat.TRANSLUCENT,
        ).apply {
            gravity = Gravity.TOP or Gravity.START
            if (Build.VERSION.SDK_INT >= 30) {
                // Cover the whole display so the captured frame maps 1:1 on screen.
                setFitInsetsTypes(0)
                layoutInDisplayCutoutMode =
                    WindowManager.LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_ALWAYS
            } else if (Build.VERSION.SDK_INT >= 28) {
                layoutInDisplayCutoutMode =
                    WindowManager.LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_SHORT_EDGES
            }
        }
        try {
            windowManager.addView(view, params)
            view.requestFocus()
        } catch (t: Throwable) {
            fail("Could not show the screen picker.")
        }
    }

    private fun finish(rgb: Int?) {
        cleanup()
        val l = listener
        listener = null
        if (rgb != null) {
            l?.onPicked(rgb)
        } else {
            l?.onCancelled()
        }
    }

    private fun fail(message: String) {
        cleanup()
        val l = listener
        listener = null
        l?.onError(message)
    }

    private fun cleanup() {
        awaitingImage = false
        timer?.let(handler::removeCallbacks)
        timer = null
        stopProjection()
        val view = pickView
        pickView = null
        if (view != null) {
            try {
                windowManager.removeView(view)
            } catch (_: Throwable) {
            }
        }
        // The bitmap is left to the GC: a removed overlay view can still have a
        // pending traversal that draws it once, so recycling here would crash.
    }

    private fun stopProjection() {
        val p = projection
        projection = null
        val cb = projectionCallback
        projectionCallback = null
        if (p != null && cb != null) {
            try {
                p.unregisterCallback(cb)
            } catch (_: Throwable) {
            }
        }
        val vd = virtualDisplay
        virtualDisplay = null
        try {
            vd?.release()
        } catch (_: Throwable) {
        }
        val reader = imageReader
        imageReader = null
        if (reader != null) {
            try {
                reader.setOnImageAvailableListener(null, null)
                reader.close()
            } catch (_: Throwable) {
            }
        }
        if (p != null) {
            try {
                p.stop()
            } catch (_: Throwable) {
            }
        }
    }

    private fun screenBounds(): Rect {
        return if (Build.VERSION.SDK_INT >= 30) {
            windowManager.currentWindowMetrics.bounds
        } else {
            val dm = DisplayMetrics()
            @Suppress("DEPRECATION")
            windowManager.defaultDisplay.getRealMetrics(dm)
            Rect(0, 0, dm.widthPixels, dm.heightPixels)
        }
    }
}
