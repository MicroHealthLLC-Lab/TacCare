#!/bin/sh
# Fetches the speech model that is built into the app, and refuses a changed file.
set -eu
cd "$(dirname "$0")/../models"
f=ggml-tiny.en-q8_0.bin
sum=5bc2b3860aa151a4c6e7bb095e1fcce7cf12c7b020ca08dcec0c6d018bb7dd94
check() { if command -v sha256sum >/dev/null; then echo "$sum  $1" | sha256sum -c - >/dev/null 2>&1; else echo "$sum  $1" | shasum -a 256 -c - >/dev/null 2>&1; fi; }
if [ -f "$f" ] && check "$f"; then echo "$f ok"; exit 0; fi
curl -sSfL -o "$f.part" "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/$f"
check "$f.part" || { echo "Checksum mismatch. Not using $f." >&2; exit 1; }
mv "$f.part" "$f"; echo "$f fetched"
