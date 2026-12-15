#!/bin/bash
# Fetches Google's LiteRT-LM library for iPhone (Apache 2.0). Needed once before `tauri ios init`.
set -euo pipefail
cd "$(dirname "$0")/../src-tauri"
sum=f7f688d9e76d3648a947f1fa750b4435798fedb6aa15d02df617ead4ef5c9d28
[ -d vendor/CLiteRTLM.xcframework ] && exit 0
mkdir -p vendor && cd vendor
curl -sSfL --retry 3 -o engine.zip https://github.com/google-ai-edge/LiteRT-LM/releases/download/v0.20.1/CLiteRTLM.xcframework.zip
echo "$sum  engine.zip" | shasum -a 256 -c -
unzip -q engine.zip && rm engine.zip
