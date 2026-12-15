-keep class com.microhealth.taccare.plugin.** { *; }
# Called by name from native code.
-keep class com.google.ai.edge.litertlm.** { *; }
-dontwarn com.google.ai.edge.litertlm.**
# ML Kit finds its parts by name and calls their empty constructors. Without this,
# scanning works in debug builds and fails in release builds.
-keep class * implements com.google.firebase.components.ComponentRegistrar { <init>(); }
# Left out on purpose, see build.gradle.kts.
-dontwarn com.google.android.play.**
