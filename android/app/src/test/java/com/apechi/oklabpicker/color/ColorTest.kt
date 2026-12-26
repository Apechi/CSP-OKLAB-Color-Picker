package com.apechi.oklabpicker.color

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class ColorTest {

    @Test
    fun knownSrgbAnchorsStayInRange() {
        val white = rgbToOklch(0xFFFFFF)
        assertTrue(kotlin.math.abs(white.l - 1.0f) < 1e-4f)
        assertTrue(white.c < 1e-4f)

        val black = rgbToOklch(0x000000)
        assertTrue(black.l < 1e-6f)
        assertTrue(black.c < 1e-6f)

        val red = rgbToOklch(0xFF0000)
        assertEquals(0.628f, red.l, 5e-3f)
        assertEquals(29.23f, red.h, 0.1f)
    }

    @Test
    fun rgbRoundtripIsExactFor8BitColors() {
        val colors = listOf(
            0x000000, 0xFFFFFF, 0x4C8DF6, 0xFF0000,
            0x00FF00, 0x0000FF, 0xF7B441, 0x124A3D,
        )
        for (rgb in colors) {
            val oklch = rgbToOklch(rgb)
            assertEquals(
                "roundtrip failed for ${rgbToHex(rgb)}",
                rgb,
                oklchToRgb(oklch.l, oklch.c, oklch.h),
            )
        }
    }

    @Test
    fun outOfGamutRequestsClipToRealSrgbColors() {
        for (l in listOf(0.0f, 0.25f, 0.5f, 0.75f, 1.0f)) {
            for (hue in 0 until 360 step 30) {
                val rgb = oklchToRgb(l, C_MAX, hue.toFloat())
                val back = rgbToOklch(rgb)
                assertTrue(back.l.isFinite() && back.c.isFinite() && back.h.isFinite())
                assertEquals(rgb, oklchToRgb(back.l, back.c, back.h))
            }
        }
    }

    @Test
    fun hexParsingIsForgivingAboutSyntaxOnly() {
        assertEquals(0x4C8DF6, parseHex("#4c8df6"))
        assertEquals(0x4C8DF6, parseHex("4C8DF6"))
        assertEquals(0x4C8DF6, parseHex("  #4c8df6 "))
        assertNull(parseHex("#4c8df"))
        assertNull(parseHex("#4c8dzz"))
        assertNull(parseHex("#4c8df6ff"))
    }

    @Test
    fun rgbToHexIsUppercaseAndPadded() {
        assertEquals("#000000", rgbToHex(0x000000))
        assertEquals("#0A0B0C", rgbToHex(0x0A0B0C))
        assertEquals("#FFFFFF", rgbToHex(0xFFFFFF))
    }

    @Test
    fun hueNormalizationWrapsIntoRange() {
        assertEquals(350.0f, normalizeHue(-10.0f), 1e-4f)
        assertEquals(10.0f, normalizeHue(370.0f), 1e-4f)
        assertEquals(0.0f, normalizeHue(360.0f), 1e-4f)
        assertEquals(0.0f, normalizeHue(0.0f), 1e-4f)
    }

    @Test
    fun maxChromaIsZeroAtExtremesAndPositiveInMiddle() {
        assertEquals(0.0f, maxChromaSrgb(0.0f, 30.0f), 0f)
        assertEquals(0.0f, maxChromaSrgb(1.0f, 30.0f), 0f)
        assertTrue(maxChromaSrgb(0.7f, 328.0f) > 0.25f)
        assertTrue(maxChromaSrgb(0.7f, 328.0f) <= C_MAX + 1e-5f)
    }
}
