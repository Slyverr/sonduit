package dev.sonduit.app

import android.Manifest
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Bundle
import android.view.HapticFeedbackConstants
import android.webkit.JavascriptInterface
import android.webkit.WebView
import androidx.activity.enableEdgeToEdge
import androidx.core.app.ActivityCompat
import androidx.core.content.ContextCompat
import androidx.core.view.WindowCompat

class MainActivity : TauriActivity() {
  /** What the web screen cannot do itself (apps/web/src/lib/native.js). */
  inner class Bridge {
    @JavascriptInterface
    fun setLightSystemBars(light: Boolean) {
      runOnUiThread {
        val bars = WindowCompat.getInsetsController(window, window.decorView)
        bars.isAppearanceLightStatusBars = light
        bars.isAppearanceLightNavigationBars = light
      }
    }

    @JavascriptInterface
    fun openUrl(url: String) {
      if (!url.startsWith("https://") && !url.startsWith("http://")) return
      // A phone without a browser has nothing to open it with.
      runOnUiThread { runCatching { startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(url))) } }
    }

    @JavascriptInterface
    fun haptic() {
      runOnUiThread { window.decorView.performHapticFeedback(HapticFeedbackConstants.VIRTUAL_KEY) }
    }
  }

  override fun onWebViewCreate(webView: WebView) {
    super.onWebViewCreate(webView)
    webView.addJavascriptInterface(Bridge(), "SonduitBridge")
  }

  override fun onCreate(savedInstanceState: Bundle?) {
    enableEdgeToEdge()
    super.onCreate(savedInstanceState)
    // Asked up front: the audio engine is native code, which cannot ask.
    val microphone = Manifest.permission.RECORD_AUDIO
    if (ContextCompat.checkSelfPermission(this, microphone) != PackageManager.PERMISSION_GRANTED) {
      ActivityCompat.requestPermissions(this, arrayOf(microphone), 1)
    }
  }
}
