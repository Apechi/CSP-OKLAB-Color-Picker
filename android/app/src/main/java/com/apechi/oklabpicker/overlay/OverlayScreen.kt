package com.apechi.oklabpicker.overlay

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.detectDragGestures
import androidx.compose.foundation.gestures.drag
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsPressedAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.FilterQuality
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.input.pointer.positionChange
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.platform.LocalSoftwareKeyboardController
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextRange
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.input.TextFieldValue
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.apechi.oklabpicker.color.C_MAX
import com.apechi.oklabpicker.color.maxChromaSrgb
import com.apechi.oklabpicker.color.oklchToRgb
import com.apechi.oklabpicker.color.parseHex
import com.apechi.oklabpicker.state.PickerController
import com.apechi.oklabpicker.state.PickerTab
import java.util.Locale
import kotlin.math.abs
import kotlin.math.atan2
import kotlin.math.cos
import kotlin.math.hypot
import kotlin.math.roundToInt
import kotlin.math.sin

/** Platform hooks the overlay needs from the service that hosts it. */
interface OverlayActions {
    fun startWindowDrag()
    fun endWindowDrag()
    fun startPick()
    fun stopOverlay()
    fun onCompactChanged(compact: Boolean)
    fun onHexEditingChanged(editing: Boolean)
    fun copyText(text: String, onResult: (Boolean) -> Unit)
}

@Composable
fun OverlayScreen(controller: PickerController, actions: OverlayActions) {
    val focusManager = LocalFocusManager.current
    val keyboard = LocalSoftwareKeyboardController.current

    val blurHex: () -> Unit = {
        focusManager.clearFocus()
        keyboard?.hide()
    }
    val copyCurrent: () -> Unit = {
        blurHex()
        controller.copyCurrent(actions::copyText)
    }

    val feedback = controller.copyFeedback
    LaunchedEffect(feedback?.id) {
        val current = feedback ?: return@LaunchedEffect
        kotlinx.coroutines.delay(1400)
        controller.clearCopyFeedback(current.id)
    }

    if (controller.compact || controller.autoCompact) {
        CompactOverlay(
            controller = controller,
            actions = actions,
            blurHex = blurHex,
            copyCurrent = copyCurrent,
            showExpand = !controller.autoCompact,
        )
    } else {
        FullOverlay(controller, actions, blurHex, copyCurrent)
    }
}

@Composable
private fun CardFrame(compact: Boolean, content: @Composable BoxScope.() -> Unit) {
    val cardWidth = if (compact) Dims.CompactCardWidth else Dims.CardWidth
    val shape = RoundedCornerShape(Dims.Radius)
    Box(
        modifier = Modifier.padding(
            start = Dims.ShadowX,
            end = Dims.ShadowX,
            top = Dims.ShadowTop,
            bottom = Dims.ShadowBottom,
        ),
    ) {
        // Layered translucent shapes instead of a RenderEffect blur: cheap and
        // safe on software-rendered overlays (and old GPUs).
        Canvas(modifier = Modifier.matchParentSize()) {
            val left = Dims.ShadowX.toPx()
            val top = Dims.ShadowTop.toPx()
            val right = size.width - Dims.ShadowX.toPx()
            val bottom = size.height - Dims.ShadowBottom.toPx()
            for (layer in 5 downTo 1) {
                val grow = layer * 1.6.dp.toPx()
                drawRoundRect(
                    color = Color.Black.copy(alpha = 0.06f),
                    topLeft = Offset(left - grow * 0.5f, top - grow * 0.2f + 3.dp.toPx()),
                    size = Size(
                        right - left + grow,
                        bottom - top + grow + 3.dp.toPx(),
                    ),
                    cornerRadius = CornerRadius(
                        Dims.Radius.toPx() + grow * 0.4f,
                        Dims.Radius.toPx() + grow * 0.4f,
                    ),
                )
            }
        }
        Box(
            modifier = Modifier
                .width(cardWidth)
                .clip(shape)
                .background(Palette.Bg),
            content = content,
        )
    }
}

