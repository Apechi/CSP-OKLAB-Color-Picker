package com.apechi.oklabpicker.pick

import android.content.Context
import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.Path
import android.graphics.Rect
import android.graphics.RectF
import android.graphics.Typeface
import android.view.KeyEvent
import android.view.MotionEvent
import android.view.View
import com.apechi.oklabpicker.color.rgbToHex
import kotlin.math.floor
import kotlin.math.max
import kotlin.math.min

/**
 * Fullscreen picker shown over the captured frame. Drag to aim the loupe,
 * lift the finger to pick the pixel under the crosshair. Back cancels.
 */
class PickOverlayView(
    context: Context,
    private val bitmap: Bitmap,
    private val onDone: (Int?) -> Unit,
) : View(context) {

    private val density = resources.displayMetrics.density
    private val scaledDensity = resources.displayMetrics.scaledDensity

    private val screenPaint = Paint(Paint.ANTI_ALIAS_FLAG or Paint.FILTER_BITMAP_FLAG)
    private val pixelPaint = Paint().apply {
        isAntiAlias = true
        isFilterBitmap = false
    }
    private val fillPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply { style = Paint.Style.FILL }
    private val strokePaint = Paint(Paint.ANTI_ALIAS_FLAG).apply { style = Paint.Style.STROKE }
    private val textPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        typeface = Typeface.create("sans-serif-medium", Typeface.NORMAL)
    }
    private val clipPath = Path()
    private val srcRect = Rect()
    private val dstRect = RectF()

    private var touching = false
    private var touchX = 0f
    private var touchY = 0f
    private var finished = false

    init {
        isFocusable = true
        isFocusableInTouchMode = true
    }

    private fun dp(value: Float): Float = value * density

    override fun onDraw(canvas: Canvas) {
        val w = width.toFloat()
        val h = height.toFloat()
        if (w <= 0f || h <= 0f) return

        // Frozen screenshot as the full-screen backdrop.
        canvas.drawBitmap(bitmap, null, RectF(0f, 0f, w, h), screenPaint)

        if (touching) {
            drawSampleHud(canvas, w, touchX, touchY)
            drawCrosshair(canvas, touchX, touchY)
            drawLoupe(canvas, w, h, touchX, touchY)
        } else {
            drawHint(canvas, w, h)
        }
    }

    override fun onTouchEvent(event: MotionEvent): Boolean {
        if (finished) return true
        when (event.actionMasked) {
            MotionEvent.ACTION_DOWN -> {
                touching = true
                touchX = event.x
                touchY = event.y
                invalidate()
                return true
            }
            MotionEvent.ACTION_MOVE -> {
                touchX = event.x
                touchY = event.y
                invalidate()
                return true
            }
            MotionEvent.ACTION_UP -> {
                touchX = event.x
                touchY = event.y
                touching = false
                finish(sampleAt(event.x, event.y))
                return true
            }
            MotionEvent.ACTION_CANCEL -> {
                touching = false
                finish(null)
                return true
            }
        }
        return super.onTouchEvent(event)
    }

    override fun dispatchKeyEvent(event: KeyEvent): Boolean {
        if (event.keyCode == KeyEvent.KEYCODE_BACK) {
            if (event.action == KeyEvent.ACTION_UP) {
                finish(null)
            }
            return true
        }
        return super.dispatchKeyEvent(event)
    }

    private fun finish(rgb: Int?) {
        if (finished) return
        finished = true
        onDone(rgb)
    }

    private fun sampleAt(viewX: Float, viewY: Float): Int {
        val bx = floor(viewX / width * bitmap.width).toInt().coerceIn(0, bitmap.width - 1)
        val by = floor(viewY / height * bitmap.height).toInt().coerceIn(0, bitmap.height - 1)
        return bitmap.getPixel(bx, by) and 0x00FFFFFF
    }

    private fun drawCrosshair(canvas: Canvas, x: Float, y: Float) {
        val r = dp(8f)
        strokePaint.color = 0xAA000000.toInt()
        strokePaint.strokeWidth = dp(3f)
        canvas.drawCircle(x, y, r, strokePaint)
        strokePaint.color = 0xFFFFFFFF.toInt()
        strokePaint.strokeWidth = dp(1.5f)
        canvas.drawCircle(x, y, r, strokePaint)
        fillPaint.color = 0xFFFFFFFF.toInt()
        canvas.drawCircle(x, y, dp(1.5f), fillPaint)
    }

    private fun drawSampleHud(canvas: Canvas, w: Float, x: Float, y: Float) {
        val rgb = sampleAt(x, y)
        val hex = rgbToHex(rgb)
        textPaint.textSize = 15f * scaledDensity
        textPaint.textAlign = Paint.Align.LEFT
        val textWidth = textPaint.measureText(hex)
        val pillH = dp(42f)
        val dotR = dp(11f)
        val pad = dp(16f)
        val gap = dp(9f)
        val pillW = pad + dotR * 2 + gap + textWidth + pad
        val left = (w - pillW) / 2f
        val top = dp(46f)

        fillPaint.color = 0xE61E1F23.toInt()
        canvas.drawRoundRect(RectF(left, top, left + pillW, top + pillH), pillH / 2f, pillH / 2f, fillPaint)
        strokePaint.color = 0x33FFFFFF
        strokePaint.strokeWidth = dp(1f)
        canvas.drawRoundRect(RectF(left, top, left + pillW, top + pillH), pillH / 2f, pillH / 2f, strokePaint)

        val dotCx = left + pad + dotR
        val cy = top + pillH / 2f
        fillPaint.color = (0xFF000000L.toInt()) or rgb
        canvas.drawCircle(dotCx, cy, dotR, fillPaint)
        strokePaint.color = 0x55FFFFFF
        canvas.drawCircle(dotCx, cy, dotR, strokePaint)

        textPaint.color = 0xFFF2F3F5.toInt()
        val metrics = textPaint.fontMetrics
        val baseline = cy - (metrics.ascent + metrics.descent) / 2f
        canvas.drawText(hex, dotCx + dotR + gap, baseline, textPaint)
    }

    private fun drawHint(canvas: Canvas, w: Float, h: Float) {
        val hint = "Drag to aim · lift to pick · Back cancels"
        textPaint.textSize = 13f * scaledDensity
        textPaint.textAlign = Paint.Align.CENTER
        val textWidth = textPaint.measureText(hint)
        val pillH = dp(36f)
        val pillW = textWidth + dp(32f)
        val left = (w - pillW) / 2f
        val bottom = h - dp(46f)
        val top = bottom - pillH
        fillPaint.color = 0xD91E1F23.toInt()
        canvas.drawRoundRect(RectF(left, top, left + pillW, bottom), pillH / 2f, pillH / 2f, fillPaint)
        textPaint.color = 0xFFF2F3F5.toInt()
        val metrics = textPaint.fontMetrics
        val baseline = top + pillH / 2f - (metrics.ascent + metrics.descent) / 2f
        canvas.drawText(hint, w / 2f, baseline, textPaint)
    }

    private fun drawLoupe(canvas: Canvas, w: Float, h: Float, x: Float, y: Float) {
        val radius = dp(58f)
        val centerX = clamp(x, radius + dp(10f), w - radius - dp(10f))
        var centerY = y - dp(150f)
        if (centerY - radius < dp(96f)) {
            centerY = y + dp(150f)
        }
        centerY = clamp(centerY, radius + dp(96f), h - radius - dp(56f))

        // Source window around the sampled bitmap pixel, kept inside the bitmap.
        val bw = bitmap.width
        val bh = bitmap.height
        val bx = floor(x / width * bw).toInt().coerceIn(0, bw - 1)
        val by = floor(y / height * bh).toInt().coerceIn(0, bh - 1)
        val span = 11
        val srcW = min(span, bw)
        val srcH = min(span, bh)
        val startX = (bx - srcW / 2).coerceIn(0, max(0, bw - srcW))
        val startY = (by - srcH / 2).coerceIn(0, max(0, bh - srcH))
        srcRect.set(startX, startY, startX + srcW, startY + srcH)
        dstRect.set(centerX - radius, centerY - radius, centerX + radius, centerY + radius)

        // Shadow/backing circle.
        fillPaint.color = 0x66000000.toInt()
        canvas.drawCircle(centerX, centerY + dp(3f), radius + dp(2f), fillPaint)
        fillPaint.color = 0xFF1E1F23.toInt()
        canvas.drawCircle(centerX, centerY, radius, fillPaint)

        clipPath.reset()
        clipPath.addCircle(centerX, centerY, radius, Path.Direction.CW)
        canvas.save()
        canvas.clipPath(clipPath)
        canvas.drawBitmap(bitmap, srcRect, dstRect, pixelPaint)

        // Pixel grid and the selected pixel outline.
        val cellW = dstRect.width() / srcW
        val cellH = dstRect.height() / srcH
        fillPaint.color = 0x40000000.toInt()
        for (i in 1 until srcW) {
            val gx = dstRect.left + i * cellW
            canvas.drawRect(gx - dp(0.5f), dstRect.top, gx + dp(0.5f), dstRect.bottom, fillPaint)
        }
        for (i in 1 until srcH) {
            val gy = dstRect.top + i * cellH
            canvas.drawRect(dstRect.left, gy - dp(0.5f), dstRect.right, gy + dp(0.5f), fillPaint)
        }
        val selX = dstRect.left + (bx - startX) * cellW
        val selY = dstRect.top + (by - startY) * cellH
        strokePaint.color = 0xFFFFFFFF.toInt()
        strokePaint.strokeWidth = dp(2f)
        canvas.drawRect(selX, selY, selX + cellW, selY + cellH, strokePaint)
        strokePaint.color = 0xCC000000.toInt()
        strokePaint.strokeWidth = dp(1f)
        canvas.drawRect(selX, selY, selX + cellW, selY + cellH, strokePaint)
        canvas.restore()

        // Loupe frame.
        strokePaint.color = 0xAA000000.toInt()
        strokePaint.strokeWidth = dp(4f)
        canvas.drawCircle(centerX, centerY, radius, strokePaint)
        strokePaint.color = 0xFFFFFFFF.toInt()
        strokePaint.strokeWidth = dp(2f)
        canvas.drawCircle(centerX, centerY, radius, strokePaint)
    }

    private fun clamp(value: Float, minValue: Float, maxValue: Float): Float =
        if (minValue > maxValue) (minValue + maxValue) / 2f else value.coerceIn(minValue, maxValue)
}
