#!/bin/bash
# build-android.sh debug x86_64    an emulator build that tests can drive
# build-android.sh release aarch64 the build for real phones
# Needs ANDROID_HOME, NDK_HOME and JAVA_HOME. Prints the APK path, or fails.
set -euo pipefail
cd "$(dirname "$0")/.."
kind=${1:-release}; target=${2:-aarch64}
./scripts/get-models.sh
export CMAKE_TOOLCHAIN_FILE_aarch64_linux_android=$PWD/scripts/ndk/arm64-v8a/android.toolchain.cmake
export CMAKE_TOOLCHAIN_FILE_x86_64_linux_android=$PWD/scripts/ndk/x86_64/android.toolchain.cmake
export ANDROID_NDK_ROOT=$NDK_HOME ANDROID_NDK=$NDK_HOME GGML_NATIVE=OFF
host=$(echo "$NDK_HOME"/toolchains/llvm/prebuilt/*)
args="--sysroot=$host/sysroot -I$(echo "$host"/lib/clang/*/include)"
export BINDGEN_EXTRA_CLANG_ARGS_aarch64_linux_android=$args BINDGEN_EXTRA_CLANG_ARGS_x86_64_linux_android=$args
apk=src-tauri/gen/android/app/build/outputs/apk/universal/$kind/app-universal-$kind.apk
# An old APK must never pass for a new one.
[ ! -e "$apk" ] || mv -f "$apk" "$apk.previous"
flag=(); [ "$kind" = debug ] && flag=(--debug)
(cd src-tauri && tauri android build "${flag[@]}" --apk --target "$target")
[ -f "$apk" ] || { echo "No APK was produced." >&2; exit 1; }
echo "$PWD/$apk"
