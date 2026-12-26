package com.apechi.oklabpicker.pick

import android.content.Intent
import android.media.projection.MediaProjectionManager
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.result.contract.ActivityResultContracts
import com.apechi.oklabpicker.OverlayService

/**
 * Invisible trampoline activity for the system MediaProjection consent dialog.
 * The dialog requires an Activity; the actual capture happens in OverlayService.
 */
class ConsentActivity : ComponentActivity() {
    private val consentLauncher = registerForActivityResult(
        ActivityResultContracts.StartActivityForResult(),
    ) { result ->
        val data = result.data
        if (result.resultCode == RESULT_OK && data != null) {
            OverlayService.deliverProjectionToken(this, result.resultCode, data)
        } else {
            OverlayService.notifyPickCancelled(this)
        }
        finish()
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        if (savedInstanceState != null) {
            finish()
            return
        }
        OverlayService.beginPickFromActivity(this)
        val manager = getSystemService(MediaProjectionManager::class.java)
        try {
            consentLauncher.launch(manager.createScreenCaptureIntent())
        } catch (t: Throwable) {
            OverlayService.notifyPickCancelled(this)
            finish()
        }
    }
}
