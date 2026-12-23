package dev.sonduit.app

import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.os.Build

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
    val press = PendingIntent.getActivity(
      context, NOTIFICATION, Intent(context, MainActivity::class.java).setAction(ACTION), PendingIntent.FLAG_IMMUTABLE,
    )
    val button = Button(connect, connect, R.drawable.ic_n_power, Tone.ON, press)
    val notification = NotificationViews.build(context, CHANNEL, title, text, listOf(button))
      .setOngoing(true)
      .build()
    manager.notify(NOTIFICATION, notification)
  }

  fun hide(context: Context) {
    context.getSystemService(NotificationManager::class.java).cancel(NOTIFICATION)
  }
}
