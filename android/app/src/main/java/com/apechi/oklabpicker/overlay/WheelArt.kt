package com.apechi.oklabpicker.overlay

import android.graphics.Bitmap
import android.graphics.Bitmap.Config
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import com.apechi.oklabpicker.color.maxChromaSrgb
import com.apechi.oklabpicker.color.normalizeHue
import com.apechi.oklabpicker.color.oklchToRgb
import kotlin.math.atan2
import kotlin.math.min
import kotlin.math.roundToInt
import kotlin.math.sqrt

/** Rasterizes the hue ring and the chroma/lightness square used by the Wheel tab. */
object WheelArt {

    private const val RING_SIZE = 384
    private const val SQUARE_SIZE = 160

    /** Static hue ring (hue 0 at 3 o'clock, increasing counter-clockwise). */
    val ringBitmap: ImageBitmap by lazy { renderRing() }

    private fun renderRing(): ImageBitmap {
        val size = RING_SIZE
        val pixels = IntArray(size * size)
        val cx = size * 0.5f
        val cy = size * 0.5f
        val outer = size * 0.5f
        val inner = outer * Dims.RingInnerRatio
        val edge = 0.75f

        for (y in 0 until size) {
            val dy = y + 0.5f - cy
            for (x in 0 until size) {
                val dx = x + 0.5f - cx
                val r = sqrt(dx * dx + dy * dy)
                if (r <= inner - edge || r >= outer + edge) continue

                val aOut = ((outer + edge - r) / (2f * edge)).coerceIn(0f, 1f)
                val aIn = ((r - (inner - edge)) / (2f * edge)).coerceIn(0f, 1f)
                val alpha = min(aOut, aIn)
                if (alpha <= 0f) continue

                val hue = normalizeHue(Math.toDegrees(atan2(-dy.toDouble(), dx.toDouble())).toFloat())
                val rgb = oklchToRgb(0.68f, 0.19f, hue)
                pixels[y * size + x] = ((alpha * 255f).roundToInt().coerceIn(0, 255) shl 24) or rgb
            }
        }
        return Bitmap.createBitmap(pixels, size, size, Config.ARGB_8888).asImageBitmap()
    }

    /**
     * Square for the current hue: lightness from top (1) to bottom (0), chroma from
     * left (0) to the sRGB gamut boundary on the right. Mirrors `draw_color_wheel`.
     */
    fun renderSquare(hue: Float): ImageBitmap {
        val size = SQUARE_SIZE
        val pixels = IntArray(size * size)
        val rowMax = FloatArray(size)
        for (y in 0 until size) {
            val yFraction = (y + 0.5f) / size
            val rowL = (1f - yFraction).coerceIn(0f, 1f)
            rowMax[y] = maxChromaSrgb(rowL, hue)
        }

        for (y in 0 until size) {
            val rowL = (1f - (y + 0.5f) / size).coerceIn(0f, 1f)
            val maxC = rowMax[y]
            val rowOffset = y * size
            for (x in 0 until size) {
                val xFraction = (x + 0.5f) / size
                val rgb = oklchToRgb(rowL, xFraction * maxC, hue)
                pixels[rowOffset + x] = (0xFF shl 24) or rgb
            }
        }
        return Bitmap.createBitmap(pixels, size, size, Config.ARGB_8888).asImageBitmap()
    }
}
