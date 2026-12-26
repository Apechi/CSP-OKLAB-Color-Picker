package com.apechi.oklabpicker.color

import kotlin.math.atan2
import kotlin.math.cos
import kotlin.math.pow
import kotlin.math.roundToInt
import kotlin.math.sin
import kotlin.math.sqrt

/**
 * OKLab / OKLCH conversion helpers, ported from the desktop `src/color.rs`.
 *
 * OKLab is the working space; OKLCH is only the cylindrical presentation of it.
 * UI sliders keep requested OKLCH values. Values outside the sRGB gamut are
 * clipped per channel when converted to 8-bit sRGB, so the swatch and copied
 * hex are always real, displayable sRGB colors.
 */

/** Upper bound for the chroma slider. The sRGB gamut peaks around 0.321. */
const val C_MAX: Float = 0.33f

/** 8-bit sRGB color packed as 0xRRGGBB. */
typealias Rgb = Int

data class OkLch(val l: Float, val c: Float, val h: Float)

fun normalizeHue(h: Float): Float {
    val wrapped = h % 360.0f
    return if (wrapped < 0.0f) {
        wrapped + 360.0f
    } else if (wrapped == 0.0f) {
        0.0f
    } else {
        wrapped
    }
}

private fun srgbToLinear(c: Float): Float =
    if (c <= 0.04045f) c / 12.92f else ((c + 0.055f) / 1.055f).pow(2.4f)

private fun linearToSrgb(c: Float): Float =
    if (c <= 0.0031308f) 12.92f * c else 1.055f * c.pow(1.0f / 2.4f) - 0.055f

/** OKLab → linear sRGB (unclamped, so gamut checks are possible). */
private fun oklabToLinearRgb(l: Float, a: Float, b: Float): FloatArray {
    val l_ = l + 0.3963377774f * a + 0.2158037573f * b
    val m_ = l - 0.1055613458f * a - 0.0638541728f * b
    val s_ = l - 0.0894841775f * a - 1.2914855480f * b

    val lc = l_ * l_ * l_
    val mc = m_ * m_ * m_
    val sc = s_ * s_ * s_

    return floatArrayOf(
        4.0767416621f * lc - 3.3077115913f * mc + 0.2309699292f * sc,
        -1.2684380046f * lc + 2.6097574011f * mc - 0.3413193965f * sc,
        -0.0041960863f * lc - 0.7034186147f * mc + 1.7076147010f * sc,
    )
}

/** OKLCH → linear sRGB (unclamped). */
private fun oklchToLinearRgb(l: Float, c: Float, hDeg: Float): FloatArray {
    val h = Math.toRadians(hDeg.toDouble()).toFloat()
    return oklabToLinearRgb(l, c * cos(h), c * sin(h))
}

private fun inGamut(l: Float, c: Float, hDeg: Float): Boolean {
    val eps = 1e-5f
    val lin = oklchToLinearRgb(l, c, hDeg)
    return lin.all { it in -eps..1.0f + eps }
}

/**
 * Chroma at which the sRGB gamut boundary is reached for this lightness/hue.
 *
 * Used by the color wheel to make its square span from neutral to the most
 * saturated displayable color at each row.
 */
fun maxChromaSrgb(l: Float, hDeg: Float): Float {
    val lightness = l.coerceIn(0.0f, 1.0f)
    if (lightness <= 1e-4f || lightness >= 1.0f - 1e-4f) {
        return 0.0f
    }
    if (inGamut(lightness, C_MAX, hDeg)) {
        return C_MAX
    }

    var lo = 0.0f
    var hi = C_MAX
    repeat(18) {
        val mid = (lo + hi) * 0.5f
        if (inGamut(lightness, mid, hDeg)) {
            lo = mid
        } else {
            hi = mid
        }
    }
    return lo
}

/** OKLCH → 8-bit sRGB (packed 0xRRGGBB). Out-of-gamut values are clipped. */
fun oklchToRgb(l: Float, c: Float, h: Float): Rgb {
    val lin = oklchToLinearRgb(l, c, h)
    val r = ((linearToSrgb(lin[0].coerceIn(0.0f, 1.0f)).coerceIn(0.0f, 1.0f) * 255.0f).roundToInt())
    val g = ((linearToSrgb(lin[1].coerceIn(0.0f, 1.0f)).coerceIn(0.0f, 1.0f) * 255.0f).roundToInt())
    val b = ((linearToSrgb(lin[2].coerceIn(0.0f, 1.0f)).coerceIn(0.0f, 1.0f) * 255.0f).roundToInt())
    return (r shl 16) or (g shl 8) or b
}

/** 8-bit sRGB (packed 0xRRGGBB) → OKLCH. */
fun rgbToOklch(rgb: Rgb): OkLch {
    val r = srgbToLinear(((rgb shr 16) and 0xFF) / 255.0f)
    val g = srgbToLinear(((rgb shr 8) and 0xFF) / 255.0f)
    val b = srgbToLinear((rgb and 0xFF) / 255.0f)

    val l = 0.4122214708f * r + 0.5363325363f * g + 0.0514459929f * b
    val m = 0.2119034982f * r + 0.6806995451f * g + 0.1073969566f * b
    val s = 0.0883024619f * r + 0.2817188376f * g + 0.6299787005f * b

    val l_ = Math.cbrt(l.toDouble()).toFloat()
    val m_ = Math.cbrt(m.toDouble()).toFloat()
    val s_ = Math.cbrt(s.toDouble()).toFloat()

    val okL = 0.2104542553f * l_ + 0.7936177850f * m_ - 0.0040720468f * s_
    val okA = 1.9779984951f * l_ - 2.4285922050f * m_ + 0.4505937099f * s_
    val okB = 0.0259040371f * l_ + 0.7827717662f * m_ - 0.8086757660f * s_

    val chroma = sqrt(okA * okA + okB * okB)
    val hue = normalizeHue(Math.toDegrees(atan2(okB, okA).toDouble()).toFloat())
    return OkLch(okL, chroma, hue)
}

fun rgbToHex(rgb: Rgb): String =
    "#%02X%02X%02X".format((rgb shr 16) and 0xFF, (rgb shr 8) and 0xFF, rgb and 0xFF)

/** Accepts `RRGGBB` or `#RRGGBB` (surrounding whitespace is ignored). */
fun parseHex(text: String): Rgb? {
    val trimmed = text.trim()
    val digits = trimmed.removePrefix("#")
    if (digits.length != 6 || !digits.all { it in '0'..'9' || it in 'a'..'f' || it in 'A'..'F' }) {
        return null
    }
    return digits.toInt(16)
}
