package dev.sonduit.app

import android.content.Context
import android.media.MediaMetadata
import android.media.session.MediaSession
import android.media.session.PlaybackState
import android.os.Handler
import android.os.Looper
import org.json.JSONObject

/**
 * Lets the buttons of headphones control the computer's player. Android hands them to the app that
 * played last, if it has an active media session. Without permission to control the player there is
 * none, so the phone's own players get them. Main thread only.
 */
class MediaButtons(context: Context, private val press: (String) -> Unit) {
  private var playing = false

  private val buttons = object : MediaSession.Callback() {
    // Headphones ask for one or the other, some by themselves when taken off; the computer only
    // knows how to switch between them.
    override fun onPlay() {
      if (!playing) press("playpause")
    }

    override fun onPause() {
      if (playing) press("playpause")
    }

    override fun onStop() = onPause()

    override fun onSkipToNext() = press("next")

    override fun onSkipToPrevious() = press("previous")
  }

  private val session = MediaSession(context, "sonduit").apply {
    setCallback(buttons, Handler(Looper.getMainLooper()))
  }

  /** `media` is the notice's player, null when the computer offers none. */
  fun update(media: JSONObject?) {
    if (media == null || !media.optBoolean("canControl")) {
      session.isActive = false
      return
    }
    playing = media.optBoolean("playing")

    val state = if (playing) PlaybackState.STATE_PLAYING else PlaybackState.STATE_PAUSED
    session.setPlaybackState(
      PlaybackState.Builder()
        .setActions(ACTIONS)
        .setState(state, PlaybackState.PLAYBACK_POSITION_UNKNOWN, if (playing) 1f else 0f)
        .build(),
    )
    // Shown by headphones and cars with a screen.
    session.setMetadata(
      MediaMetadata.Builder()
        .putString(MediaMetadata.METADATA_KEY_TITLE, media.optString("title"))
        .putString(MediaMetadata.METADATA_KEY_ARTIST, media.optString("subtitle"))
        .build(),
    )
    session.isActive = true
  }

  fun release() = session.release()

  private companion object {
    const val ACTIONS = PlaybackState.ACTION_PLAY or
      PlaybackState.ACTION_PAUSE or
      PlaybackState.ACTION_PLAY_PAUSE or
      PlaybackState.ACTION_STOP or
      PlaybackState.ACTION_SKIP_TO_NEXT or
      PlaybackState.ACTION_SKIP_TO_PREVIOUS
  }
}
