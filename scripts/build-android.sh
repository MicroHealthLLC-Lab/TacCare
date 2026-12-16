#!/bin/bash
# build-android.sh debug x86_64    an emulator build that tests can drive
# build-android.sh release aarch64 the build for real phones
# build-android.sh inspect x86_64  the release build, minified the same way, that tests can drive
# Needs ANDROID_HOME, NDK_HOME and JAVA_HOME. Prints the APK path, or fails.
set -euo pipefail
cd "$(dirname "$0")/.."
kind=${1:-release}; target=${2:-aarch64}; flag=()
export TACCARE_INSPECT=0
case $kind in
  debug) flag=(--debug) ;;
  inspect) flag=(--features inspect); kind=release; inspect=1; export TACCARE_INSPECT=1 ;;
  release) ;;
  *) echo "Unknown kind: $kind" >&2; exit 2 ;;
esac
./scripts/get-models.sh
export CMAKE_TOOLCHAIN_FILE_aarch64_linux_android=$PWD/scripts/ndk/arm64-v8a/android.toolchain.cmake
export CMAKE_TOOLCHAIN_FILE_x86_64_linux_android=$PWD/scripts/ndk/x86_64/android.toolchain.cmake
export ANDROID_NDK_ROOT=$NDK_HOME ANDROID_NDK=$NDK_HOME GGML_NATIVE=OFF
# The fast instructions for speech. crates/speech checks for them before it starts.
[ "$target" != aarch64 ] || export GGML_CPU_ARM_ARCH=armv8.2-a+dotprod+fp16
# Cargo does not notice that these flags changed, and would keep the old, slow copy.
mark=src-tauri/target/.speech-flags-$target
if [ "$(cat "$mark" 2>/dev/null)" != "${GGML_CPU_ARM_ARCH:-none}" ]; then
  case $target in aarch64|x86_64) (cd src-tauri && cargo clean -p whisper-rs-sys --target "$target-linux-android" --release; cargo clean -p whisper-rs-sys --target "$target-linux-android") ;; esac
  mkdir -p src-tauri/target; echo "${GGML_CPU_ARM_ARCH:-none}" > "$mark"
fi
host=$(echo "$NDK_HOME"/toolchains/llvm/prebuilt/*)
args="--sysroot=$host/sysroot -I$(echo "$host"/lib/clang/*/include)"
export BINDGEN_EXTRA_CLANG_ARGS_aarch64_linux_android=$args BINDGEN_EXTRA_CLANG_ARGS_x86_64_linux_android=$args
apk=src-tauri/gen/android/app/build/outputs/apk/universal/$kind/app-universal-$kind.apk
# An old APK must never pass for a new one.
[ ! -e "$apk" ] || mv -f "$apk" "$apk.previous"
# A release run sets TACCARE_VERSION, and TACCARE_AAB=1 when it has the store key.
[ -z "${TACCARE_VERSION:-}" ] || flag+=(--config "{\"version\":\"$TACCARE_VERSION\"}")
[ "${TACCARE_AAB:-}" != 1 ] || flag+=(--aab)
(cd src-tauri && tauri android build "${flag[@]}" --apk --target "$target")
[ -f "$apk" ] || { echo "No APK was produced." >&2; exit 1; }
# Renamed so that it is never handed out as the release.
if [ -n "${inspect:-}" ]; then mv -f "$apk" "${apk%-release.apk}-inspect.apk"; apk=${apk%-release.apk}-inspect.apk; fi
echo "$PWD/$apk"