@Composable
private fun FullOverlay(
    controller: PickerController,
    actions: OverlayActions,
    blurHex: () -> Unit,
    copyCurrent: () -> Unit,
) {
    val focusManager = LocalFocusManager.current
    val keyboard = LocalSoftwareKeyboardController.current

    var hexValue by remember { mutableStateOf(TextFieldValue(controller.hexText)) }
    var hexFocused by remember { mutableStateOf(false) }
    val hexFocusRequester = remember { FocusRequester() }

    LaunchedEffect(controller.hexText, hexFocused) {
        if (!hexFocused) {
            hexValue = TextFieldValue(controller.hexText)
        }
    }
    LaunchedEffect(controller.hexBlurTick) {
        if (hexFocused) {
            focusManager.clearFocus()
            keyboard?.hide()
        }
    }

    val rgb = controller.currentRgb

    CardFrame(compact = false) {
        Column(modifier = Modifier.padding(Dims.CardPad)) {
            // ---- Header ---------------------------------------------------
            Row(
                modifier = Modifier.fillMaxWidth().height(Dims.HeaderHeight),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Box(
                    modifier = Modifier
                        .weight(1f)
                        .fillMaxHeight()
                        .pointerInputDrag(
                            onStart = {
                                blurHex()
                                actions.startWindowDrag()
                            },
                            onEnd = actions::endWindowDrag,
                        ),
                    contentAlignment = Alignment.CenterStart,
                ) {
                    Text(
                        text = "OKLab Picker",
                        color = Palette.Text,
                        fontSize = 15.sp,
                        fontWeight = FontWeight.SemiBold,
                    )
                }
                HeaderIconButton(
                    description = "Compact overlay",
                    onClick = {
                        blurHex()
                        controller.setCompactMode(true)
                        actions.onCompactChanged(true)
                    },
                ) { CompactIcon(expand = false) }
                HeaderIconButton(
                    description = "Close overlay",
                    onClick = {
                        blurHex()
                        actions.stopOverlay()
                    },
                ) { CloseIcon() }
            }

            Spacer(Modifier.height(6.dp))

            // ---- Tabs -----------------------------------------------------
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .height(Dims.TabsHeight)
                    .clip(RoundedCornerShape(Dims.Radius))
                    .background(Palette.Surface)
                    .padding(2.dp),
            ) {
                for (tab in PickerTab.entries) {
                    val selected = controller.tab == tab
                    val interaction = remember(tab) { MutableInteractionSource() }
                    val pressed by interaction.collectIsPressedAsState()
                    Box(
                        modifier = Modifier
                            .weight(1f)
                            .fillMaxHeight()
                            .clip(RoundedCornerShape(8.dp))
                            .background(
                                when {
                                    selected -> Palette.TabActive
                                    pressed -> Palette.TabHover
                                    else -> Color.Transparent
                                },
                            )
                            .clickable(
                                interactionSource = interaction,
                                indication = null,
                                onClick = {
                                    if (!selected) {
                                        blurHex()
                                        controller.selectTab(tab)
                                    }
                                },
                            ),
                        contentAlignment = Alignment.Center,
                    ) {
                        Text(
                            text = tab.label,
                            color = if (selected) Palette.Text else Palette.TextMuted,
                            fontSize = 13.sp,
                            fontWeight = if (selected) FontWeight.SemiBold else FontWeight.Normal,
                        )
                    }
                }
            }

            Spacer(Modifier.height(10.dp))

            // ---- Swatch ---------------------------------------------------
            val swatchInteraction = remember { MutableInteractionSource() }
            val swatchPressed by swatchInteraction.collectIsPressedAsState()
            Box(
                modifier = Modifier
                    .fillMaxWidth()
                    .height(Dims.SwatchHeight)
                    .clip(RoundedCornerShape(Dims.Radius))
                    .background(Color(0xFF000000L.toInt() or rgb))
                    .then(
                        if (swatchPressed) {
                            Modifier.background(Color.White.copy(alpha = 0.08f))
                        } else {
                            Modifier
                        },
                    )
                    .clickable(
                        interactionSource = swatchInteraction,
                        indication = null,
                        onClick = copyCurrent,
                    )
                    .semantics { contentDescription = "Current color. Tap to copy hex." },
            )

            Spacer(Modifier.height(10.dp))

            // ---- Hex field + Copy ----------------------------------------
            Row(
                modifier = Modifier.fillMaxWidth().height(Dims.HexHeight),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Box(
                    modifier = Modifier
                        .weight(1f)
                        .fillMaxHeight()
                        .clip(RoundedCornerShape(Dims.Radius))
                        .background(if (hexFocused) Palette.SurfaceHover else Palette.Surface),
                    contentAlignment = Alignment.CenterStart,
                ) {
                    BasicTextField(
                        value = hexValue,
                        onValueChange = { next ->
                            if (next.text == hexValue.text) {
                                // Cursor/selection move only: keep the OKLCH values
                                // untouched (the desktop app applies on text edits).
                                hexValue = next
                            } else {
                                val cleaned = sanitizeHexInput(next.text)
                                hexValue = TextFieldValue(cleaned, TextRange(cleaned.length))
                                parseHex(cleaned)?.let(controller::applyRgbFromHex)
                            }
                        },
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(horizontal = 12.dp)
                            .focusRequester(hexFocusRequester)
                            .onFocusChanged { state ->
                                if (state.isFocused != hexFocused) {
                                    hexFocused = state.isFocused
                                    if (state.isFocused) {
                                        val text = controller.hexText
                                        hexValue = TextFieldValue(
                                            text = text,
                                            selection = TextRange(0, text.length),
                                        )
                                        actions.onHexEditingChanged(true)
                                    } else {
                                        parseHex(hexValue.text)?.let(controller::applyRgb)
                                        controller.resetHexText()
                                        hexValue = TextFieldValue(controller.currentHex)
                                        actions.onHexEditingChanged(false)
                                    }
                                }
                            },
                        singleLine = true,
                        textStyle = TextStyle(
                            color = Palette.Text,
                            fontSize = 15.sp,
                            fontWeight = FontWeight.SemiBold,
                        ),
                        cursorBrush = SolidColor(Palette.Text),
                        keyboardOptions = KeyboardOptions(
                            capitalization = KeyboardCapitalization.Characters,
                            autoCorrectEnabled = false,
                            keyboardType = KeyboardType.Ascii,
                            imeAction = ImeAction.Done,
                        ),
                        keyboardActions = KeyboardActions(
                            onDone = {
                                parseHex(hexValue.text)?.let(controller::applyRgb)
                                controller.resetHexText()
                                hexValue = TextFieldValue(controller.currentHex)
                                focusManager.clearFocus()
                                keyboard?.hide()
                            },
                        ),
                    )
                    if (!hexFocused) {
                        // Intercept the first tap so the field opens with the whole
                        // value selected, ready to be replaced by typing.
                        val tapInteraction = remember { MutableInteractionSource() }
                        Box(
                            modifier = Modifier
                                .matchParentSize()
                                .clickable(
                                    interactionSource = tapInteraction,
                                    indication = null,
                                    onClick = { hexFocusRequester.requestFocus() },
                                ),
                        )
                    }
                }

                Spacer(Modifier.width(8.dp))

                val feedback = controller.copyFeedback
                val (copyLabel, copyColor) = when {
                    feedback?.ok == true -> "Copied" to Palette.Success
                    feedback?.ok == false -> "Copy failed" to Palette.Danger
                    else -> "Copy" to Palette.Text
                }
                OverlayButton(
                    modifier = Modifier.width(Dims.CopyWidth).fillMaxHeight(),
                    backgroundColor = Palette.Surface,
                    pressedBackgroundColor = Palette.SurfacePressed,
                    onClick = copyCurrent,
                ) {
                    Text(
                        text = copyLabel,
                        color = copyColor,
                        fontSize = 13.sp,
                        fontWeight = FontWeight.SemiBold,
                    )
                }
            }

            Spacer(Modifier.height(8.dp))

            // ---- Pick from screen ----------------------------------------
            PickButton(
                modifier = Modifier.fillMaxWidth().height(Dims.PickHeight),
                compact = false,
                onClick = {
                    blurHex()
                    actions.startPick()
                },
            )

            Spacer(Modifier.height(12.dp))

            // ---- Tab body -------------------------------------------------
            when (controller.tab) {
                PickerTab.OKLAB -> OkLabBody(controller, blurHex)
                PickerTab.WHEEL -> {
                    Box(
                        modifier = Modifier.fillMaxWidth(),
                        contentAlignment = Alignment.Center,
                    ) {
                        WheelControl(
                            l = controller.l,
                            c = controller.c,
                            h = controller.h,
                            area = Dims.FullWheelArea,
                            squareSize = Dims.FullWheelSquare,
                            compactBackgroundDrag = false,
                            onHue = { blurHex(); controller.setHue(it) },
                            onSquare = { x, y -> blurHex(); controller.setFromWheelSquare(x, y) },
                            onInteractionStart = { blurHex() },
                            onWindowDragStart = { actions.startWindowDrag() },
                            onWindowDragEnd = { actions.endWindowDrag() },
                            modifier = Modifier
                                .fillMaxWidth()
                                .height(Dims.FullWheelArea),
                        )
                    }
                }
            }

            if (controller.recent.isNotEmpty()) {
                Spacer(Modifier.height(10.dp))
                RecentGrid(
                    recent = controller.recent,
                    onPick = { color ->
                        blurHex()
                        controller.applyRgb(color)
                        controller.copyCurrent(actions::copyText)
                    },
                )
            }
        }
    }
}

