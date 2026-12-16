#!/bin/bash
# check-apk.sh <apk> <version>: refuses to let a wrong APK be published.
set -euo pipefail
apk=$1; want=$2; tools=$(ls -d "$ANDROID_HOME"/build-tools/* | sort -V | tail -1); bad=0
no() { echo "REFUSED: $*" >&2; bad=1; }
info=$("$tools/aapt2" dump badging "$apk")
grep -q "name='com.microhealth.taccare'.*versionName='$want'" <<< "$info" || no "not TacCare $want"
! grep -q application-debuggable <<< "$info" || no "debuggable"
[ "$(unzip -l "$apk" | grep -oE 'lib/[^/]+/' | sort -u)" = lib/arm64-v8a/ ] || no "not arm64 only"
# Location: only Android 10 and 11, which cannot find Bluetooth phones without it.
info=$(sed "/ACCESS_FINE_LOCATION.*maxSdkVersion='30'/d" <<< "$info")
for p in RECEIVE_BOOT_COMPLETED WAKE_LOCK FOREGROUND_SERVICE ACCESS_FINE_LOCATION READ_PHONE_STATE AD_ID; do ! grep -q "permission.*$p" <<< "$info" || no "asks for $p"; done
# Speech is slower without the dot-product instructions.
dump=$(ls "$NDK_HOME"/toolchains/llvm/prebuilt/*/bin/llvm-objdump); tmp=$(mktemp -d); unzip -qo "$apk" lib/arm64-v8a/libtaccare_lib.so -d "$tmp"
[ "$("$dump" -d --mattr=+dotprod "$tmp/lib/arm64-v8a/libtaccare_lib.so" | grep -cE '\b[su]dot\b')" -gt 50 ] || no "built without the fast speech instructions"
rm -rf "$tmp"
"$tools/apksigner" verify "$apk" || no "signature"
! "$tools/apksigner" verify --print-certs "$apk" | grep -q 'CN=Android Debug' || no "signed with the shared debug key"
"$tools/zipalign" -c -P 16 4 "$apk" || no "not aligned for 16 KB pages"
[ $bad = 0 ] && echo "APK is good: $(basename "$apk"), $(stat -c %s "$apk") bytes"
