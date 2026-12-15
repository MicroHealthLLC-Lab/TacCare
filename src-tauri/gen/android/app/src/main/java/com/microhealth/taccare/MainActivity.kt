package com.microhealth.taccare

import android.graphics.Color
import android.os.Bundle
import android.view.View
import android.webkit.WebView
import androidx.activity.SystemBarStyle
import androidx.activity.enableEdgeToEdge
import androidx.core.view.ViewCompat
import androidx.core.view.WindowInsetsCompat

class MainActivity : TauriActivity() {
  // Some Android system images turn web view debugging on for every app. It would let a
  // computer on the cable read the open card, so a real release always turns it off.
  override fun onWebViewCreate(webView: WebView) {
    super.onWebViewCreate(webView)
    if (!BuildConfig.DEBUG && !BuildConfig.INSPECT) WebView.setWebContentsDebuggingEnabled(false)
  }

  override fun onCreate(savedInstanceState: Bundle?) {
    enableEdgeToEdge(SystemBarStyle.dark(Color.TRANSPARENT), SystemBarStyle.dark(Color.TRANSPARENT))
    super.onCreate(savedInstanceState)
    // Keep controls clear of the status bar, the gesture bar, camera cutouts and the
    // keyboard on every WebView version, instead of relying on CSS to know about them.
    val root = findViewById<View>(android.R.id.content)
    root.setBackgroundColor(Color.BLACK)
    ViewCompat.setOnApplyWindowInsetsListener(root) { v, insets ->
      val i = insets.getInsets(WindowInsetsCompat.Type.systemBars() or WindowInsetsCompat.Type.displayCutout() or WindowInsetsCompat.Type.ime())
      v.setPadding(i.left, i.top, i.right, i.bottom)
      WindowInsetsCompat.CONSUMED
    }
  }
}
