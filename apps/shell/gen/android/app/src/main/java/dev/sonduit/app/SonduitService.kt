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
import android.os.IBinder
import android.os.PowerManager
import androidx.core.app.NotificationCompat
import androidx.core.app.ServiceCompat
import androidx.core.content.ContextCompat

/** What the notification says; the web screen supplies it in the user's language. */
data class LinkNotice(val title: String, val text: String, val disconnect: String)

/**
 * Keeps the app's process, microphone and network alive while a link is up, so audio goes on
 * with the screen off or another app in front. The audio itself runs in the app's native code.
 */
class SonduitService : Service() {
  private var wakeLock: PowerManager.WakeLock? = null
  private var wifiLock: WifiManager.WifiLock? = null

  override fun onBind(intent: Intent?): IBinder? = null

  override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
    if (intent?.action == ACTION_DISCONNECT) {
      MainActivity.disconnect()
      return START_NOT_STICKY
    }
    val notice = pending
    if (notice == null) {
      stopSelf()
      return START_NOT_STICKY
    }
    running = this
    ServiceCompat.startForeground(this, NOTIFICATION, build(notice), types())
    acquireLocks()
    return START_NOT_STICKY
  }

  // Swiping the app away ends the link, so nothing is left running unseen.
  override fun onTaskRemoved(rootIntent: Intent?) {
    stopSelf()
  }

  override fun onDestroy() {
    running = null
    wakeLock?.takeIf { it.isHeld }?.release()
    wifiLock?.takeIf { it.isHeld }?.release()
    super.onDestroy()
  }

  private fun update(notice: LinkNotice) {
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

  private fun build(notice: LinkNotice): Notification {
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
      val channel = NotificationChannel(CHANNEL, notice.title, NotificationManager.IMPORTANCE_LOW)
      getSystemService(NotificationManager::class.java).createNotificationChannel(channel)
    }
    val open = PendingIntent.getActivity(
      this, 0, Intent(this, MainActivity::class.java), PendingIntent.FLAG_IMMUTABLE,
    )
    val disconnect = PendingIntent.getService(
      this, 1, Intent(this, SonduitService::class.java).setAction(ACTION_DISCONNECT), PendingIntent.FLAG_IMMUTABLE,
    )
    return NotificationCompat.Builder(this, CHANNEL)
      .setSmallIcon(R.drawable.ic_stat_sonduit)
      .setContentTitle(notice.title)
      .setContentText(notice.text)
      .setContentIntent(open)
      .setOngoing(true)
      .setOnlyAlertOnce(true)
      .addAction(0, notice.disconnect, disconnect)
      .build()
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
    private const val ACTION_DISCONNECT = "dev.sonduit.app.DISCONNECT"

    private var running: SonduitService? = null
    private var pending: LinkNotice? = null

    /** Starts the service, or updates its notification. */
    fun show(context: Context, notice: LinkNotice) {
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
