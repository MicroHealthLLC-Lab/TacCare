// Short-range links between phones running TacCare. This file moves bytes and knows nothing
// about records: everything that crosses is already encrypted by crates/link.
//
// The giver advertises one service and opens an L2CAP channel. What it announces is eight
// bytes (a random tag, the channel number and a two-digit number to show on screen), never a
// name. The radio is on only while the hand-off or receive screen is open.
package com.microhealth.taccare.plugin

import android.annotation.SuppressLint
import android.bluetooth.BluetoothDevice
import android.bluetooth.BluetoothManager
import android.bluetooth.BluetoothServerSocket
import android.bluetooth.BluetoothSocket
import android.bluetooth.le.AdvertiseCallback
import android.bluetooth.le.AdvertiseData
import android.bluetooth.le.AdvertiseSettings
import android.bluetooth.le.ScanCallback
import android.bluetooth.le.ScanFilter
import android.bluetooth.le.ScanResult
import android.bluetooth.le.ScanSettings
import android.content.Context
import android.os.ParcelUuid
import java.util.UUID
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.CountDownLatch
import java.util.concurrent.LinkedBlockingQueue
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicInteger
import kotlin.concurrent.thread

private val SERVICE = ParcelUuid(UUID.fromString("6f2b7a10-5c1e-4d0a-9b7e-7acca2e00002"))

@SuppressLint("MissingPermission") // TacCarePlugin asks before any of these is called.
class Radio(context: Context) {
  class Near(val device: BluetoothDevice, val beacon: String, val rssi: Int, val seen: Long)
  private class Line(val socket: BluetoothSocket) {
    val got = LinkedBlockingQueue<ByteArray>()
    @Volatile var open = true
  }

  private val adapter = (context.getSystemService(Context.BLUETOOTH_SERVICE) as? BluetoothManager)?.adapter
  private val lines = ConcurrentHashMap<Int, Line>()
  private val knocks = LinkedBlockingQueue<Int>()
  private val near = ConcurrentHashMap<String, Near>()
  private val ids = AtomicInteger(1)
  private var server: BluetoothServerSocket? = null
  private var advert: AdvertiseCallback? = null
  private var scan: ScanCallback? = null

  /** ready, off or no */
  fun state() = when { adapter?.bluetoothLeScanner == null && adapter?.isEnabled != true -> if (adapter == null) "no" else "off"; adapter.isEnabled -> "ready"; else -> "off" }

  private fun hex(b: ByteArray) = b.joinToString("") { "%02x".format(it) }

  /** Listens and announces. `tag` and `number` are hex; the channel number goes between. */
  @Synchronized
  fun host(tag: String, number: String): Int {
    quietGiver()
    val bt = adapter ?: throw IllegalStateException("This phone has no Bluetooth.")
    val s = bt.listenUsingInsecureL2capChannel()
    server = s
    val data = (tag + "%04x".format(s.psm) + number).chunked(2).map { it.toInt(16).toByte() }.toByteArray()
    val le = bt.bluetoothLeAdvertiser ?: throw IllegalStateException("This phone cannot be found by others. Use the QR-only tab.")
    val up = CountDownLatch(1); var bad = 0
    val cb = object : AdvertiseCallback() {
      override fun onStartSuccess(x: AdvertiseSettings?) = up.countDown()
      override fun onStartFailure(code: Int) { bad = code; up.countDown() }
    }
    advert = cb
    le.startAdvertising(
      AdvertiseSettings.Builder().setAdvertiseMode(AdvertiseSettings.ADVERTISE_MODE_LOW_LATENCY).setTxPowerLevel(AdvertiseSettings.ADVERTISE_TX_POWER_MEDIUM).setConnectable(true).build(),
      AdvertiseData.Builder().addServiceUuid(SERVICE).build(),
      AdvertiseData.Builder().addServiceData(SERVICE, data).build(), cb)
    if (!up.await(4, TimeUnit.SECONDS) || bad != 0) { quietGiver(); throw IllegalStateException("Bluetooth did not start. Turn it off and on again.") }
    thread(name = "link-accept") {
      while (server === s) {
        val c = try { s.accept() } catch (e: Exception) { break }
        knocks.put(keep(c))
      }
    }
    return s.psm
  }

