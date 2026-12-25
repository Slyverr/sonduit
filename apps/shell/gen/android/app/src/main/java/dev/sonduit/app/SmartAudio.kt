package dev.sonduit.app

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.media.AudioAttributes
import android.media.AudioManager
import android.media.AudioPlaybackConfiguration
import android.media.AudioRecordingConfiguration
import android.media.MediaRecorder
import android.os.Build
import android.os.Handler
import android.os.Looper
import androidx.core.content.ContextCompat
import org.json.JSONObject

/**
 * Watches what else the phone is doing with audio, so Sonduit can step aside instead of fighting it.
 * The web screen decides what each decision means (apps/web/src/lib/audio-policy.js).
 *
 *  - speaker: another app plays media, a game, an alarm or a call: "pause". Navigation, the
 *    assistant or accessibility speech: "duck". Notification and touch sounds are ignored.
 *  - microphone: Android gave it to another app and silences ours: "pause".
 *  - a phone call, or ringing, pauses both. A call in an app gets the microphone, and lowers the
 *    speaker: its player runs all through the call, and Android does not tell when it is silent.
 *  - unplugged headphones and a low battery are passed on as one-off events.
 *
 * It yields quickly and resumes slowly, so a change of track does not flap. Main thread only.
 */
class SmartAudio(
  private val context: Context,
  private val onDecision: (String) -> Unit,
  private val onEvent: (String) -> Unit,
) {
  private data class Decision(val state: String, val why: String)

  /** One direction, with its own delays before yielding and resuming. */
  private inner class Direction(private val yieldMs: Long, private val resumeMs: Long) {
    var shown = PLAY
      private set
    private var pending: Decision? = null
    private val settle = Runnable {
      pending?.let {
        shown = it
        pending = null
        publish()
      }
    }

    fun offer(target: Decision) {
      if (target == pending) return
      main.removeCallbacks(settle)
      pending = null
      if (target == shown) return
      pending = target
      main.postDelayed(settle, if (strength(target) >= strength(shown)) yieldMs else resumeMs)
    }

    /** Takes a state at once. */
    fun set(target: Decision) {
      main.removeCallbacks(settle)
      pending = null
      shown = target
    }

    private fun strength(decision: Decision) = when (decision.state) {
      "pause" -> 2
      "duck" -> 1
      else -> 0
    }
  }

  private val main = Handler(Looper.getMainLooper())
  private val audio = context.getSystemService(AudioManager::class.java)
  private val speaker = Direction(yieldMs = 250, resumeMs = 1500)
  private val microphone = Direction(yieldMs = 300, resumeMs = 800)

  private var running = false
  private var inCall = false
  private var inAppCall = false
  private var othersListening = false
  private var othersPlaying = false
  private var othersSpeaking = false
  private var micSilenced = false
  private var micAlone = false

  private val playback = object : AudioManager.AudioPlaybackCallback() {
    override fun onPlaybackConfigChanged(configs: MutableList<AudioPlaybackConfiguration>) {
      readPlayback(configs)
      evaluate()
    }
  }

  private val recording = object : AudioManager.AudioRecordingCallback() {
    override fun onRecordingConfigChanged(configs: MutableList<AudioRecordingConfiguration>) {
      readRecording(configs)
      evaluate()
    }
  }

  private val modeListener: Any? =
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
      AudioManager.OnModeChangedListener {
        readMode()
        evaluate()
      }
    } else {
      null
    }

  /** Android tells of mode changes only from 12 on. */
  private val modePoll = object : Runnable {
    override fun run() {
      readMode()
      evaluate()
      main.postDelayed(this, 1500)
    }
  }

  private val events = object : BroadcastReceiver() {
    override fun onReceive(received: Context?, intent: Intent?) {
      when (intent?.action) {
        AudioManager.ACTION_AUDIO_BECOMING_NOISY -> onEvent("noisy")
        Intent.ACTION_BATTERY_LOW -> onEvent("lowBattery")
      }
    }
  }

  fun start() {
    if (running) return
    running = true
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
      audio.registerAudioPlaybackCallback(playback, main)
      readPlayback(audio.activePlaybackConfigurations)
    }
    audio.registerAudioRecordingCallback(recording, main)
    readRecording(audio.activeRecordingConfigurations)
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
      audio.addOnModeChangedListener(
        ContextCompat.getMainExecutor(context),
        modeListener as AudioManager.OnModeChangedListener,
      )
    } else {
      main.postDelayed(modePoll, 1500)
    }
    readMode()
    val filter = IntentFilter().apply {
      addAction(AudioManager.ACTION_AUDIO_BECOMING_NOISY)
      addAction(Intent.ACTION_BATTERY_LOW)
    }
    ContextCompat.registerReceiver(context, events, filter, ContextCompat.RECEIVER_NOT_EXPORTED)
    // Without delay, so connecting while another app plays starts paused.
    speaker.set(speakerDecision())
    microphone.set(microphoneDecision())
    publish()
  }

  fun stop() {
    if (!running) return
    running = false
    main.removeCallbacksAndMessages(null)
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) audio.unregisterAudioPlaybackCallback(playback)
    audio.unregisterAudioRecordingCallback(recording)
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
      audio.removeOnModeChangedListener(modeListener as AudioManager.OnModeChangedListener)
    }
    context.unregisterReceiver(events)
    speaker.set(PLAY)
    microphone.set(PLAY)
  }

  private fun readPlayback(configs: List<AudioPlaybackConfiguration>) {
    // Our own speaker stream plays as media: skip exactly one of those.
    var ownSkipped = false
    othersPlaying = false
    othersSpeaking = false
    for (config in configs) {
      val usage = config.audioAttributes.usage
      if (usage == AudioAttributes.USAGE_MEDIA && !ownSkipped) {
        ownSkipped = true
        continue
      }
      when (usage) {
        AudioAttributes.USAGE_NOTIFICATION,
        AudioAttributes.USAGE_NOTIFICATION_COMMUNICATION_REQUEST,
        AudioAttributes.USAGE_NOTIFICATION_COMMUNICATION_INSTANT,
        AudioAttributes.USAGE_NOTIFICATION_COMMUNICATION_DELAYED,
        AudioAttributes.USAGE_ASSISTANCE_SONIFICATION,
        AudioAttributes.USAGE_VOICE_COMMUNICATION_SIGNALLING,
        -> {}
        AudioAttributes.USAGE_ASSISTANCE_NAVIGATION_GUIDANCE,
        AudioAttributes.USAGE_ASSISTANCE_ACCESSIBILITY,
        USAGE_ASSISTANT,
        -> othersSpeaking = true
        // From 1000 up are the system's own announcements.
        else -> if (usage >= 1000) othersSpeaking = true else othersPlaying = true
      }
    }
  }

  private fun readRecording(configs: List<AudioRecordingConfiguration>) {
    if (Build.VERSION.SDK_INT < Build.VERSION_CODES.Q) return
    // Our capture is one of these two, with echo cancellation on or off. Android does not say whose a
    // recording is, so this may be another app's: the app believes it only while its own capture
    // gives nothing but zeros.
    val mayBeOurs = configs.filter {
      it.clientAudioSource == MediaRecorder.AudioSource.VOICE_COMMUNICATION ||
        it.clientAudioSource == MediaRecorder.AudioSource.MIC
    }
    micSilenced = mayBeOurs.any { it.isClientSilenced }
    micAlone = configs.size <= 1
    othersListening = configs.any { it.clientAudioSource == MediaRecorder.AudioSource.VOICE_RECOGNITION }
  }

  private fun readMode() {
    val mode = audio.mode
    inAppCall = mode == AudioManager.MODE_IN_COMMUNICATION
    inCall = mode != AudioManager.MODE_NORMAL && !inAppCall
  }

  /** Voice assistants talk without telling Android of a call: they play and listen at once. */
  private fun inConversation() = inAppCall || (othersPlaying && othersListening)

  private fun speakerDecision() = when {
    inCall -> Decision("pause", "call")
    inConversation() -> Decision("duck", "call")
    othersPlaying -> Decision("pause", "media")
    othersSpeaking -> Decision("duck", "duck")
    else -> PLAY
  }

  private fun microphoneDecision() = when {
    inCall || inConversation() -> Decision("pause", "call")
    // Silenced with nobody else recording: the privacy switch, or Android's own rules.
    micSilenced -> Decision("pause", if (micAlone) "blocked" else "recording")
    else -> PLAY
  }

  private fun evaluate() {
    if (!running) return
    speaker.offer(speakerDecision())
    microphone.offer(microphoneDecision())
  }

  private fun publish() {
    onDecision(
      JSONObject()
        .put("spk", speaker.shown.state)
        .put("spkWhy", speaker.shown.why)
        .put("mic", microphone.shown.state)
        .put("micWhy", microphone.shown.why)
        .toString(),
    )
  }

  private companion object {
    /** AudioAttributes.USAGE_ASSISTANT, named only from Android 8. */
    const val USAGE_ASSISTANT = 16
    val PLAY = Decision("play", "")
  }
}
