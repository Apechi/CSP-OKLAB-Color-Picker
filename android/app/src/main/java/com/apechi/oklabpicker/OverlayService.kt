package com.apechi.oklabpicker

import android.app.Activity
import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.content.Intent
import android.content.SharedPreferences
import android.content.pm.ServiceInfo
import android.content.res.Configuration
import android.graphics.PixelFormat
import android.graphics.Rect
import android.os.Build
import android.os.Handler
import android.os.Looper
import android.provider.Settings
import android.util.DisplayMetrics
import android.view.Gravity
import android.view.MotionEvent
import android.view.ViewGroup
import android.view.ViewTreeObserver
import android.view.WindowInsets
import android.view.WindowManager
import android.view.inputmethod.InputMethodManager
import android.widget.FrameLayout
import android.widget.Toast
import androidx.compose.ui.platform.ComposeView
import androidx.compose.ui.platform.ViewCompositionStrategy
import androidx.core.app.NotificationCompat
import androidx.core.content.ContextCompat
import androidx.core.view.ViewCompat
import androidx.core.view.WindowInsetsCompat
import androidx.lifecycle.LifecycleService
import androidx.lifecycle.ViewModelStore
import androidx.lifecycle.ViewModelStoreOwner
import androidx.lifecycle.setViewTreeLifecycleOwner
import androidx.lifecycle.setViewTreeViewModelStoreOwner
import androidx.savedstate.SavedStateRegistry
import androidx.savedstate.SavedStateRegistryController
import androidx.savedstate.SavedStateRegistryOwner
import androidx.savedstate.setViewTreeSavedStateRegistryOwner
import com.apechi.oklabpicker.overlay.OverlayActions
import com.apechi.oklabpicker.overlay.OverlayScreen
import com.apechi.oklabpicker.pick.ConsentActivity
import com.apechi.oklabpicker.pick.ScreenPicker
import com.apechi.oklabpicker.state.PickerController
import kotlin.math.roundToInt

/**
 * Foreground service that owns the floating card, its notification, clipboard
 * access and the one-shot screen picker.
 */
class OverlayService : LifecycleService(), SavedStateRegistryOwner, ViewModelStoreOwner {

    companion object {
        private const val CHANNEL_ID = "overlay"
        private const val NOTIFICATION_ID = 0x4F4B // "OK"

        const val ACTION_SHOW = "com.apechi.oklabpicker.action.SHOW"
        const val ACTION_HIDE = "com.apechi.oklabpicker.action.HIDE"
        const val ACTION_STOP = "com.apechi.oklabpicker.action.STOP"
        const val ACTION_BEGIN_PICK = "com.apechi.oklabpicker.action.BEGIN_PICK"
        const val ACTION_PICK_TOKEN = "com.apechi.oklabpicker.action.PICK_TOKEN"
        const val ACTION_PICK_CANCEL = "com.apechi.oklabpicker.action.PICK_CANCEL"

        private const val EXTRA_RESULT_CODE = "result_code"
        private const val EXTRA_RESULT_DATA = "result_data"

        private const val PREFS_NAME = "oklab_picker"
        private const val KEY_X = "x"
        private const val KEY_Y = "y"

        @Volatile
        var isRunning: Boolean = false
            private set

        fun startOverlay(context: Context) {
            val intent = Intent(context, OverlayService::class.java).setAction(ACTION_SHOW)
            ContextCompat.startForegroundService(context, intent)
        }

        fun stopOverlay(context: Context) {
            context.stopService(Intent(context, OverlayService::class.java))
        }

        fun beginPickFromActivity(context: Context) {
            val intent = Intent(context, OverlayService::class.java).setAction(ACTION_BEGIN_PICK)
            ContextCompat.startForegroundService(context, intent)
        }

        fun deliverProjectionToken(context: Context, resultCode: Int, data: Intent) {
            val intent = Intent(context, OverlayService::class.java)
                .setAction(ACTION_PICK_TOKEN)
                .putExtra(EXTRA_RESULT_CODE, resultCode)
                .putExtra(EXTRA_RESULT_DATA, data)
            ContextCompat.startForegroundService(context, intent)
        }

        fun notifyPickCancelled(context: Context) {
            val intent = Intent(context, OverlayService::class.java).setAction(ACTION_PICK_CANCEL)
            ContextCompat.startForegroundService(context, intent)
        }
    }

