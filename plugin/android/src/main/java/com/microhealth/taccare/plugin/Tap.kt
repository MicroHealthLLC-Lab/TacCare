// Tap two phones together. The giver acts as an NFC Forum Type 4 tag holding the same text
// as its QR code, and only while the hand-off screen is open. The receiver reads it.
package com.microhealth.taccare.plugin

import android.app.Activity
import android.content.ComponentName
import android.nfc.NdefMessage
import android.nfc.NdefRecord
import android.nfc.NfcAdapter
import android.nfc.cardemulation.CardEmulation
import android.nfc.cardemulation.HostApduService
import android.nfc.tech.Ndef
import android.os.Bundle

private const val KIND = "application/vnd.taccare.handoff"
private val OK = byteArrayOf(0x90.toByte(), 0)
private val NO = byteArrayOf(0x6a, 0x82.toByte())

class TapService : HostApduService() {
  companion object {
    /** Length and NDEF message, or null when nothing is offered. */
    @Volatile var file: ByteArray? = null
    private val CC = byteArrayOf(0, 15, 0x20, 0, 0xff.toByte(), 0, 0xff.toByte(), 4, 6, 0xe1.toByte(), 4, 4, 0, 0, 0xff.toByte())
    fun offer(text: String?) {
      file = text?.let { NdefMessage(NdefRecord.createMime(KIND, it.toByteArray())).toByteArray() }?.let { byteArrayOf((it.size shr 8).toByte(), it.size.toByte()) + it }
    }
  }
  private var open: ByteArray? = null

  override fun processCommandApdu(a: ByteArray, extras: Bundle?): ByteArray {
    val f = file ?: return NO
    if (a.size < 5) return NO
    return when (a[1].toInt() and 0xff) {
      0xa4 -> if (a[2].toInt() == 4) { open = null; OK } else if (a.size >= 7) {
        open = when (((a[5].toInt() and 0xff) shl 8) or (a[6].toInt() and 0xff)) { 0xe103 -> CC; 0xe104 -> f; else -> null }
        if (open == null) NO else OK
      } else NO
      0xb0 -> {
        val b = open ?: return NO
        val at = ((a[2].toInt() and 0xff) shl 8) or (a[3].toInt() and 0xff); val n = (a[4].toInt() and 0xff).let { if (it == 0) 256 else it }
        if (at > b.size) NO else b.copyOfRange(at, minOf(b.size, at + n)) + OK
      }
      else -> NO
    }
  }
  override fun onDeactivated(reason: Int) { open = null }
}

class Tap(private val activity: Activity) {
  private val nfc = NfcAdapter.getDefaultAdapter(activity)
  @Volatile private var got: String? = null
  fun ready() = nfc?.isEnabled == true

  fun offer(text: String) {
    if (!ready()) return
    TapService.offer(text)
    activity.runOnUiThread { runCatching { CardEmulation.getInstance(nfc).setPreferredService(activity, ComponentName(activity, TapService::class.java)) } }
  }
  fun listen() {
    got = null
    if (!ready()) return
    activity.runOnUiThread { runCatching {
      nfc.enableReaderMode(activity, { tag ->
        runCatching {
          val n = Ndef.get(tag) ?: return@runCatching
          val m = n.cachedNdefMessage ?: run { n.connect(); n.use { it.ndefMessage } }
          m?.records?.firstOrNull { it.toMimeType() == KIND }?.let { got = String(it.payload) }
        }
      }, NfcAdapter.FLAG_READER_NFC_A or NfcAdapter.FLAG_READER_NFC_B, null)
    } }
  }
  fun tapped(): String? = got.also { got = null }
  fun stop() {
    TapService.offer(null); got = null
    if (nfc != null) activity.runOnUiThread { runCatching { nfc.disableReaderMode(activity) }; runCatching { CardEmulation.getInstance(nfc).unsetPreferredService(activity) } }
  }
}
