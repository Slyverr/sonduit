package dev.sonduit.app

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Context
import android.graphics.Bitmap
import android.os.Build
import android.view.View
import android.widget.RemoteViews
import androidx.core.app.NotificationCompat
import androidx.core.content.ContextCompat
import org.json.JSONObject

/** How a button is tinted. */
enum class Tone(val background: Int, val foreground: Int) {
  ON(R.drawable.notif_btn_on, R.color.sonduit_notif_on_fg),
  OFF(R.drawable.notif_btn_off, R.color.sonduit_notif_off_fg),
  DANGER(R.drawable.notif_btn_danger, R.color.sonduit_notif_danger_fg),
}

/** One button of the row, spoken as `description`; without a press it only shows a state. */
data class Button(val label: String, val description: String, val icon: Int, val tone: Tone, val press: PendingIntent?)

/** The computer's player, as far as the computer lets this phone see and control it. */
data class Player(
  /** What is playing, for the collapsed view; empty when unknown. */
  val song: String,
  val title: String,
  val subtitle: String,
  val playing: Boolean,
  val cover: Bitmap?,
  /** Spoken names of the three buttons. */
  val previous: Pair<String, PendingIntent?>,
  val playPause: Pair<String, PendingIntent?>,
  val next: Pair<String, PendingIntent?>,
)

/**
 * Creates the channel `id` of a notification that only stands for something running, so it adds nothing to
 * the count on the app's icon. Android keeps that choice as a channel was first made, so `before`, the
 * channel of older versions, which did count, is deleted.
 */
fun createQuietChannel(context: Context, id: String, name: CharSequence, before: String) {
  if (Build.VERSION.SDK_INT < Build.VERSION_CODES.O) return
  val channel = NotificationChannel(id, name, NotificationManager.IMPORTANCE_LOW).apply { setShowBadge(false) }
  val manager = context.getSystemService(NotificationManager::class.java)
  manager.createNotificationChannel(channel)
  manager.deleteNotificationChannel(before)
}

/** The app's own notification layout, inside the system's header. */
object NotificationViews {
  private val SLOTS = listOf(
    Triple(R.id.n_btn1, R.id.n_ic1, R.id.n_lb1),
    Triple(R.id.n_btn2, R.id.n_ic2, R.id.n_lb2),
    Triple(R.id.n_btn3, R.id.n_ic3, R.id.n_lb3),
  )

  fun build(
    context: Context,
    channel: String,
    title: String,
    text: String,
    buttons: List<Button>,
    player: Player? = null,
    /** Beside the app's name, in the system's header. */
    header: String? = null,
  ): NotificationCompat.Builder {
    val small = RemoteViews(context.packageName, R.layout.notif_status_collapsed)
    val song = player?.song?.takeIf { it.isNotEmpty() }
    line(small, R.id.n_title, song?.let { "♪ $it" } ?: title)
    line(small, R.id.n_text, text.ifEmpty { song?.let { player?.subtitle }.orEmpty() })

    val big = RemoteViews(context.packageName, R.layout.notif_status_expanded)
    // With a header the computer is already named there.
    line(big, R.id.n_text, if (header == null) "$title · $text" else text)
    SLOTS.forEachIndexed { index, (slot, icon, label) ->
      val button = buttons.getOrNull(index)
      big.setViewVisibility(slot, if (button == null) View.GONE else View.VISIBLE)
      if (button == null) return@forEachIndexed
      val color = ContextCompat.getColor(context, button.tone.foreground)
      big.setInt(slot, "setBackgroundResource", button.tone.background)
      big.setImageViewResource(icon, button.icon)
      big.setInt(icon, "setColorFilter", color)
      big.setTextViewText(label, button.label)
      big.setTextColor(label, color)
      big.setContentDescription(slot, button.description)
      button.press?.let { big.setOnClickPendingIntent(slot, it) }
    }

    if (player != null) {
      val control = ContextCompat.getColor(context, R.color.sonduit_notif_ctl_fg)
      val accent = ContextCompat.getColor(context, R.color.sonduit_notif_on_fg)
      val icon = if (player.playing) R.drawable.ic_n_pause else R.drawable.ic_n_play
      big.setViewVisibility(R.id.n_np, View.VISIBLE)
      big.setTextViewText(R.id.n_np_title, player.title)
      big.setTextViewText(R.id.n_np_sub, player.subtitle)
      player.cover?.let {
        big.setImageViewBitmap(R.id.n_cover, it)
        big.setViewVisibility(R.id.n_cover, View.VISIBLE)
      }
      media(big, R.id.n_prev, R.drawable.ic_n_prev, control, player.previous)
      media(big, R.id.n_play, icon, accent, player.playPause)
      media(big, R.id.n_next, R.drawable.ic_n_next, control, player.next)
      if (player.playPause.second != null) {
        small.setViewVisibility(R.id.n_c_play, View.VISIBLE)
        media(small, R.id.n_c_play, icon, accent, player.playPause)
      }
    }

    val open = PendingIntent.getActivity(
      context, 0, android.content.Intent(context, MainActivity::class.java), PendingIntent.FLAG_IMMUTABLE,
    )
    return NotificationCompat.Builder(context, channel)
      .setSmallIcon(R.drawable.ic_stat_sonduit)
      .setColor(0xFF0284C7.toInt())
      .setContentTitle(title)
      .setContentText(text)
      .setSubText(header)
      .setStyle(NotificationCompat.DecoratedCustomViewStyle())
      .setCustomContentView(small)
      .setCustomBigContentView(big)
      .setContentIntent(open)
      .setCategory(Notification.CATEGORY_SERVICE)
      .setOnlyAlertOnce(true)
      .setPriority(NotificationCompat.PRIORITY_LOW)
      .setShowWhen(false)
  }

  /** A line of text, gone when there is nothing to say. */
  private fun line(views: RemoteViews, id: Int, text: String) {
    views.setTextViewText(id, text)
    views.setViewVisibility(id, if (text.isEmpty()) View.GONE else View.VISIBLE)
  }

  /** A player button, dimmed when the computer does not let this phone press it. */
  private fun media(views: RemoteViews, id: Int, icon: Int, color: Int, button: Pair<String, PendingIntent?>) {
    val (name, press) = button
    views.setImageViewResource(id, icon)
    views.setInt(id, "setColorFilter", if (press == null) color and 0x00FFFFFF or 0x55000000 else color)
    views.setContentDescription(id, name)
    press?.let { views.setOnClickPendingIntent(id, it) }
  }
}

/** A string of the object, empty when it is absent. */
fun JSONObject.text(name: String): String = optString(name, "")
