package com.apechi.oklabpicker

import android.Manifest
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.provider.Settings
import androidx.activity.ComponentActivity
import androidx.activity.SystemBarStyle
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsPressedAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.systemBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.core.content.ContextCompat
import com.apechi.oklabpicker.overlay.Palette
import com.apechi.oklabpicker.pick.ConsentActivity

class MainActivity : ComponentActivity() {
    private var refresh by mutableIntStateOf(0)

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge(
            statusBarStyle = SystemBarStyle.dark(android.graphics.Color.TRANSPARENT),
            navigationBarStyle = SystemBarStyle.dark(android.graphics.Color.TRANSPARENT),
        )
        setContent {
            // Read the counter so onResume refreshes permission and service state.
            val tick = refresh
            MainScreen(activity = this, refreshKey = tick)
        }
    }

    override fun onResume() {
        super.onResume()
        refresh++
    }

    fun refreshState() {
        refresh++
    }
}

@Composable
private fun MainScreen(activity: MainActivity, refreshKey: Int) {
    val overlayGranted = remember(refreshKey) { Settings.canDrawOverlays(activity) }
    val notificationsGranted = remember(refreshKey) {
        Build.VERSION.SDK_INT < 33 || ContextCompat.checkSelfPermission(
            activity,
            Manifest.permission.POST_NOTIFICATIONS,
        ) == PackageManager.PERMISSION_GRANTED
    }
    var running by remember { mutableStateOf(OverlayService.isRunning) }
    LaunchedEffect(refreshKey) {
        running = OverlayService.isRunning
    }

    val notificationPermissionLauncher = rememberLauncherForActivityResult(
        ActivityResultContracts.RequestPermission(),
    ) {
        activity.refreshState()
    }

    val openOverlaySettings: () -> Unit = {
        try {
            activity.startActivity(
                Intent(
                    Settings.ACTION_MANAGE_OVERLAY_PERMISSION,
                    Uri.parse("package:${activity.packageName}"),
                ),
            )
        } catch (_: Throwable) {
            try {
                activity.startActivity(Intent(Settings.ACTION_MANAGE_OVERLAY_PERMISSION))
            } catch (_: Throwable) {
            }
        }
    }

    val startOverlay: () -> Unit = {
        if (!Settings.canDrawOverlays(activity)) {
            openOverlaySettings()
        } else {
            if (Build.VERSION.SDK_INT >= 33 && !notificationsGranted) {
                notificationPermissionLauncher.launch(Manifest.permission.POST_NOTIFICATIONS)
            }
            OverlayService.startOverlay(activity)
            running = true
        }
    }

    val startPick: () -> Unit = {
        if (!Settings.canDrawOverlays(activity)) {
            openOverlaySettings()
        } else {
            try {
                activity.startActivity(
                    Intent(activity, ConsentActivity::class.java)
                        .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK),
                )
            } catch (_: Throwable) {
            }
        }
    }

    Box(
        modifier = Modifier
            .fillMaxSize()
            .background(Palette.AppBackground)
            .systemBarsPadding(),
    ) {
        Column(
            modifier = Modifier
                .fillMaxSize()
                .verticalScroll(rememberScrollState())
                .padding(horizontal = 20.dp, vertical = 18.dp),
        ) {
            // ---- Header ---------------------------------------------------
            Row(verticalAlignment = Alignment.CenterVertically) {
                Box(
                    modifier = Modifier
                        .size(46.dp)
                        .clip(RoundedCornerShape(13.dp))
                        .background(Palette.Accent),
                    contentAlignment = Alignment.Center,
                ) {
                    Canvas(modifier = Modifier.size(28.dp)) {
                        val cx = size.width / 2f
                        val cy = size.height / 2f
                        drawCircle(
                            color = Color.White,
                            radius = size.minDimension * 0.33f,
                            center = androidx.compose.ui.geometry.Offset(cx, cy),
                            style = Stroke(width = size.minDimension * 0.16f),
                        )
                    }
                }
                Spacer(Modifier.width(12.dp))
                Column {
                    Text(
                        text = "OKLab Picker",
                        color = Palette.Text,
                        fontSize = 23.sp,
                        fontWeight = FontWeight.SemiBold,
                    )
                    Text(
                        text = "Floating OKLab color picker",
                        color = Palette.TextMuted,
                        fontSize = 13.sp,
                    )
                }
            }

            Spacer(Modifier.height(20.dp))

            // ---- Status card ----------------------------------------------
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(14.dp))
                    .background(Palette.Bg)
                    .padding(horizontal = 16.dp, vertical = 10.dp),
            ) {
                StatusRow(
                    title = "Overlay permission",
                    value = if (overlayGranted) "Allowed" else "Required to show the floating card",
                    ok = overlayGranted,
                    actionLabel = if (overlayGranted) null else "Allow",
                    onAction = openOverlaySettings,
                )
                if (Build.VERSION.SDK_INT >= 33) {
                    StatusRow(
                        title = "Notifications",
                        value = if (notificationsGranted) "Allowed" else "Optional · shows overlay controls",
                        ok = notificationsGranted,
                        actionLabel = if (notificationsGranted) null else "Allow",
                        onAction = {
                            notificationPermissionLauncher.launch(Manifest.permission.POST_NOTIFICATIONS)
                        },
                    )
                }
                StatusRow(
                    title = "Overlay service",
                    value = if (running) "Running" else "Stopped",
                    ok = running,
                    actionLabel = null,
                    onAction = null,
                    last = true,
                )
            }

            Spacer(Modifier.height(16.dp))

            // ---- Primary actions -----------------------------------------
            PrimaryButton(
                text = "Show overlay",
                modifier = Modifier.fillMaxWidth(),
                onClick = startOverlay,
            )
            Spacer(Modifier.height(10.dp))
            SecondaryButton(
                text = "Pick from screen",
                icon = true,
                modifier = Modifier.fillMaxWidth(),
                onClick = startPick,
            )
            if (running) {
                Spacer(Modifier.height(8.dp))
                StopButton(
                    modifier = Modifier.fillMaxWidth(),
                    onClick = {
                        OverlayService.stopOverlay(activity)
                        running = false
                    },
                )
            }

            Spacer(Modifier.height(20.dp))

            InfoCard(
                title = "How it works",
                lines = listOf(
                    "Drag the title bar to move the card. The card stays above other apps.",
                    "Use the OKLab sliders or the wheel. Type a hex value, or tap the swatch or Copy to copy the hex without #.",
                    "Pick from screen hides the card and asks Android for screen-capture permission. Drag to aim, lift to pick; the hex without # is copied automatically. Back cancels.",
                    "The compact button shrinks the card to the wheel and Pick button.",
                    "Recent keeps the last 12 copied or picked colors. Tap one to use and copy it.",
                ),
            )

            Spacer(Modifier.height(12.dp))

            InfoCard(
                title = "Privacy",
                lines = listOf(
                    "No network permission. Screen captures are processed in memory only and are never saved or sent.",
                ),
            )

            Spacer(Modifier.height(18.dp))

            Text(
                text = "Version ${BuildConfig.VERSION_NAME} · MIT License",
                color = Palette.TextMuted,
                fontSize = 12.sp,
                modifier = Modifier.fillMaxWidth(),
            )
        }
    }
}

