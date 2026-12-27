package dev.sonduit.app

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.media.AudioDeviceCallback
import android.media.AudioDeviceInfo
import android.media.AudioManager
import android.os.Handler
import android.os.Looper
import androidx.core.content.ContextCompat

/**
 * Tells what the phone plays into: `attached`, anything besides itself; `worn`, a headset its microphone cannot hear, and `bluetooth`,
 * which adds delay. Only what is certainly worn counts: a plain headphone jack or Bluetooth music
 * output may be a loudspeaker. `onGone` comes when headphones are taken away and the sound is about to
 * come out of the phone itself. Main thread only.
 */
class Headset(
  private val context: Context,
  private val onChange: (attached: Boolean, worn: Boolean, bluetooth: Boolean) -> Unit,
  private val onGone: () -> Unit,
) {
  private val audio = context.getSystemService(AudioManager::class.java)

  private val devices = object : AudioDeviceCallback() {
    override fun onAudioDevicesAdded(added: Array<AudioDeviceInfo>) = report()

    override fun onAudioDevicesRemoved(removed: Array<AudioDeviceInfo>) = report()
  }

  private val noisy = object : BroadcastReceiver() {
    override fun onReceive(received: Context?, intent: Intent?) = onGone()
  }
  private var listening = false

  /** Android calls back at once with the devices there are, so this also reports the present state. */
  fun start() {
    audio.unregisterAudioDeviceCallback(devices)
    audio.registerAudioDeviceCallback(devices, Handler(Looper.getMainLooper()))

    if (listening) return
    listening = true
    val filter = IntentFilter(AudioManager.ACTION_AUDIO_BECOMING_NOISY)
    ContextCompat.registerReceiver(context, noisy, filter, ContextCompat.RECEIVER_NOT_EXPORTED)
  }

  fun stop() {
    audio.unregisterAudioDeviceCallback(devices)
    if (listening) context.unregisterReceiver(noisy)
    listening = false
  }

  private fun report() {
    val attached = audio.getDevices(AudioManager.GET_DEVICES_OUTPUTS).map { it.type } - IGNORED
    fun only(kind: Set<Int>) = attached.isNotEmpty() && kind.containsAll(attached)

    onChange(attached.isNotEmpty(), only(WORN), only(BLUETOOTH))
  }

  private companion object {
    /** Built in, or for calls only. Some phones always list their FM radio. */
    val IGNORED = setOf(
      AudioDeviceInfo.TYPE_BUILTIN_SPEAKER,
      AudioDeviceInfo.TYPE_BUILTIN_SPEAKER_SAFE,
      AudioDeviceInfo.TYPE_BUILTIN_EARPIECE,
      AudioDeviceInfo.TYPE_TELEPHONY,
      AudioDeviceInfo.TYPE_FM,
      AudioDeviceInfo.TYPE_BLUETOOTH_SCO,
    )
    val WORN = setOf(
      AudioDeviceInfo.TYPE_WIRED_HEADSET,
      AudioDeviceInfo.TYPE_USB_HEADSET,
      AudioDeviceInfo.TYPE_BLE_HEADSET,
      AudioDeviceInfo.TYPE_HEARING_AID,
    )
    val BLUETOOTH = setOf(
      AudioDeviceInfo.TYPE_BLUETOOTH_A2DP,
      AudioDeviceInfo.TYPE_BLE_HEADSET,
      AudioDeviceInfo.TYPE_BLE_SPEAKER,
    )
  }
}
