// The Android half of TacCare's phone plugin. Nothing here logs keys, record content,
// or anything recognized from a picture.
//
// Keys: two AES-256-GCM keys in the Android Keystore, in StrongBox where the phone has it.
//   taccare.device  no prompt, never leaves the hardware. Seals the PIN wrap.
//   taccare.bio     usable only inside a BiometricPrompt. A newly enrolled face or finger
//                   makes it permanently invalid, and the PIN takes over.
// Sealed data is a 12-byte nonce followed by ciphertext and tag.
package com.microhealth.taccare.plugin

import android.Manifest
import android.app.Activity
import android.app.ActivityManager
import android.content.ComponentCallbacks2
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.content.pm.PackageManager
import android.content.res.Configuration
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.Color
import android.graphics.pdf.PdfRenderer
import android.net.ConnectivityManager
import android.net.NetworkCapabilities
import android.os.BatteryManager
import android.os.Build
import android.os.ParcelFileDescriptor
import android.os.PowerManager
import android.os.VibrationEffect
import android.os.Vibrator
import android.provider.Settings
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyPermanentlyInvalidatedException
import android.security.keystore.KeyProperties
import android.security.keystore.StrongBoxUnavailableException
import android.util.Base64
import android.view.WindowManager
import android.webkit.CookieManager
import android.webkit.WebStorage
import androidx.biometric.BiometricManager
import androidx.biometric.BiometricManager.Authenticators.BIOMETRIC_STRONG
import androidx.biometric.BiometricManager.Authenticators.BIOMETRIC_WEAK
import androidx.biometric.BiometricPrompt
import androidx.core.content.ContextCompat
import androidx.core.content.FileProvider
import androidx.fragment.app.FragmentActivity
import app.tauri.annotation.Command
import app.tauri.annotation.InvokeArg
import app.tauri.annotation.Permission
import app.tauri.annotation.PermissionCallback
import app.tauri.PermissionState
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Channel
import app.tauri.plugin.Invoke
import app.tauri.plugin.JSArray
import app.tauri.plugin.JSObject
import app.tauri.plugin.Plugin
import com.google.android.gms.tasks.Tasks
import com.google.mlkit.vision.barcode.BarcodeScanning
import com.google.mlkit.vision.common.InputImage
import com.google.mlkit.vision.text.TextRecognition
import com.google.mlkit.vision.text.latin.TextRecognizerOptions
import java.io.File
import java.security.KeyStore
import java.util.concurrent.Executors
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec

class ShareProvider : FileProvider()

@InvokeArg class DataArgs { lateinit var data: String }
@InvokeArg class OnArgs { var on: Boolean = false }
@InvokeArg class MsArgs { var ms: Long = 20 }
@InvokeArg class SeeArgs { lateinit var jpeg: String; var codes: Boolean = false }
@InvokeArg class PdfArgs { lateinit var pdf: String }
@InvokeArg class ShareArgs { lateinit var name: String; lateinit var mime: String; lateinit var data: String }
@InvokeArg class HandlerArgs { lateinit var handler: Channel }
@InvokeArg class MicArgs { var keep: Boolean = true }
@InvokeArg class HostArgs { lateinit var tag: String; lateinit var number: String }
@InvokeArg class TextArgs { lateinit var text: String }
@InvokeArg class LineArgs { var id: Int = 0; var ms: Long = 0; var data: String = "" }
@InvokeArg class PathArgs { lateinit var path: String }
@InvokeArg class AskArgs { lateinit var jpeg: String; lateinit var prompt: String }

private const val DEVICE = "taccare.device"
private const val BIO = "taccare.bio"
private const val AES = "AES/GCM/NoPadding"