@Composable
private fun StatusRow(
    title: String,
    value: String,
    ok: Boolean,
    actionLabel: String?,
    onAction: (() -> Unit)?,
    last: Boolean = false,
) {
    Row(
        modifier = Modifier.fillMaxWidth().padding(vertical = 9.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Column(modifier = Modifier.weight(1f)) {
            Text(
                text = title,
                color = Palette.Text,
                fontSize = 14.sp,
                fontWeight = FontWeight.SemiBold,
            )
            Text(
                text = value,
                color = if (ok) Palette.Success else Palette.Danger,
                fontSize = 12.sp,
            )
        }
        if (actionLabel != null && onAction != null) {
            SmallButton(label = actionLabel, onClick = onAction)
        }
    }
    if (!last) {
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .height(1.dp)
                .background(Color.White.copy(alpha = 0.06f)),
        )
    }
}

@Composable
private fun SmallButton(label: String, onClick: () -> Unit) {
    val interaction = remember { MutableInteractionSource() }
    val pressed by interaction.collectIsPressedAsState()
    Box(
        modifier = Modifier
            .clip(RoundedCornerShape(9.dp))
            .background(if (pressed) Palette.AccentPressed else Palette.Accent)
            .clickable(
                interactionSource = interaction,
                indication = null,
                onClick = onClick,
            )
            .padding(horizontal = 16.dp, vertical = 9.dp),
        contentAlignment = Alignment.Center,
    ) {
        Text(
            text = label,
            color = Palette.White,
            fontSize = 13.sp,
            fontWeight = FontWeight.SemiBold,
        )
    }
}

