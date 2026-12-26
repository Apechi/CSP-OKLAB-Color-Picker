package com.apechi.oklabpicker.state

import android.content.SharedPreferences
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import com.apechi.oklabpicker.color.C_MAX
import com.apechi.oklabpicker.color.Rgb
import com.apechi.oklabpicker.color.maxChromaSrgb
import com.apechi.oklabpicker.color.oklchToRgb
import com.apechi.oklabpicker.color.parseHex
import com.apechi.oklabpicker.color.rgbToHex
import com.apechi.oklabpicker.color.rgbToOklch

enum class PickerTab(val label: String) {
    OKLAB("OKLab"),
    WHEEL("Wheel"),
}

data class CopyFeedback(val ok: Boolean, val id: Int)

const val MAX_RECENT = 12

/** State holder for the overlay. Survives overlay detach/re-attach during screen picking. */
class PickerController(private val prefs: SharedPreferences) {

    var l by mutableFloatStateOf(0.0f)
        private set
    var c by mutableFloatStateOf(0.0f)
        private set
    var h by mutableFloatStateOf(0.0f)
        private set

    var recent by mutableStateOf<List<Rgb>>(emptyList())
        private set
    var tab by mutableStateOf(PickerTab.OKLAB)
        private set
    var compact by mutableStateOf(false)
        private set

    /** Forced compact layout when the display is too short (for example landscape). */
    var autoCompact by mutableStateOf(false)
        private set
    var hexText by mutableStateOf("")
        private set
    var copyFeedback by mutableStateOf<CopyFeedback?>(null)
        private set

    /** Bumped when the service needs the hex field to blur (window lost focus). */
    var hexBlurTick by mutableIntStateOf(0)
        private set

    private var feedbackSeq = 0

    init {
        val default = rgbToOklch(DEFAULT_RGB)
        l = prefs.getFloat(KEY_L, default.l).let { if (it.isFinite()) it.coerceIn(0f, 1f) else default.l }
        c = prefs.getFloat(KEY_C, default.c).let { if (it.isFinite()) it.coerceIn(0f, C_MAX) else default.c }
        h = prefs.getFloat(KEY_H, default.h).let { if (it.isFinite()) it.coerceIn(0f, 360f) else default.h }
        recent = parseRecent(prefs.getString(KEY_RECENT, null))
        tab = if (prefs.getInt(KEY_TAB, 0) == 1) PickerTab.WHEEL else PickerTab.OKLAB
        compact = prefs.getBoolean(KEY_COMPACT, false)
        hexText = currentHex
    }

    val currentRgb: Rgb
        get() = oklchToRgb(l, c, h)

    val currentHex: String
        get() = rgbToHex(currentRgb)

    fun setLightness(value: Float) {
        if (value.isFinite()) {
            l = value.coerceIn(0f, 1f)
            onLchChanged()
        }
    }

    fun setChroma(value: Float) {
        if (value.isFinite()) {
            c = value.coerceIn(0f, C_MAX)
            onLchChanged()
        }
    }

    fun setHue(value: Float) {
        if (value.isFinite()) {
            h = value.coerceIn(0f, 360f)
            onLchChanged()
        }
    }

    /** Wheel square: lightness from top to bottom, chroma from left to right at the current hue. */
    fun setFromWheelSquare(xFraction: Float, yFraction: Float) {
        val lightness = (1f - yFraction).coerceIn(0f, 1f)
        l = lightness
        c = (xFraction.coerceIn(0f, 1f) * maxChromaSrgb(lightness, h)).coerceIn(0f, C_MAX)
        onLchChanged()
    }

    /** Apply a complete sRGB color and replace the hex field text. */
    fun applyRgb(rgb: Rgb) {
        applyOklch(rgb)
        hexText = currentHex
        persist()
    }

    /** Apply a valid hex input without fighting the text field's contents. */
    fun applyRgbFromHex(rgb: Rgb) {
        applyOklch(rgb)
        persist()
    }

    private fun applyOklch(rgb: Rgb) {
        val oklch = rgbToOklch(rgb)
        l = oklch.l.coerceIn(0f, 1f)
        c = oklch.c.coerceIn(0f, C_MAX)
        h = oklch.h.coerceIn(0f, 360f)
    }

    private fun onLchChanged() {
        hexText = currentHex
        persist()
    }

    fun updateAutoCompact(value: Boolean) {
        if (autoCompact != value) {
            autoCompact = value
        }
    }

    fun selectTab(value: PickerTab) {
        if (tab != value) {
            tab = value
            persist()
        }
    }

    fun setCompactMode(value: Boolean) {
        if (compact != value) {
            compact = value
            persist()
        }
    }

    fun resetHexText() {
        hexText = currentHex
    }

    fun cancelHexInput() {
        hexText = currentHex
        hexBlurTick++
    }

    fun remember(rgb: Rgb) {
        recent = (listOf(rgb) + recent.filter { it != rgb }).take(MAX_RECENT)
        persist()
    }

    /**
     * Copy the current hex through the platform clipboard. The recent list only
     * updates when the platform reports success, matching the desktop app.
     */
    fun copyCurrent(writer: (String, (Boolean) -> Unit) -> Unit) {
        val hex = currentHex
        val rgb = currentRgb
        // Android copies bare hex digits so they paste cleanly into color fields.
        writer(hex.removePrefix("#")) { ok ->
            if (ok) {
                remember(rgb)
            }
            feedbackSeq++
            copyFeedback = CopyFeedback(ok, feedbackSeq)
        }
    }

    fun clearCopyFeedback(id: Int) {
        if (copyFeedback?.id == id) {
            copyFeedback = null
        }
    }

    private fun persist() {
        prefs.edit()
            .putFloat(KEY_L, l)
            .putFloat(KEY_C, c)
            .putFloat(KEY_H, h)
            .putString(KEY_RECENT, recent.joinToString(",") { rgbToHex(it) })
            .putInt(KEY_TAB, tab.ordinal)
            .putBoolean(KEY_COMPACT, compact)
            .apply()
    }

    companion object {
        const val DEFAULT_RGB: Rgb = 0x4C8DF6

        const val KEY_L = "l"
        const val KEY_C = "c"
        const val KEY_H = "h"
        const val KEY_RECENT = "recent"
        const val KEY_TAB = "tab"
        const val KEY_COMPACT = "compact"

        private fun parseRecent(raw: String?): List<Rgb> =
            raw.orEmpty()
                .split(',')
                .mapNotNull { parseHex(it) }
                .take(MAX_RECENT)
    }
}
