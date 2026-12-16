// 16 kHz mono PCM from the microphone, kept in memory only and overwritten after use.
package com.microhealth.taccare.plugin

import android.annotation.SuppressLint
import android.media.AudioFormat
import android.media.AudioRecord
import android.media.MediaRecorder
import java.io.ByteArrayOutputStream
import kotlin.concurrent.thread
import kotlin.math.abs

private const val RATE = 16_000
private const val MAX_BYTES = RATE * 2 * 90

class Ear {
  private class Buffer : ByteArrayOutputStream(RATE * 2 * 10) { fun wipe() { buf.fill(0); reset() } }
  @Volatile private var live = false
  @Volatile private var level = 0f
  /** The loudest since this was last asked, so that a short word cannot fall between two looks. */
  fun peak(): Float { val l = level; level = 0f; return l }
  private var loop: Thread? = null
  private val out = Buffer()

  @SuppressLint("MissingPermission") // checked by the caller
  @Synchronized
  fun start(): Boolean {
    stop()
    val min = AudioRecord.getMinBufferSize(RATE, AudioFormat.CHANNEL_IN_MONO, AudioFormat.ENCODING_PCM_16BIT)
    // A full second of room: a busy phone must not drop pieces of words.
    val rec = listOf(MediaRecorder.AudioSource.VOICE_RECOGNITION, MediaRecorder.AudioSource.MIC).firstNotNullOfOrNull { s ->
      runCatching { AudioRecord(s, RATE, AudioFormat.CHANNEL_IN_MONO, AudioFormat.ENCODING_PCM_16BIT, maxOf(min * 2, RATE * 2)) }.getOrNull()?.let { if (it.state == AudioRecord.STATE_INITIALIZED) it else { it.release(); null } }
    } ?: return false
    rec.startRecording()
    if (rec.recordingState != AudioRecord.RECORDSTATE_RECORDING) { rec.release(); return false }
    live = true
    loop = thread(name = "ear", priority = Thread.MAX_PRIORITY) {
      val b = ByteArray(RATE * 2 / 20)
      try {
        while (live) {
          val n = rec.read(b, 0, b.size)
          if (n <= 0) break
          var top = 0
          for (i in 0 until n - 1 step 2) top = maxOf(top, abs((b[i].toInt() and 255) or (b[i + 1].toInt() shl 8)))
          level = maxOf(level, top / 32768f)
          synchronized(out) { if (out.size() < MAX_BYTES) out.write(b, 0, n) }
        }
      } finally { b.fill(0); runCatching { rec.stop() }; rec.release(); level = 0f }
    }
    return true
  }

  @Synchronized
  fun stop(): ByteArray {
    live = false
    loop?.join(500)
    loop = null
    return synchronized(out) { out.toByteArray().also { out.wipe() } }
  }
}