    private val savedStateController = SavedStateRegistryController.create(this)
    private val viewModelStoreHolder = ViewModelStore()
    override val savedStateRegistry: SavedStateRegistry
        get() = savedStateController.savedStateRegistry
    override val viewModelStore: ViewModelStore
        get() = viewModelStoreHolder

    private val handler = Handler(Looper.getMainLooper())

    private lateinit var windowManager: WindowManager
    private lateinit var prefs: SharedPreferences
    private lateinit var controller: PickerController
    private lateinit var composeView: ComposeView
    private lateinit var rootView: FrameLayout
    private lateinit var params: WindowManager.LayoutParams

    private var overlayAttached = false
    private var picking = false
    private var hadCardBeforePick = false
    private var cardHiddenByUser = false
    private var foregroundWithProjection = false

    private var hexEditing = false
    private var imeHeightPx = 0

    private var baseX = 0
    private var baseY = 0
    private var draggingWindow = false
    private var dragAnchorRawX = 0f
    private var dragAnchorRawY = 0f
    private var dragStartWindowX = 0f
    private var dragStartWindowY = 0f
    private var activePointerId = -1
    private var rawPointerX = 0f
    private var rawPointerY = 0f

    private var clipboardBusy = false
    private var picker: ScreenPicker? = null
    private var pendingCapture: Runnable? = null
    private var windowFocusListener: ViewTreeObserver.OnWindowFocusChangeListener? = null

    private val actions = object : OverlayActions {
        override fun startWindowDrag() = beginWindowDrag()

        override fun endWindowDrag() = finishWindowDrag()

        override fun startPick() = launchConsentActivity()

        override fun stopOverlay() {
            stopSelf()
        }

        override fun onCompactChanged(compact: Boolean) {
            handler.post {
                if (overlayAttached && !picking) {
                    clampBaseToScreen()
                    applyWindowPosition()
                }
            }
        }

        override fun onHexEditingChanged(editing: Boolean) = setHexEditing(editing)

        override fun copyText(text: String, onResult: (Boolean) -> Unit) =
            copyTextToClipboard(text, onResult)
    }

