package dev.sonduit.app

import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.os.Build
import androidx.core.app.NotificationCompat

/**
 * A notification whose button connects to the selected computer. It only opens the app, so nothing
 * has to stay running for it.
 */
object QuickConnect {
  const val ACTION = "dev.sonduit.app.CONNECT"
  private const val CHANNEL = "quick-connect"
  private const val NOTIFICATION = 2

  fun show(context: Context, title: String, text: String, connect: String) {
    val manager = context.getSystemService(NotificationManager::class.java)
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
      manager.createNotificationChannel(NotificationChannel(CHANNEL, connect, NotificationManager.IMPORTANCE_LOW))
    }
    val open = PendingIntent.getActivity(
      context, 0, Intent(context, MainActivity::class.java), PendingIntent.FLAG_IMMUTABLE,
    )
    val press = PendingIntent.getActivity(
      context, NOTIFICATION, Intent(context, MainActivity::class.java).setAction(ACTION), PendingIntent.FLAG_IMMUTABLE,
    )
    val notification = NotificationCompat.Builder(context, CHANNEL)
      .setSmallIcon(R.drawable.ic_stat_sonduit)
      .setContentTitle(title)
      .setContentText(text)
      .setContentIntent(open)
      .setOngoing(true)
      .setOnlyAlertOnce(true)
      .addAction(0, connect, press)
      .build()
    manager.notify(NOTIFICATION, notification)
  }

  fun hide(context: Context) {
    context.getSystemService(NotificationManager::class.java).cancel(NOTIFICATION)
  }
}
