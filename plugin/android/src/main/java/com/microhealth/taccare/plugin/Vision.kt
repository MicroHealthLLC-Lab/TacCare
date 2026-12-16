package com.microhealth.taccare.plugin

import android.content.Context
import com.google.ai.edge.litertlm.Backend
import com.google.ai.edge.litertlm.Content
import com.google.ai.edge.litertlm.Contents
import com.google.ai.edge.litertlm.Conversation
import com.google.ai.edge.litertlm.ConversationConfig
import com.google.ai.edge.litertlm.Engine
import com.google.ai.edge.litertlm.EngineConfig
import com.google.ai.edge.litertlm.SamplerConfig
import java.io.File

/** Gemma on the phone. Holds over a gigabyte while loaded, so it is loaded late and dropped early. */
class Vision(private val context: Context) {
  private var engine: Engine? = null
  @Volatile private var running: Conversation? = null

  fun load(path: String) {
    if (engine != null) return
    val cache = File(context.cacheDir, "vision").apply { mkdirs() }.path
    fun start(main: Backend, eyes: Backend) = Engine(EngineConfig(modelPath = path, backend = main, visionBackend = eyes, maxNumTokens = 2048, maxNumImages = 1, cacheDir = cache)).also {
      try { it.initialize() } catch (e: Throwable) { try { it.close() } catch (_: Throwable) {}; throw e }
    }
    // The graphics chip is several times faster, but not every 2020 phone has one it accepts.
    engine = try { start(Backend.GPU(), Backend.GPU()) } catch (e: Throwable) { start(Backend.CPU(), Backend.CPU()) }
  }

  fun ask(jpeg: ByteArray, prompt: String): String {
    val e = engine ?: throw IllegalStateException("not loaded")
    // Always the likeliest word: the same photo has to give the same answer.
    val cfg = ConversationConfig(samplerConfig = SamplerConfig(topK = 1, topP = 1.0, temperature = 0.0), maxOutputToken = 400)
    return e.createConversation(cfg).use { c ->
      running = c
      try { c.sendMessage((if (jpeg.isEmpty()) Contents.of(Content.Text(prompt)) else Contents.of(Content.ImageBytes(jpeg), Content.Text(prompt)))).contents.contents.filterIsInstance<Content.Text>().joinToString("") { it.text } } finally { running = null }
    }
  }

  /** Ends an answer in progress so that unload does not wait for it. Safe from any thread. */
  fun stop() { try { running?.cancelProcess() } catch (_: Throwable) {} }

  fun unload() {
    val e = engine ?: return
    engine = null
    try { e.close() } catch (_: Throwable) {}
  }
}