@Composable
private fun CompactOverlay(
    controller: PickerController,
    actions: OverlayActions,
    blurHex: () -> Unit,
    copyCurrent: () -> Unit,
    showExpand: Boolean,
) {
    CardFrame(compact = true) {
        Column(modifier = Modifier.padding(Dims.CompactPad)) {
            WheelControl(
                l = controller.l,
                c = controller.c,
                h = controller.h,
                area = Dims.CompactWheelArea,
                squareSize = Dims.CompactWheelSquare,
                compactBackgroundDrag = true,
                onHue = { controller.setHue(it) },
                onSquare = { x, y -> controller.setFromWheelSquare(x, y) },
                onInteractionStart = {},
                onWindowDragStart = { actions.startWindowDrag() },
                onWindowDragEnd = { actions.endWindowDrag() },
                modifier = Modifier.size(Dims.CompactWheelArea),
            )
            Spacer(Modifier.height(8.dp))
            PickButton(
                modifier = Modifier.fillMaxWidth().height(Dims.CompactPickHeight),
                compact = true,
                onClick = { actions.startPick() },
            )
        }

        // Quiet controls in the empty card corner outside the hue ring.
        Row(
            modifier = Modifier
                .align(Alignment.TopEnd)
                .padding(6.dp)
                .clip(RoundedCornerShape(10.dp))
                .background(Palette.Bg.copy(alpha = 0.72f)),
        ) {
            if (showExpand) {
                HeaderIconButton(
                    description = "Back to full picker",
                    onClick = {
                        controller.setCompactMode(false)
                        actions.onCompactChanged(false)
                    },
                ) { CompactIcon(expand = true) }
            }
            HeaderIconButton(
                description = "Close overlay",
                onClick = { actions.stopOverlay() },
            ) { CloseIcon() }
        }
    }
}

