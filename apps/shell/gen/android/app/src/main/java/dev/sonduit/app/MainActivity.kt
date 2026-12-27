package dev.sonduit.app

import android.Manifest
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Bundle
import android.provider.Settings
import android.view.HapticFeedbackConstants
import android.webkit.JavascriptInterface
import android.webkit.WebView
import android.os.Build
import java.lang.ref.WeakReference
import org.json.JSONObject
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

    /** A link is up: keep it running in the background, behind this notification. */
    @JavascriptInterface
    fun showLink(notice: String) {
      val parsed = runCatching { JSONObject(notice) }.getOrNull() ?: return
      runOnUiThread { SonduitService.show(this@MainActivity, parsed) }
    }

    @JavascriptInterface
    fun hideLink() {
      runOnUiThread { SonduitService.stop(this@MainActivity) }
    }

    /** What to offer from notifications while the app is away, nothing when empty, and whether a link is up. */
    @JavascriptInterface
    fun setQuickConnect(notice: String, linked: Boolean) {
      val parsed = runCatching { JSONObject(notice) }.getOrNull()
      runOnUiThread { QuickConnect.update(applicationContext, parsed, linked) }
    }

    /** The computer to connect to when a notification asked for it, empty for the selected one; once. */
    @JavascriptInterface
    fun takeQuickConnect(): String? = connectAsked.also { connectAsked = null }

    /** Reports what else the phone is doing with audio while `on`. */
    @JavascriptInterface
    fun watchAudio(on: Boolean) {
      runOnUiThread { if (on) smartAudio().start() else smart?.stop() }
    }

    /** Reports now, and on every change, whether the phone plays into a headset or over Bluetooth. */
    @JavascriptInterface
    fun watchHeadset() {
      runOnUiThread { headset().start() }
    }

    /** Whether the user has allowed recording. */
    @JavascriptInterface
    fun microphoneAllowed(): Boolean =
      ContextCompat.checkSelfPermission(this@MainActivity, Manifest.permission.RECORD_AUDIO) ==
        PackageManager.PERMISSION_GRANTED

    /** The name the user gave the phone in Android's settings, else its model. */
    @JavascriptInterface
    fun deviceName(): String =
      Settings.Global.getString(contentResolver, Settings.Global.DEVICE_NAME)?.ifBlank { null } ?: Build.MODEL

    /** The pairing link the app was opened with, once. */
    @JavascriptInterface
    fun takePairLink(): String = pairLink.also { pairLink = "" }

    @JavascriptInterface
    fun haptic() {
      runOnUiThread { window.decorView.performHapticFeedback(HapticFeedbackConstants.VIRTUAL_KEY) }
    }
  }

  private fun smartAudio() = smart ?: SmartAudio(
    applicationContext,
    onDecision = { dispatch("sonduit:smartaudio", it) },
    onEvent = { dispatch("sonduit:audioevent", "'$it'") },
  ).also { smart = it }

  private fun headset() = headset ?: Headset(
    applicationContext,
    onChange = { attached, worn, bluetooth ->
      dispatch("sonduit:headset", "{ attached: $attached, worn: $worn, bluetooth: $bluetooth }")
    },
    onGone = { dispatch("sonduit:audioevent", "'noisy'") },
  ).also { headset = it }

  /** Keeps a `sonduit://pair` link for the web screen to take. */
  private fun receive(intent: Intent?): Boolean {
    val data = intent?.data?.takeIf { it.scheme == "sonduit" && it.host == "pair" } ?: return false
    pairLink = data.toString()
    return true
  }

  /** Notes a press on the quick-connect button. Reopening from recents replays it, which is none. */
  private fun receiveConnect(intent: Intent?): Boolean {
    if (intent?.action != QuickConnect.ACTION) return false
    if (intent.flags and Intent.FLAG_ACTIVITY_LAUNCHED_FROM_HISTORY != 0) return false
    connectAsked = intent.getStringExtra(QuickConnect.HOST) ?: ""
    return true
  }

  override fun onNewIntent(intent: Intent) {
    super.onNewIntent(intent)
    if (receive(intent)) dispatch("sonduit:pairlink")
    if (receiveConnect(intent)) dispatch("sonduit:quickconnect")
  }

  override fun onWebViewCreate(webView: WebView) {
    super.onWebViewCreate(webView)
    webView.addJavascriptInterface(Bridge(), "SonduitBridge")
    web = WeakReference(webView)
  }

  override fun onCreate(savedInstanceState: Bundle?) {
    enableEdgeToEdge()
    receive(intent)
    if (savedInstanceState == null) receiveConnect(intent)
    super.onCreate(savedInstanceState)
    // Asked up front: the audio engine is native code, which cannot ask.
    val wanted = mutableListOf(Manifest.permission.RECORD_AUDIO)
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
      wanted += Manifest.permission.POST_NOTIFICATIONS
    }
    val missing = wanted.filter {
      ContextCompat.checkSelfPermission(this, it) != PackageManager.PERMISSION_GRANTED
    }
    if (missing.isNotEmpty()) {
      ActivityCompat.requestPermissions(this, missing.toTypedArray(), 1)
    }
  }

  override fun onStart() {
    super.onStart()
    QuickConnect.appShown(applicationContext)
  }

  override fun onStop() {
    super.onStop()
    QuickConnect.appHidden(applicationContext)
  }

  override fun onDestroy() {
    if (isFinishing) {
      smart?.stop()
      headset?.stop()
      SonduitService.stop(this)
      QuickConnect.appClosed(applicationContext)
    }
    super.onDestroy()
  }

  companion object {
    private var web: WeakReference<WebView>? = null
    private var smart: SmartAudio? = null
    private var headset: Headset? = null

    @Volatile
    private var pairLink = ""

    @Volatile
    private var connectAsked: String? = null

    /** The notification's button: the web screen disconnects, as if tapped there. */
    fun disconnect() = dispatch("sonduit:disconnect")

    /** A notification's mute button: the web screen flips that channel's switch. */
    fun toggle(channel: String) = dispatch("sonduit:toggle", "'$channel'")

    /** A notification's player button. */
    fun media(action: String) = dispatch("sonduit:media", "'$action'")

    /** Has the web screen look at the link, which its own timers no longer do after long out of sight. */
    fun look() = dispatch("sonduit:look")

    /** Raises `event` on the web screen; `detail` is JavaScript. */
    private fun dispatch(event: String, detail: String = "null") {
      val view = web?.get() ?: return
      val script = "window.dispatchEvent(new CustomEvent('$event', { detail: $detail }))"
      view.post { view.evaluateJavascript(script, null) }
    }
  }
}
