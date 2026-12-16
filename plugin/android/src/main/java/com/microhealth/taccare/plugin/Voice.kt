// The phone's own voice, for Chat and Walk me through. Only voices that work with no network.
package com.microhealth.taccare.plugin

import android.content.Context
import android.media.AudioAttributes
import android.speech.tts.TextToSpeech
import android.speech.tts.UtteranceProgressListener
import java.util.Locale
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.atomic.AtomicInteger

class Voice(private val context: Context) {
  private var tts: TextToSpeech? = null
  private var state = 0 // 0 not started, 1 starting, 2 ready, 3 none
  private val queue = ArrayList<() -> Unit>()
  private val ends = ConcurrentHashMap<String, (Boolean) -> Unit>()
  private val next = AtomicInteger()

  private fun begin() {
    state = 1
    tts = TextToSpeech(context.applicationContext) { s ->
      synchronized(this) {
        val t = tts
        val ok = s == TextToSpeech.SUCCESS && t != null && t.setLanguage(Locale.US) >= TextToSpeech.LANG_AVAILABLE
        if (ok && t != null) {
          runCatching {
            val now = t.voice
            if (now == null || now.isNetworkConnectionRequired) t.voices?.filter { it.locale.language == "en" && !it.isNetworkConnectionRequired && !it.features.contains(TextToSpeech.Engine.KEY_FEATURE_NOT_INSTALLED) }?.maxByOrNull { (if (it.locale == Locale.US) 1000 else 0) + it.quality }?.let { t.voice = it }
          }
          t.setSpeechRate(1.05f)
          t.setAudioAttributes(AudioAttributes.Builder().setUsage(AudioAttributes.USAGE_ASSISTANCE_NAVIGATION_GUIDANCE).setContentType(AudioAttributes.CONTENT_TYPE_SPEECH).build())
          t.setOnUtteranceProgressListener(object : UtteranceProgressListener() {
            override fun onStart(id: String?) {}
            override fun onDone(id: String?) { end(id, true) }
            @Deprecated("Deprecated in Java") override fun onError(id: String?) { end(id, false) }
            override fun onError(id: String?, code: Int) { end(id, false) }
            override fun onStop(id: String?, interrupted: Boolean) { end(id, false) }
          })
        }
        state = if (ok) 2 else 3
        queue.forEach { it() }
        queue.clear()
      }
    }
  }
  private fun end(id: String?, ok: Boolean) { id?.let { ends.remove(it) }?.invoke(ok) }

  /** Calls back when the last word is out (true), or when it was stopped or could not speak. */
  @Synchronized
  fun say(text: String, done: (Boolean) -> Unit) {
    val go: () -> Unit = {
      val t = tts
      if (state != 2 || t == null) done(false) else {
        val id = "t${next.incrementAndGet()}"
        // A new sentence replaces the old one, and whoever waits for the old one is told.
        val old = ends.keys.toList()
        ends[id] = done
        if (t.speak(text, TextToSpeech.QUEUE_FLUSH, null, id) != TextToSpeech.SUCCESS) end(id, false)
        old.forEach { end(it, false) }
      }
    }
    when (state) { 0 -> { queue.add(go); begin() } 1 -> queue.add(go) else -> go() }
  }
  fun hush() { runCatching { tts?.stop() }; ends.keys.toList().forEach { end(it, false) } }
}