@TauriPlugin(permissions = [
  Permission(strings = ["android.permission.BLUETOOTH_SCAN", "android.permission.BLUETOOTH_ADVERTISE", "android.permission.BLUETOOTH_CONNECT"], alias = "nearby"),
  // Android 10 and 11 tie finding Bluetooth devices to this one.
  Permission(strings = [Manifest.permission.ACCESS_FINE_LOCATION], alias = "place"),
])
class TacCarePlugin(private val activity: Activity) : Plugin(activity) {
  private val keys: KeyStore = KeyStore.getInstance("AndroidKeyStore").apply { load(null) }
  private val work = Executors.newSingleThreadExecutor()
  private val visionWork = Executors.newSingleThreadExecutor()
  private val barcodes by lazy { BarcodeScanning.getClient() }
  private val text by lazy { TextRecognition.getClient(TextRecognizerOptions.DEFAULT_OPTIONS) }
  private val vision = Vision(activity)

  // ---- keys ----

  private fun make(alias: String, bio: Boolean, strong: Boolean): SecretKey {
    val spec = KeyGenParameterSpec.Builder(alias, KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT)
      .setBlockModes(KeyProperties.BLOCK_MODE_GCM).setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE).setKeySize(256)
    if (bio) {
      spec.setUserAuthenticationRequired(true).setInvalidatedByBiometricEnrollment(true)
      if (Build.VERSION.SDK_INT >= 30) spec.setUserAuthenticationParameters(0, KeyProperties.AUTH_BIOMETRIC_STRONG)
    }
    if (strong) spec.setIsStrongBoxBacked(true)
    return KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, "AndroidKeyStore").apply { init(spec.build()) }.generateKey()
  }

  private fun create(alias: String, bio: Boolean) = try { make(alias, bio, true) } catch (e: StrongBoxUnavailableException) { make(alias, bio, false) }
  private fun find(alias: String) = keys.getKey(alias, null) as SecretKey?
  private fun bytes(invoke: Invoke) = Base64.decode(invoke.parseArgs(DataArgs::class.java).data, Base64.NO_WRAP)
  private fun answer(invoke: Invoke, b: ByteArray) = invoke.resolve(JSObject().apply { put("data", Base64.encodeToString(b, Base64.NO_WRAP)) })
  private fun decryptor(k: SecretKey, blob: ByteArray) = Cipher.getInstance(AES).apply { init(Cipher.DECRYPT_MODE, k, GCMParameterSpec(128, blob, 0, 12)) }

  @Command
  fun deviceSeal(invoke: Invoke) {
    try {
      val c = Cipher.getInstance(AES).apply { init(Cipher.ENCRYPT_MODE, find(DEVICE) ?: create(DEVICE, false)) }
      answer(invoke, c.iv + c.doFinal(bytes(invoke)))
    } catch (e: Exception) { invoke.reject("This phone's secure storage refused the key.") }
  }

  @Command
  fun deviceOpen(invoke: Invoke) {
    try {
      val k = find(DEVICE) ?: return invoke.reject("This phone's key is gone.")
      val b = bytes(invoke)
      answer(invoke, decryptor(k, b).doFinal(b, 12, b.size - 12))
    } catch (e: Exception) { invoke.reject("This phone's secure storage refused the key.") }
  }

  @Command
  fun bioSeal(invoke: Invoke) {
    try {
      keys.deleteEntry(BIO)
      val c = Cipher.getInstance(AES).apply { init(Cipher.ENCRYPT_MODE, create(BIO, true)) }
      val plain = bytes(invoke)
      prompt(invoke, c) { answer(invoke, it.iv + it.doFinal(plain)); plain.fill(0) }
    } catch (e: Exception) { invoke.reject("No fingerprint or face is set up on this phone.", "unavailable") }
  }

  /** ready, none (nothing added yet), weak (a face unlock Android does not trust with keys) or no. */
  private fun bioState(): String {
    val m = BiometricManager.from(activity)
    return when (m.canAuthenticate(BIOMETRIC_STRONG)) {
      BiometricManager.BIOMETRIC_SUCCESS -> "ready"
      BiometricManager.BIOMETRIC_ERROR_NONE_ENROLLED -> if (m.canAuthenticate(BIOMETRIC_WEAK) == BiometricManager.BIOMETRIC_SUCCESS) "weak" else "none"
      BiometricManager.BIOMETRIC_ERROR_HW_UNAVAILABLE -> "busy"
      else -> "no"
    }
  }

  /** The phone's own screen for adding a finger or face. */
  @Command
  fun bioEnroll(invoke: Invoke) {
    val tries = buildList {
      if (Build.VERSION.SDK_INT >= 30) add(Intent(Settings.ACTION_BIOMETRIC_ENROLL).putExtra(Settings.EXTRA_BIOMETRIC_AUTHENTICATORS_ALLOWED, BIOMETRIC_STRONG))
      else if (Build.VERSION.SDK_INT >= 28) @Suppress("DEPRECATION") add(Intent(Settings.ACTION_FINGERPRINT_ENROLL))
      add(Intent(Settings.ACTION_SECURITY_SETTINGS))
      add(Intent(Settings.ACTION_SETTINGS))
    }
    if (tries.any { runCatching { activity.startActivity(it) }.isSuccess }) invoke.resolve() else invoke.reject("Open the phone's settings to add a fingerprint.")
  }

  @Command
  fun bioOpen(invoke: Invoke) {
    try {
      val k = find(BIO) ?: return invoke.reject("", "changed")
      val b = bytes(invoke)
      val c = try { decryptor(k, b) } catch (e: KeyPermanentlyInvalidatedException) { keys.deleteEntry(BIO); return invoke.reject("", "changed") }
      prompt(invoke, c) { answer(invoke, it.doFinal(b, 12, b.size - 12)) }
    } catch (e: Exception) { invoke.reject("", "unavailable") }
  }

  private fun prompt(invoke: Invoke, cipher: Cipher, go: (Cipher) -> Unit) {
    val host = activity as? FragmentActivity ?: return invoke.reject("", "unavailable")
    host.runOnUiThread {
      val cb = object : BiometricPrompt.AuthenticationCallback() {
        override fun onAuthenticationSucceeded(r: BiometricPrompt.AuthenticationResult) {
          try { go(r.cryptoObject!!.cipher!!) } catch (e: Exception) { invoke.reject("", "unavailable") }
        }
        override fun onAuthenticationError(code: Int, msg: CharSequence) = invoke.reject("", "cancelled")
      }
      val info = BiometricPrompt.PromptInfo.Builder().setTitle("TacCare").setNegativeButtonText("Use PIN").setAllowedAuthenticators(BIOMETRIC_STRONG).setConfirmationRequired(false).build()
      BiometricPrompt(host, ContextCompat.getMainExecutor(activity), cb).authenticate(info, BiometricPrompt.CryptoObject(cipher))
    }
  }

  @Command
  fun destroyKeys(invoke: Invoke) {
    for (a in listOf(DEVICE, BIO)) try { keys.deleteEntry(a) } catch (_: Exception) {}
    invoke.resolve()
  }

  @Command
  fun clearWebData(invoke: Invoke) {
    activity.runOnUiThread {
      try {
        WebStorage.getInstance().deleteAllData()
        CookieManager.getInstance().removeAllCookies(null)
        activity.cacheDir.listFiles()?.forEach { it.deleteRecursively() }
      } catch (_: Exception) {}
      invoke.resolve()
    }
  }

  // ---- the phone ----

  @Command
  fun info(invoke: Invoke) {
    val mem = ActivityManager.MemoryInfo().also { (activity.getSystemService(Context.ACTIVITY_SERVICE) as ActivityManager).getMemoryInfo(it) }
    val cm = activity.getSystemService(Context.CONNECTIVITY_SERVICE) as ConnectivityManager
    val net = cm.getNetworkCapabilities(cm.activeNetwork)
    val bat = activity.registerReceiver(null, IntentFilter(Intent.ACTION_BATTERY_CHANGED))
    val level = bat?.getIntExtra(BatteryManager.EXTRA_LEVEL, -1) ?: -1
    val pm = activity.getSystemService(Context.POWER_SERVICE) as PowerManager
    invoke.resolve(JSObject().apply {
      put("ram_mb", mem.totalMem / 1048576)
      put("free_mb", mem.availMem / 1048576)
      put("bio", bioState())
      put("online", net?.hasCapability(NetworkCapabilities.NET_CAPABILITY_INTERNET) == true)
      put("wifi", net?.hasTransport(NetworkCapabilities.TRANSPORT_WIFI) == true || net?.hasTransport(NetworkCapabilities.TRANSPORT_ETHERNET) == true)
      put("battery", if (level >= 0) level / 100.0 else -1.0)
      put("charging", (bat?.getIntExtra(BatteryManager.EXTRA_PLUGGED, 0) ?: 0) > 0)
      put("hot", pm.currentThermalStatus >= PowerManager.THERMAL_STATUS_SEVERE)
      put("model", "${Build.MANUFACTURER} ${Build.MODEL}")
    })
  }

  @Command
  fun secureScreen(invoke: Invoke) {
    val on = invoke.parseArgs(OnArgs::class.java).on
    activity.runOnUiThread {
      val f = WindowManager.LayoutParams.FLAG_SECURE
      if (on) activity.window.addFlags(f) else activity.window.clearFlags(f)
      invoke.resolve()
    }
  }

  override fun onPause() {
    if (Build.VERSION.SDK_INT >= 33) activity.setRecentsScreenshotEnabled(false)
    dropVision()
  }

  @Command
  fun haptic(invoke: Invoke) {
    val ms = invoke.parseArgs(MsArgs::class.java).ms.coerceIn(1, 400)
    (activity.getSystemService(Context.VIBRATOR_SERVICE) as Vibrator).vibrate(VibrationEffect.createOneShot(ms, VibrationEffect.DEFAULT_AMPLITUDE))
    invoke.resolve()
  }

  @Command
  fun onLowMemory(invoke: Invoke) {
    val ch = invoke.parseArgs(HandlerArgs::class.java).handler
    activity.applicationContext.registerComponentCallbacks(object : ComponentCallbacks2 {
      override fun onTrimMemory(level: Int) { if (level >= ComponentCallbacks2.TRIM_MEMORY_RUNNING_LOW) { dropVision(); ch.send(JSObject()) } }
      override fun onConfigurationChanged(c: Configuration) {}
      @Deprecated("Deprecated in Java") override fun onLowMemory() { dropVision(); ch.send(JSObject()) }
    })
    invoke.resolve()
  }

  @Command
  fun share(invoke: Invoke) {
    try {
      val a = invoke.parseArgs(ShareArgs::class.java)
      val dir = File(activity.cacheDir, "share").apply { deleteRecursively(); mkdirs() }
      val f = File(dir, a.name.replace(Regex("[^A-Za-z0-9._ -]"), "_")).apply { writeBytes(Base64.decode(a.data, Base64.NO_WRAP)) }
      val uri = FileProvider.getUriForFile(activity, "${activity.packageName}.share", f)
      val i = Intent(Intent.ACTION_SEND).setType(a.mime).putExtra(Intent.EXTRA_STREAM, uri).addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
      i.clipData = android.content.ClipData.newRawUri(null, uri)
      activity.startActivity(Intent.createChooser(i, a.name))
      invoke.resolve()
    } catch (e: Exception) { invoke.reject("That file could not be shared.") }
  }

  // ---- recognition ----

  private fun look(bmp: Bitmap, codes: Boolean, down: Int, outCodes: JSArray, outLines: JSArray) {
    val img = InputImage.fromBitmap(bmp, 0)
    val b = barcodes.process(img)
    val t = if (codes) null else text.process(img)
    Tasks.await(b).forEach { it.rawValue?.let { v -> outCodes.put(v) } }
    if (t != null) for (block in Tasks.await(t).textBlocks) for (l in block.lines) {
      val r = l.boundingBox ?: continue
      outLines.put(JSObject().apply { put("text", l.text); put("x", r.left); put("y", r.top + down); put("w", r.width()); put("h", r.height()) })
    }
  }

  @Command
  fun recognize(invoke: Invoke) = work.execute {
    try {
      val a = invoke.parseArgs(SeeArgs::class.java)
      val raw = Base64.decode(a.jpeg, Base64.NO_WRAP)
      val (c, l) = JSArray() to JSArray()
      look(BitmapFactory.decodeByteArray(raw, 0, raw.size), a.codes, 0, c, l)
      invoke.resolve(JSObject().apply { put("barcodes", c); put("lines", l) })
    } catch (e: Exception) { invoke.reject("The picture could not be read.") }
  }

  @Command
  fun readPdf(invoke: Invoke) = work.execute {
    val f = File(activity.cacheDir, "in.pdf")
    try {
      f.writeBytes(Base64.decode(invoke.parseArgs(PdfArgs::class.java).pdf, Base64.NO_WRAP))
      val (c, l) = JSArray() to JSArray()
      var down = 0
      ParcelFileDescriptor.open(f, ParcelFileDescriptor.MODE_READ_ONLY).use { fd ->
        PdfRenderer(fd).use { pdf ->
          for (n in 0 until minOf(pdf.pageCount, 20)) pdf.openPage(n).use { p ->
            val k = 2000f / p.width
            val bmp = Bitmap.createBitmap(2000, (p.height * k).toInt(), Bitmap.Config.ARGB_8888).apply { eraseColor(Color.WHITE) }
            p.render(bmp, null, null, PdfRenderer.Page.RENDER_MODE_FOR_DISPLAY)
            look(bmp, false, down, c, l)
            down += bmp.height
            bmp.recycle()
          }
        }
      }
      invoke.resolve(JSObject().apply { put("barcodes", c); put("lines", l) })
    } catch (e: Exception) { invoke.reject("That PDF could not be read. It may be password protected.") } finally { f.delete() }
  }

  // ---- photo model ----

  // ---- other phones ----

  private val radio by lazy { Radio(activity) }
  private val tap by lazy { Tap(activity) }
  private val link = Executors.newCachedThreadPool()
  private fun net(invoke: Invoke, f: () -> JSObject) = link.execute { try { invoke.resolve(f()) } catch (e: SecurityException) { invoke.reject("Allow Nearby devices for TacCare in the phone's settings.", "denied") } catch (e: Exception) { invoke.reject(e.message ?: "Bluetooth failed.") } }

  /** Asks for what Bluetooth needs. Answers ready, off, denied or no. */
  @Command
  fun linkReady(invoke: Invoke) {
    val alias = if (Build.VERSION.SDK_INT >= 31) "nearby" else "place"
    if (getPermissionState(alias) == PermissionState.GRANTED) linkState(invoke) else requestPermissionForAlias(alias, invoke, "linkAsked")
  }
  @PermissionCallback
  fun linkAsked(invoke: Invoke) {
    val alias = if (Build.VERSION.SDK_INT >= 31) "nearby" else "place"
    if (getPermissionState(alias) == PermissionState.GRANTED) linkState(invoke) else invoke.resolve(JSObject().put("state", "denied"))
  }
  private fun linkState(invoke: Invoke) {
    val s = radio.state()
    if (s == "off") runCatching { activity.startActivity(Intent(android.bluetooth.BluetoothAdapter.ACTION_REQUEST_ENABLE)) }
    invoke.resolve(JSObject().put("state", s).put("nfc", tap.ready()))
  }
  @Command fun linkHost(invoke: Invoke) { val a = invoke.parseArgs(HostArgs::class.java); net(invoke) { JSObject().put("psm", radio.host(a.tag, a.number)) } }
  @Command fun linkOffer(invoke: Invoke) { val a = invoke.parseArgs(TextArgs::class.java); net(invoke) { tap.offer(a.text); JSObject() } }
  @Command fun linkKnock(invoke: Invoke) { val a = invoke.parseArgs(LineArgs::class.java); net(invoke) { JSObject().put("id", radio.knock(a.ms)) } }
  @Command fun linkFind(invoke: Invoke) = net(invoke) { radio.find(); tap.listen(); JSObject() }
  @Command fun linkFound(invoke: Invoke) = net(invoke) { JSObject().put("beacons", JSArray(radio.found())).put("ticket", tap.tapped() ?: "") }
  @Command fun linkJoin(invoke: Invoke) { val a = invoke.parseArgs(TextArgs::class.java); net(invoke) { JSObject().put("id", radio.join(a.text)) } }
  @Command fun linkRead(invoke: Invoke) { val a = invoke.parseArgs(LineArgs::class.java); net(invoke) { JSObject().put("data", radio.read(a.id, a.ms)?.let { Base64.encodeToString(it, Base64.NO_WRAP) } ?: "") } }
  @Command fun linkWrite(invoke: Invoke) { val a = invoke.parseArgs(LineArgs::class.java); net(invoke) { radio.write(a.id, Base64.decode(a.data, Base64.NO_WRAP)); JSObject() } }
  @Command fun linkClose(invoke: Invoke) { val a = invoke.parseArgs(LineArgs::class.java); net(invoke) { radio.close(a.id); JSObject() } }
  @Command fun linkStop(invoke: Invoke) = net(invoke) { radio.stop(); tap.stop(); JSObject() }

  // Speech straight from the phone's recognition microphone. The web view's own capture is
  // tuned for calls, and what it does to a voice makes the speech model guess.
  private val ear = Ear()

  @Command
  fun micStart(invoke: Invoke) {
    if (ContextCompat.checkSelfPermission(activity, Manifest.permission.RECORD_AUDIO) != PackageManager.PERMISSION_GRANTED) return invoke.reject("permission")
    if (ear.start()) invoke.resolve() else invoke.reject("busy")
  }

  @Command
  fun micLevel(invoke: Invoke) = invoke.resolve(JSObject().put("level", ear.peak().toDouble()))

  @Command
  fun micStop(invoke: Invoke) {
    val keep = invoke.parseArgs(MicArgs::class.java).keep
    work.execute { invoke.resolve(JSObject().put("data", ear.stop().let { if (keep) Base64.encodeToString(it, Base64.NO_WRAP) else "" })) }
  }

  private val voice by lazy { Voice(activity) }

  @Command
  fun speak(invoke: Invoke) {
    val a = invoke.parseArgs(TextArgs::class.java)
    activity.runOnUiThread { voice.say(a.text) { ok -> invoke.resolve(JSObject().put("done", ok)) } }
  }
  @Command
  fun hush(invoke: Invoke) { activity.runOnUiThread { voice.hush(); invoke.resolve() } }

  @Command
  fun visionLoad(invoke: Invoke) = visionWork.execute {
    try { vision.load(invoke.parseArgs(PathArgs::class.java).path); invoke.resolve() } catch (e: Throwable) { invoke.reject("The photo model could not start on this phone.", "unavailable") }
  }

  @Command
  fun visionAsk(invoke: Invoke) = visionWork.execute {
    try {
      val a = invoke.parseArgs(AskArgs::class.java)
      val t = vision.ask(Base64.decode(a.jpeg, Base64.NO_WRAP), a.prompt)
      invoke.resolve(JSObject().apply { put("text", t) })
    } catch (e: Throwable) { invoke.reject("The photo model stopped.") }
  }

  @Command
  fun visionUnload(invoke: Invoke) { vision.stop(); visionWork.execute { vision.unload(); invoke.resolve() } }

  private fun dropVision() { vision.stop(); visionWork.execute { vision.unload() } }
}