@Composable
private fun OverlayButton(
    modifier: Modifier = Modifier,
    backgroundColor: Color,
    pressedBackgroundColor: Color,
    onClick: () -> Unit,
    content: @Composable BoxScope.() -> Unit,
) {
    val interaction = remember { MutableInteractionSource() }
    val pressed by interaction.collectIsPressedAsState()
    Box(
        modifier = modifier
            .clip(RoundedCornerShape(Dims.Radius))
            .background(if (pressed) pressedBackgroundColor else backgroundColor)
            .clickable(
                interactionSource = interaction,
                indication = null,
                onClick = onClick,
            ),
        contentAlignment = Alignment.Center,
        content = content,
    )
}

@Composable
private fun HeaderIconButton(
    description: String,
    onClick: () -> Unit,
    content: @Composable () -> Unit,
) {
    val interaction = remember { MutableInteractionSource() }
    val pressed by interaction.collectIsPressedAsState()
    Box(
        modifier = Modifier
            .size(36.dp)
            .clip(RoundedCornerShape(8.dp))
            .background(if (pressed) Palette.Surface else Color.Transparent)
            .clickable(
                interactionSource = interaction,
                indication = null,
                onClick = onClick,
            )
            .semantics { contentDescription = description },
        contentAlignment = Alignment.Center,
    ) {
        content()
    }
}

