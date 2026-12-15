# cmake-rs needs the toolchain file to have this exact name.
set(ANDROID_ABI arm64-v8a)
set(ANDROID_PLATFORM android-29)
set(ANDROID_STL c++_shared)
include("$ENV{NDK_HOME}/build/cmake/android.toolchain.cmake")
