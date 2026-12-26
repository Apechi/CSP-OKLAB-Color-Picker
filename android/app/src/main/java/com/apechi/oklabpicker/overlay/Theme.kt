package com.apechi.oklabpicker.overlay

import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.dp

/** Colors and measurements shared with the desktop picker's `app.rs`. */
object Palette {
    val Bg = Color(0xFF1E1F23)
    val Surface = Color(0xFF282A2F)
    val SurfaceHover = Color(0xFF32353B)
    val SurfacePressed = Color(0xFF222428)
    val TabActive = Color(0xFF3A3D45)
    val TabHover = Color(0xFF2F3238)
    val Text = Color(0xFFF2F3F5)
    val TextSoft = Color(0xFFCED2D9)
    val TextMuted = Color(0xFF9298A2)
    val Accent = Color(0xFF3F6DE8)
    val AccentPressed = Color(0xFF345ED0)
    val Success = Color(0xFF7ED699)
    val Danger = Color(0xFFF28585)
    val White = Color(0xFFFFFFFF)
    val AppBackground = Color(0xFF121318)
}

object Dims {
    val Radius = 10.dp
    val CardWidth = 300.dp
    val CompactCardWidth = 200.dp
    val CardPad = 16.dp
    val CompactPad = 14.dp

    val ShadowX = 12.dp
    val ShadowTop = 10.dp
    val ShadowBottom = 20.dp

    val HeaderHeight = 40.dp
    val TabsHeight = 36.dp
    val SwatchHeight = 86.dp
    val HexHeight = 44.dp
    val PickHeight = 46.dp
    val CompactPickHeight = 44.dp
    val CopyWidth = 86.dp
    val SliderRowHeight = 56.dp

    val FullWheelArea = 196.dp
    val CompactWheelArea = 172.dp
    val FullWheelSquare = 104.dp
    val CompactWheelSquare = 90.dp
    val RingOuterRatio = 1.0f
    val RingInnerRatio = 0.787234f // 74 / 94

    val RecentChipHeight = 40.dp
    val RecentGap = 5.dp
    val RecentCols = 6
}