@Composable
private fun PickButton(
    modifier: Modifier,
    compact: Boolean,
    onClick: () -> Unit,
) {
    OverlayButton(
        modifier = modifier,
        backgroundColor = Palette.Accent,
        pressedBackgroundColor = Palette.AccentPressed,
        onClick = onClick,
    ) {
        if (compact) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                CrosshairIcon()
                Spacer(Modifier.width(8.dp))
                Text(
                    text = "Pick from screen",
                    color = Palette.White,
                    fontSize = 13.sp,
                    fontWeight = FontWeight.SemiBold,
                )
            }
        } else {
            Box(modifier = Modifier.fillMaxSize()) {
                CrosshairIcon(modifier = Modifier.align(Alignment.CenterStart).padding(start = 16.dp))
                Text(
                    text = "Pick from screen",
                    color = Palette.White,
                    fontSize = 13.sp,
                    fontWeight = FontWeight.SemiBold,
                    modifier = Modifier.align(Alignment.CenterStart).padding(start = 42.dp),
                )
            }
        }
    }
}

@Composable
private fun OkLabBody(controller: PickerController, blurHex: () -> Unit) {
    val l = controller.l
    val c = controller.c
    val h = controller.h

    Column(modifier = Modifier.fillMaxWidth()) {
        GradientSliderRow(
            label = "Lightness",
            valueText = "${(l * 100f).roundToInt()}%",
            fraction = l,
            stops = gradientStops { t -> oklchToRgb(t, c, h) },
            onValue = { blurHex(); controller.setLightness(it) },
            onInteractionStart = { blurHex() },
        )
        GradientSliderRow(
            label = "Chroma",
            valueText = String.format(Locale.US, "%.3f", c),
            fraction = c / C_MAX,
            stops = gradientStops { t -> oklchToRgb(l, t * C_MAX, h) },
            onValue = { blurHex(); controller.setChroma(it * C_MAX) },
            onInteractionStart = { blurHex() },
        )
        GradientSliderRow(
            label = "Hue",
            valueText = "${h.roundToInt()}°",
            fraction = h / 360f,
            stops = gradientStops { t -> oklchToRgb(0.68f, 0.19f, t * 360f) },
            onValue = { blurHex(); controller.setHue(it * 360f) },
            onInteractionStart = { blurHex() },
        )

        Spacer(Modifier.height(4.dp))

        val hRad = Math.toRadians(h.toDouble()).toFloat()
        var a = c * cos(hRad)
        var b = c * sin(hRad)
        if (abs(a) < 0.0005f) a = 0f
        if (abs(b) < 0.0005f) b = 0f
        Text(
            text = String.format(Locale.US, "OKLab   L %.3f   a %+.3f   b %+.3f", l, a, b),
            color = Palette.TextMuted,
            fontSize = 12.sp,
            modifier = Modifier.fillMaxWidth().padding(vertical = 4.dp),
        )
    }
}

private fun gradientStops(colorAt: (Float) -> Int): List<Pair<Float, Color>> {
    val count = 17
    return List(count) { index ->
        val t = index.toFloat() / (count - 1)
        t to Color(0xFF000000L.toInt() or colorAt(t))
    }
}

@Composable
private fun GradientSliderRow(
    label: String,
    valueText: String,
    fraction: Float,
    stops: List<Pair<Float, Color>>,
    onValue: (Float) -> Unit,
    onInteractionStart: () -> Unit,
) {
    val displayed = fraction.coerceIn(0f, 1f)
    var pressed by remember { mutableStateOf(false) }
    val currentOnValue by rememberUpdatedState(onValue)
    val currentOnInteractionStart by rememberUpdatedState(onInteractionStart)

    Column(modifier = Modifier.fillMaxWidth().height(Dims.SliderRowHeight)) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(text = label, color = Palette.TextSoft, fontSize = 13.sp)
            Text(
                text = valueText,
                color = Palette.Text,
                fontSize = 13.sp,
                fontWeight = FontWeight.SemiBold,
            )
        }
        Spacer(Modifier.height(4.dp))
        Canvas(
            modifier = Modifier
                .fillMaxWidth()
                .height(30.dp)
                .pointerInput(Unit) {
                    awaitEachGesture {
                        val down = awaitFirstDown()
                        currentOnInteractionStart()
                        down.consume()
                        pressed = true
                        try {
                            fun update(x: Float) {
                                val pad = 8.dp.toPx()
                                val thumbR = 11.dp.toPx()
                                val minX = pad + thumbR
                                val maxX = size.width - pad - thumbR
                                val t = ((x - minX) / (maxX - minX)).coerceIn(0f, 1f)
                                currentOnValue(t)
                            }
                            update(down.position.x)
                            drag(down.id) { change ->
                                change.consume()
                                update(change.position.x)
                            }
                        } finally {
                            pressed = false
                        }
                    }
                },
        ) {
            val pad = 8.dp.toPx()
            val trackH = 12.dp.toPx()
            val cy = size.height / 2f
            val trackLeft = pad
            val trackRight = size.width - pad
            val thumbR = 11.dp.toPx()
            val thumbMin = trackLeft + 6.5.dp.toPx()
            val thumbMax = trackRight - 6.5.dp.toPx()

            drawRoundRect(
                brush = Brush.horizontalGradient(
                    colorStops = stops.toTypedArray(),
                    startX = trackLeft,
                    endX = trackRight,
                ),
                topLeft = Offset(trackLeft, cy - trackH / 2f),
                size = Size(trackRight - trackLeft, trackH),
                cornerRadius = CornerRadius(trackH / 2f, trackH / 2f),
            )

            val thumbX = thumbMin + displayed * (thumbMax - thumbMin)
            if (pressed) {
                drawCircle(
                    color = Color.White.copy(alpha = 0.14f),
                    radius = 15.dp.toPx(),
                    center = Offset(thumbX, cy),
                )
            }
            drawCircle(
                color = Color.Black.copy(alpha = 0.28f),
                radius = thumbR + 1.dp.toPx(),
                center = Offset(thumbX, cy + 1.5.dp.toPx()),
            )
            drawCircle(
                color = Color.White,
                radius = thumbR,
                center = Offset(thumbX, cy),
            )
        }
    }
}

