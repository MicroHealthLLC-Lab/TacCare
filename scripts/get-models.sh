#!/bin/sh
# Fetches the speech model that is built into the app, and refuses a changed file.
set -eu
cd "$(dirname "$0")/../models"
f=ggml-tiny.en-q5_1.bin
sum=c77c5766f1cef09b6b7d47f21b546cbddd4157886b3b5d6d4f709e91e66c7c2b
check() { if command -v sha256sum >/dev/null; then echo "$sum  $1" | sha256sum -c - >/dev/null 2>&1; else echo "$sum  $1" | shasum -a 256 -c - >/dev/null 2>&1; fi; }
if [ -f "$f" ] && check "$f"; then echo "$f ok"; exit 0; fi
curl -sSfL -o "$f.part" "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/$f"
check "$f.part" || { echo "Checksum mismatch. Not using $f." >&2; exit 1; }
mv "$f.part" "$f"; echo "$f fetched"
