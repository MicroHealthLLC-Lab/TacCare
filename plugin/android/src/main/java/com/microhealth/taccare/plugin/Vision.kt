package com.microhealth.taccare.plugin

import android.content.Context

/** The on-device photo model. Filled in with LiteRT-LM in phase 5. */
class Vision(@Suppress("unused") private val context: Context) {
  fun load(path: String) { throw UnsupportedOperationException(path) }
  fun ask(jpeg: ByteArray, prompt: String): String = throw UnsupportedOperationException()
  fun unload() {}
}
