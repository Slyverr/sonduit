package dev.sonduit.app

import android.Manifest
import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.content.pm.ServiceInfo
import android.net.wifi.WifiManager
import android.os.Build
import android.os.Handler
import android.os.IBinder
import android.os.Looper
import android.os.PowerManager
import androidx.core.app.ServiceCompat
import androidx.core.content.ContextCompat
import org.json.JSONObject


/**
 * Keeps the app's process, microphone and network alive while a link is up, so audio goes on
 * with the screen off or another app in front. The audio itself runs in the app's native code.
 */
class SonduitService : Service() {
  private var wakeLock: PowerManager.WakeLock? = null
  private var wifiLock: WifiManager.WifiLock? = null
  private var buttons: MediaButtons? = null
  private val clock = Handler(Looper.getMainLooper())
  private val look = object : Runnable {
    override fun run() {
      MainActivity.look()
      clock.postDelayed(this, LOOK_MS)
    }
  }

  override fun onBind(intent: Intent?): IBinder? = null

  override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
    // The buttons only ask the web screen, which owns the switches and the link to the player.
    when (intent?.action) {
      ACTION_DISCONNECT -> MainActivity.disconnect()
      ACTION_MICROPHONE -> MainActivity.toggle("mic")
      ACTION_SPEAKER -> MainActivity.toggle("speaker")
      ACTION_PREVIOUS -> MainActivity.media("previous")
      ACTION_PLAY_PAUSE -> MainActivity.media("playpause")
      ACTION_NEXT -> MainActivity.media("next")
    }
    if (intent?.action != null) return START_NOT_STICKY
    val notice = pending
    if (notice == null) {
      stopSelf()
      return START_NOT_STICKY
    }
    running = this
    val buttons = buttons ?: MediaButtons(this, MainActivity::media).also { buttons = it }
    buttons.update(notice.optJSONObject("media"))
    ServiceCompat.startForeground(this, NOTIFICATION, build(notice), types())
    acquireLocks()
    clock.removeCallbacks(look)
    clock.postDelayed(look, LOOK_MS)
    return START_NOT_STICKY
  }

  // Swiping the app away ends the link, so nothing records unseen.
  override fun onTaskRemoved(rootIntent: Intent?) {
    QuickConnect.appClosed(applicationContext)
    stopSelf()
  }

  override fun onDestroy() {
    running = null
    clock.removeCallbacks(look)
    buttons?.release()
    wakeLock?.takeIf { it.isHeld }?.release()
    wifiLock?.takeIf { it.isHeld }?.release()
    super.onDestroy()
  }

  private fun update(notice: JSONObject) {
    buttons?.update(notice.optJSONObject("media"))
    getSystemService(NotificationManager::class.java).notify(NOTIFICATION, build(notice))
  }

  /** The microphone may only be claimed once the user has allowed it. */
  private fun types(): Int {
    var types = ServiceInfo.FOREGROUND_SERVICE_TYPE_MEDIA_PLAYBACK
    val microphone = ContextCompat.checkSelfPermission(this, Manifest.permission.RECORD_AUDIO)
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R && microphone == PackageManager.PERMISSION_GRANTED) {
      types = types or ServiceInfo.FOREGROUND_SERVICE_TYPE_MICROPHONE
    }
    return types
  }

  private fun build(notice: JSONObject): Notification {
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
      // Named after the app: the title changes with the computer.
      val name = applicationInfo.loadLabel(packageManager)
      val channel = NotificationChannel(CHANNEL, name, NotificationManager.IMPORTANCE_LOW)
      getSystemService(NotificationManager::class.java).createNotificationChannel(channel)
    }
    val buttons = listOf(
      channelButton(notice, "mic", R.drawable.ic_n_mic, R.drawable.ic_n_mic_off, ACTION_MICROPHONE),
      channelButton(notice, "speaker", R.drawable.ic_n_speaker, R.drawable.ic_n_speaker_off, ACTION_SPEAKER),
      Button(notice.text("end"), notice.text("disconnect"), R.drawable.ic_n_power, Tone.DANGER, press(ACTION_DISCONNECT)),
    )
    return NotificationViews
      .build(this, CHANNEL, notice.text("title"), notice.text("text"), buttons, player(notice), notice.text("header"))
      .setOngoing(true)
      .build()
  }

  /** A switch of the Live screen; one the computer has blocked cannot be pressed. */
  private fun channelButton(notice: JSONObject, name: String, icon: Int, offIcon: Int, action: String): Button {
    val channel = notice.optJSONObject(name) ?: JSONObject()
    val on = channel.optBoolean("on")
    val press = if (channel.optBoolean("enabled")) press(action) else null
    return Button(channel.text("label"), channel.text("description"), if (on) icon else offIcon, if (on) Tone.ON else Tone.OFF, press)
  }

  private fun player(notice: JSONObject): Player? {
    val media = notice.optJSONObject("media") ?: return null
    val control = media.optBoolean("canControl")
    fun button(name: String, action: String) = media.text(name) to if (control) press(action) else null
    return Player(
      media.text("song"),
      media.text("title"),
      media.text("subtitle"),
      media.optBoolean("playing"),
      CoverArt.get(notice.text("art")) { pending?.let { running?.update(it) } },
      button("previous", ACTION_PREVIOUS),
      button("playPause", ACTION_PLAY_PAUSE),
      button("next", ACTION_NEXT),
    )
  }

  /** Starts this service with `action`. */
  private fun press(action: String): PendingIntent {
    val intent = Intent(this, SonduitService::class.java).setAction(action)
    return PendingIntent.getService(this, 1, intent, PendingIntent.FLAG_IMMUTABLE)
  }

  private fun acquireLocks() {
    if (wakeLock == null) {
      wakeLock = getSystemService(PowerManager::class.java)
        .newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "sonduit:link")
        .apply { acquire() }
    }
    if (wifiLock == null) {
      val mode = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
        WifiManager.WIFI_MODE_FULL_LOW_LATENCY
      } else {
        @Suppress("DEPRECATION") WifiManager.WIFI_MODE_FULL_HIGH_PERF
      }
      wifiLock = (applicationContext.getSystemService(Context.WIFI_SERVICE) as WifiManager)
        .createWifiLock(mode, "sonduit:link")
        .apply { acquire() }
    }
  }

  companion object {
    private const val CHANNEL = "link"
    private const val NOTIFICATION = 1
    /** Between looks at the link, as often as the web screen does by itself while out of sight. */
    private const val LOOK_MS = 1000L
    private const val ACTION_DISCONNECT = "dev.sonduit.app.DISCONNECT"
    private const val ACTION_MICROPHONE = "dev.sonduit.app.MICROPHONE"
    private const val ACTION_SPEAKER = "dev.sonduit.app.SPEAKER"
    private const val ACTION_PREVIOUS = "dev.sonduit.app.PREVIOUS"
    private const val ACTION_PLAY_PAUSE = "dev.sonduit.app.PLAY_PAUSE"
    private const val ACTION_NEXT = "dev.sonduit.app.NEXT"

    private var running: SonduitService? = null
    private var pending: JSONObject? = null

    /** Starts the service, or updates its notification. */
    fun show(context: Context, notice: JSONObject) {
      pending = notice
      // Android refuses to start a service from the background; a running one is only updated.
      running?.update(notice)
        ?: runCatching { ContextCompat.startForegroundService(context, Intent(context, SonduitService::class.java)) }
    }

    fun stop(context: Context) {
      pending = null
      context.stopService(Intent(context, SonduitService::class.java))
    }
  }
}
