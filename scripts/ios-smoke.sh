#!/bin/bash
# Installs the simulator build, opens it, and checks that it stays open. Saves a screenshot.
set -euo pipefail
cd "$(dirname "$0")/.."
app=$(find src-tauri/gen/apple/build src-tauri/target -name 'TacCare.app' -type d 2>/dev/null | head -1)
[ -n "$app" ] || { echo "No simulator app was built." >&2; exit 1; }
id=com.microhealth.taccare
dev=$(xcrun simctl list devices available -j | python3 -c "import json,sys; d=json.load(sys.stdin)['devices']; print([x['udid'] for k in sorted(d) if 'iOS' in k for x in d[k] if 'iPhone' in x['name']][-1])")
xcrun simctl bootstatus "$dev" -b
xcrun simctl install "$dev" "$app"
xcrun simctl launch "$dev" "$id"
sleep 25
mkdir -p out; xcrun simctl io "$dev" screenshot out/ios.png
xcrun simctl spawn "$dev" launchctl list | grep "$id" || { echo "The app closed itself." >&2; xcrun simctl spawn "$dev" log show --last 2m --predicate 'process == "TacCare"' | tail -60; exit 1; }