@Composable
private fun RecentGrid(
    recent: List<Int>,
    onPick: (Int) -> Unit,
) {
    Column(modifier = Modifier.fillMaxWidth()) {
        Text(text = "Recent", color = Palette.TextMuted, fontSize = 13.sp)
        Spacer(Modifier.height(6.dp))
        for ((rowIndex, rowColors) in recent.chunked(Dims.RecentCols).withIndex()) {
            if (rowIndex > 0) {
                Spacer(Modifier.height(Dims.RecentGap))
            }
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(Dims.RecentGap),
            ) {
                for (color in rowColors) {
                    RecentChip(
                        color = color,
                        modifier = Modifier.weight(1f).height(Dims.RecentChipHeight),
                        onClick = { onPick(color) },
                    )
                }
                repeat(Dims.RecentCols - rowColors.size) {
                    Spacer(Modifier.weight(1f))
                }
            }
        }
    }
}

@Composable
private fun RecentChip(
    color: Int,
    modifier: Modifier,
    onClick: () -> Unit,
) {
    val interaction = remember { MutableInteractionSource() }
    val pressed by interaction.collectIsPressedAsState()
    Box(
        modifier = modifier
            .clip(RoundedCornerShape(Dims.Radius))
            .background(Color(0xFF000000L.toInt() or color))
            .then(
                if (pressed) {
                    Modifier.background(Color.White.copy(alpha = 0.12f))
                } else {
                    Modifier
                },
            )
            .clickable(
                interactionSource = interaction,
                indication = null,
                onClick = onClick,
            ),
    )
}

