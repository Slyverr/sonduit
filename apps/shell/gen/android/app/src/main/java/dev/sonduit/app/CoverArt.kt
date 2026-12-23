package dev.sonduit.app

import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.BitmapShader
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.Shader
import android.media.ThumbnailUtils
import android.os.Handler
import android.os.Looper
import android.util.Base64
import java.io.ByteArrayOutputStream
import java.net.URL
import kotlin.concurrent.thread

/**
 * The notification's cover: a `data:` address for one the app fetched sealed from the computer, or
 * a web address. Only the last one is kept.
 */
object CoverArt {
  private const val SIZE = 132
  private const val CORNER = 24f
  private const val MOST_BYTES = 4 * 1024 * 1024

  private var address = ""
  private var cover: Bitmap? = null

  /** The cover if it is at hand; a web address is downloaded, and `ready` called once it is. */
  fun get(art: String, ready: () -> Unit): Bitmap? {
    if (art == address) return cover
    address = art
    cover = null
    if (art.startsWith("data:")) {
      cover = decode(runCatching { Base64.decode(art.substringAfter(','), Base64.DEFAULT) }.getOrNull())
    } else if (art.startsWith("https://") || art.startsWith("http://")) {
      thread {
        val image = decode(runCatching { download(art) }.getOrNull())
        Handler(Looper.getMainLooper()).post {
          if (address == art && image != null) {
            cover = image
            ready()
          }
        }
      }
    }
    return cover
  }

  private fun download(art: String): ByteArray? {
    val connection = URL(art).openConnection()
    connection.connectTimeout = 4000
    connection.readTimeout = 6000
    connection.getInputStream().use { input ->
      val bytes = ByteArrayOutputStream()
      val chunk = ByteArray(16 * 1024)
      while (true) {
        val read = input.read(chunk)
        if (read < 0) return bytes.toByteArray()
        bytes.write(chunk, 0, read)
        if (bytes.size() > MOST_BYTES) return null
      }
    }
  }

  /** Cropped to a square with rounded corners. */
  private fun decode(bytes: ByteArray?): Bitmap? {
    if (bytes == null || bytes.size > MOST_BYTES) return null
    // Measured first, so a huge picture is not unpacked whole.
    val options = BitmapFactory.Options().apply { inJustDecodeBounds = true }
    BitmapFactory.decodeByteArray(bytes, 0, bytes.size, options)
    options.inSampleSize = maxOf(1, minOf(options.outWidth, options.outHeight) / SIZE)
    options.inJustDecodeBounds = false
    val source = BitmapFactory.decodeByteArray(bytes, 0, bytes.size, options) ?: return null
    val square = ThumbnailUtils.extractThumbnail(source, SIZE, SIZE)
    val rounded = Bitmap.createBitmap(SIZE, SIZE, Bitmap.Config.ARGB_8888)
    val paint = Paint(Paint.ANTI_ALIAS_FLAG)
    paint.shader = BitmapShader(square, Shader.TileMode.CLAMP, Shader.TileMode.CLAMP)
    Canvas(rounded).drawRoundRect(0f, 0f, SIZE.toFloat(), SIZE.toFloat(), CORNER, CORNER, paint)
    return rounded
  }
}
