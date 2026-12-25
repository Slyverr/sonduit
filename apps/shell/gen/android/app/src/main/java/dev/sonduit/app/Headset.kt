package dev.sonduit.app

import android.content.Context
import android.media.AudioDeviceCallback
import android.media.AudioDeviceInfo
import android.media.AudioManager
import android.os.Handler
import android.os.Looper

/**
 * Tells whether the phone plays into a headset, which its microphone cannot hear. Only what is
 * certainly worn counts: a plain headphone jack or Bluetooth music output may be a loudspeaker.
 * Main thread only.
 */
class Headset(context: Context, private val onChange: (Boolean) -> Unit) {
  private val audio = context.getSystemService(AudioManager::class.java)

  private val devices = object : AudioDeviceCallback() {
    override fun onAudioDevicesAdded(added: Array<AudioDeviceInfo>) = report()

    override fun onAudioDevicesRemoved(removed: Array<AudioDeviceInfo>) = report()
  }

  /** Android calls back at once with the devices there are, so this also reports the present state. */
  fun start() {
    audio.unregisterAudioDeviceCallback(devices)
    audio.registerAudioDeviceCallback(devices, Handler(Looper.getMainLooper()))
  }

  fun stop() = audio.unregisterAudioDeviceCallback(devices)

  private fun report() {
    val attached = audio.getDevices(AudioManager.GET_DEVICES_OUTPUTS).map { it.type } - BUILT_IN
    onChange(attached.isNotEmpty() && WORN.containsAll(attached))
  }

  private companion object {
    val BUILT_IN = setOf(
      AudioDeviceInfo.TYPE_BUILTIN_SPEAKER,
      AudioDeviceInfo.TYPE_BUILTIN_SPEAKER_SAFE,
      AudioDeviceInfo.TYPE_BUILTIN_EARPIECE,
      AudioDeviceInfo.TYPE_TELEPHONY,
    )
    val WORN = setOf(
      AudioDeviceInfo.TYPE_WIRED_HEADSET,
      AudioDeviceInfo.TYPE_USB_HEADSET,
      AudioDeviceInfo.TYPE_BLE_HEADSET,
      AudioDeviceInfo.TYPE_HEARING_AID,
    )
  }
}