@Composable
private fun WheelControl(
    l: Float,
    c: Float,
    h: Float,
    area: Dp,
    squareSize: Dp,
    compactBackgroundDrag: Boolean,
    onHue: (Float) -> Unit,
    onSquare: (Float, Float) -> Unit,
    onInteractionStart: () -> Unit,
    onWindowDragStart: () -> Unit,
    onWindowDragEnd: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val density = LocalDensity.current
    val areaPx = with(density) { area.toPx() }
    val squarePx = with(density) { squareSize.toPx() }
    val outerRadius = areaPx / 2f
    val innerRadius = outerRadius * Dims.RingInnerRatio

    val squareBitmap = remember(h) { WheelArt.renderSquare(h) }

    val currentOnHue by rememberUpdatedState(onHue)
    val currentOnSquare by rememberUpdatedState(onSquare)
    val currentOnInteractionStart by rememberUpdatedState(onInteractionStart)
    val currentOnWindowDragStart by rememberUpdatedState(onWindowDragStart)
    val currentOnWindowDragEnd by rememberUpdatedState(onWindowDragEnd)

    Box(
        modifier = modifier.pointerInput(Unit) {
            awaitEachGesture {
                val down = awaitFirstDown()
                val cx = size.width / 2f
                val cy = size.height / 2f
                val sqHalf = squarePx / 2f
                val ringSlop = 10.dp.toPx()
                val origin = down.position

                val part = when {
                    abs(origin.x - cx) <= sqHalf && abs(origin.y - cy) <= sqHalf -> WheelPart.SQUARE
                    hypot(origin.x - cx, origin.y - cy) in
                        (innerRadius - ringSlop)..(outerRadius + ringSlop) -> WheelPart.RING
                    compactBackgroundDrag -> WheelPart.BACKGROUND
                    else -> null
                }
                if (part == null) return@awaitEachGesture

                down.consume()
                if (part == WheelPart.BACKGROUND) {
                    currentOnWindowDragStart()
                } else {
                    currentOnInteractionStart()
                }

                fun apply(target: Offset) {
                    when (part) {
                        WheelPart.RING -> {
                            val angle = Math.toDegrees(
                                atan2(
                                    -(target.y - cy).toDouble(),
                                    (target.x - cx).toDouble(),
                                ),
                            ).toFloat()
                            currentOnHue(if (angle < 0f) angle + 360f else angle)
                        }
                        WheelPart.SQUARE -> {
                            val xFraction = ((target.x - (cx - sqHalf)) / squarePx).coerceIn(0f, 1f)
                            val yFraction = ((target.y - (cy - sqHalf)) / squarePx).coerceIn(0f, 1f)
                            currentOnSquare(xFraction, yFraction)
                        }
                        WheelPart.BACKGROUND -> Unit
                    }
                }

                apply(origin)
                drag(down.id) { change ->
                    change.consume()
                    if (part != WheelPart.BACKGROUND) {
                        apply(change.position)
                    }
                }
                if (part == WheelPart.BACKGROUND) {
                    currentOnWindowDragEnd()
                }
            }
        },
    ) {
        Image(
            bitmap = WheelArt.ringBitmap,
            contentDescription = "Hue ring",
            modifier = Modifier.fillMaxSize(),
            filterQuality = FilterQuality.Medium,
        )
        Image(
            bitmap = squareBitmap,
            contentDescription = "Chroma and lightness square",
            modifier = Modifier.size(squareSize).align(Alignment.Center),
            filterQuality = FilterQuality.Low,
        )
        Canvas(modifier = Modifier.fillMaxSize()) {
            val cx = size.width / 2f
            val cy = size.height / 2f
            val knobRadius = (outerRadius + innerRadius) / 2f

            // Hue marker
            val hRad = Math.toRadians(h.toDouble()).toFloat()
            val ringKnob = Offset(
                cx + cos(hRad) * knobRadius,
                cy - sin(hRad) * knobRadius,
            )
            drawCircle(
                color = Color.Black.copy(alpha = 0.30f),
                radius = 10.dp.toPx(),
                center = Offset(ringKnob.x, ringKnob.y + 1.5.dp.toPx()),
            )
            drawCircle(color = Color.White, radius = 9.dp.toPx(), center = ringKnob)
            drawCircle(
                color = Color(0xFF000000L.toInt() or oklchToRgb(0.68f, 0.19f, h)),
                radius = 5.8.dp.toPx(),
                center = ringKnob,
            )

            // Chroma/lightness marker
            val maxC = maxChromaSrgb(l, h)
            val xFraction = if (maxC > 1e-4f) (c / maxC).coerceIn(0f, 1f) else 0f
            val yFraction = (1f - l).coerceIn(0f, 1f)
            val point = Offset(
                cx - squarePx / 2f + xFraction * squarePx,
                cy - squarePx / 2f + yFraction * squarePx,
            )
            drawCircle(
                color = Color.Black.copy(alpha = 0.35f),
                radius = 8.dp.toPx(),
                center = Offset(point.x, point.y + 1.5.dp.toPx()),
            )
            drawCircle(color = Color.White, radius = 7.dp.toPx(), center = point)
            drawCircle(
                color = Color(0xFF000000L.toInt() or oklchToRgb(l, c, h)),
                radius = 4.6.dp.toPx(),
                center = point,
            )
        }
    }
}

private enum class WheelPart { RING, SQUARE, BACKGROUND }

private fun sanitizeHexInput(raw: String): String {
    val out = StringBuilder()
    for (ch in raw) {
        if (out.length >= 7) break
        when {
            ch == '#' && out.isEmpty() -> out.append(ch)
            ch in '0'..'9' || ch in 'a'..'f' || ch in 'A'..'F' -> out.append(ch)
        }
    }
    return out.toString()
}

