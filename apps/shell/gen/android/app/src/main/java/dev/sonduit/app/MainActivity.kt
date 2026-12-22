package dev.sonduit.app

import android.Manifest
import android.content.pm.PackageManager
import android.os.Bundle
import androidx.activity.enableEdgeToEdge
import androidx.core.app.ActivityCompat
import androidx.core.content.ContextCompat

class MainActivity : TauriActivity() {
  override fun onCreate(savedInstanceState: Bundle?) {
    enableEdgeToEdge()
    super.onCreate(savedInstanceState)
    // Asked up front: the audio engine is native code, which cannot ask.
    val microphone = Manifest.permission.RECORD_AUDIO
    if (ContextCompat.checkSelfPermission(this, microphone) != PackageManager.PERMISSION_GRANTED) {
      ActivityCompat.requestPermissions(this, arrayOf(microphone), 1)
    }
  }
}