    override fun onCreate() {
        super.onCreate()
        savedStateController.performRestore(null)

        windowManager = getSystemService(WindowManager::class.java)
        prefs = getSharedPreferences(PREFS_NAME, MODE_PRIVATE)
        controller = PickerController(prefs)

        createNotificationChannel()
        startForegroundCompat(withProjection = false)

        buildComposeView()
        restorePosition()

        isRunning = true
    }

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        super.onStartCommand(intent, flags, startId)
        when (intent?.action) {
            ACTION_SHOW -> {
                cardHiddenByUser = false
                if (!picking) {
                    attachCard()
                }
                updateNotification()
            }

            ACTION_HIDE -> {
                if (!picking) {
                    detachCard()
                    cardHiddenByUser = true
                }
                updateNotification()
            }

            ACTION_STOP -> stopSelf()

            ACTION_BEGIN_PICK -> handleBeginPick()

            ACTION_PICK_TOKEN -> handlePickToken(intent)

            ACTION_PICK_CANCEL -> restoreAfterCancel()

            null -> if (!overlayAttached && !picking) {
                stopSelf()
            }
        }
        return START_NOT_STICKY
    }

    override fun onConfigurationChanged(newConfig: Configuration) {
        super.onConfigurationChanged(newConfig)
        handler.post {
            refreshAutoCompact()
            if (overlayAttached && !picking) {
                if (hexEditing) {
                    applyWindowPosition()
                } else {
                    clampBaseToScreen()
                    applyWindowPosition()
                }
            }
        }
    }

    override fun onDestroy() {
        isRunning = false
        cancelPendingCapture()
        picker?.dispose()
        picker = null

        if (::composeView.isInitialized) {
            windowFocusListener?.let {
                composeView.viewTreeObserver.removeOnWindowFocusChangeListener(it)
            }
            if (overlayAttached) {
                try {
                    windowManager.removeViewImmediate(rootView)
                } catch (_: Throwable) {
                }
                overlayAttached = false
            }
        }
        handler.removeCallbacksAndMessages(null)
        stopForeground(STOP_FOREGROUND_REMOVE)
        viewModelStoreHolder.clear()
        super.onDestroy()
    }

    // -----------------------------------------------------------------------
    // Overlay window
    // -----------------------------------------------------------------------

    private fun buildComposeView() {
        composeView = ComposeView(this).apply {
            setViewCompositionStrategy(
                ViewCompositionStrategy.DisposeOnDetachedFromWindowOrReleasedFromPool,
            )
            setViewTreeLifecycleOwner(this@OverlayService)
            setViewTreeSavedStateRegistryOwner(this@OverlayService)
            setViewTreeViewModelStoreOwner(this@OverlayService)
            setContent {
                OverlayScreen(controller, actions)
            }
            addOnLayoutChangeListener { _, l, t, r, b, ol, ot, or, ob ->
                val w = r - l
                val h = b - t
                if (w > 0 && h > 0 && (w != or - ol || h != ob - ot)) {
                    onOverlaySizeChanged()
                }
            }
            ViewCompat.setOnApplyWindowInsetsListener(this) { _, insets ->
                updateImeHeight(insets.getInsets(WindowInsetsCompat.Type.ime()).bottom)
                insets
            }
        }

        val listener = ViewTreeObserver.OnWindowFocusChangeListener { hasFocus ->
            if (!hasFocus && hexEditing && overlayAttached && !picking && !clipboardBusy) {
                // The user tapped another app while editing the hex field.
                endHexEditing(clearComposeFocus = false, resetText = true)
            }
        }
        windowFocusListener = listener
        composeView.viewTreeObserver.addOnWindowFocusChangeListener(listener)

        rootView = TouchObservingFrameLayout(this) { event -> observeRawTouch(event) }
        rootView.setViewTreeLifecycleOwner(this@OverlayService)
        rootView.setViewTreeSavedStateRegistryOwner(this@OverlayService)
        rootView.setViewTreeViewModelStoreOwner(this@OverlayService)
        rootView.addView(composeView)
    }

    private fun attachCard() {
        if (overlayAttached || picking) return
        if (!Settings.canDrawOverlays(this)) {
            toast("Overlay permission is required.")
            stopSelf()
            return
        }
        clampBaseToScreen()
        params.x = baseX
        params.y = baseY
        params.flags = params.flags or WindowManager.LayoutParams.FLAG_NOT_FOCUSABLE
        try {
            windowManager.addView(rootView, params)
            overlayAttached = true
        } catch (_: Throwable) {
            toast("Could not show the overlay.")
            stopSelf()
        }
    }

    private fun detachCard() {
        endHexEditing(clearComposeFocus = true, resetText = true)
        if (overlayAttached) {
            try {
                windowManager.removeView(rootView)
            } catch (_: Throwable) {
            }
            overlayAttached = false
        }
    }

    private fun restorePosition() {
        refreshAutoCompact()
        val metrics = screenMetrics()
        val defaultWidthPx = dp(if (controller.compact || controller.autoCompact) 224 else 324)
        val availableWidth = metrics.bounds.width() - metrics.leftInset - metrics.rightInset
        val defaultX = availableWidth - defaultWidthPx - dp(12)
        val defaultY = dp(12)
        baseX = prefs.getInt(KEY_X, defaultX)
        baseY = prefs.getInt(KEY_Y, defaultY)

        params = WindowManager.LayoutParams(
            WindowManager.LayoutParams.WRAP_CONTENT,
            WindowManager.LayoutParams.WRAP_CONTENT,
            WindowManager.LayoutParams.TYPE_APPLICATION_OVERLAY,
            WindowManager.LayoutParams.FLAG_NOT_FOCUSABLE or
                WindowManager.LayoutParams.FLAG_NOT_TOUCH_MODAL or
                WindowManager.LayoutParams.FLAG_HARDWARE_ACCELERATED,
            PixelFormat.TRANSLUCENT,
        ).apply {
            gravity = Gravity.TOP or Gravity.START
            x = baseX
            y = baseY
            softInputMode = WindowManager.LayoutParams.SOFT_INPUT_ADJUST_NOTHING
        }
    }

    private fun refreshAutoCompact() {
        val metrics = screenMetrics()
        val availableHeight = metrics.bounds.height() - metrics.topInset - metrics.bottomInset
        controller.updateAutoCompact(availableHeight < dp(575))
    }

    private fun onOverlaySizeChanged() {
        refreshAutoCompact()
        if (!overlayAttached) return
        if (hexEditing) {
            applyWindowPosition()
        } else {
            clampBaseToScreen()
            applyWindowPosition()
        }
    }

    private fun applyWindowPosition() {
        if (!overlayAttached) return
        val targetX = baseX
        val targetY = if (hexEditing) baseY - computeImeLift() else baseY
        if (params.x != targetX || params.y != targetY) {
            params.x = targetX
            params.y = targetY
            try {
                windowManager.updateViewLayout(rootView, params)
            } catch (_: Throwable) {
            }
        }
    }

    private fun updateImeHeight(ime: Int) {
        if (ime == imeHeightPx) return
        imeHeightPx = ime
        if (hexEditing) {
            applyWindowPosition()
        }
    }

    /**
     * Overlay windows do not always get IME insets dispatched when
     * softInputMode is adjustNothing, so read the display-level inset instead.
     */
    private fun refreshImeHeight() {
        if (!hexEditing || !overlayAttached) return
        if (Build.VERSION.SDK_INT >= 30) {
            val ime = windowManager.currentWindowMetrics.windowInsets
                .getInsets(WindowInsets.Type.ime()).bottom
            updateImeHeight(ime)
        }
    }

    private fun computeImeLift(): Int {
        if (!hexEditing || imeHeightPx <= 0) return 0
        val metrics = screenMetrics()
        val availableHeight = metrics.bounds.height() - metrics.topInset - metrics.bottomInset
        val viewHeight = if (composeView.height > 0) composeView.height else dp(554)
        // Keep the top of the card (through the hex field) above the keyboard.
        val focusSpan = minOf(viewHeight, dp(310))
        val bottomLimit = availableHeight - imeHeightPx - dp(8)
        val needed = (baseY + focusSpan - bottomLimit).coerceAtLeast(0)
        val room = (baseY - dp(8)).coerceAtLeast(0)
        return minOf(needed, room)
    }

    private fun clampBaseToScreen() {
        val metrics = screenMetrics()
        val widthPx = if (::composeView.isInitialized && composeView.width > 0) {
            composeView.width
        } else {
            dp(if (controller.compact || controller.autoCompact) 224 else 324)
        }
        val heightPx = if (::composeView.isInitialized && composeView.height > 0) {
            composeView.height
        } else {
            0
        }
        val availableWidth = metrics.bounds.width() - metrics.leftInset - metrics.rightInset
        val availableHeight = metrics.bounds.height() - metrics.topInset - metrics.bottomInset
        val margin = dp(8)
        val minX = margin
        val maxX = maxOf(minX, availableWidth - widthPx - margin)
        val minY = margin
        val maxY = maxOf(minY, availableHeight - heightPx - margin)
        baseX = baseX.coerceIn(minX, maxX)
        baseY = baseY.coerceIn(minY, maxY)
    }

    /**
     * Compose pointer coordinates are local to the overlay window, so they
     * cannot drive the window drag directly (moving the window would cancel
     * the delta). Observe raw screen coordinates from the touch stream instead.
     */
    private fun observeRawTouch(event: MotionEvent) {
        when (event.actionMasked) {
            MotionEvent.ACTION_DOWN -> {
                activePointerId = event.getPointerId(0)
                rawPointerX = event.rawX
                rawPointerY = event.rawY
            }

            MotionEvent.ACTION_MOVE -> {
                // The drag uses the first pointer (index 0); rawX/rawY are the
                // screen coordinates for that pointer on every API level.
                if (event.findPointerIndex(activePointerId) == 0) {
                    rawPointerX = event.rawX
                    rawPointerY = event.rawY
                    if (draggingWindow) {
                        updateWindowFromDrag()
                    }
                }
            }

            MotionEvent.ACTION_UP, MotionEvent.ACTION_CANCEL -> {
                if (draggingWindow) {
                    finishWindowDrag()
                }
                activePointerId = -1
            }
        }
    }

    private fun beginWindowDrag() {
        if (!overlayAttached || picking || draggingWindow) return
        if (hexEditing) {
            endHexEditing(clearComposeFocus = true, resetText = true)
        }
        draggingWindow = true
        dragAnchorRawX = rawPointerX
        dragAnchorRawY = rawPointerY
        dragStartWindowX = params.x.toFloat()
        dragStartWindowY = params.y.toFloat()
    }

    private fun updateWindowFromDrag() {
        val metrics = screenMetrics()
        val widthPx = composeView.width.takeIf { it > 0 } ?: dp(324)
        val heightPx = composeView.height.takeIf { it > 0 } ?: 0
        val availableWidth = metrics.bounds.width() - metrics.leftInset - metrics.rightInset
        val availableHeight = metrics.bounds.height() - metrics.topInset - metrics.bottomInset
        val margin = dp(8)
        val minX = margin
        val maxX = maxOf(minX, availableWidth - widthPx - margin)
        val minY = margin
        val maxY = maxOf(minY, availableHeight - heightPx - margin)

        val nextX = (dragStartWindowX + (rawPointerX - dragAnchorRawX)).roundToInt()
            .coerceIn(minX, maxX)
        val nextY = (dragStartWindowY + (rawPointerY - dragAnchorRawY)).roundToInt()
            .coerceIn(minY, maxY)
        if (params.x != nextX || params.y != nextY) {
            params.x = nextX
            params.y = nextY
            try {
                windowManager.updateViewLayout(rootView, params)
            } catch (_: Throwable) {
            }
        }
    }

    private fun finishWindowDrag() {
        if (!draggingWindow) return
        draggingWindow = false
        if (overlayAttached) {
            baseX = params.x
            baseY = params.y
            prefs.edit().putInt(KEY_X, baseX).putInt(KEY_Y, baseY).apply()
        }
    }

    // -----------------------------------------------------------------------
    // Hex editing and IME
    // -----------------------------------------------------------------------

    private fun setHexEditing(editing: Boolean) {
        if (editing) {
            if (picking || !overlayAttached || hexEditing || clipboardBusy) return
            hexEditing = true
            composeView.descendantFocusability = ViewGroup.FOCUS_AFTER_DESCENDANTS
            params.flags = params.flags and WindowManager.LayoutParams.FLAG_NOT_FOCUSABLE.inv()
            try {
                windowManager.updateViewLayout(rootView, params)
            } catch (_: Throwable) {
                return
            }
            composeView.requestFocus()
            ViewCompat.requestApplyInsets(composeView)
            handler.postDelayed({
                if (hexEditing && overlayAttached) {
                    val imm = getSystemService(InputMethodManager::class.java)
                    imm.showSoftInput(composeView, 0)
                }
            }, 120)
            handler.postDelayed({ refreshImeHeight() }, 260)
            handler.postDelayed({ refreshImeHeight() }, 520)
        } else {
            endHexEditing(clearComposeFocus = false, resetText = false)
        }
    }

    private fun endHexEditing(clearComposeFocus: Boolean, resetText: Boolean) {
        val wasEditing = hexEditing
        hexEditing = false
        val imm = getSystemService(InputMethodManager::class.java)
        imm.hideSoftInputFromWindow(composeView.windowToken, 0)
        imeHeightPx = 0
        if (wasEditing && overlayAttached) {
            params.flags = params.flags or WindowManager.LayoutParams.FLAG_NOT_FOCUSABLE
            params.y = baseY
            try {
                windowManager.updateViewLayout(rootView, params)
            } catch (_: Throwable) {
            }
        }
        if (clearComposeFocus && ::composeView.isInitialized) {
            composeView.clearFocus()
        }
        if (resetText) {
            controller.cancelHexInput()
        }
    }

    // -----------------------------------------------------------------------
    // Clipboard
    // -----------------------------------------------------------------------

    private fun copyTextToClipboard(text: String, onResult: (Boolean) -> Unit) {
        if (!overlayAttached) {
            onResult(false)
            return
        }
        val focusableNow = (params.flags and WindowManager.LayoutParams.FLAG_NOT_FOCUSABLE) == 0
        if (hexEditing || focusableNow) {
            writeClipboardNow(text, onResult)
            return
        }
        if (clipboardBusy) {
            onResult(false)
            return
        }
        clipboardBusy = true

        var done = false
        lateinit var listener: ViewTreeObserver.OnWindowFocusChangeListener
        lateinit var timeout: Runnable

        val finish: (Boolean) -> Unit = { ok ->
            if (!done) {
                done = true
                clipboardBusy = false
                handler.removeCallbacks(timeout)
                composeView.viewTreeObserver.removeOnWindowFocusChangeListener(listener)
                restoreAfterClipboardFocus()
                onResult(ok)
            }
        }

        listener = ViewTreeObserver.OnWindowFocusChangeListener { hasFocus ->
            if (hasFocus && !done) {
                composeView.post {
                    if (!done) {
                        writeClipboardNow(text) { ok -> finish(ok) }
                    }
                }
            }
        }
        timeout = Runnable {
            if (!done) {
                writeClipboardNow(text) { ok -> finish(ok) }
            }
        }

        composeView.viewTreeObserver.addOnWindowFocusChangeListener(listener)
        // Give the window focus just long enough to write the clipboard, without
        // letting the hex field grab focus and open the keyboard.
        composeView.descendantFocusability = ViewGroup.FOCUS_BLOCK_DESCENDANTS
        params.flags = params.flags and WindowManager.LayoutParams.FLAG_NOT_FOCUSABLE.inv()
        try {
            windowManager.updateViewLayout(rootView, params)
        } catch (_: Throwable) {
            finish(false)
            return
        }
        handler.postDelayed(timeout, 350)
    }

    private fun restoreAfterClipboardFocus() {
        composeView.descendantFocusability = ViewGroup.FOCUS_AFTER_DESCENDANTS
        if (!overlayAttached || hexEditing) return
        composeView.clearFocus()
        params.flags = params.flags or WindowManager.LayoutParams.FLAG_NOT_FOCUSABLE
        params.x = baseX
        params.y = baseY
        try {
            windowManager.updateViewLayout(rootView, params)
        } catch (_: Throwable) {
        }
    }

    private fun writeClipboardNow(text: String, onResult: (Boolean) -> Unit) {
        val ok = try {
            val clipboard = getSystemService(ClipboardManager::class.java)
            clipboard.setPrimaryClip(ClipData.newPlainText("OKLab Picker", text))
            if (Build.VERSION.SDK_INT >= 29) {
                val item = clipboard.primaryClip
                    ?.takeIf { it.itemCount > 0 }
                    ?.getItemAt(0)
                item?.coerceToText(this)?.toString() == text
            } else {
                true
            }
        } catch (_: Throwable) {
            false
        }
        onResult(ok)
    }

    // -----------------------------------------------------------------------
    // Screen picking
    // -----------------------------------------------------------------------

    private fun launchConsentActivity() {
        if (picking) return
        try {
            startActivity(
                Intent(this, ConsentActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK),
            )
        } catch (_: Throwable) {
            toast("Could not open the screen capture prompt.")
        }
    }

    private fun handleBeginPick() {
        cancelPendingCapture()
        picker?.dispose()
        picker = null
        if (picking) return

        picking = true
        hadCardBeforePick = overlayAttached
        detachCard()
        updateNotification()
    }

    private fun handlePickToken(intent: Intent) {
        if (!picking) return
        val resultCode = intent.getIntExtra(EXTRA_RESULT_CODE, Activity.RESULT_CANCELED)
        val data: Intent? = if (Build.VERSION.SDK_INT >= 33) {
            intent.getParcelableExtra(EXTRA_RESULT_DATA, Intent::class.java)
        } else {
            @Suppress("DEPRECATION")
            intent.getParcelableExtra(EXTRA_RESULT_DATA)
        }
        if (resultCode != Activity.RESULT_OK || data == null) {
            restoreAfterCancel()
            return
        }

        // Android 10+ requires the mediaProjection foreground service type before
        // getMediaProjection(); Android 14+ requires the user's consent first.
        startForegroundCompat(withProjection = true)

        val task = Runnable {
            if (!picking) return@Runnable
            if (!Settings.canDrawOverlays(this)) {
                toast("Overlay permission is required to pick from the screen.")
                restoreAfterCancel()
                return@Runnable
            }
            val screenPicker = ScreenPicker(this, windowManager)
            picker = screenPicker
            screenPicker.startCapture(
                resultCode,
                data,
                object : ScreenPicker.Listener {
                    override fun onPicked(rgb: Int) = handlePickSuccess(rgb)

                    override fun onCancelled() = restoreAfterCancel()

                    override fun onError(message: String) {
                        toast(message)
                        restoreAfterCancel()
                    }
                },
            )
        }
        pendingCapture = task
        // Let the consent dialog and ConsentActivity finish so they are not captured.
        handler.postDelayed(task, 350)
    }

    private fun handlePickSuccess(rgb: Int) {
        cancelPendingCapture()
        picker?.dispose()
        picker = null
        val wasPicking = picking
        picking = false
        hadCardBeforePick = false
        if (!wasPicking) return
        startForegroundCompat(withProjection = false)
        cardHiddenByUser = false
        controller.applyRgb(rgb)
        attachCard()
        updateNotification()
        controller.copyCurrent(actions::copyText)
    }

    private fun restoreAfterCancel() {
        if (!picking) return
        cancelPendingCapture()
        picker?.dispose()
        picker = null
        picking = false
        startForegroundCompat(withProjection = false)

        if (hadCardBeforePick) {
            attachCard()
            updateNotification()
        } else if (cardHiddenByUser) {
            updateNotification()
        } else {
            stopSelf()
        }
        hadCardBeforePick = false
    }

    private fun cancelPendingCapture() {
        pendingCapture?.let(handler::removeCallbacks)
        pendingCapture = null
    }

    // -----------------------------------------------------------------------
    // Notification and metrics
    // -----------------------------------------------------------------------

    private fun createNotificationChannel() {
        val manager = getSystemService(NotificationManager::class.java)
        val channel = NotificationChannel(
            CHANNEL_ID,
            "Overlay",
            NotificationManager.IMPORTANCE_LOW,
        ).apply {
            description = "Keeps the floating color picker running"
            setShowBadge(false)
            enableLights(false)
            enableVibration(false)
        }
        manager.createNotificationChannel(channel)
    }

    private fun startForegroundCompat(withProjection: Boolean) {
        foregroundWithProjection = withProjection
        val notification = buildNotification()
        when {
            Build.VERSION.SDK_INT >= 34 -> {
                val type = ServiceInfo.FOREGROUND_SERVICE_TYPE_SPECIAL_USE or
                    if (withProjection) {
                        ServiceInfo.FOREGROUND_SERVICE_TYPE_MEDIA_PROJECTION
                    } else {
                        0
                    }
                startForeground(NOTIFICATION_ID, notification, type)
            }

            Build.VERSION.SDK_INT >= 29 && withProjection -> {
                startForeground(
                    NOTIFICATION_ID,
                    notification,
                    ServiceInfo.FOREGROUND_SERVICE_TYPE_MEDIA_PROJECTION,
                )
            }

            else -> startForeground(NOTIFICATION_ID, notification)
        }
    }

    private fun updateNotification() {
        if (!::windowManager.isInitialized) return
        try {
            startForegroundCompat(foregroundWithProjection)
        } catch (_: Throwable) {
        }
    }

    private fun buildNotification(): Notification {
        val openIntent = PendingIntent.getActivity(
            this,
            0,
            Intent(this, MainActivity::class.java)
                .addFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP or Intent.FLAG_ACTIVITY_CLEAR_TOP),
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
        )
        val pickIntent = PendingIntent.getActivity(
            this,
            1,
            Intent(this, ConsentActivity::class.java)
                .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_CLEAR_TOP),
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
        )
        val toggleVisible = picking || overlayAttached
        val toggleAction = if (toggleVisible) ACTION_HIDE else ACTION_SHOW
        val toggleIntent = servicePendingIntent(2, toggleAction)
        val stopIntent = servicePendingIntent(3, ACTION_STOP)

        val text = when {
            picking -> "Picking a color…"
            overlayAttached -> "Overlay is active"
            else -> "Overlay is hidden"
        }

        val builder = NotificationCompat.Builder(this, CHANNEL_ID)
            .setSmallIcon(R.drawable.ic_stat_picker)
            .setContentTitle("OKLab Picker")
            .setContentText(text)
            .setContentIntent(openIntent)
            .setOngoing(true)
            .setSilent(true)
            .setShowWhen(false)
            .setCategory(NotificationCompat.CATEGORY_SERVICE)
            .setPriority(NotificationCompat.PRIORITY_LOW)
            .setColor(0xFF3F6DE8.toInt())
        if (!picking) {
            builder.addAction(0, "Pick from screen", pickIntent)
        }
        builder
            .addAction(0, if (toggleVisible) "Hide" else "Show", toggleIntent)
            .addAction(0, "Stop", stopIntent)
        return builder.build()
    }

    private fun servicePendingIntent(requestCode: Int, action: String): PendingIntent {
        val intent = Intent(this, OverlayService::class.java).setAction(action)
        return PendingIntent.getService(
            this,
            requestCode,
            intent,
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
        )
    }

    private data class ScreenMetrics(
        val bounds: Rect,
        val leftInset: Int,
        val topInset: Int,
        val rightInset: Int,
        val bottomInset: Int,
    )

    /**
     * Overlay windows are fitted inside the system bar insets, so window
     * coordinates are relative to the area inside those insets.
     */
    private fun screenMetrics(): ScreenMetrics {
        return if (Build.VERSION.SDK_INT >= 30) {
            val wm = windowManager.currentWindowMetrics
            val insets = wm.windowInsets.getInsetsIgnoringVisibility(
                WindowInsets.Type.statusBars() or
                    WindowInsets.Type.navigationBars() or
                    WindowInsets.Type.displayCutout(),
            )
            ScreenMetrics(wm.bounds, insets.left, insets.top, insets.right, insets.bottom)
        } else {
            val dm = DisplayMetrics()
            @Suppress("DEPRECATION")
            windowManager.defaultDisplay.getRealMetrics(dm)
            val statusRes = resources.getIdentifier("status_bar_height", "dimen", "android")
            val top = if (statusRes > 0) resources.getDimensionPixelSize(statusRes) else 0
            val navRes = resources.getIdentifier("navigation_bar_height", "dimen", "android")
            val bottom = if (navRes > 0) resources.getDimensionPixelSize(navRes) else 0
            ScreenMetrics(Rect(0, 0, dm.widthPixels, dm.heightPixels), 0, top, 0, bottom)
        }
    }

    private fun dp(value: Int): Int = (value * resources.displayMetrics.density).roundToInt()

    private fun toast(message: String) {
        Toast.makeText(this, message, Toast.LENGTH_SHORT).show()
    }
}

/** Root container that forwards the raw touch stream for screen-space window dragging. */
private class TouchObservingFrameLayout(
    context: Context,
    private val onTouch: (MotionEvent) -> Unit,
) : FrameLayout(context) {
    override fun dispatchTouchEvent(ev: MotionEvent): Boolean {
        onTouch(ev)
        return super.dispatchTouchEvent(ev)
    }
}