// ---------------------------------------------------------------------------
// Icons drawn on a 20 dp canvas, matching the desktop glyphs.
// ---------------------------------------------------------------------------

@Composable
private fun CloseIcon() {
    Canvas(modifier = Modifier.size(18.dp)) {
        val cx = size.width / 2f
        val cy = size.height / 2f
        val r = 4.4.dp.toPx()
        val stroke = 1.7.dp.toPx()
        drawLine(
            color = Palette.TextMuted,
            start = Offset(cx - r, cy - r),
            end = Offset(cx + r, cy + r),
            strokeWidth = stroke,
            cap = StrokeCap.Round,
        )
        drawLine(
            color = Palette.TextMuted,
            start = Offset(cx - r, cy + r),
            end = Offset(cx + r, cy - r),
            strokeWidth = stroke,
            cap = StrokeCap.Round,
        )
    }
}

@Composable
private fun CompactIcon(expand: Boolean) {
    Canvas(modifier = Modifier.size(18.dp)) {
        val cx = size.width / 2f
        val cy = size.height / 2f
        val stroke = 1.6.dp.toPx()
        val color = Palette.TextMuted

        fun arrow(from: Offset, to: Offset) {
            drawLine(color, from, to, strokeWidth = stroke, cap = StrokeCap.Round)
            val vx = to.x - from.x
            val vy = to.y - from.y
            val len = hypot(vx, vy).coerceAtLeast(0.001f)
            val dx = vx / len
            val dy = vy / len
            val px = -dy
            val py = dx
            val baseX = to.x - dx * 2.8.dp.toPx()
            val baseY = to.y - dy * 2.8.dp.toPx()
            val wing = 2.3.dp.toPx()
            drawLine(
                color,
                to,
                Offset(baseX + px * wing, baseY + py * wing),
                strokeWidth = stroke,
                cap = StrokeCap.Round,
            )
            drawLine(
                color,
                to,
                Offset(baseX - px * wing, baseY - py * wing),
                strokeWidth = stroke,
                cap = StrokeCap.Round,
            )
        }

        val outer = 5.6.dp.toPx()
        val inner = 1.4.dp.toPx()
        if (expand) {
            arrow(Offset(cx - inner, cy - inner), Offset(cx - outer, cy - outer))
            arrow(Offset(cx + inner, cy + inner), Offset(cx + outer, cy + outer))
        } else {
            arrow(Offset(cx - outer, cy - outer), Offset(cx - inner, cy - inner))
            arrow(Offset(cx + outer, cy + outer), Offset(cx + inner, cy + inner))
        }
    }
}

@Composable
private fun CrosshairIcon(modifier: Modifier = Modifier) {
    Canvas(modifier = modifier.size(18.dp)) {
        val center = Offset(size.width / 2f, size.height / 2f)
        val stroke = 1.6.dp.toPx()
        drawCircle(
            color = Palette.White,
            radius = 4.4.dp.toPx(),
            center = center,
            style = Stroke(width = stroke),
        )
        val inner = 2.7.dp.toPx()
        val outer = 7.2.dp.toPx()
        drawLine(Palette.White, center + Offset(-outer, 0f), center + Offset(-inner, 0f), stroke, StrokeCap.Round)
        drawLine(Palette.White, center + Offset(inner, 0f), center + Offset(outer, 0f), stroke, StrokeCap.Round)
        drawLine(Palette.White, center + Offset(0f, -outer), center + Offset(0f, -inner), stroke, StrokeCap.Round)
        drawLine(Palette.White, center + Offset(0f, inner), center + Offset(0f, outer), stroke, StrokeCap.Round)
        drawCircle(color = Palette.White, radius = 1.3.dp.toPx(), center = center)
    }
}

// ---------------------------------------------------------------------------
// Small pointer input helpers.
// ---------------------------------------------------------------------------

private fun Modifier.pointerInputDrag(
    onStart: () -> Unit,
    onEnd: () -> Unit,
): Modifier = this.then(
    Modifier.pointerInput(Unit) {
        detectDragGestures(
            onDragStart = { onStart() },
            onDragEnd = { onEnd() },
            onDragCancel = { onEnd() },
        ) { change, _ ->
            // The window follows raw screen coordinates in OverlayService.
            change.consume()
        }
    },
)
