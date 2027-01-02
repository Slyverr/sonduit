package dev.sonduit.app

import android.content.Context
import org.json.JSONObject

/**
 * Lets the user connect while the app is not on screen: from a notification with a button, or when
 * the computer asks. [ListenService] does both, whenever there is neither the app nor a link to look at.
 */
object QuickConnect {
  fun action(context: Context) = "${context.packageName}.CONNECT"

  /** The id of the computer to connect to; the selected one without it. */
  const val HOST = "host"

  /** What the notifications say; null while the user has this switched off. */
  private var notice: JSONObject? = null
  private var linked = false
  private var onScreen = false

  /** What the web screen says of the switch and the link. */
  fun update(context: Context, notice: JSONObject?, linked: Boolean) {
    this.notice = notice
    this.linked = linked
    settle(context)
  }

  fun appShown(context: Context) {
    onScreen = true
    ListenService.dismissRequest(context)
    settle(context)
  }

  fun appHidden(context: Context) {
    onScreen = false
    settle(context)
  }

  /** The app is closing, which ends the link without the web screen to tell. */
  fun appClosed(context: Context) {
    onScreen = false
    linked = false
    settle(context)
  }

  private fun settle(context: Context) {
    val notice = notice
    if (notice != null && !linked && !onScreen) ListenService.start(context, notice) else ListenService.stop(context)
  }
}