  private fun keep(c: BluetoothSocket): Int {
    val id = ids.getAndIncrement(); val line = Line(c); lines[id] = line
    thread(name = "link-read") {
      val b = ByteArray(maxOf(c.maxReceivePacketSize, 4096))
      try { while (line.open) { val n = c.inputStream.read(b); if (n < 0) break; if (n > 0) line.got.put(b.copyOf(n)) } } catch (_: Exception) {}
      line.open = false
      line.got.put(ByteArray(0))
    }
    return id
  }

  /** The next phone that connected, or 0. */
  fun knock(ms: Long): Int = knocks.poll(ms, TimeUnit.MILLISECONDS) ?: 0

  @Synchronized
  fun find() {
    if (scan != null) return
    val le = adapter?.bluetoothLeScanner ?: throw IllegalStateException("Turn on Bluetooth.")
    near.clear()
    val cb = object : ScanCallback() {
      override fun onScanResult(type: Int, r: ScanResult) {
        // iPhones cannot announce data, so they put the same bytes in the name.
        val d = r.scanRecord?.getServiceData(SERVICE)?.let(::hex) ?: r.scanRecord?.deviceName?.takeIf { it.matches(Regex("TC[0-9a-f]{16}")) }?.drop(2) ?: return
        if (d.length == 16) near[d.take(8)] = Near(r.device, d, r.rssi, System.currentTimeMillis())
      }
    }
    scan = cb
    le.startScan(listOf(ScanFilter.Builder().setServiceUuid(SERVICE).build()), ScanSettings.Builder().setScanMode(ScanSettings.SCAN_MODE_LOW_LATENCY).build(), cb)
  }

  /** Beacons heard in the last eight seconds, nearest first. */
  fun found(): List<String> = near.values.filter { System.currentTimeMillis() - it.seen < 8000 }.sortedByDescending { it.rssi }.map { it.beacon }

  fun join(tag: String): Int {
    val n = near[tag] ?: throw IllegalStateException("That phone is gone. Hold them close and try again.")
    // Scanning takes air time away from the link.
    quietFinder()
    var last: Exception? = null
    repeat(3) {
      val s = adapter!!.getRemoteDevice(n.device.address).let { n.device.createInsecureL2capChannel(n.beacon.substring(8, 12).toInt(16)) }
      try { s.connect(); return keep(s) } catch (e: Exception) { last = e; runCatching { s.close() }; Thread.sleep(400) }
    }
    throw IllegalStateException("The other phone did not answer. Hold them close and try again.", last)
  }

  /** Null when the link is down or nothing came in time. */
  fun read(id: Int, ms: Long): ByteArray? {
    val l = lines[id] ?: return null
    val first = l.got.poll(ms, TimeUnit.MILLISECONDS) ?: return null
    if (first.isEmpty()) { l.got.put(first); return null }
    val out = java.io.ByteArrayOutputStream(); out.write(first)
    while (out.size() < 60_000) { val b = l.got.peek() ?: break; if (b.isEmpty()) break; out.write(l.got.poll() ?: break) }
    return out.toByteArray()
  }

  fun write(id: Int, d: ByteArray) {
    val l = lines[id]?.takeIf { it.open } ?: throw IllegalStateException("closed")
    val step = l.socket.maxTransmitPacketSize.coerceIn(20, 8192); var i = 0
    while (i < d.size) { val n = minOf(step, d.size - i); l.socket.outputStream.write(d, i, n); i += n }
    l.socket.outputStream.flush()
  }

  fun close(id: Int) { lines.remove(id)?.let { it.open = false; runCatching { it.socket.close() } } }

  private fun quietGiver() {
    advert?.let { a -> runCatching { adapter?.bluetoothLeAdvertiser?.stopAdvertising(a) } }; advert = null
    val s = server; server = null; runCatching { s?.close() }
    knocks.clear()
  }
  private fun quietFinder() { scan?.let { s -> runCatching { adapter?.bluetoothLeScanner?.stopScan(s) } }; scan = null }

  @Synchronized
  fun stop() { quietGiver(); quietFinder(); lines.keys.toList().forEach(::close); near.clear() }
}
