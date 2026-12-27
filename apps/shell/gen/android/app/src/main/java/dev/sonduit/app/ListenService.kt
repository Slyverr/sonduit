package dev.sonduit.app

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import android.os.Build
import android.os.IBinder
import android.os.PowerManager
import androidx.core.app.NotificationCompat
import androidx.core.app.ServiceCompat
import androidx.core.content.ContextCompat
import java.io.File
import kotlin.concurrent.thread
import org.json.JSONObject

/**
 * Behind the quick-connect notification: tells the paired computers that the phone is there, and shows a
 * notification when one asks it to connect. It runs in a process of its own, because the app's ends with
 * its window, and takes no wake lock: with the screen off it looks whenever the phone is awake.
 */
class ListenService : Service() {
  @Volatile
  private var notice = JSONObject()
  private var listener: Thread? = null

  override fun onBind(intent: Intent?): IBinder? = null

  override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
    notice = JSONObject(intent?.getStringExtra(NOTICE) ?: "{}")
    val shown = runCatching {
      ServiceCompat.startForeground(
        this, OFFER, offer(this, notice), ServiceInfo.FOREGROUND_SERVICE_TYPE_CONNECTED_DEVICE,
      )
    }
    // Android may not let it come back by itself after ending it.
    if (shown.isFailure) {
      stopSelf()
      return START_NOT_STICKY
    }

    if (listener == null) listener = thread(name = "listen") { listen() }
    return START_REDELIVER_INTENT
  }

  override fun onDestroy() {
    listener?.interrupt()
    super.onDestroy()
  }

  private fun listen() {
    System.loadLibrary("sonduit_app_lib")
    val pairings = File(dataDir, "hosts.json").path
    val power = getSystemService(PowerManager::class.java)
    try {
      while (!Thread.interrupted()) {
        announce(pairings)?.let { ask(JSONObject(it)) }
        Thread.sleep(if (power.isInteractive) AWAKE_MS else ASLEEP_MS)
      }
    } catch (_: InterruptedException) {
      // The service has ended.
    }
  }

  /** Shows that `computer` asks to connect. It is gone after a while, as the request is. */
  private fun ask(computer: JSONObject) {
    val manager = getSystemService(NotificationManager::class.java)
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
      manager.createNotificationChannel(
        NotificationChannel(REQUESTS, notice.text("requests"), NotificationManager.IMPORTANCE_HIGH),
      )
    }
    val connect = connect(this, REQUEST, computer.text("id"))
    val notification = NotificationCompat.Builder(this, REQUESTS)
      .setSmallIcon(R.drawable.ic_stat_sonduit)
      .setColor(ContextCompat.getColor(this, R.color.sonduit_notif_on_fg))
      .setContentTitle(notice.text("ask").replace("{host}", computer.text("name")))
      .setContentText(notice.text("askBody"))
      .setContentIntent(connect)
      .addAction(R.drawable.ic_n_power, notice.text("connect"), connect)
      .setPriority(NotificationCompat.PRIORITY_HIGH)
      .setAutoCancel(true)
      .setTimeoutAfter(REQUEST_MS)
      .build()
    manager.notify(REQUEST, notification)
  }

  companion object {
    private const val NOTICE = "notice"
    private const val OFFERS = "quick-connect"
    private const val REQUESTS = "connect-request"
    private const val OFFER = 2
    private const val REQUEST = 3
    /** Between announcements. The computer forgets a phone that is silent for 12 seconds. */
    private const val AWAKE_MS = 5_000L
    private const val ASLEEP_MS = 10_000L
    private const val REQUEST_MS = 60_000L

    /** Tells the computers in the file `pairings` that the phone is there: `{ id, name }` of one asking to connect. */
    @JvmStatic
    private external fun announce(pairings: String): String?

    fun start(context: Context, notice: JSONObject) {
      val intent = Intent(context, ListenService::class.java).putExtra(NOTICE, notice.toString())
      // Not allowed long after the app was on screen: the notification still offers to connect.
      runCatching { ContextCompat.startForegroundService(context, intent) }
        .onFailure { context.getSystemService(NotificationManager::class.java).notify(OFFER, offer(context, notice)) }
    }

    fun stop(context: Context) {
      context.stopService(Intent(context, ListenService::class.java))
      context.getSystemService(NotificationManager::class.java).cancel(OFFER)
    }

    fun dismissRequest(context: Context) {
      context.getSystemService(NotificationManager::class.java).cancel(REQUEST)
    }

    /** The notification with a button that connects to the selected computer. */
    private fun offer(context: Context, notice: JSONObject): Notification {
      val label = notice.text("connect")
      if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
        context.getSystemService(NotificationManager::class.java)
          .createNotificationChannel(NotificationChannel(OFFERS, label, NotificationManager.IMPORTANCE_LOW))
      }
      val button = Button(label, label, R.drawable.ic_n_power, Tone.ON, connect(context, OFFER, null))
      return NotificationViews.build(context, OFFERS, notice.text("title"), notice.text("text"), listOf(button))
        .setOngoing(true)
        .build()
    }

    /** Opens the app to connect to the computer `host`, or the selected one. */
    private fun connect(context: Context, code: Int, host: String?): PendingIntent {
      val intent = Intent(context, MainActivity::class.java).setAction(QuickConnect.ACTION).putExtra(QuickConnect.HOST, host)
      return PendingIntent.getActivity(
        context, code, intent, PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
      )
    }
  }
}