@Composable
private fun PrimaryButton(
    text: String,
    modifier: Modifier = Modifier,
    onClick: () -> Unit,
) {
    val interaction = remember { MutableInteractionSource() }
    val pressed by interaction.collectIsPressedAsState()
    Box(
        modifier = modifier
            .height(52.dp)
            .clip(RoundedCornerShape(13.dp))
            .background(if (pressed) Palette.AccentPressed else Palette.Accent)
            .clickable(
                interactionSource = interaction,
                indication = null,
                onClick = onClick,
            ),
        contentAlignment = Alignment.Center,
    ) {
        Text(
            text = text,
            color = Palette.White,
            fontSize = 15.sp,
            fontWeight = FontWeight.SemiBold,
        )
    }
}

@Composable
private fun SecondaryButton(
    text: String,
    icon: Boolean,
    modifier: Modifier = Modifier,
    onClick: () -> Unit,
) {
    val interaction = remember { MutableInteractionSource() }
    val pressed by interaction.collectIsPressedAsState()
    Box(
        modifier = modifier
            .height(52.dp)
            .clip(RoundedCornerShape(13.dp))
            .background(if (pressed) Palette.SurfacePressed else Palette.Surface)
            .clickable(
                interactionSource = interaction,
                indication = null,
                onClick = onClick,
            ),
        contentAlignment = Alignment.Center,
    ) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            if (icon) {
                Canvas(modifier = Modifier.size(18.dp)) {
                    val center = androidx.compose.ui.geometry.Offset(size.width / 2f, size.height / 2f)
                    val stroke = 1.6.dp.toPx()
                    drawCircle(
                        color = Palette.Text,
                        radius = 4.4.dp.toPx(),
                        center = center,
                        style = Stroke(width = stroke),
                    )
                    val inner = 2.7.dp.toPx()
                    val outer = 7.2.dp.toPx()
                    drawLine(Palette.Text, center + androidx.compose.ui.geometry.Offset(-outer, 0f), center + androidx.compose.ui.geometry.Offset(-inner, 0f), stroke, StrokeCap.Round)
                    drawLine(Palette.Text, center + androidx.compose.ui.geometry.Offset(inner, 0f), center + androidx.compose.ui.geometry.Offset(outer, 0f), stroke, StrokeCap.Round)
                    drawLine(Palette.Text, center + androidx.compose.ui.geometry.Offset(0f, -outer), center + androidx.compose.ui.geometry.Offset(0f, -inner), stroke, StrokeCap.Round)
                    drawLine(Palette.Text, center + androidx.compose.ui.geometry.Offset(0f, inner), center + androidx.compose.ui.geometry.Offset(0f, outer), stroke, StrokeCap.Round)
                    drawCircle(color = Palette.Text, radius = 1.3.dp.toPx(), center = center)
                }
                Spacer(Modifier.width(9.dp))
            }
            Text(
                text = text,
                color = Palette.Text,
                fontSize = 15.sp,
                fontWeight = FontWeight.SemiBold,
            )
        }
    }
}

@Composable
private fun StopButton(
    modifier: Modifier = Modifier,
    onClick: () -> Unit,
) {
    val interaction = remember { MutableInteractionSource() }
    val pressed by interaction.collectIsPressedAsState()
    Box(
        modifier = modifier
            .height(46.dp)
            .clip(RoundedCornerShape(13.dp))
            .background(if (pressed) Palette.SurfacePressed else Color.Transparent)
            .clickable(
                interactionSource = interaction,
                indication = null,
                onClick = onClick,
            ),
        contentAlignment = Alignment.Center,
    ) {
        Text(
            text = "Stop overlay",
            color = Palette.Danger,
            fontSize = 14.sp,
            fontWeight = FontWeight.SemiBold,
        )
    }
}

@Composable
private fun InfoCard(
    title: String,
    lines: List<String>,
) {
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(14.dp))
            .background(Palette.Bg)
            .padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        Text(
            text = title,
            color = Palette.Text,
            fontSize = 14.sp,
            fontWeight = FontWeight.SemiBold,
        )
        for (line in lines) {
            Row {
                Text(
                    text = "•",
                    color = Palette.Accent,
                    fontSize = 13.sp,
                    modifier = Modifier.width(14.dp),
                )
                Text(
                    text = line,
                    color = Palette.TextSoft,
                    fontSize = 13.sp,
                    lineHeight = 19.sp,
                )
            }
        }
    }
}
